//! The menu bar on a Mac, and the shortcuts every program has there. Without
//! them the bar shows only the program's name, and Cmd+Q does nothing.
//!
//! Quit ends the window's program, as closing the window does. The agent goes
//! on, and so do its copies: only Quit in Settings stops it.

use gpui_kit::{App, KeyBinding, Menu, MenuItem, Window, actions};

use crate::jobs_view::{NewCopy, OpenSettings};

actions!(
    gannet_app,
    [
        /// End this program; the agent goes on.
        Quit,
        /// Hide gannet's window.
        Hide,
        /// Hide the windows of all other programs.
        HideOthers,
        /// Show the windows of all programs again.
        ShowAll,
        /// Close the window, and with it this program.
        CloseWindow,
        /// Put the window into the Dock.
        Minimize,
        /// Make the window as large as the screen allows, or as it was.
        Zoom,
    ]
);

/// Fill the menu bar. The window's own shortcuts have to be bound already:
/// the menus show those they know.
pub fn set_up(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &CloseWindow, cx| in_window(cx, Window::remove_window));
    cx.on_action(|_: &Minimize, cx| in_window(cx, |window| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| in_window(cx, |window| window.zoom_window()));
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-m", Minimize, None),
    ]);
    cx.set_menus([
        Menu::new("gannet").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Hide gannet", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit gannet", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Copy", NewCopy),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        // macOS adds its own entries to a menu of this name.
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
        ]),
    ]);
}

/// Do something with the window in front. Later, as it can't be reached while
/// it handles the key or the click that asks for this.
fn in_window(cx: &mut App, act: fn(&mut Window)) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            let _ = window.update(cx, |_, window, _| act(window));
        }
    });
}
