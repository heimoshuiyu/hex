//! Persisted OpenCode Console choices in General's speech model picker.
//!
//! Console authentication and live catalog state deliberately live outside
//! settings: only the selected backend, provider, model, and reasoning
//! variant IDs are saved here.

#[cfg(target_os = "macos")]
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

#[cfg(target_os = "macos")]
static RUNTIME: OnceLock<RwLock<(bool, RemoteTranscriptionSettings)>> = OnceLock::new();

/// Whether this settings snapshot sends hotkey dictations to Console.
pub fn remote_transcription_enabled(settings: &super::AppSettings) -> bool {
    settings.remote_transcription.backend == RemoteTranscriptionBackend::Console
}

#[cfg(target_os = "macos")]
pub(crate) fn apply_runtime(settings: &super::AppSettings) {
    *RUNTIME
        .get_or_init(|| RwLock::new((false, RemoteTranscriptionSettings::default())))
        .write()
        .unwrap_or_else(|error| error.into_inner()) = (
        remote_transcription_enabled(settings),
        settings.remote_transcription.clone(),
    );
}

#[cfg(target_os = "macos")]
pub(crate) fn runtime() -> (bool, RemoteTranscriptionSettings) {
    RUNTIME
        .get_or_init(|| RwLock::new((false, RemoteTranscriptionSettings::default())))
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

#[cfg(target_os = "macos")]
pub(crate) fn runtime_enabled() -> bool {
    runtime().0
}

/// The speech source selected in General's model picker.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteTranscriptionBackend {
    /// Hex's local speech model, whose selection remains in `transcription`.
    #[default]
    Local,
    /// A model provided by the signed-in OpenCode Console account.
    Console,
}

impl RemoteTranscriptionBackend {
    #[cfg(test)]
    pub const ALL: [Self; 2] = [Self::Local, Self::Console];
}

/// The non-secret Console model selection. Empty strings mean no selection;
/// an empty `variant` means the model's Default (no reasoning_effort).
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ConsoleTranscriptionSettings {
    pub provider_key: String,
    pub model_id: String,
    /// One capability reasoning effort ID, empty for Default.
    pub variant: String,
}

/// Console transcription choices. Context switches are used only while the
/// Console card is the selected speech source.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct RemoteTranscriptionSettings {
    pub backend: RemoteTranscriptionBackend,
    pub console: ConsoleTranscriptionSettings,
    /// Allow a screenshot to accompany a Console transcription request.
    pub include_screenshot: bool,
    /// Allow clipboard text to accompany a Console transcription request.
    pub include_clipboard: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_older_file_defaults_to_local_without_context() {
        let settings: RemoteTranscriptionSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.backend, RemoteTranscriptionBackend::Local);
        assert_eq!(settings.console, ConsoleTranscriptionSettings::default());
        assert_eq!(settings.console.variant, "");
        assert!(!settings.include_screenshot);
        assert!(!settings.include_clipboard);
    }

    #[test]
    fn the_console_card_is_the_only_runtime_opt_in() {
        let mut settings = crate::app_settings::AppSettings::default();
        assert!(!remote_transcription_enabled(&settings));
        settings.remote_transcription.backend = RemoteTranscriptionBackend::Console;
        assert!(remote_transcription_enabled(&settings));
    }

    #[test]
    fn only_the_model_selection_and_explicit_context_choices_round_trip() {
        let settings: RemoteTranscriptionSettings = serde_json::from_value(json!({
            "backend": "console",
            "console": {
                "provider_key": "example-provider",
                "model_id": "example-model",
                "variant": "high",
                "access_token": "not persisted",
                "refresh_token": "not persisted",
                "device_code": "not persisted",
                "org_session": "not persisted"
            },
            "include_screenshot": true,
            "include_clipboard": true,
            "access_token": "not persisted",
            "refresh_token": "not persisted",
            "device_code": "not persisted",
            "org_session": "not persisted"
        }))
        .unwrap();

        let saved = serde_json::to_value(settings).unwrap();
        assert_eq!(saved["backend"], "console");
        assert_eq!(saved["console"]["provider_key"], "example-provider");
        assert_eq!(saved["console"]["model_id"], "example-model");
        assert_eq!(saved["console"]["variant"], "high");
        assert_eq!(saved["include_screenshot"], true);
        assert_eq!(saved["include_clipboard"], true);
        assert!(!saved.to_string().contains("not persisted"));
        for section in [&saved, &saved["console"]] {
            for key in [
                "access_token",
                "refresh_token",
                "device_code",
                "org_session",
            ] {
                assert!(section.get(key).is_none());
            }
        }
    }
}
