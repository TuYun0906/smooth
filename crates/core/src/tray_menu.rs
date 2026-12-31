//! Focus transitions while an app shows a menu for its tray icon.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuFocus {
    #[default]
    Waiting,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foreground {
    Panel,
    Owner,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    KeepWaiting,
    WatchPopup,
    TrackOwner,
    WaitForExit,
    Clear,
    Close,
    Restore,
}

/// A click on the panel should leave its controls usable. The app's ordinary
/// taskbar windows are outside its popup, even though they share a process.
pub fn press(target: Foreground, task_window: bool) -> Action {
    match target {
        Foreground::Panel => Action::Clear,
        Foreground::Owner if !task_window => Action::KeepWaiting,
        Foreground::Owner | Foreground::Elsewhere => Action::Close,
    }
}

impl MenuFocus {
    /// A context menu can be a separate, non-activating window. A timeout can end
    /// our bookkeeping, but must never take focus from the app and dismiss its UI.
    pub fn context_change(self, foreground: Foreground, settled: bool, popup: bool, task_window: bool) -> Action {
        match (foreground, settled) {
            _ if popup => Action::WatchPopup,
            (Foreground::Owner, true) if task_window => Action::Close,
            (Foreground::Owner, true) => Action::Clear,
            _ => self.change(foreground, settled, true),
        }
    }

    pub fn change(self, foreground: Foreground, settled: bool, owner_alive: bool) -> Action {
        match (self, foreground, settled) {
            (_, Foreground::Owner, _) => Action::TrackOwner,
            (Self::App, Foreground::Panel, _) | (_, Foreground::Panel, true) => Action::Clear,
            // Activation can be transient while the tray window hands over to a popup.
            // An actual press is handled separately, without waiting on either timer.
            (Self::Waiting, _, false) => Action::KeepWaiting,
            (Self::App, Foreground::Elsewhere, false) => Action::WaitForExit,
            (Self::App, Foreground::Elsewhere, true) if !owner_alive => Action::Restore,
            (_, Foreground::Elsewhere, true) => Action::Close,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_activation_during_a_second_click_does_not_cancel_the_handoff() {
        assert_eq!(MenuFocus::Waiting.change(Foreground::Panel, false, true), Action::KeepWaiting);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Owner, false, true), Action::TrackOwner);
        assert_eq!(MenuFocus::App.change(Foreground::Panel, false, true), Action::Clear);
    }

    #[test]
    fn exit_returns_to_the_tray_but_switching_away_dismisses_it() {
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, false, true), Action::WaitForExit);
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, true, false), Action::Restore);
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, true, true), Action::Close);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Elsewhere, true, false), Action::Close);
    }

    #[test]
    fn outside_click_cancels_a_menu_handoff_without_waiting_for_the_timer() {
        assert_eq!(MenuFocus::Waiting.change(Foreground::Elsewhere, false, true), Action::KeepWaiting);
        assert_eq!(press(Foreground::Elsewhere, false), Action::Close);
        assert_eq!(press(Foreground::Panel, false), Action::Clear);
    }

    #[test]
    fn clicking_the_apps_main_window_is_different_from_clicking_its_submenu() {
        assert_eq!(press(Foreground::Owner, true), Action::Close);
        assert_eq!(press(Foreground::Owner, false), Action::KeepWaiting);
    }

    #[test]
    fn tray_popup_survives_idle_checks_without_activation() {
        for focus in [MenuFocus::Waiting, MenuFocus::App] {
            for front in [Foreground::Owner, Foreground::Panel, Foreground::Elsewhere] {
                for _ in 0..5 {
                    assert_eq!(focus.context_change(front, true, true, false), Action::WatchPopup);
                }
            }
        }
        assert_eq!(press(Foreground::Elsewhere, false), Action::Close);
        assert_eq!(MenuFocus::App.context_change(Foreground::Panel, true, false, false), Action::Clear);
    }

    #[test]
    fn a_tray_context_timeout_never_takes_the_keyboard_from_an_app() {
        for focus in [MenuFocus::Waiting, MenuFocus::App] {
            assert_eq!(focus.context_change(Foreground::Owner, true, false, false), Action::Clear);
            assert_eq!(focus.context_change(Foreground::Owner, true, false, true), Action::Close);
            assert_eq!(focus.context_change(Foreground::Elsewhere, true, false, false), Action::Close);
            assert_eq!(focus.context_change(Foreground::Owner, false, false, false), Action::TrackOwner);
        }
    }
}
