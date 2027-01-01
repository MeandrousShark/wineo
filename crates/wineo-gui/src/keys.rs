use iced::Task;
use iced::keyboard::{Key, Modifiers, key::Named};

use crate::{App, Message, SEARCH_ID};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    None,
    Move(Direction),
    GridFromSearch,
    OpenOrPlay,
    CloseLog,
    ClosePanel,
    ClearSearch,
    FocusSearch,
    ToggleFavorite,
    PickRandom,
    MarkAll,
    MarkSelected,
    ToggleLayout,
    /// Home: the first game.
    First,
    /// End: the last game.
    Last,
    /// PageUp and PageDown: a screenful of rows up or down.
    Page(Direction),
}

pub(crate) fn action(
    key: &Key,
    modifiers: Modifiers,
    search_focused: bool,
    log_open: bool,
    panel_open: bool,
    search_empty: bool,
) -> Action {
    match key.as_ref() {
        Key::Character(character)
            if crate::modifiers::Keys::here().find(modifiers)
                && character.eq_ignore_ascii_case("f") =>
        {
            Action::FocusSearch
        }
        Key::Character("/") if !search_focused => Action::FocusSearch,
        Key::Character(character)
            if crate::modifiers::primary_only(modifiers)
                && !modifiers.alt()
                && character.eq_ignore_ascii_case("l") =>
        {
            Action::ToggleLayout
        }
        Key::Character(character)
            if !search_focused
                && crate::modifiers::primary_only(modifiers)
                && !modifiers.alt()
                && character.eq_ignore_ascii_case("a") =>
        {
            Action::MarkAll
        }
        Key::Named(Named::Space) | Key::Character(" ")
            if !search_focused && !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
        {
            Action::MarkSelected
        }
        // Shift is allowed, so Caps Lock doesn't matter.
        Key::Character(character)
            if !search_focused
                && !(modifiers.control() || modifiers.alt() || modifiers.logo())
                && character.eq_ignore_ascii_case("f") =>
        {
            Action::ToggleFavorite
        }
        Key::Character(character)
            if !search_focused
                && !(modifiers.control() || modifiers.alt() || modifiers.logo())
                && character.eq_ignore_ascii_case("r") =>
        {
            Action::PickRandom
        }
        Key::Named(Named::Escape) if log_open => Action::CloseLog,
        Key::Named(Named::Escape) if panel_open => Action::ClosePanel,
        Key::Named(Named::Escape) if !search_empty => Action::ClearSearch,
        Key::Named(Named::ArrowDown) if search_focused => Action::GridFromSearch,
        Key::Named(Named::ArrowLeft) if !search_focused => Action::Move(Direction::Left),
        Key::Named(Named::ArrowRight) if !search_focused => Action::Move(Direction::Right),
        Key::Named(Named::ArrowUp) if !search_focused => Action::Move(Direction::Up),
        Key::Named(Named::ArrowDown) if !search_focused => Action::Move(Direction::Down),
        Key::Named(Named::Enter) if !search_focused => Action::OpenOrPlay,
        // A focused text field takes Home and End for its own cursor, so
        // these wait for the grid like the arrows do.
        Key::Named(Named::Home) if !search_focused && !jump_modified(modifiers) => Action::First,
        Key::Named(Named::End) if !search_focused && !jump_modified(modifiers) => Action::Last,
        Key::Named(Named::PageUp) if !search_focused && !jump_modified(modifiers) => {
            Action::Page(Direction::Up)
        }
        Key::Named(Named::PageDown) if !search_focused && !jump_modified(modifiers) => {
            Action::Page(Direction::Down)
        }
        _ => Action::None,
    }
}

/// Shift is allowed, as for the letter keys, so Caps Lock doesn't matter.
fn jump_modified(modifiers: Modifiers) -> bool {
    modifiers.control() || modifiers.alt() || modifiers.logo()
}

impl App {
    /// Closing a menu opened from the panel's Actions button hands focus back
    /// to that button. If the panel no longer shows it, the focus is a no-op.
    pub(crate) fn close_action_menu(&mut self) -> Task<Message> {
        self.action_menu = None;
        if std::mem::take(&mut self.action_menu_from_panel) {
            self.refocus(crate::panel::PANEL_ACTIONS_ID)
        } else {
            Task::none()
        }
    }

    /// Shows the control Tab went to, when it's one the panel scrolls.
    pub(crate) fn reveal_tabbed(&self) -> Task<Message> {
        let panel = iced::advanced::widget::operate(crate::library_menu::reveal_focused_with(
            crate::panel::PANEL_SCROLL_ID,
            crate::panel_buttons::REVEAL_ROOM,
        ));
        self.version_reveal().chain(panel.discard())
    }

    pub(crate) fn handle_key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        search_focused: bool,
        captured: bool,
    ) -> Task<Message> {
        if self.dialog_open() {
            return Task::none();
        }
        if self.settings.is_some() {
            return self.settings_key(&key, modifiers, captured);
        }
        if self.art_page.is_some() {
            return self.art_key(&key, modifiers, captured);
        }
        if self.feature_page_open() {
            return self.feature_key(&key, modifiers, captured);
        }
        if self.section == crate::sidebar::Section::Library {
            self.search_focused = search_focused;
        }
        if self.sort_menu_shown() {
            return crate::sort_control::key(self, &key, modifiers);
        }
        if self.filter_menu_shown() {
            return crate::filter_control::key(self, &key, modifiers);
        }
        if self.random_menu_shown() {
            return crate::random_pick::key(self, &key, modifiers);
        }
        if self.more_menu_shown() {
            return crate::more_menu::key(self, &key, modifiers);
        }
        if self.tag_menu_shown() {
            return crate::action_bar::key(self, &key, modifiers);
        }
        if self.bulk_progress_menu_shown() {
            return crate::bulk_progress::key(self, &key, modifiers);
        }
        if self.progress_menu_shown() {
            return crate::panel_progress::key(self, &key, modifiers);
        }
        if let Some(task) = crate::checkup::key(
            self,
            &key,
            modifiers,
            if captured {
                iced::event::Status::Captured
            } else {
                iced::event::Status::Ignored
            },
        ) {
            return task;
        }
        if self.section == crate::sidebar::Section::Downloads {
            return crate::downloads_page::key(self, &key, modifiers, captured);
        }
        if self.section != crate::sidebar::Section::Library {
            return Task::none();
        }
        if self.action_menu.is_some() {
            return self.action_menu_key(&key);
        }
        // Leaving the drop-down's field closes it, keeping the text, so the
        // toolbar's menus can open again and nothing hangs over the grid.
        if self.search_dropdown_shown() && search_focused && !crate::modifiers::primary(modifiers) {
            if key == Key::Named(Named::Tab) && !captured {
                // Collapsed search means Filters is folded, so there's no
                // filter tab, and the version picker isn't near the toolbar.
                self.search_open = false;
                // From the icon, which holds search's place in Tab's order.
                let walk = if modifiers.shift() {
                    iced::widget::operation::focus_previous()
                } else {
                    iced::widget::operation::focus_next()
                };
                return iced::widget::operation::focus(iced::widget::Id::new(
                    crate::search_drop::ICON_ID,
                ))
                .chain(walk);
            }
            // Down only leaves when there's a card to go to.
            if key == Key::Named(Named::ArrowDown) && !self.nowhere_to_go() {
                self.search_open = false;
            }
        }
        if key == Key::Named(Named::Tab)
            && let Some(task) = crate::removal::key(
                self,
                &key,
                modifiers,
                if captured {
                    iced::event::Status::Captured
                } else {
                    iced::event::Status::Ignored
                },
            )
        {
            return task;
        }
        if key == Key::Named(Named::Delete) && modifiers.is_empty() {
            return crate::removal::delete_key(self, search_focused, captured);
        }
        if key == Key::Named(Named::Tab) && !captured && !crate::modifiers::primary(modifiers) {
            if self.filter_tab().is_some() {
                return crate::filter_tab::step(self, modifiers.shift())
                    .chain(self.reveal_tabbed());
            }
            let walk = if modifiers.shift() {
                iced::widget::operation::focus_previous()
            } else {
                iced::widget::operation::focus_next()
            };
            return walk.chain(self.reveal_tabbed());
        }
        if captured
            && !search_focused
            && matches!(
                key,
                Key::Named(
                    Named::ArrowLeft
                        | Named::ArrowRight
                        | Named::ArrowUp
                        | Named::ArrowDown
                        | Named::Enter
                        | Named::Home
                        | Named::End
                        | Named::PageUp
                        | Named::PageDown
                )
            )
        {
            // The picker's builds take Up and Down to move their focus.
            return if matches!(key, Key::Named(Named::ArrowUp | Named::ArrowDown)) {
                self.version_reveal()
            } else {
                Task::none()
            };
        }
        // Marks clear after the log, version picker, results, and context
        // menu, and before the panel.
        if key == Key::Named(Named::Escape)
            && !self.marked.is_empty()
            && !(self.panel_log_visible()
                || self.version_visible()
                || self.checkup_visible()
                || self.action_menu.is_some())
        {
            self.clear_marks();
            return Task::none();
        }
        let coverflow = self.layout == crate::grid_motion::ViewLayout::Coverflow;
        match action(
            &key,
            modifiers,
            search_focused,
            self.panel_log_visible() || self.version_visible(),
            // A panel a card hides stays open for the next game.
            self.panel_open && !self.panel_hidden_by_card(),
            self.search.is_empty(),
        ) {
            Action::None => Task::none(),
            // Collapsed, search opens in its drop-down.
            Action::FocusSearch if self.search_icon => self.open_search(),
            Action::FocusSearch => iced::widget::operation::focus(iced::widget::Id::new(SEARCH_ID))
                .chain(crate::search_drop::field_focused().map(Message::SearchFocusChanged)),
            Action::CloseLog => {
                self.close_log();
                Task::none()
            }
            Action::ClosePanel => {
                self.close_panel();
                Task::none()
            }
            Action::ClearSearch => self.update(Message::SearchChanged(String::new())),
            Action::GridFromSearch => {
                self.interrupt_zoom();
                // With nothing in view there's nowhere to go, so the kept
                // selection and the search's focus both stay.
                if self.nowhere_to_go() {
                    return Task::none();
                }
                let landed = if coverflow {
                    self.step_strip(|_, _| Some(0))
                } else {
                    let old = self.selected.clone();
                    if let Some(first) = self.grid_places().ids.first() {
                        self.set_cursor(first.clone());
                    }
                    if self.selected != old {
                        self.selection_changed();
                    }
                    Task::none()
                };
                iced::advanced::widget::operate(
                    iced::advanced::widget::operation::focusable::unfocus::<()>(),
                )
                .discard()
                .chain(Task::batch([
                    landed,
                    self.scroll_selection(),
                    self.load_visible_art(),
                    self.load_panel_art(),
                ]))
                .chain(crate::search_drop::field_focused().map(Message::SearchFocusChanged))
            }
            Action::Move(direction) if coverflow => self
                .step_strip(|places, current| crate::coverflow::walk(places, current, direction)),
            Action::Move(direction) => {
                self.step_cursor(|places, current| walk(places, current, direction))
            }
            Action::First if coverflow => {
                self.step_strip(|places, _| (!places.strip.is_empty()).then_some(0))
            }
            Action::First => self.step_cursor(|places, _| (!places.ids.is_empty()).then_some(0)),
            Action::Last if coverflow => {
                self.step_strip(|places, _| places.strip.len().checked_sub(1))
            }
            Action::Last => self.step_cursor(|places, _| places.ids.len().checked_sub(1)),
            Action::Page(direction) if coverflow => {
                let covers = self.covers_per_screen();
                self.step_strip(|places, current| {
                    crate::coverflow::page(places, current, direction, covers)
                })
            }
            Action::Page(direction) => {
                let rows = self.rows_per_screen();
                self.step_cursor(|places, current| page(places, current, direction, rows))
            }
            // Same rule as Enter: only a shown card, and only when nothing
            // else has the keys.
            Action::ToggleFavorite => {
                if captured
                    || self.panel_takes_keys()
                    || !self.selected_shown()
                    || self.panel_hidden_by_card()
                {
                    return Task::none();
                }
                match self.selected.clone() {
                    Some(name) => self.toggle_flag(&name, crate::library_actions::Flag::Favorite),
                    None => Task::none(),
                }
            }
            // Same scope as favoriting: nothing else has the keys. A card
            // doesn't need to be selected.
            Action::PickRandom => {
                if captured || self.panel_takes_keys() {
                    return Task::none();
                }
                self.update(Message::Random(crate::random_pick::Event::Pick))
            }
            // Search has no use for Ctrl+L, but anything else that took it
            // keeps it.
            Action::ToggleLayout => {
                if captured && !search_focused {
                    return Task::none();
                }
                self.update(Message::Layout(crate::layout_switch::Event::Toggle))
            }
            // A captured Ctrl+A is the log's or the search's own select all.
            Action::MarkAll => {
                if captured || !self.marking_keys_free() {
                    return Task::none();
                }
                self.mark_all();
                Task::none()
            }
            // A focused button takes Space only when it isn't a repeat, so
            // whether anything has focus is asked rather than read from the
            // capture.
            Action::MarkSelected => {
                if captured
                    || !self.marking_keys_free()
                    || !self.selected_shown()
                    || self.panel_hidden_by_card()
                {
                    return Task::none();
                }
                iced::advanced::widget::operate(
                    iced::advanced::widget::operation::focusable::count(),
                )
                .map(|count| Message::SpaceFocus(count.focused.is_some()))
            }
            Action::OpenOrPlay => {
                // A collapsed section's card opens it. Its games aren't
                // shown, so this comes before the shown selection's check.
                if self.panel_hidden_by_card()
                    && self.action_menu.is_none()
                    && let Some(key) = self.header_cursor().cloned()
                {
                    return self.open_collapsed(key);
                }
                if self.panel_takes_keys() || !self.selected_shown() {
                    Task::none()
                } else if self.panel_open {
                    self.start_selected()
                } else if let Some(name) = self.selected.clone() {
                    self.update(Message::OpenCard(name))
                } else {
                    Task::none()
                }
            }
        }
    }

    /// Moves the cursor to the slot `pick` chooses from where it is now, a
    /// card or a section's header, and brings it into view.
    fn step_cursor(
        &mut self,
        pick: impl FnOnce(&crate::grid_motion::Places, Option<Spot>) -> Option<usize>,
    ) -> Task<Message> {
        self.interrupt_zoom();
        let old = self.selected.clone();
        let places = self.grid_places();
        // A selection the filters hide stays put when there's nothing to
        // move to.
        if places.ids.is_empty() {
            return Task::none();
        }
        // The arrows walk slots, so stepping onto another copy of the
        // selected game moves the cursor and leaves the panel. A cursor on
        // a header starts from there.
        let current = match self.header_cursor().and_then(|key| {
            places
                .headers
                .iter()
                .position(|place| &place.header.key == key)
        }) {
            Some(header) => Some(Spot::Header(header)),
            None => self.selected_index(&places).map(Spot::Card),
        };
        if let Some(next) = pick(&places, current) {
            self.set_cursor(places.ids[next].clone());
            self.player_chose(Some(places.ids[next].name()));
        }
        if self.selected != old {
            self.selection_changed();
        }
        Task::batch([
            self.scroll_selection(),
            self.load_visible_art(),
            self.load_panel_art(),
        ])
    }

    /// How many rows PageUp and PageDown move: the rows that fit in the
    /// view at once, at least one.
    fn rows_per_screen(&self) -> usize {
        let gap = crate::grid_motion::row_gap(self.layout);
        let tallest = self
            .grid_places()
            .slots
            .iter()
            .map(|slot| slot.height)
            .fold(0.0, f32::max);
        if tallest <= 0.0 {
            return 1;
        }
        ((self.viewport_height + gap) / (tallest + gap))
            .floor()
            .max(1.0) as usize
    }

    /// Nothing is in view to move to: no card, and in coverflow no
    /// collapsed section's card either.
    fn nowhere_to_go(&self) -> bool {
        let places = self.grid_places();
        places.ids.is_empty() && places.strip.is_empty()
    }

    /// The selected game has a copy in view: shown, and not only in
    /// collapsed sections (plan 0062, question 22).
    pub(crate) fn selected_shown(&self) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|name| self.grid_places().first(name).is_some())
    }

    pub(crate) fn selection_changed(&mut self) {
        self.close_log();
        self.close_checkup();
        self.target = self
            .selected
            .as_ref()
            .and_then(|name| self.cards.iter().find(|card| &card.name == name))
            .and_then(|card| card.default_target.clone());
        self.panel_error = None;
        self.panel_note = None;
        if self.panel_open
            && let Some(name) = self.selected.clone()
        {
            self.show_held_switch(&name);
        }
    }

    /// Brings the card the cursor is on into view, now or, while the grid
    /// moves, once it settles.
    pub(crate) fn scroll_selection(&mut self) -> Task<Message> {
        // The strip has no scroll: the cursor's stop goes to the middle.
        if self.layout == crate::grid_motion::ViewLayout::Coverflow {
            self.center_strip();
            return Task::none();
        }
        let Some(name) = self.selected.clone() else {
            return Task::none();
        };
        if self.grid_motion.active() || self.zooming.moving() {
            // The copy is found again when it fires, so it follows the
            // cursor meanwhile.
            self.grid_scroll_after_settle = Some(name);
        }
        // A selection the grid doesn't show has no card to find.
        let Some(slot) = self.selected_slot() else {
            return Task::none();
        };
        let generation = self.grid_revision();
        crate::grid_motion::locate_card(&slot)
            .map(move |bounds| Message::GridCardLocated(slot.clone(), generation, bounds))
    }
}

/// Where the cursor is: on a card's slot, or on a section's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    Card(usize),
    Header(usize),
}

/// The slot an arrow moves the cursor to from `current`, the first slot
/// without one. Left and Right follow the shown order and wrap; from a
/// header they go to the cards either side of it. Up and Down go to the
/// nearest row above or below by where the slots sit, so they cross
/// section headers, and land on the slot whose middle is nearest the
/// cursor's, the leftmost on a tie; from a header that's the row's first.
/// With no row there, the cursor stays: `None` from a header.
pub(crate) fn walk(
    places: &crate::grid_motion::Places,
    current: Option<Spot>,
    direction: Direction,
) -> Option<usize> {
    let count = places.slots.len();
    if count == 0 {
        return None;
    }
    let (here, middle, before, after) = match current {
        None => return Some(0),
        Some(Spot::Card(index)) => {
            let here = places.slots[index];
            (here, here.center_x(), index + count - 1, index + 1)
        }
        Some(Spot::Header(header)) => {
            let place = places.headers.get(header)?;
            let at = place.header.at;
            (place.slot, place.slot.x, at + count - 1, at)
        }
    };
    let stay = match current {
        Some(Spot::Card(index)) => Some(index),
        _ => None,
    };
    let row = match direction {
        Direction::Left => return Some(before % count),
        Direction::Right => return Some(after % count),
        Direction::Up => places
            .slots
            .iter()
            .map(|slot| slot.y)
            .filter(|y| *y < here.y)
            .reduce(f32::max),
        Direction::Down => places
            .slots
            .iter()
            .map(|slot| slot.y)
            .filter(|y| *y > here.y)
            .reduce(f32::min),
    };
    let Some(row) = row else {
        return stay;
    };
    places
        .slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.y == row)
        .min_by(|(_, a), (_, b)| {
            (a.center_x() - middle)
                .abs()
                .total_cmp(&(b.center_x() - middle).abs())
        })
        .map(|(index, _)| index)
}

/// The slot PageUp or PageDown moves the cursor to: `rows` steps of the
/// arrow, stopping at the first or last row rather than wrapping.
pub(crate) fn page(
    places: &crate::grid_motion::Places,
    current: Option<Spot>,
    direction: Direction,
    rows: usize,
) -> Option<usize> {
    let mut at = walk(places, current, direction)?;
    // With nothing under the cursor the first press lands on the first
    // card, like an arrow, instead of going on from there.
    if current.is_none() {
        return Some(at);
    }
    // The arrow stays on the card at the first or last row, so more steps
    // than rows left end there.
    for _ in 1..rows {
        at = walk(places, Some(Spot::Card(at)), direction).unwrap_or(at);
    }
    Some(at)
}

/// The arrows on one uniform grid, as the art picker's are. `walk` moves
/// the same way over a flat library.
pub(crate) fn move_index(
    selected: Option<usize>,
    count: usize,
    columns: usize,
    direction: Direction,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let Some(index) = selected else {
        return Some(0);
    };
    let columns = columns.max(1);
    let column = index % columns;
    let row = index / columns;
    let last_row = (count - 1) / columns;
    Some(match direction {
        Direction::Left => (index + count - 1) % count,
        Direction::Right => (index + 1) % count,
        Direction::Up if row > 0 => (row - 1) * columns + column,
        Direction::Up => index,
        Direction::Down if row < last_row => ((row + 1) * columns + column).min(count - 1),
        Direction::Down => index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movement_wraps_and_clamps_partial_rows() {
        assert_eq!(move_index(None, 5, 3, Direction::Down), Some(0));
        assert_eq!(move_index(Some(2), 5, 3, Direction::Down), Some(4));
        assert_eq!(move_index(Some(3), 5, 3, Direction::Down), Some(3));
        assert_eq!(move_index(Some(3), 5, 3, Direction::Up), Some(0));
        assert_eq!(move_index(Some(2), 5, 3, Direction::Up), Some(2));
        assert_eq!(move_index(Some(2), 5, 3, Direction::Right), Some(3));
        assert_eq!(move_index(Some(0), 5, 3, Direction::Left), Some(4));
        assert_eq!(move_index(Some(4), 5, 3, Direction::Right), Some(0));
        assert_eq!(move_index(Some(0), 0, 3, Direction::Right), None);
        assert_eq!(move_index(Some(1), 3, 1, Direction::Down), Some(2));
        assert_eq!(move_index(Some(3), 7, 4, Direction::Down), Some(6));
        assert_eq!(move_index(Some(4), 7, 4, Direction::Down), Some(4));
        let down = move_index(Some(3), 6, 5, Direction::Down);
        assert_eq!(down, Some(5));
        assert_eq!(move_index(down, 6, 5, Direction::Up), Some(0));
    }
    #[test]
    fn escape_order_and_search_focus() {
        let esc = Key::Named(Named::Escape);
        assert_eq!(
            action(&esc, Modifiers::empty(), false, true, true, false),
            Action::CloseLog
        );
        assert_eq!(
            action(&esc, Modifiers::empty(), false, false, true, false),
            Action::ClosePanel
        );
        assert_eq!(
            action(&esc, Modifiers::empty(), false, false, false, false),
            Action::ClearSearch
        );
        assert_eq!(
            action(
                &Key::Named(Named::ArrowLeft),
                Modifiers::empty(),
                true,
                false,
                false,
                false
            ),
            Action::None
        );
        assert_eq!(
            action(
                &Key::Named(Named::ArrowDown),
                Modifiers::empty(),
                true,
                false,
                false,
                false
            ),
            Action::GridFromSearch
        );
    }

    fn letter(letter: &str, held: Modifiers) -> Action {
        let key = Key::Character(letter.into());
        action(&key, held, false, false, false, true)
    }

    #[test]
    fn layout_and_mark_all_reject_the_other_key_and_find_does_on_macos() {
        use crate::modifiers::{Keys, tests::pretend};
        for keys in [Keys::LINUX, Keys::MACOS] {
            let _keys = pretend(keys);
            let both = keys.primary | keys.other;
            for (key, does) in [
                ("l", Action::ToggleLayout),
                ("a", Action::MarkAll),
                ("f", Action::FocusSearch),
            ] {
                assert_eq!(letter(key, keys.primary), does, "{keys:?}");
                assert_eq!(letter(key, keys.other), Action::None, "{keys:?} {key}");
            }
            assert_eq!(letter("l", both), Action::None, "{keys:?}");
            assert_eq!(letter("a", both), Action::None, "{keys:?}");
            // Ctrl+Cmd+F is macOS's full screen key; Linux has always found.
            let found = if keys.macos() {
                Action::None
            } else {
                Action::FocusSearch
            };
            assert_eq!(letter("f", both), found, "{keys:?}");
        }
    }
}

#[cfg(test)]
mod jump_tests;
