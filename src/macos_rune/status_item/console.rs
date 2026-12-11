//! The Speech Model menu's OpenCode Console row.
//!
//! General's Console card is a speech source without a `TranscriptionModelId`,
//! so the menu names and checks it on its own.

use objc2::rc::Retained;
use objc2::sel;
use objc2_app_kit::{NSMenu, NSMenuItem};
use objc2_foundation::{MainThreadMarker, NSString};

use super::StatusItemTarget;
use super::add_item;
use crate::app_settings::AppSettings;
use crate::desktop::tray_menu::console_menu_entry;

/// Adds the Console row above the local models.
pub(super) fn install(
    menu: &NSMenu,
    target: &StatusItemTarget,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let item = add_item(
        menu,
        target,
        "OpenCode Console",
        sel!(selectConsoleModel:),
        mtm,
    );
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    item
}

/// Names and checks the Console row for `settings`.
pub(super) fn update(item: &NSMenuItem, settings: &AppSettings, signed_in: bool) {
    let console = console_menu_entry(settings, signed_in);
    item.setTitle(&NSString::from_str(&console.title));
    item.setState(if console.selected { 1 } else { 0 });
    item.setEnabled(console.enabled);
}

/// Names and checks the Speech Model menu's Console row. Sign-in and the
/// chosen Console model change with settings, not with the local model menu,
/// so this runs on every menu tick rather than the entry-change guard.
pub(in crate::macos_rune) fn update_console(settings: &AppSettings) {
    super::STATUS_ITEM.with(|controller| {
        let controller = controller.borrow();
        let Some(controller) = controller.as_ref() else {
            return;
        };
        update(
            &controller.model_console,
            settings,
            crate::macos_rune::console_signed_in(),
        );
    });
}
