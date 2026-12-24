//! The app's menu bar.

use std::ffi::CStr;

use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSMenu};
use objc2_foundation::NSString;
use serde_json::Value;

use super::main_thread::on_main;
use crate::drive::Result;

/// Chooses the menu bar item `path` names, one title per level from the bar
/// down, through the action its `NSMenuItem` sends, so the item does what a
/// click on it does without the menu being drawn.
pub(crate) fn choose_menu_bar(path: Vec<String>) -> Result<Value> {
    on_main(move |main| {
        let (title, parents) = path
            .split_last()
            .ok_or("name the menu bar item to choose")?;
        let mut menu = NSApplication::sharedApplication(main)
            .mainMenu()
            .ok_or("the app has no menu bar")?;
        for parent in parents {
            menu = submenu(&menu, parent)?;
        }

        // Validation sets each item's enabled state, as opening the menu would.
        menu.update();
        let index = menu.indexOfItemWithTitle(&NSString::from_str(title));
        // AppKit raises, and the app aborts, on an index outside the menu.
        let item = (index >= 0)
            .then(|| menu.itemAtIndex(index))
            .flatten()
            .ok_or_else(|| format!("no menu bar item titled {title}"))?;
        if !item.isEnabled() {
            return Err(format!("the menu bar item titled {title} is disabled").into());
        }
        if item.hasSubmenu() {
            return Err(format!("{title} opens a submenu; name one of its items too").into());
        }
        let action = item
            .action()
            .ok_or_else(|| format!("{title} does nothing"))?;
        if ON_SCREEN.contains(&action.name()) {
            return Err(format!(
                "{title} acts on the screen ({}), which the drive route never does",
                action.name().to_string_lossy()
            )
            .into());
        }

        menu.performActionForItemAtIndex(index);
        Ok(Value::Null)
    })?
}

fn submenu(menu: &NSMenu, title: &str) -> Result<Retained<NSMenu>> {
    menu.update();
    let item = menu
        .itemWithTitle(&NSString::from_str(title))
        .ok_or_else(|| format!("no menu bar item titled {title}"))?;
    if !item.isEnabled() {
        return Err(format!("the menu bar item titled {title} is disabled").into());
    }

    item.submenu()
        .ok_or_else(|| format!("{title} has no submenu").into())
}

/// The actions of the standard menu items (muda-0.20.0
/// `platform_impl/macos/mod.rs`, `PredefinedMenuItemType`) that draw a window,
/// move one, or show or hide other apps, on the operator's screen.
const ON_SCREEN: [&CStr; 10] = [
    c"customShowAboutPanel:",
    c"toggleFullScreen:",
    c"performMiniaturize:",
    c"performZoom:",
    c"arrangeInFront:",
    c"hide:",
    c"hideOtherApplications:",
    c"unhideAllApplications:",
    c"orderFrontCharacterPalette:",
    c"startDictation:",
];
