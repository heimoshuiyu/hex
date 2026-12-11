//! A shortcut's row in General and the other panes' shortcut cards: the
//! recorder, its Reset action, and what the desktop's shortcuts portal
//! granted.

use super::*;
use crate::app_settings::HotkeyBinding;

/// A shortcut's row with what a shortcuts portal granted, and the note when
/// the desktop kept it.
pub(in crate::rune_ui) fn shortcut_rows(
    ui: &Ui,
    p: Paint,
    key: &str,
    glyph: &'static rune::Icon,
    title: &str,
    target: ShortcutTarget,
    purpose: Option<&str>,
) -> Vec<CardRow> {
    let mut control = row()
        .key(format!("{key}-control"))
        .gap(4.0)
        .center_y()
        .child(keys_button(ui, p, target));
    // Paste last dictation's default, offered while the shortcut is
    // something else or off. Cancel's default, Escape, can't be recorded
    // (Escape ends the recorder), so Reset is how it comes back.
    let mut default_note = None;
    let default = match target {
        ShortcutTarget::PasteLast => Some(HotkeyBinding::paste_last_default()),
        ShortcutTarget::Cancel => Some(HotkeyBinding::cancel_default()),
        _ => None,
    };
    if let Some(default) = default {
        let current = s::binding(&ui.settings, target);
        if current.is_none() {
            default_note = Some((
                tr_fill("Default shortcut: {}", &default.keycaps().join("+")),
                p.muted(),
            ));
        }
        if current != Some(&default) {
            let reset = quiet_button(
                p,
                &format!("restore-{key}"),
                tr("Reset"),
                tr("Restore default shortcut"),
                move |ui: &mut Ui| s::restore_default(ui, target, default.clone()),
            );
            control = row().gap(6.0).center_y().child(reset).child(control);
        }
    }
    // While an optional shortcut records, plain ⌫ turns it off.
    let listening =
        matches!(ui.capture, Capture::Listening { target: active, .. } if active == target);
    // Labs › New settings window puts a ⌫ key in the recorder instead.
    let erase_hint = (listening && !p.rows_v2 && s::can_turn_off(target)).then(|| {
        let erase = if cfg!(target_os = "macos") {
            "⌫"
        } else {
            "Backspace"
        };
        (tr_fill("Press {} to turn it off", erase), p.muted())
    });
    let mut rows: Vec<CardRow> = vec![
        icon_described_row(
            p,
            key,
            glyph,
            title,
            erase_hint
                .or(default_note)
                .or_else(|| s::granted(ui, p, target))
                .or_else(|| purpose.map(|purpose| (purpose.to_string(), p.muted()))),
            control,
        )
        .into(),
    ];
    rows.extend(s::refused_note(ui, p, target).map(CardRow::from));
    rows.extend(s::gnome_clash_note(ui, p, target).map(CardRow::from));
    rows
}

/// The inset of an unbound shortcut's "Off" inside its button.
const OFF_PX: f32 = 8.0;

/// A shortcut's keys, pressed to record a new one; while recording, the
/// recorder's prompt in their place.
pub(in crate::rune_ui) fn keys_button(ui: &Ui, p: Paint, target: ShortcutTarget) -> El {
    let c = &p.k.c;
    let face = s::face(ui, target);
    let listening = matches!(
        ui.capture,
        Capture::Listening { target: active, .. } if active == target
    );
    let unbound =
        matches!(face, Face::Shortcut { .. }) && s::binding(&ui.settings, target).is_none();
    let content = match face {
        Face::Listening(_) => s::recorder_face(p, face, true).key("face"),
        Face::Shortcut { saved } => {
            let keys = match s::binding(&ui.settings, target) {
                Some(binding) => {
                    let caps = s::shortcut_caps(binding, false);
                    key_tray(
                        p,
                        "keys",
                        KeySize::Small,
                        caps.iter()
                            .enumerate()
                            .map(|(index, cap)| keycap(p, index, cap, KeySize::Small, false)),
                    )
                }
                None => row().key("off").h(24.0).px(OFF_PX).center().child(
                    text(tr("Off"))
                        .key("label")
                        .font(value_font(p))
                        .color(p.faint()),
                ),
            };
            row()
                .key("face")
                .gap(4.0)
                .center_y()
                .children(saved.then(|| {
                    rune::icon(&rune_theme_opencode::icons::CHECK_SMALL, 16.0)
                        .key("saved")
                        .color(p.success())
                }))
                .child(keys)
        }
    };
    let mut button = row()
        .key(s::hotkey_key(target))
        .role("button")
        .label(s::face_label(face))
        .center_y()
        .padding(2.0)
        // A key tray ends on the control rail; "Off" has no tray, so its
        // word does, and the hover fill hangs past it.
        .mr(if unbound { -3.0 - OFF_PX } else { -3.0 })
        .radius(p.k.radius.md)
        // While listening, keys reach the recorder rather than pressing it again.
        .focusable(!listening)
        .focus_ring(2.0, 0.0, c.border_focus)
        .on_press(move |ui: &mut Ui| s::begin_capture(ui, target))
        .child(col().key("content").child(content));
    if listening {
        button = button.fill(c.bg_button_neutral);
    } else {
        button = button.hover(c.hover).press(c.pressed);
    }
    button
}
