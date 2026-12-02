//! Finishing a Windows capture: the clip goes to the dictation worker as the
//! job its output stage reads. A Console capture carries its pinned selection
//! only; its one request is built where that stage waits, never on the
//! listener's audio thread.

use super::*;
use crate::transcription::remote::RemoteCapture;
use crate::transcription::remote_worker::{RemotePending, RemoteWorker};

/// The Console transcriber's serial worker. The output stage starts it with
/// the first remote job, and the listener stops it before joining that stage,
/// so a shutdown never waits on a network call. Starting and stopping share
/// one lock, so a job still building its request when the listener stops
/// cannot start a worker the join no longer stops.
#[derive(Clone, Default)]
pub(super) struct RemoteSlot(Arc<Mutex<RemoteState>>);

#[derive(Default)]
struct RemoteState {
    worker: Option<RemoteWorker>,
    /// The listener has begun shutting down: no worker may start or take work.
    stopping: bool,
}

impl RemoteSlot {
    fn submit(
        &self,
        request: crate::transcription::remote::RemoteRequest,
    ) -> Result<RemotePending, String> {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if state.stopping {
            return Err(crate::transcription::remote::failure(
                "remote transcription worker stopped",
            ));
        }
        if state.worker.is_none() {
            state.worker = Some(
                crate::console::shared()
                    .and_then(RemoteWorker::start)
                    .map_err(crate::transcription::remote::failure)?,
            );
        }
        state
            .worker
            .as_ref()
            .expect("the remote worker was just started")
            .submit(request)
    }

    pub(super) fn stop(&self) {
        let worker = {
            let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
            state.stopping = true;
            state.worker.take()
        };
        // Joining no longer depends on this lock: a submit that lost the race
        // sees `stopping` and never starts a replacement.
        if let Some(mut worker) = worker {
            worker.shutdown();
        }
    }
}

/// A Console capture pinned at the press: the output stage builds its request,
/// which collects the capture's clipboard and screenshot context, encodes the
/// clip, and submits it to the remote worker, and then waits for its text.
pub(super) struct RemoteSubmission {
    capture: RemoteCapture,
    samples: Vec<f32>,
    remote: RemoteSlot,
}

impl PendingTranscription for RemoteSubmission {
    fn wait(self: Box<Self>) -> Result<crate::transcription::engine::Transcribed, String> {
        let Self {
            capture,
            samples,
            remote,
        } = *self;
        let request = capture.request(samples, crate::dictation::attachment::FINISH_WAIT_CAP)?;
        remote.submit(request)?.wait()
    }
}

/// What a finished capture became.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Submitted {
    /// The clip went to the dictation worker.
    pub job: bool,
    /// The clip was discarded and every sample was exactly zero: the stream
    /// runs but delivers digital silence (#3228).
    pub digital_silence: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn submit_capture(
    capture: &mut DictationCapture,
    ended_at: CaptureInstant,
    tail: Duration,
    engine: &TranscriptionEngine,
    jobs: &SyncSender<OutputJob>,
    events: &mut EventLog,
    pending: &mut usize,
    print: Option<PrintReply>,
    flavour: crate::dictation::DictationFlavour,
    by_shortcut: bool,
    context: crate::windows::context::PendingContext,
    stop_phrase: Option<String>,
    return_to: Option<crate::windows::paste::CaptureWindow>,
    remote: Option<RemoteCapture>,
    remote_worker: &RemoteSlot,
) -> Result<Submitted> {
    let mut submitted = Submitted::default();
    let no_speech = |print: Option<PrintReply>| {
        if let Some(print) = print {
            print.send(PrintedTranscript::NoSpeech);
        }
    };
    match capture.finish_with_tail(ended_at, tail) {
        Finish::Discard => {
            no_speech(print);
            events.dictation(DictationPhase::Discarded, "")?
        }
        Finish::Transcribe(clip) if clip.is_near_silent() => {
            submitted.digital_silence = clip.is_digital_silence();
            no_speech(print);
            events.dictation(DictationPhase::Discarded, "")?
        }
        Finish::Transcribe(mut clip) => {
            let audio_ms = clip.duration_ms();
            let stream = clip.take_stream();
            let pause_chunks = clip.take_pause_chunks();
            let samples = clip.into_transcription_samples();
            let language = engine
                .held_selection()
                .unwrap_or_else(|| crate::app_settings::transcription_selection().1)
                .language;
            let recording = crate::history::Recording::keep(&samples);
            let transcript: Box<dyn PendingTranscription> = match remote {
                // A Console capture keeps no local stream: its clip waits as
                // the request the output stage builds from it.
                Some(capture) => Box::new(RemoteSubmission {
                    capture,
                    samples,
                    remote: remote_worker.clone(),
                }),
                None => Box::new(engine.finish(stream, pause_chunks, samples)?),
            };
            let job = OutputJob::Dictation(Box::new(Job {
                context,
                transcript,
                audio_ms,
                language,
                recording,
                print,
                flavour,
                by_shortcut,
                stop_phrase,
                return_to,
            }));
            match jobs.try_send(job) {
                Ok(()) => {
                    *pending += 1;
                    submitted.job = true;
                    events.dictation(DictationPhase::Transcribing, "")?;
                }
                Err(TrySendError::Full(_)) => fail(events, "dictation queue is full")?,
                Err(TrySendError::Disconnected(_)) => {
                    return Err(eyre!("Windows dictation worker is unavailable"));
                }
            }
        }
    }
    Ok(submitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::transcription::remote::RemoteRequest;

    fn request() -> RemoteRequest {
        RemoteRequest::new(
            crate::console::RemoteModel {
                provider_key: "opencode".into(),
                model_id: "fixture".into(),
                name: "Fixture".into(),
                image_input: false,
                variants: Vec::new(),
            },
            vec![0.0],
        )
    }

    /// A Console job still building its request when the listener stops must
    /// not start a worker afterwards: the join it escapes would wait on the
    /// network call instead of ending Hex.
    #[test]
    fn a_slot_stopped_before_its_first_submit_never_starts_a_worker() {
        let slot = RemoteSlot::default();
        slot.stop();
        let error = match slot.submit(request()) {
            Ok(_) => panic!("a stopped slot accepted work"),
            Err(error) => error,
        };
        assert!(error.starts_with("Remote transcription: "), "{error}");
        let state = slot.0.lock().unwrap_or_else(|error| error.into_inner());
        assert!(state.worker.is_none());
        drop(state);
        // Stopping again, as the listener's end and the slot's drop both do,
        // changes nothing.
        slot.stop();
    }
}
