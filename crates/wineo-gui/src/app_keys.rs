//! Message handlers for keys that no page or dialog consumed first.

use std::ops::ControlFlow;

use iced::{Task, keyboard};

use crate::{App, Early, Message, downloads_page, flow, removal, sidebar};

/// Keys a flow, the notes dialog, or an open summary takes once per press: a held number key,
/// Esc, or Ctrl+Enter would otherwise walk on across pages, and on into the
/// library.
fn once_per_press(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> bool {
    use iced::keyboard::{Key, key::Named};
    match key.as_ref() {
        Key::Named(Named::Escape) => true,
        Key::Named(Named::Enter) => crate::modifiers::primary(modifiers),
        Key::Character(text) => !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// Keys a Library menu or a focused control takes once per press, whatever
/// the modifiers: Esc closes a menu, and Enter and Space pick a row or press
/// a button. Held, their repeats would land on the Library once the menu
/// closes, clearing the marks or starting a game.
fn menu_once_per_press(key: &keyboard::Key) -> bool {
    use iced::keyboard::{Key, key::Named};
    matches!(
        key.as_ref(),
        Key::Named(Named::Escape | Named::Enter | Named::Space) | Key::Character(" ")
    )
}

impl App {
    /// A held key's repeat as the press it repeats, or None when it's a
    /// number key, Esc, or Ctrl+Enter and a flow or a view in the panel's place is open,
    /// or Esc, Enter, or Space while a Library menu is open, or repeats the
    /// key one of them took the first press of, whatever its modifiers are
    /// by now. Any other press forgets the held key.
    ///
    /// In the Library, a press of Esc, Enter, or Space that a widget
    /// captured is held too, menu or not: a menu row's pick reaches `update`
    /// before the key does, so the menu is already closed by then, and the
    /// controls drop repeats themselves. Text fields still get every repeat,
    /// since a widget sees its keys before this does.
    pub(crate) fn unrepeated(&mut self, message: Message) -> Option<Message> {
        let guarded = self.flow.is_some() || self.panel_view_open();
        // The Library itself, with no page or dialog over it.
        let library = !self.panel_hidden();
        let menu = library && (self.library_menu_shown() || self.action_menu.is_some());
        match message {
            Message::KeyRepeat(key, modifiers, status) => {
                // The held key's repeats stay held whatever the modifiers do:
                // Ctrl let go before Enter must not turn the rest of a held
                // Ctrl+Enter into Enter presses.
                let held = self.flow_held_key.as_ref() == Some(&key)
                    || (guarded && once_per_press(&key, modifiers))
                    || (menu && menu_once_per_press(&key));
                (!held).then_some(Message::Key(key, modifiers, status))
            }
            Message::Key(key, modifiers, status) => {
                let captured = library && status == iced::event::Status::Captured;
                let taken = (guarded && once_per_press(&key, modifiers))
                    || ((menu || captured) && menu_once_per_press(&key))
                    // A Settings list closes on a held Esc's first press,
                    // and its repeats would go on to leave the page.
                    || (self.settings.is_some()
                        && status == iced::event::Status::Captured
                        && key == keyboard::Key::Named(keyboard::key::Named::Escape));
                self.flow_held_key = taken.then(|| key.clone());
                Some(Message::Key(key, modifiers, status))
            }
            message => Some(message),
        }
    }

    pub(crate) fn flow_key(
        &mut self,
        key: keyboard::Key,
        modifiers: keyboard::Modifiers,
        status: iced::event::Status,
    ) -> Early {
        use iced::keyboard::{Key, key::Named};
        if sidebar::shortcut(&key, modifiers).is_some() {
            return ControlFlow::Break(Task::none());
        }
        let generation = self.flow_generation;
        let width = self.flow_width();
        let new_choosing = matches!(&self.flow, Some(flow::Page::New(page)) if page.choosing());
        let own = if status == iced::event::Status::Captured {
            None
        } else {
            self.flow.as_mut().unwrap().key(&key, modifiers, width)
        };
        ControlFlow::Continue(if let Some(task) = own {
            task.map(move |event| Message::Flow(generation, event))
        } else {
            match key.as_ref() {
                Key::Character(choice) if matches!(self.flow, Some(flow::Page::Choose(_))) => {
                    let event = match choice {
                        "1" => flow::Event::New,
                        "2" => flow::Event::Prefix,
                        "3" => flow::Event::Heroic,
                        "4" => flow::Event::Steam,
                        "5" => flow::Event::Gog,
                        "6" => flow::Event::Epic,
                        "7" => flow::Event::Emulated,
                        _ => return ControlFlow::Break(Task::none()),
                    };
                    self.flow_update(self.flow_generation, event)
                }
                Key::Character(digit) if new_choosing => {
                    let Some(event) = flow::new::Page::numbered(digit) else {
                        return ControlFlow::Break(Task::none());
                    };
                    self.flow_update(self.flow_generation, event.into())
                }
                Key::Named(Named::Enter) if crate::modifiers::primary(modifiers) => {
                    let generation = self.flow_generation;
                    // Add's submit puts New in its place at once, so focus
                    // lands by the rows before and after, as in flow_update.
                    let before = self.flow.as_ref().and_then(flow::Page::rows);
                    let task = self
                        .flow
                        .as_mut()
                        .unwrap()
                        .submit(self.steamgriddb_available)
                        .map(move |event| Message::Flow(generation, event));
                    let after = self.flow.as_ref().and_then(flow::Page::rows);
                    let land = crate::focus_button::land(before.as_ref(), after.as_ref())
                        .unwrap_or_else(Task::none);
                    Task::batch([
                        task.chain(self.flow_update(generation, flow::Event::AfterSubmit)),
                        land,
                    ])
                }
                // The page's rows took the arrow and moved focus.
                Key::Named(Named::ArrowUp | Named::ArrowDown)
                    if status == iced::event::Status::Captured =>
                {
                    self.flow_rows_reveal()
                }
                Key::Named(Named::Tab) if modifiers.shift() => {
                    iced::widget::operation::focus_previous().chain(self.flow_rows_reveal())
                }
                Key::Named(Named::Tab) => {
                    iced::widget::operation::focus_next().chain(self.flow_rows_reveal())
                }
                Key::Named(Named::Escape)
                    if status != iced::event::Status::Captured && !self.close_prompt =>
                {
                    self.flow_update(self.flow_generation, flow::Event::Back)
                }
                _ => Task::none(),
            }
        })
    }

    /// Shows the open page's focused row, if one of its rows has focus.
    fn flow_rows_reveal(&self) -> Task<Message> {
        self.flow
            .as_ref()
            .and_then(flow::Page::rows)
            .map_or_else(Task::none, |rows| crate::focus_button::reveal(rows.ids))
    }

    pub(crate) fn page_key(
        &mut self,
        key: keyboard::Key,
        modifiers: keyboard::Modifiers,
        status: iced::event::Status,
    ) -> Early {
        let results_tab = self.checkup_key_scope().is_some()
            && key == keyboard::Key::Named(keyboard::key::Named::Tab);
        if !results_tab && let Some(task) = removal::key(self, &key, modifiers, status) {
            return ControlFlow::Break(task);
        }
        // shortcuts::capture normally takes these first. This covers a
        // key an open overlay saw and left uncaptured.
        ControlFlow::Continue(if let Some(section) = sidebar::shortcut(&key, modifiers) {
            if status == iced::event::Status::Captured {
                Task::none()
            } else {
                self.by_key(|app| app.navigate_section(section))
            }
        } else if self.settings.is_some() {
            self.settings_key(&key, modifiers, status == iced::event::Status::Captured)
        } else if self.art_page.is_some() {
            self.art_key(&key, modifiers, status == iced::event::Status::Captured)
        } else if self.feature_page_open() {
            self.feature_key(&key, modifiers, status == iced::event::Status::Captured)
        } else if self.section == sidebar::Section::Downloads {
            downloads_page::key(
                self,
                &key,
                modifiers,
                status == iced::event::Status::Captured,
            )
        } else if crate::modifiers::primary(modifiers)
            && matches!(key.as_ref(), keyboard::Key::Character("n" | "N"))
        {
            self.update(Message::Add)
        } else {
            crate::search_drop::field_focused()
                .map(move |focused| Message::KeyWithFocus(key.clone(), modifiers, status, focused))
        })
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::{Key, Modifiers, key::Named};

    use super::once_per_press;

    #[test]
    fn flows_take_digits_esc_and_ctrl_enter_once_per_press() {
        let none = Modifiers::empty();
        assert!(once_per_press(&Key::Character("3".into()), none));
        assert!(once_per_press(&Key::Named(Named::Escape), none));
        assert!(once_per_press(
            &Key::Named(Named::Enter),
            Modifiers::COMMAND
        ));
        assert!(!once_per_press(&Key::Named(Named::Enter), none));
        assert!(!once_per_press(&Key::Character("a".into()), none));
        assert!(!once_per_press(&Key::Character("".into()), none));
        assert!(!once_per_press(&Key::Named(Named::ArrowDown), none));
    }
}
