//! The panel's Progress row: a menu button that saves where someone is with
//! a game, and the writes it starts.

use std::collections::BTreeMap;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Column, Space, button, container, row, scrollable, stack, text};
use iced::{Center, Element, Fill, Task};
use jiff::Timestamp;
use wineo_core::library::{self, Progress};
use wineo_core::paths::Paths;

use crate::language::{Saying, tr};
use crate::library::Card;
use crate::panel_buttons::Spot;
use crate::ui::ScrollStyle;
use crate::{App, Message, focus_button, rescan, ui};

pub(crate) const BUTTON_ID: &str = "panel-progress";
/// The menu's rows scroll in a window too short for all seven.
const SCROLL_ID: &str = "panel-progress-scroll";
/// The button is only as wide as its value, so the menu gets room for the
/// longest label, "Plan to play".
const MENU_WIDTH: f32 = 160.0;
/// Less than a pick list's, so the row stays close to the panel's text rows.
const BUTTON_PADDING: [u16; 2] = [4, 10];

/// What the row and the menu call a value.
pub(crate) fn label(progress: Option<Progress>) -> String {
    match progress {
        None => tr!("progress-none"),
        Some(Progress::Playing) => tr!("progress-playing"),
        Some(Progress::OnHold) => tr!("progress-on-hold"),
        Some(Progress::PlanToPlay) => tr!("progress-plan-to-play"),
        Some(Progress::Beaten) => tr!("progress-beaten"),
        Some(Progress::Completed) => tr!("progress-completed"),
        Some(Progress::Abandoned) => tr!("progress-abandoned"),
    }
}

/// The menu's choices in order: no value, then the six.
pub(crate) fn choices() -> impl Iterator<Item = Option<Progress>> {
    std::iter::once(None).chain(Progress::ALL.into_iter().map(Some))
}

pub(crate) fn row_id(progress: Option<Progress>) -> String {
    format!(
        "panel-progress-row:{}",
        progress.map_or("none", Progress::as_str)
    )
}

/// The choice of the row `id`.
pub(crate) fn choice_of(id: &iced::widget::Id) -> Option<Option<Progress>> {
    choices().find(|choice| iced::widget::Id::from(row_id(*choice)) == *id)
}

fn row_ids() -> Vec<String> {
    choices().map(row_id).collect()
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// The button: opens the menu for the panel's card, or closes it.
    ToggleMenu,
    /// A click outside the menu.
    CloseMenu,
    /// A row of the menu.
    Pick(Option<Progress>),
    /// A write finished.
    Saved(Saved),
}

impl Event {
    /// Input from the controls, which an overlay or dialog blocks.
    pub(crate) fn is_input(&self) -> bool {
        !matches!(self, Self::Saved(_))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Saved {
    pub(crate) name: String,
    /// Which environment of that name the write was for.
    pub(crate) added: Option<Timestamp>,
    pub(crate) result: Result<library::Guarded, Saying>,
    /// The value as the file has it once the write is over, or None when
    /// the worker died before it could look.
    pub(crate) on_disk: Option<Option<Progress>>,
}

/// The writes in flight, one per card. A pick made meanwhile is written
/// when the one in flight returns, so the last pick wins.
#[derive(Debug, Default)]
pub(crate) struct Writes(BTreeMap<String, Pending>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pending {
    /// The card's `added` when it was picked; see `bulk_tags::Pending`.
    pub(crate) added: Option<Timestamp>,
    /// The value the card showed before the pick, which a failed write
    /// puts back.
    pub(crate) before: Option<Progress>,
    pub(crate) writing: Option<Progress>,
    /// What to write once `writing` lands, when the window wants otherwise.
    pub(crate) next: Option<Option<Progress>>,
}

impl Pending {
    fn wanted(self) -> Option<Progress> {
        self.next.unwrap_or(self.writing)
    }
}

impl Writes {
    /// A write is in flight, which closing the window waits for.
    pub(crate) fn pending(&self) -> bool {
        !self.0.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn get(&self, name: &str) -> Option<Pending> {
        self.0.get(name).copied()
    }

    /// Matches the writes to cards just read, like the favorite writes: a
    /// write whose environment is gone or made again is forgotten, and the
    /// rest show the window's pick over a read made before it landed.
    pub(crate) fn reconcile(&mut self, cards: &mut [Card]) {
        self.0.retain(|name, pending| {
            match cards
                .iter_mut()
                .find(|card| &card.name == name && card.added == pending.added)
            {
                Some(card) => {
                    card.progress = pending.wanted();
                    true
                }
                None => false,
            }
        });
    }

    fn expects(&self, saved: &Saved) -> bool {
        self.0
            .get(&saved.name)
            .is_some_and(|pending| pending.added == saved.added)
    }

    /// Queues `progress` behind the write in flight for this environment,
    /// when there is one, so the panel and the action bar never have two
    /// writes of one game racing. Returns whether it was queued.
    pub(crate) fn queue(
        &mut self,
        name: &str,
        added: Option<Timestamp>,
        progress: Option<Progress>,
    ) -> bool {
        match self.0.get_mut(name) {
            Some(pending) if pending.added == added => {
                pending.next = (progress != pending.writing).then_some(progress);
                true
            }
            _ => false,
        }
    }

    /// Notes a write starting. Any other write of this name was for an
    /// environment that's gone, so its reply no longer matches.
    pub(crate) fn begin(
        &mut self,
        name: &str,
        added: Option<Timestamp>,
        before: Option<Progress>,
        progress: Option<Progress>,
    ) {
        self.0.insert(
            name.to_owned(),
            Pending {
                added,
                before,
                writing: progress,
                next: None,
            },
        );
    }

    /// Ends the write for this environment, if it's the one in flight.
    pub(crate) fn end(&mut self, name: &str, added: Option<Timestamp>) -> Option<Pending> {
        if self.0.get(name)?.added != added {
            return None;
        }
        self.0.remove(name)
    }
}

/// Writes the value, then rereads the rescan's cache whatever happened and
/// returns the value as the file has it now.
pub(crate) fn save(
    paths: &Paths,
    watch: &rescan::Watch,
    name: &str,
    added: Option<Timestamp>,
    progress: Option<Progress>,
) -> (Result<library::Guarded, Saying>, Option<Progress>) {
    let result = library::set_progress_for(paths, name, added, progress);
    let entry = watch.refresh_library_entry(paths, name);
    (
        result.map_err(|error| crate::sort_control::error_text(paths, &error)),
        entry.progress,
    )
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::ToggleMenu => {
            if app.progress_menu.is_some() {
                app.progress_menu = None;
                return Task::none();
            }
            let Some(card) = app.panel_card() else {
                return Task::none();
            };
            if !app.library_menu_may_open() || !app.progress_row_drawn(card) {
                return Task::none();
            }
            let current = card.progress;
            let name = card.name.clone();
            app.close_library_menus();
            app.progress_menu = Some(name);
            // Focus moves into the menu, so a second Enter or Space picks a
            // row instead of closing it again.
            crate::library_menu::focus(iced::widget::Id::from(row_id(current)), SCROLL_ID)
        }
        Event::CloseMenu => {
            app.progress_menu = None;
            Task::none()
        }
        Event::Pick(progress) => {
            let Some(name) = app.progress_menu.take() else {
                return Task::none();
            };
            let focus = app.refocus(BUTTON_ID);
            Task::batch([focus, app.pick_progress(&name, progress)])
        }
        Event::Saved(saved) => app.progress_saved(saved),
    }
}

/// Keys while the menu is open: Escape closes it and gives the button its
/// focus back, Tab and the arrows move through its rows, and the rows take
/// Enter and Space themselves. Nothing else reaches the Library.
pub(crate) fn key(app: &mut App, key: &Key, modifiers: Modifiers) -> Task<Message> {
    match key {
        Key::Named(Named::Escape) => {
            app.progress_menu = None;
            app.refocus(BUTTON_ID)
        }
        Key::Named(Named::Tab | Named::ArrowDown | Named::ArrowUp) => {
            let reverse = *key == Key::Named(Named::ArrowUp)
                || (*key == Key::Named(Named::Tab) && modifiers.shift());
            crate::library_menu::cycle(&row_ids(), reverse, SCROLL_ID)
        }
        _ => Task::none(),
    }
}

/// Question 14: the row is for games, and for anything already given a
/// value some other way.
pub(crate) fn progress_row_shown(card: &Card) -> bool {
    card.progress.is_some() || card.is_game()
}

impl App {
    /// The card the panel shows, if it's open on one.
    pub(crate) fn panel_card(&self) -> Option<&Card> {
        if !self.panel_open || self.panel_hidden_by_card() {
            return None;
        }
        let name = self.selected.as_ref()?;
        self.cards.iter().find(|card| &card.name == name)
    }

    /// The menu shows only over the Library, on the card it opened for,
    /// while the panel draws its row.
    pub(crate) fn progress_menu_shown(&self) -> bool {
        self.progress_menu.as_ref().is_some_and(|name| {
            self.section == crate::sidebar::Section::Library
                && !self.panel_hidden()
                && self.hook_stop_confirm.is_none()
                && !self.panel_view_open()
                && self
                    .panel_card()
                    .is_some_and(|card| &card.name == name && self.progress_row_drawn(card))
        })
    }

    /// The panel draws the Progress row for `card`: its details show, not
    /// the log, the version picker, Checkup, or an error, and the row is
    /// one the card gets.
    pub(crate) fn progress_row_drawn(&self, card: &Card) -> bool {
        !self.panel_log_visible()
            && !self.version_visible()
            && !self.checkup_visible()
            && card.error.is_none()
            && progress_row_shown(card)
    }

    /// Shows `progress` on the card `name` at once and writes it off the UI
    /// thread.
    pub(crate) fn pick_progress(
        &mut self,
        name: &str,
        progress: Option<Progress>,
    ) -> Task<Message> {
        let Some(card) = self.cards.iter().find(|card| card.name == name) else {
            return Task::none();
        };
        if card.progress == progress {
            return Task::none();
        }
        let added = card.added;
        let before = card.progress;
        if let Some(problem) = &self.library_problem {
            let refused = wineo_core::error::Error::LibraryUnreadable {
                newer_version: problem.newer_version,
                source: problem.message().into(),
            };
            let title = card.display_title.clone();
            let notice = Saying::top(&refused).framed(move |error| {
                tr!(
                    "notice-progress-failed",
                    title = title.as_str(),
                    error = error
                )
            });
            self.flag_notice(notice);
            return Task::none();
        }
        let write = self.write_progress(name, added, before, progress);
        let shown = self.show_progress(name, progress);
        Task::batch([shown, write])
    }

    /// Starts writing `progress`, or queues it behind the write in flight.
    fn write_progress(
        &mut self,
        name: &str,
        added: Option<Timestamp>,
        before: Option<Progress>,
        progress: Option<Progress>,
    ) -> Task<Message> {
        if self.progress_writes.queue(name, added, progress) {
            return Task::none();
        }
        self.progress_writes.begin(name, added, before, progress);
        let paths = self.paths.clone();
        let watch = self.shown.clone();
        let name = name.to_owned();
        let reply = name.clone();
        crate::task::blocking_value(
            move || save(&paths, &watch, &name, added, progress),
            move |result| {
                let (result, on_disk) = match result {
                    Ok((result, on_disk)) => (result, Some(on_disk)),
                    Err(error) => (Err(error), None),
                };
                Message::Progress(Event::Saved(Saved {
                    name: reply,
                    added,
                    result,
                    on_disk,
                }))
            },
        )
    }

    fn progress_saved(&mut self, saved: Saved) -> Task<Message> {
        if !self.progress_writes.expects(&saved) {
            return Task::none();
        }
        let Some(pending) = self.progress_writes.0.remove(&saved.name) else {
            return Task::none();
        };
        if self.exiting {
            return Task::none();
        }
        let reads = self.outdate_reads();
        let shown = match saved.result {
            Ok(library::Guarded::Gone) => self.reload_library_once(),
            Ok(library::Guarded::Set(_)) => match pending.next {
                Some(next)
                    if self
                        .cards
                        .iter()
                        .any(|card| card.name == saved.name && card.added == saved.added) =>
                {
                    self.write_progress(&saved.name, saved.added, pending.writing, next)
                }
                Some(_) => Task::none(),
                None => saved.on_disk.map_or_else(Task::none, |on_disk| {
                    self.show_progress(&saved.name, on_disk)
                }),
            },
            Err(error) => {
                let title = self
                    .cards
                    .iter()
                    .find(|card| card.name == saved.name)
                    .map_or(saved.name.as_str(), |card| card.display_title.as_str());
                let title = title.to_owned();
                let notice = error.framed(move |error| {
                    tr!(
                        "notice-progress-failed",
                        title = title.as_str(),
                        error = error
                    )
                });
                self.flag_notice(notice);
                // A pick queued behind the failed write goes too.
                self.show_progress(&saved.name, pending.before)
            }
        };
        Task::batch([reads, shown])
    }

    fn show_progress(&mut self, name: &str, progress: Option<Progress>) -> Task<Message> {
        let before = self.shown_order();
        let Some(card) = self.cards.iter_mut().find(|card| card.name == name) else {
            return Task::none();
        };
        if card.progress == progress {
            return Task::none();
        }
        card.progress = progress;
        self.flags_edited(&before)
    }

    /// The panel's Progress row for `card`: the label, and the menu button
    /// with its menu under it while open.
    pub(crate) fn progress_row<'a>(&self, card: &'a Card) -> Element<'a, Message> {
        let palette = self.palette;
        let open = self.progress_menu_shown();
        let control = button(
            row![
                text(label(card.progress)),
                // Room for the arrow laid over the button.
                Space::new().width(14),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding(BUTTON_PADDING)
        .on_press(Message::Progress(Event::ToggleMenu))
        .style(move |_, status| ui::dropdown_style(palette, open, status));
        let control = stack![control, ui::dropdown_arrow(palette, open)];
        let control = focus_button::control(
            control.into(),
            true,
            BUTTON_ID,
            Message::Progress(Event::ToggleMenu),
        );
        let control = self.at_spot(control, Spot::Progress);
        let popup = open.then(|| self.progress_popup(card.progress));
        let control =
            crate::dropdown::dropdown(control, popup, Message::Progress(Event::CloseMenu))
                .escape_passes()
                .popup_min_width(MENU_WIDTH);
        row![
            text(tr!("panel-progress")).color(palette.muted),
            Space::new().width(Fill),
            control,
        ]
        .spacing(8)
        .align_y(Center)
        .width(Fill)
        .into()
    }

    fn progress_popup(&self, current: Option<Progress>) -> Element<'static, Message> {
        let palette = self.palette;
        let rows = Column::with_children(choices().map(|progress| {
            crate::library_menu::menu_row(
                text(label(progress)).size(14).into(),
                palette,
                progress == current,
                iced::widget::Id::from(row_id(progress)),
                Message::Progress(Event::Pick(progress)),
            )
        }))
        .spacing(2)
        .padding(iced::Padding {
            right: ui::SCROLLBAR_WIDTH + 4.0,
            ..iced::Padding::ZERO
        });
        container(
            scrollable(rows)
                .id(iced::widget::Id::new(SCROLL_ID))
                .wineo_style(palette),
        )
        .padding(4)
        .style(move |_| ui::dropdown_popup_style(palette))
        .into()
    }
}

#[cfg(test)]
pub(crate) mod tests;
