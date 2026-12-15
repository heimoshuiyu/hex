//! Local OCR context for one dictation capture.
//!
//! The quiet focused-window capture starts at the shortcut press so its OCR
//! runs while the person speaks. The result is memory-only and belongs to this
//! capture; failures and timeouts simply leave the dictation without a prompt.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::dictation::attachment::{ContextPart, capture_window_image};
use crate::dictation::ocr;

/// The local transcription waits at most this long for a capture's OCR text
/// inside its inference task, never on the audio or hotkey path.
pub(crate) const OCR_WAIT_CAP: Duration = Duration::from_millis(1500);

/// One capture's in-flight local OCR read.
#[derive(Default)]
pub(crate) struct OcrCapture {
    read: Option<mpsc::Receiver<String>>,
}

impl OcrCapture {
    /// Starts one background OCR read when the Labs switch is on, the selected
    /// model reads prompts (Whisper/Qwen3-ASR), and this capture is local.
    pub(crate) fn start_for_capture(remote_pinned: bool) -> Self {
        if remote_pinned
            || !crate::labs::local_ocr()
            || !crate::dictation::vocabulary::uses_ocr_prompt()
        {
            return Self::default();
        }
        ocr::prepare();
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("hex-screen-ocr".into())
            .spawn(move || {
                let started = Instant::now();
                let text = match capture_window_image() {
                    ContextPart::Captured(image) => match ocr::recognize_jpeg(&image.bytes) {
                        Ok(text) => {
                            let text = text.trim().to_owned();
                            (!text.is_empty()).then_some(text)
                        }
                        Err(error) => {
                            tracing::debug!(%error, "local OCR did not read the window screenshot");
                            None
                        }
                    },
                    part => {
                        tracing::debug!(
                            screenshot_status = ?part.status(),
                            "local OCR skipped: no focused-window screenshot"
                        );
                        None
                    }
                };
                tracing::debug!(
                    elapsed_ms = started.elapsed().as_millis() as u64,
                    chars = text.as_ref().map_or(0, |text| text.chars().count()),
                    "local OCR context finished"
                );
                // Screen text is private. Only an explicit HEX_OCR_DEBUG=1
                // puts the recognized text in the owner-only logs.
                if std::env::var("HEX_OCR_DEBUG").as_deref() == Ok("1") {
                    match text.as_deref() {
                        Some(text) => tracing::info!(ocr_text = %text, "local OCR text"),
                        None => tracing::info!(ocr_text = "", "local OCR text"),
                    }
                }
                if let Some(text) = text {
                    let _ = sender.send(text);
                }
            });
        if spawned.is_err() {
            return Self::default();
        }
        Self {
            read: Some(receiver),
        }
    }

    /// Takes this capture's OCR text, waiting up to `wait` for a read that is
    /// still running. Called on the inference worker, not the hotkey path.
    pub(crate) fn take_wait(&mut self, wait: Duration) -> Option<String> {
        let read = self.read.take()?;
        match read.recv_timeout(wait) {
            Ok(text) if !text.trim().is_empty() => Some(text),
            Ok(_) | Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

/// Runs a transcription with this capture's OCR prompt (waiting at most
/// [`OCR_WAIT_CAP`] if still in flight). Absence leaves the prompt unchanged.
pub(crate) fn with_ocr_prompt<R>(ocr: Option<&mut OcrCapture>, work: impl FnOnce() -> R) -> R {
    let prompt = ocr.and_then(|ocr| ocr.take_wait(OCR_WAIT_CAP));
    crate::dictation::vocabulary::for_capture_prompt(prompt.as_deref(), work)
}
