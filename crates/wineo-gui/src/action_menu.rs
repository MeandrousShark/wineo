//! The Actions menu's rows, its keys, and where it opens: at the pointer
//! from a card's right-click, and under the panel's Actions button from
//! there.

use iced::keyboard::{Key, key::Named};
use iced::widget::Id;
use iced::{Rectangle, Task};
use wineo_core::capabilities::Feature;

use crate::language::tr;
use crate::library_actions::{Event, Flag};
use crate::{App, Message};

/// The menu's rows between its name and Close.
pub(crate) const SCROLL_ID: &str = "action-menu-scroll";
const CLOSE_ID: &str = "action-menu-close";

pub(crate) enum Item {
    Row(Box<Row>),
    Divider,
}

impl Item {
    fn row(row: Row) -> Self {
        Self::Row(Box::new(row))
    }
}

/// One row of the menu, with what choosing it sends.
pub(crate) struct Row {
    pub(crate) id: &'static str,
    pub(crate) label: String,
    /// Remove, drawn in red.
    pub(crate) danger: bool,
    pub(crate) enabled: bool,
    pub(crate) message: Message,
}

impl Row {
    fn new(id: &'static str, label: String, message: Message) -> Self {
        Self {
            id,
            label,
            danger: false,
            enabled: true,
            message,
        }
    }

    fn when(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn close() -> Self {
        Self::new(CLOSE_ID, tr!("menu-close"), Message::CloseMenu)
    }
}

impl App {
    /// The menu of `name` between its header and Close. `removal_reason` is
    /// why it can't be removed now, if it can't.
    pub(crate) fn action_menu_items(&self, name: &str, removal_reason: Option<&str>) -> Vec<Item> {
        let owned = || name.to_owned();
        let card = self.cards.iter().find(|card| card.name == name);
        // A Linux-only game runs nothing here, not even a tool.
        let wine = self.wine_actions_with(&self.facts, name) && !self.linux_only(name);
        let transfer = self.transfer_actions(name);
        let flag = |id, flag: Flag, on| {
            let toggle = Message::Mark(Event::Toggle(owned(), flag));
            Item::row(Row::new(id, flag.action_label(on), toggle))
        };
        let mut items = vec![
            flag(
                "action-menu-favorite",
                Flag::Favorite,
                card.is_some_and(|card| card.favorite),
            ),
            flag(
                "action-menu-hide",
                Flag::Hidden,
                card.is_some_and(|card| card.hidden),
            ),
            Item::Divider,
        ];
        let mut add = |row| items.push(row);
        let row = |id, label, message| Item::row(Row::new(id, label, message));
        add(row(
            "action-menu-settings",
            tr!("menu-settings"),
            Message::ContextSettings(owned()),
        ));
        add(row(
            "action-menu-art",
            tr!("menu-art"),
            Message::ContextArt(owned()),
        ));
        // GOG's when both have one.
        let update = if self.gog_update_action(name) {
            Some(Message::GogUpdate(owned()))
        } else if self.epic_update_action(name) {
            Some(Message::EpicUpdate(owned()))
        } else {
            None
        };
        if let Some(update) = update {
            let enabled = card.is_some_and(|card| self.gog_update_enabled_with(&self.facts, card));
            add(Item::row(
                Row::new("action-menu-update", tr!("menu-update"), update).when(enabled),
            ));
        }
        if card.is_some_and(crate::version_picker::has_version) {
            add(row(
                "action-menu-version",
                tr!("menu-version"),
                Message::Version(crate::version_picker::Event::Open(owned())),
            ));
        }
        if self.uninstall_action(name) {
            // Steam's own dialog asks before anything is removed.
            add(Item::row(
                Row::new(
                    "action-menu-uninstall",
                    tr!("menu-uninstall"),
                    Message::Uninstall(owned()),
                )
                .when(self.steam_request.is_none()),
            ));
        }
        if wine && self.can(Feature::Snapshots) {
            add(row(
                "action-menu-snapshots",
                tr!("menu-snapshots"),
                Message::SnapshotsEnvironment(owned()),
            ));
        }
        if transfer {
            add(row(
                "action-menu-copy",
                tr!("menu-copy-portable"),
                Message::CopyPortable(owned()),
            ));
        }
        if wine {
            use crate::tools_page::Kind;
            add(Item::Divider);
            add(row(
                "action-menu-run",
                tr!("menu-run-program"),
                Message::OpenTool(owned(), Kind::Exec),
            ));
            if self.can(Feature::Winetricks) {
                add(row(
                    "action-menu-winetricks",
                    tr!("menu-winetricks"),
                    Message::OpenTool(owned(), Kind::Winetricks),
                ));
            }
        }
        add(row(
            "action-menu-check",
            tr!("menu-check"),
            Message::Checkup(crate::checkup::Event::Open(
                crate::checkup::Scope::Environment(owned()),
            )),
        ));
        add(Item::Divider);
        if transfer {
            add(Item::row(
                Row::new(
                    "action-menu-clone",
                    tr!("menu-clone"),
                    Message::CloneEnvironment(owned()),
                )
                .when(!self.management_busy() && removal_reason.is_none()),
            ));
        }
        let mut remove = Row::new(
            "action-menu-remove",
            tr!("menu-remove"),
            Message::Remove(owned()),
        )
        .when(removal_reason.is_none());
        remove.danger = true;
        add(Item::row(remove));
        items
    }

    /// The rows that can be chosen now, Close last.
    pub(crate) fn action_menu_rows(&self) -> Vec<Row> {
        let Some(name) = &self.action_menu else {
            return Vec::new();
        };
        let reason = self.remove_reason_with(&self.facts, name);
        self.action_menu_items(name, reason.as_deref())
            .into_iter()
            .filter_map(|item| match item {
                Item::Row(row) => Some(*row),
                Item::Divider => None,
            })
            .chain([Row::close()])
            .filter(|row| row.enabled)
            .collect()
    }

    /// The menu is up. From the panel it waits until its button is found.
    pub(crate) fn action_menu_drawn(&self) -> bool {
        self.action_menu.is_some() && self.action_opening.pending.is_none()
    }

    /// The panel's Actions button: opens the menu under it, or closes it.
    pub(crate) fn open_panel_actions(&mut self, name: String) -> Task<Message> {
        let task = self.update(Message::Context(name));
        self.action_menu_from_panel = self.action_menu.is_some();
        if !self.action_menu_from_panel {
            return task;
        }
        task.chain(crate::library_menu::request_bounds(
            &mut self.action_opening,
            crate::panel::PANEL_ACTIONS_ID,
            Message::ActionsUnder,
        ))
    }

    /// The Actions button's bounds, for the open request with this number.
    /// A button that isn't there leaves the menu at the pointer.
    pub(crate) fn actions_under(
        &mut self,
        request: u64,
        bounds: Option<Rectangle>,
    ) -> Task<Message> {
        if !self.action_opening.answer(request) || self.action_menu.is_none() {
            return Task::none();
        }
        if let Some(bounds) = bounds {
            self.action_menu_position = crate::library_menu::anchor_under(bounds);
        }
        // Focus moves into the menu, so a second Enter or Space chooses a
        // row instead of closing it again.
        self.focus_action_row(false)
    }

    fn focus_action_row(&self, last: bool) -> Task<Message> {
        let rows = self.action_menu_rows();
        let row = if last { rows.last() } else { rows.first() };
        row.map_or_else(Task::none, |row| {
            crate::library_menu::focus(Id::new(row.id), SCROLL_ID)
        })
    }

    /// Keys while the menu is open: Esc closes it, Up, Down, Home, and End
    /// move through its rows, and the rows take Enter and Space themselves.
    /// No key reaches the grid, the panel, or a focused button behind it.
    pub(crate) fn action_menu_key(&mut self, key: &Key) -> Task<Message> {
        match key {
            Key::Named(Named::Escape) => self.close_action_menu(),
            Key::Named(Named::ArrowDown | Named::ArrowUp) => {
                let reverse = *key == Key::Named(Named::ArrowUp);
                let ids: Vec<_> = self.action_menu_rows().iter().map(|row| row.id).collect();
                crate::library_menu::cycle(&ids, reverse, SCROLL_ID)
            }
            Key::Named(Named::Home) => self.focus_action_row(false),
            Key::Named(Named::End) => self.focus_action_row(true),
            _ => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests;
