//! Application actions and keyboard dispatch.

use gpui::{actions, KeyBinding};

use crate::ui::text_input;

actions!(
    rgmusic,
    [
        PlayPause,
        NextTrack,
        PrevTrack,
        VolumeUp,
        VolumeDown,
        ToggleSidebar,
        FocusSearch,
        OpenSettings,
        ToggleTheme,
        CloseOverlay,
        QuitApp,
    ]
);

pub fn bindings() -> Vec<KeyBinding> {
    let ctx = Some("RGmusic");
    vec![
        KeyBinding::new("space", PlayPause, ctx),
        KeyBinding::new("ctrl-right", NextTrack, ctx),
        KeyBinding::new("ctrl-left", PrevTrack, ctx),
        KeyBinding::new("ctrl-up", VolumeUp, ctx),
        KeyBinding::new("ctrl-down", VolumeDown, ctx),
        KeyBinding::new("ctrl-b", ToggleSidebar, ctx),
        KeyBinding::new("ctrl-f", FocusSearch, ctx),
        KeyBinding::new("ctrl-,", OpenSettings, ctx),
        KeyBinding::new("ctrl-t", ToggleTheme, ctx),
        KeyBinding::new("escape", CloseOverlay, ctx),
        KeyBinding::new("ctrl-q", QuitApp, ctx),
        // text input
        KeyBinding::new("backspace", text_input::Backspace, Some("TextInput")),
        KeyBinding::new("delete", text_input::Delete, Some("TextInput")),
        KeyBinding::new("left", text_input::Left, Some("TextInput")),
        KeyBinding::new("right", text_input::Right, Some("TextInput")),
        KeyBinding::new("shift-left", text_input::SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", text_input::SelectRight, Some("TextInput")),
        KeyBinding::new("home", text_input::Home, Some("TextInput")),
        KeyBinding::new("end", text_input::End, Some("TextInput")),
        KeyBinding::new("ctrl-a", text_input::SelectAll, Some("TextInput")),
        KeyBinding::new("ctrl-v", text_input::Paste, Some("TextInput")),
        KeyBinding::new("ctrl-c", text_input::Copy, Some("TextInput")),
        KeyBinding::new("ctrl-x", text_input::Cut, Some("TextInput")),
        KeyBinding::new("enter", text_input::Submit, Some("TextInput")),
    ]
}
