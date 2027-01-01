//! The action bar's **Progress** button: a menu above it that gives every
//! marked game one value, the panel's choices in the panel's order. The
//! cards change at once, the games are written off the UI thread, and the
//! ones that fail go back to their own old value.
//!
//! Its writes share the panel's pending state (`panel_progress::Writes`),
//! one per environment with the value before and the value wanted, so a
//! pick from the bar and one from the panel for the same game queue behind
//! each other instead of racing.

use std::collections::BTreeMap;

use iced::alignment::Vertical;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Column, Space, container, mouse_area, scrollable, text};
use iced::{Element, Fill, Padding, Point, Rectangle, Task};
use jiff::Timestamp;
use wineo_core::library::{self, Guarded, Progress};
use wineo_core::paths::Paths;

use crate::grid::{ACTION_MENU_MARGIN, ACTION_MENU_PADDING, menu_position_of};
use crate::language::{Saying, tr};
use crate::panel_progress::{choices, label};
use crate::ui::ScrollStyle;
use crate::{App, Message, rescan};

pub(crate) const BUTTON_ID: &str = "library-action-progress";
const SCROLL_ID: &str = "library-progress-menu";
/// Room for the longest label, "Plan to play", as the panel's menu has.
const MENU_WIDTH: f32 = 160.0;

pub(crate) fn row_id(progress: Option<Progress>) -> String {
    format!(
        "library-progress-row:{}",
        progress.map_or("none", Progress::as_str)
    )
}

fn row_ids() -> Vec<String> {
    choices().map(row_id).collect()
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// A click, Enter, or Space on Progress, which opens the menu above it
    /// once its bounds are found.
    ToggleMenu,
    /// The button's bounds, found for the open request with this number.
    OpenAbove(u64, Option<Rectangle>),
    /// A click outside the menu.
    CloseMenu,
    /// A row of the menu.
    Pick(Option<Progress>),
    /// A batch of writes finished.
    Saved(Saved),
}

impl Event {
    /// Input from the controls, which an overlay or dialog blocks.
    pub(crate) fn is_input(&self) -> bool {
        // The replies always arrive; `OpenAbove` checks the window itself.
        !matches!(self, Self::OpenAbove(..) | Self::Saved(_))
    }
}

/// One game's write: what the guarded setter said, and the value the file
/// has once it's over.
pub(crate) type Written = (Result<Guarded, Saying>, Option<Progress>);

#[derive(Debug, Clone)]
pub(crate) struct Saved {
    /// Each game in the batch, with its `added` when the pick was made.
    pub(crate) games: Vec<(String, Option<Timestamp>)>,
    /// One result per game, in order, or why the worker gave none.
    pub(crate) results: Result<Vec<Written>, Saying>,
}

/// Writes `progress` to each of `games` in turn, each on its own as with
/// `wineo progress set`, then rereads the rescan's cache once, whatever
/// happened, and takes every game's value from that one read.
pub(crate) fn save(
    paths: &Paths,
    watch: &rescan::Watch,
    games: &[(String, Option<Timestamp>)],
    progress: Option<Progress>,
) -> Vec<Written> {
    let results: Vec<Result<Guarded, Saying>> = games
        .iter()
        .map(|(name, added)| {
            library::set_progress_for(paths, name, *added, progress).map_err(|error| {
                // A parse error spans lines, which a notice can't.
                crate::sort_control::error_text(paths, &error).one_line()
            })
        })
        .collect();
    let entries = watch.refresh_library_entries(paths, games.iter().map(|(name, _)| name.as_str()));
    results
        .into_iter()
        .zip(entries)
        .map(|(result, entry)| (result, entry.progress))
        .collect()
}

/// The notice for a batch where `failed` of `total` games couldn't be
/// written, naming them and the first reason.
fn failure_notice(failed: &[(String, Saying)], total: usize) -> Saying {
    let failed = failed.to_vec();
    failed[0].1.clone().framed(move |reason| {
        if total == 1 {
            return tr!(
                "notice-progress-failed",
                title = failed[0].0.as_str(),
                error = reason
            );
        }
        tr!(
            "bulk-progress-failed-some",
            count = failed.len(),
            total = total,
            titles = crate::bulk_tags::failed_titles(&failed),
            reason = reason
        )
    })
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::ToggleMenu => {
            if app.bulk_progress_menu || app.bulk_progress_opening.pending.is_some() {
                app.bulk_progress_opening.cancel();
                app.bulk_progress_menu = false;
                return Task::none();
            }
            if !app.action_bar_shown() {
                return Task::none();
            }
            crate::library_menu::request_bounds(
                &mut app.bulk_progress_opening,
                BUTTON_ID,
                |request, bounds| Message::BulkProgress(Event::OpenAbove(request, bounds)),
            )
        }
        Event::OpenAbove(request, bounds) => {
            // Whatever took the window since the press keeps it.
            if !app.bulk_progress_opening.answer(request)
                || !app.library_menu_may_open()
                || !app.action_bar_shown()
            {
                return Task::none();
            }
            let Some(anchor) = bounds else {
                return Task::none();
            };
            app.close_library_menus();
            app.bulk_progress_menu = true;
            app.bulk_progress_anchor = anchor;
            // Focus moves into the menu, so a second Enter or Space picks a
            // row instead of closing it again.
            let current = app.marked_progress().flatten();
            crate::library_menu::focus(iced::widget::Id::from(row_id(current)), SCROLL_ID)
        }
        Event::CloseMenu => {
            app.bulk_progress_opening.cancel();
            app.bulk_progress_menu = false;
            Task::none()
        }
        Event::Pick(progress) => {
            if !app.bulk_progress_menu_shown() {
                return Task::none();
            }
            app.bulk_progress_menu = false;
            let focus = iced::widget::operation::focus(iced::widget::Id::new(BUTTON_ID));
            Task::batch([focus, app.pick_marked_progress(progress)])
        }
        Event::Saved(saved) => app.bulk_progress_saved(saved),
    }
}

/// Keys while the menu is open: Escape closes it and gives the button its
/// focus back, Tab and the arrows move through its rows, and the rows take
/// Enter and Space themselves. Nothing else reaches the grid behind it, so
/// Esc closes the menu before it would clear the marks.
pub(crate) fn key(app: &mut App, key: &Key, modifiers: Modifiers) -> Task<Message> {
    match key {
        Key::Named(Named::Escape) => {
            app.bulk_progress_menu = false;
            iced::widget::operation::focus(iced::widget::Id::new(BUTTON_ID))
        }
        Key::Named(Named::Tab | Named::ArrowDown | Named::ArrowUp) => {
            let reverse = *key == Key::Named(Named::ArrowUp)
                || (*key == Key::Named(Named::Tab) && modifiers.shift());
            crate::library_menu::cycle(&row_ids(), reverse, SCROLL_ID)
        }
        _ => Task::none(),
    }
}

impl App {
    /// The menu shows only with its bar, and like the bar's tag popup.
    pub(crate) fn bulk_progress_menu_shown(&self) -> bool {
        self.bulk_progress_menu
            && self.action_bar_shown()
            && !self.panel_hidden()
            && self.hook_stop_confirm.is_none()
            && !self.panel_view_open()
    }

    /// The value every marked game has, when they all have the same one.
    pub(crate) fn marked_progress(&self) -> Option<Option<Progress>> {
        let marked = self.marked_cards();
        let first = marked.first()?.progress;
        marked
            .iter()
            .all(|card| card.progress == first)
            .then_some(first)
    }

    /// Shows `progress` on every marked game at once and writes it off the
    /// UI thread, behind any write of that game already in flight.
    pub(crate) fn pick_marked_progress(&mut self, progress: Option<Progress>) -> Task<Message> {
        let targets: Vec<(String, Option<Timestamp>, Option<Progress>)> = self
            .marked_cards()
            .into_iter()
            .filter(|card| card.progress != progress)
            .map(|card| (card.name.clone(), card.added, card.progress))
            .collect();
        if targets.is_empty() {
            return Task::none();
        }
        // Same as the panel's pick: the banner already says the file can't
        // be used, so nothing is written and nothing changes.
        if let Some(problem) = &self.library_problem {
            let refused = wineo_core::error::Error::LibraryUnreadable {
                newer_version: problem.newer_version,
                source: problem.message().into(),
            };
            let failed: Vec<(String, Saying)> = self
                .marked_cards()
                .into_iter()
                .filter(|card| card.progress != progress)
                .map(|card| (card.display_title.clone(), Saying::top(&refused)))
                .collect();
            let notice = failure_notice(&failed, failed.len());
            self.flag_notice(notice);
            return Task::none();
        }
        let mut start = Vec::new();
        for (name, added, before) in &targets {
            if !self.progress_writes.queue(name, *added, progress) {
                start.push((name.clone(), *added, *before));
            }
        }
        let shown = self.show_progresses(
            targets
                .into_iter()
                .map(|(name, _, _)| (name, progress))
                .collect(),
        );
        let write = self.write_progress_batch(start, progress);
        Task::batch([shown, write])
    }

    /// Starts one batch that writes `progress` to `games`, each given with
    /// the value it had before, which a failure puts back.
    fn write_progress_batch(
        &mut self,
        games: Vec<(String, Option<Timestamp>, Option<Progress>)>,
        progress: Option<Progress>,
    ) -> Task<Message> {
        if games.is_empty() {
            return Task::none();
        }
        for (name, added, before) in &games {
            self.progress_writes.begin(name, *added, *before, progress);
        }
        let games: Vec<(String, Option<Timestamp>)> = games
            .into_iter()
            .map(|(name, added, _)| (name, added))
            .collect();
        let paths = self.paths.clone();
        let watch = self.shown.clone();
        let work = games.clone();
        crate::task::blocking_value(
            move || save(&paths, &watch, &work, progress),
            move |results| Message::BulkProgress(Event::Saved(Saved { games, results })),
        )
    }

    fn bulk_progress_saved(&mut self, saved: Saved) -> Task<Message> {
        let Saved { games, results } = saved;
        let worker = results.as_ref().err().cloned();
        // The value on disk goes unused for a failure, which puts back the
        // card's own value from before.
        let results = results.unwrap_or_else(|error| vec![(Err(error), None); games.len()]);
        let mut failed = Vec::new();
        let mut shows = Vec::new();
        // Picks queued behind this batch, by the value they want.
        let mut again: BTreeMap<Option<Progress>, Vec<_>> = BTreeMap::new();
        let mut gone = false;
        for ((name, added), (result, on_disk)) in games.iter().zip(results) {
            // A write for an environment that has since left the library.
            let Some(pending) = self.progress_writes.end(name, *added) else {
                continue;
            };
            match result {
                Ok(Guarded::Gone) => gone = true,
                Ok(Guarded::Set(_)) => match pending.next {
                    // Only while the card is still the one it was queued for.
                    Some(next)
                        if self
                            .cards
                            .iter()
                            .any(|card| &card.name == name && card.added == *added) =>
                    {
                        again.entry(next).or_default().push((
                            name.clone(),
                            *added,
                            pending.writing,
                        ));
                    }
                    Some(_) => {}
                    // Normally what was written; another writer may have
                    // changed it since.
                    None => shows.push((name.clone(), on_disk)),
                },
                Err(error) => {
                    // A pick queued behind a failed write goes too: the card
                    // goes back to its own value from before.
                    let title = self
                        .cards
                        .iter()
                        .find(|card| &card.name == name)
                        .map_or(name.as_str(), |card| card.display_title.as_str());
                    failed.push((title.to_owned(), error));
                    shows.push((name.clone(), pending.before));
                }
            }
        }
        if self.exiting {
            return Task::none();
        }
        let reads = self.outdate_reads();
        if !failed.is_empty() {
            let notice = failure_notice(&failed, games.len());
            self.flag_notice(notice);
        }
        let shown = self.show_progresses(shows);
        // A worker that died may have written some before it did, so the
        // file says which.
        let reload = if worker.is_some() || gone {
            self.reload_library_once()
        } else {
            Task::none()
        };
        let mut tasks = vec![reads, shown, reload];
        for (next, games) in again {
            tasks.push(self.write_progress_batch(games, next));
        }
        Task::batch(tasks)
    }

    /// Shows each value on its card, rebuilding the order once, as the
    /// panel's pick does: the view re-filters and re-groups at once.
    fn show_progresses(&mut self, values: Vec<(String, Option<Progress>)>) -> Task<Message> {
        let before = self.shown_order();
        let mut changed = false;
        for (name, progress) in values {
            if let Some(card) = self.cards.iter_mut().find(|card| card.name == name)
                && card.progress != progress
            {
                card.progress = progress;
                changed = true;
            }
        }
        if changed {
            self.flags_edited(&before)
        } else {
            Task::none()
        }
    }

    /// The open menu, above the Progress button with left edges aligned,
    /// in the tag popup's chrome. It grows up to the window's top edge,
    /// then scrolls.
    pub(crate) fn bulk_progress_menu_view(&self) -> [Element<'_, Message>; 2] {
        let palette = self.palette;
        let anchor = self.bulk_progress_anchor;
        let left = menu_position_of(
            Point::new(anchor.x - 4.0, 0.0),
            self.window_size,
            MENU_WIDTH,
            0.0,
        )
        .x;
        let gap = crate::action_bar::GAP;
        let bottom = (self.window_size.height - anchor.y + gap).max(0.0);
        let max_height = (anchor.y - gap - ACTION_MENU_MARGIN).max(0.0);
        let current = self.marked_progress();
        let rows = Column::with_children(choices().map(|progress| {
            crate::library_menu::menu_row(
                text(label(progress)).size(14).into(),
                palette,
                current == Some(progress),
                iced::widget::Id::from(row_id(progress)),
                Message::BulkProgress(Event::Pick(progress)),
            )
        }))
        .spacing(2);
        let menu = container(
            scrollable(rows)
                .id(iced::widget::Id::new(SCROLL_ID))
                .wineo_style(palette),
        )
        .padding(ACTION_MENU_PADDING)
        .width(MENU_WIDTH)
        .max_height(max_height)
        .style(move |_| crate::library_menu::surface_style(palette));
        let close = Message::BulkProgress(Event::CloseMenu);
        [
            mouse_area(Space::new().width(Fill).height(Fill))
                .on_press(close.clone())
                .on_right_press(close)
                .into(),
            container(menu)
                .padding(Padding {
                    top: 0.0,
                    left,
                    right: 0.0,
                    bottom,
                })
                .width(Fill)
                .height(Fill)
                .align_y(Vertical::Bottom)
                .into(),
        ]
    }
}

#[cfg(test)]
mod tests;
