//! The Speech Model menu's OpenCode Console row.
//!
//! General's Console card is a speech source without a `TranscriptionModelId`,
//! so the menu names and checks it on its own.

use objc2::rc::Retained;
use objc2::sel;
use objc2_app_kit::{NSMenu, NSMenuItem};
use objc2_foundation::{MainThreadMarker, NSString};

use super::StatusItemTarget;
use super::menu_items::add_item;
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
