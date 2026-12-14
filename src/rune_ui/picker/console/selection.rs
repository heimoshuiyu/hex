//! Console catalog choices: the provider/model lists, the first-login
//! default, reasoning variants, the control width, and the signed-in fixture.

use super::super::super::controls::Paint;
use super::super::super::general::quiet_select_width;
use super::{AuthState, Busy, State};
use crate::app_settings::RemoteTranscriptionBackend;
use crate::console::RemoteModel;
use crate::desktop::i18n::tr;
use crate::rune_ui::Ui;

pub(super) fn auth_status(state: &State) -> &'static str {
    match (&state.auth, state.busy) {
        (_, Some(Busy::Status)) => tr("Checking…"),
        (_, Some(Busy::Login)) => tr("Signing in…"),
        (_, Some(Busy::Catalog)) => tr("Loading models…"),
        (_, Some(Busy::Refresh)) => tr("Refreshing…"),
        (_, Some(Busy::Logout)) => tr("Signing out…"),
        (AuthState::Unknown, None) => tr("Checking…"),
        (AuthState::SignedOut, None) => tr("Signed out"),
        (AuthState::SignedIn, None) => tr("Signed in"),
    }
}

/// General's speech row: the chosen Console model and the account state,
/// without making the retained local model look active.
pub(in crate::rune_ui) fn general_summary(ui: &Ui) -> String {
    let model = if ui.settings.remote_transcription.console.model_id.is_empty() {
        tr("Choose a model").to_owned()
    } else {
        ui.settings.remote_transcription.console.model_id.clone()
    };
    format!("{} · {}", model, auth_status(&ui.picker.console))
}

/// A long BYOK `name · id` may widen the Model control only so far; the
/// card's content rail leaves room for this and the row's label.
const MAX_SELECT_WIDTH: f32 = 520.0;

/// The Model or Variant control's width: every label, capped so an extreme
/// catalog name can never push the row outside the Console card.
pub(super) fn select_width(p: Paint, labels: &[String]) -> f32 {
    quiet_select_width(p, labels).min(MAX_SELECT_WIDTH)
}

/// The Variant select's choices and selected index. Default is first; a
/// saved ID the current catalog no longer lists is appended as itself, so
/// the field never shows Default while the request would still send it.
pub(super) fn variant_choices(model: &RemoteModel, saved: &str) -> (Vec<String>, usize) {
    let saved = saved.trim();
    let mut choices = vec![tr("Default").to_owned()];
    choices.extend(model.variants.iter().cloned());
    let default = saved.is_empty() || saved.eq_ignore_ascii_case("default");
    if !default
        && !model
            .variants
            .iter()
            .any(|variant| variant.as_str() == saved)
    {
        choices.push(saved.to_owned());
    }
    let selected = if default {
        0
    } else {
        choices
            .iter()
            .position(|choice| choice.as_str() == saved)
            .unwrap_or(0)
    };
    (choices, selected)
}

pub(super) fn providers(models: &[RemoteModel], screenshot: bool) -> Vec<String> {
    let mut providers: Vec<String> = models
        .iter()
        .filter(|model| !screenshot || model.image_input)
        .map(|model| model.provider_key.clone())
        .collect();
    providers.sort();
    providers.dedup();
    providers
}

pub(super) fn models_for(
    models: &[RemoteModel],
    provider: &str,
    screenshot: bool,
) -> Vec<RemoteModel> {
    models
        .iter()
        .filter(|model| model.provider_key == provider && (!screenshot || model.image_input))
        .cloned()
        .collect()
}

/// Console's General audio model: the first choice when no provider is saved.
const DEFAULT_PROVIDER: &str = "opencode";
const DEFAULT_MODEL: &str = "gemini-4-hydrogen";

/// The model to save when no provider is selected. `models` keeps the
/// catalog's (provider, model) order, so `min_by_key` returns the first
/// minimum and the fallback is stable; the screenshot filter keeps every
/// choice image-capable.
pub(super) fn default_model(models: &[RemoteModel], screenshot: bool) -> Option<&RemoteModel> {
    models
        .iter()
        .filter(|model| !screenshot || model.image_input)
        .min_by_key(|model| {
            (
                !(model.provider_key == DEFAULT_PROVIDER && model.model_id == DEFAULT_MODEL),
                model.provider_key != DEFAULT_PROVIDER,
            )
        })
}

/// The first sign-in's variant: `low` when the model offers it, otherwise
/// Default (an empty variant).
pub(super) fn login_variant(model: &RemoteModel) -> String {
    model
        .variants
        .iter()
        .find(|variant| variant.eq_ignore_ascii_case("low"))
        .cloned()
        .unwrap_or_default()
}

/// The Console card with one long `name · id`, for the model-menu width
/// test. Only the Linux test harness (`rune_ui::tests`) consumes it, so it
/// follows that harness's gate; other targets would see it as dead code.
#[cfg(all(test, target_os = "linux"))]
pub(in crate::rune_ui) fn fixture_long(ui: &mut Ui) {
    fixture(ui);
    ui.picker.console.models = vec![RemoteModel {
        provider_key: "opencode".into(),
        model_id: "gemini-4-hydrogen".into(),
        name: "Gemini 4 Hydrogen".into(),
        image_input: true,
        variants: vec!["low".into(), "high".into()],
    }];
    ui.settings.remote_transcription.console.model_id = "gemini-4-hydrogen".into();
}

/// General's signed-in Console card with the catalog and account state a
/// scene needs.
pub(in crate::rune_ui) fn fixture(ui: &mut Ui) {
    ui.settings.labs.console_dictation = true;
    ui.settings.remote_transcription.backend = RemoteTranscriptionBackend::Console;
    ui.picker.console.auth = super::AuthState::SignedIn;
    ui.picker.console.models = vec![
        RemoteModel {
            provider_key: "opencode".into(),
            model_id: "audio-general".into(),
            name: "General audio".into(),
            image_input: false,
            variants: Vec::new(),
        },
        RemoteModel {
            provider_key: "opencode".into(),
            model_id: "audio-vision".into(),
            name: "Vision audio".into(),
            image_input: true,
            variants: vec!["low".into(), "medium".into(), "high".into()],
        },
    ];
    ui.picker.console.models_loaded = true;
    ui.settings.remote_transcription.console.provider_key = "opencode".into();
    ui.settings.remote_transcription.console.model_id = "audio-vision".into();
}
