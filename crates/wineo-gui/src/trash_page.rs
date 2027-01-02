use crate::ui::{text_input, tooltip};
use std::collections::HashMap;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Space, column, container, row, scrollable, text};
use iced::{Center, Element, Fill, Task, border};
use wineo_core::paths::Paths;
use wineo_core::text::{Message as CoreMessage, Text};
use wineo_core::trash::{Entry, PendingEntry, Phase, PruneReview, Unreadable};

use crate::language::{self, Saying, tr};
use crate::ui::{
    ScrollStyle, accent_button, page_title, secondary_button, section, section_heading,
};
use crate::{App, Message, focus_button, removal, sidebar, spinner, trash_work};

const CANCEL_ID: &str = "trash-cancel";
const CONFIRM_ID: &str = "trash-confirm";

#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    pub(crate) entries: Vec<Entry>,
    pub(crate) unreadable: Vec<Unreadable>,
    pub(crate) pending: Vec<PendingEntry>,
}

#[derive(Debug, Clone)]
pub(crate) enum Selection {
    Id(String),
    OlderThan(u32),
    All,
}

#[derive(Debug, Clone)]
pub(crate) struct Outcome {
    pub(crate) id: String,
    /// The environment's name, or for an entry nothing names, what it blocks.
    pub(crate) name: Text,
    pub(crate) result: Result<(), CoreMessage>,
}

impl Outcome {
    pub(crate) fn label(&self) -> String {
        let name = || language::text(&self.name);
        match &self.result {
            Ok(()) => tr!("trash-deleted", name = name(), id = self.id.as_str()),
            Err(error) => language::as_one(|| {
                language::message(error).within(|error| {
                    tr!(
                        "trash-delete-failed",
                        name = name(),
                        id = self.id.as_str(),
                        error = error
                    )
                })
            }),
        }
    }
}

/// Why the page's last action didn't do all it was asked, worded when it's
/// drawn.
#[derive(Debug, Clone)]
pub(crate) enum PageError {
    /// The number of days typed isn't one.
    Days,
    Core(CoreMessage),
    /// The entries a review had to leave out, by id.
    Review(Vec<(String, CoreMessage)>),
}

impl PageError {
    pub(crate) fn shown(&self) -> String {
        match self {
            Self::Days => tr!("trash-days-invalid"),
            Self::Core(error) => language::message(error).whole(),
            Self::Review(errors) => errors
                .iter()
                .map(|(id, error)| {
                    language::message(error)
                        .within(|error| tr!("trash-review-failed", id = id.as_str(), error = error))
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
}

pub(crate) struct Page {
    pub(crate) snapshot: Option<Result<Snapshot, CoreMessage>>,
    pub(crate) loading: bool,
    pub(crate) days: String,
    pub(crate) error: Option<PageError>,
    pub(crate) row_errors: HashMap<String, CoreMessage>,
    pub(crate) recovery_errors: HashMap<String, CoreMessage>,
    pub(crate) results: Vec<Outcome>,
    pub(crate) notice: Option<Saying>,
    /// What the last recovery kept in the trash instead of returning.
    pub(crate) notes: Vec<CoreMessage>,
    pub(crate) review: Option<PruneReview>,
    pub(crate) reviewing: bool,
    pub(crate) review_generation: u64,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            snapshot: None,
            loading: false,
            days: "30".into(),
            error: None,
            row_errors: HashMap::new(),
            recovery_errors: HashMap::new(),
            results: Vec::new(),
            notice: None,
            notes: Vec::new(),
            review: None,
            reviewing: false,
            review_generation: 0,
        }
    }
}

impl Page {
    pub(crate) fn cancel_review(&mut self) {
        self.review = None;
        self.reviewing = false;
        self.review_generation = self.review_generation.wrapping_add(1);
    }

    fn clear_feedback(&mut self) {
        self.results.clear();
        self.notice = None;
        self.notes.clear();
        self.error = None;
        self.row_errors.clear();
        self.recovery_errors.clear();
    }

    fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()?.as_ref().ok()
    }

    fn feedback(&self) -> Vec<(String, bool)> {
        let mut feedback = Vec::new();
        if let Some(error) = &self.error {
            feedback.push((error.shown(), true));
        }
        if let Some(notice) = &self.notice {
            feedback.push((notice.whole(), false));
        }
        feedback.extend(
            self.notes
                .iter()
                .map(|note| (language::message(note).whole(), false)),
        );
        for (id, error) in &self.row_errors {
            if self.snapshot().is_none_or(|snapshot| {
                !snapshot.entries.iter().any(|entry| &entry.id == id)
                    && !snapshot.unreadable.iter().any(|entry| &entry.id == id)
            }) {
                feedback.push((
                    language::message(error)
                        .within(|error| tr!("pages-id-error", id = id.as_str(), error = error)),
                    true,
                ));
            }
        }
        for (id, error) in &self.recovery_errors {
            if self
                .snapshot()
                .is_none_or(|snapshot| !snapshot.pending.iter().any(|entry| &entry.id == id))
            {
                feedback.push((
                    language::message(error)
                        .within(|error| tr!("pages-id-error", id = id.as_str(), error = error)),
                    true,
                ));
            }
        }
        feedback.extend(
            self.results
                .iter()
                .map(|result| (result.label(), result.result.is_err())),
        );
        feedback
    }

    pub(crate) fn row_enabled(&self, id: &str) -> bool {
        self.snapshot().is_some_and(|snapshot| {
            snapshot
                .entries
                .iter()
                .any(|entry| entry.id == id && entry.phase == Phase::Trashed)
                && !snapshot.pending.iter().any(|entry| entry.id == id)
        })
    }

    /// Whether the unreadable entry `id` offers its guarded delete.
    pub(crate) fn unreadable_enabled(&self, id: &str) -> bool {
        self.snapshot().is_some_and(|snapshot| {
            snapshot
                .unreadable
                .iter()
                .any(|entry| entry.id == id && entry.deletable.is_ok())
                && !snapshot.pending.iter().any(|entry| entry.id == id)
        })
    }
}

pub(crate) enum Change {
    Restore {
        id: String,
        name: String,
    },
    Prune {
        ids: Vec<String>,
    },
    Recover {
        id: String,
        name: String,
        /// Whether recovering finishes a delete.
        deletes: bool,
    },
}

impl Change {
    /// What it's doing, for `removal::Change::work`. English on purpose: the
    /// only reader is the exit watchdog's stderr line.
    pub(crate) fn work(&self) -> String {
        match self {
            Self::Restore { name, .. } => format!("restoring {name}"),
            Self::Prune { .. } => "deleting trash entries".into(),
            Self::Recover { name, .. } => format!("recovering {name}"),
        }
    }

    fn affects(&self, id: &str) -> bool {
        match self {
            Self::Restore { id: active, .. } | Self::Recover { id: active, .. } => active == id,
            Self::Prune { ids } => ids.iter().any(|active| active == id),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Loaded(u64, Result<Snapshot, CoreMessage>),
    CheckAgain,
    Days(String),
    Restore(String),
    Restored(u64, Result<Vec<CoreMessage>, CoreMessage>),
    Review(Selection),
    ReviewOlder,
    Reviewed(u64, Result<PruneReview, CoreMessage>),
    Dismiss,
    Confirm,
    Pruned(u64, Result<Vec<Outcome>, CoreMessage>),
    Recover(String),
    Recovered(u64, Result<Vec<CoreMessage>, CoreMessage>),
}

impl Event {
    pub(crate) fn is_input(&self) -> bool {
        !matches!(
            self,
            Self::Loaded(..)
                | Self::Restored(..)
                | Self::Reviewed(..)
                | Self::Pruned(..)
                | Self::Recovered(..)
        )
    }
}

fn message(event: Event) -> Message {
    Message::Trash(event)
}

pub(crate) fn key(app: &mut App, key: &Key, modifiers: Modifiers) -> Task<Message> {
    match key {
        Key::Named(Named::Escape) => update(app, Event::Dismiss),
        Key::Named(Named::Tab) => iced::advanced::widget::operate(focus_button::cycle(
            &app.trash_confirm_controls(),
            modifiers.shift(),
        ))
        .discard(),
        _ => Task::none(),
    }
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Loaded(generation, result) if generation == app.trash_generation => {
            app.trash_refreshing = false;
            app.trash_page.loading = false;
            app.trash_badge = match &result {
                Ok(snapshot) => sidebar::TrashBadge::from_entries(
                    Some(&snapshot.entries),
                    &snapshot.unreadable,
                    Some(&snapshot.pending),
                ),
                Err(_) => sidebar::TrashBadge::from_entries(None, &[], None),
            };
            if result.is_err() {
                app.trash_page.cancel_review();
            }
            app.shown.show_badge(app.trash_badge.clone());
            app.shown
                .show_trash(result.clone(), crate::clock::timestamp());
            app.trash_page.snapshot = Some(result);
            Task::none()
        }
        Event::Loaded(..) => Task::none(),
        Event::CheckAgain if !app.close_prompt && !app.trash_confirm_open() => {
            app.trash_page.clear_feedback();
            app.reload_trash_page()
        }
        Event::Days(days) if app.trash_action_allowed() => {
            app.trash_page.days = days;
            Task::none()
        }
        Event::Restore(id) if app.trash_action_allowed() && app.trash_page.row_enabled(&id) => {
            let name = app
                .trash_page
                .snapshot()
                .unwrap()
                .entries
                .iter()
                .find(|entry| entry.id == id)
                .unwrap()
                .name
                .clone();
            app.trash_page.clear_feedback();
            app.begin_trash_change(Change::Restore {
                id: id.clone(),
                name,
            });
            trash_work::restore(app.change_generation, app.paths.clone(), id)
        }
        Event::Recover(id) if app.trash_action_allowed() => {
            let snapshot = app.trash_page.snapshot().unwrap();
            let Some(entry) = snapshot.pending.iter().find(|entry| entry.id == id) else {
                return Task::none();
            };
            let name = entry.name.clone();
            // A delete that stopped before it began leaves the entry as it was.
            let deletes = snapshot
                .entries
                .iter()
                .find(|entry| entry.id == id)
                .map_or(entry.pruning, |entry| entry.phase == Phase::Pruning);
            app.trash_page.clear_feedback();
            app.begin_trash_change(Change::Recover {
                id: id.clone(),
                name,
                deletes,
            });
            trash_work::recover(app.change_generation, app.paths.clone(), id)
        }
        Event::Restored(generation, result) if generation == app.change_generation => {
            if !matches!(
                app.change,
                Some(removal::Change::Trash(Change::Restore { .. }))
            ) {
                return Task::none();
            }
            let Some(removal::Change::Trash(Change::Restore { id, name })) = app.change.take()
            else {
                unreachable!()
            };
            match result {
                Ok(notes) => {
                    app.trash_page.notice = Some(Saying::said(move || {
                        tr!("trash-restored", name = name.as_str(), id = id.as_str())
                    }));
                    app.trash_page.notes = notes;
                }
                Err(error) => {
                    app.trash_page.row_errors.insert(id, error);
                }
            }
            app.reload_after_uses_change()
        }
        Event::Recovered(generation, result) if generation == app.change_generation => {
            if !matches!(
                app.change,
                Some(removal::Change::Trash(Change::Recover { .. }))
            ) {
                return Task::none();
            }
            let Some(removal::Change::Trash(Change::Recover { id, name, deletes })) =
                app.change.take()
            else {
                unreachable!()
            };
            match result {
                Ok(notes) => {
                    app.trash_page.notice = Some(Saying::said(move || {
                        if deletes {
                            tr!("trash-recover-deleted", name = name.as_str())
                        } else {
                            tr!("trash-recovered", name = name.as_str())
                        }
                    }));
                    app.trash_page.notes = notes;
                }
                Err(error) => {
                    app.trash_page.recovery_errors.insert(id, error);
                }
            }
            app.reload_after_uses_change()
        }
        Event::Review(selection) if app.trash_action_allowed() => {
            if let Selection::Id(id) = &selection
                && !app.trash_page.row_enabled(id)
                && !app.trash_page.unreadable_enabled(id)
            {
                return Task::none();
            }
            app.trash_page.clear_feedback();
            app.trash_page.reviewing = true;
            app.trash_page.review_generation = app.trash_page.review_generation.wrapping_add(1);
            trash_work::review(
                app.trash_page.review_generation,
                app.paths.clone(),
                selection,
            )
        }
        Event::ReviewOlder if app.trash_action_allowed() => {
            match parse_days(&app.trash_page.days) {
                Some(days) => update(app, Event::Review(Selection::OlderThan(days))),
                None => {
                    app.trash_page.clear_feedback();
                    app.trash_page.error = Some(PageError::Days);
                    Task::none()
                }
            }
        }
        Event::Reviewed(generation, result)
            if generation == app.trash_page.review_generation && app.trash_page.reviewing =>
        {
            app.trash_page.reviewing = false;
            match result {
                Ok(review) if review.entries.is_empty() && review.unreadable.is_empty() => {
                    app.trash_page.notice = Some(Saying::said(|| tr!("trash-none-selected")));
                    app.trash_page.error = review_errors(&review);
                }
                Ok(review) => app.trash_page.review = Some(review),
                Err(error) => {
                    app.trash_page.error = Some(PageError::Core(error));
                }
            }
            iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus())
        }
        Event::Dismiss if !app.management_busy() => {
            app.trash_page.review = None;
            Task::none()
        }
        Event::Confirm
            if app.trash_confirm_open() && !app.management_busy() && !app.close_prompt =>
        {
            let review = app.trash_page.review.take().unwrap();
            let ids = review
                .entries
                .iter()
                .map(|entry| entry.id.clone())
                .chain(review.unreadable.iter().map(|entry| entry.id.clone()))
                .collect();
            app.trash_page.error = review_errors(&review);
            app.begin_trash_change(Change::Prune { ids });
            trash_work::prune(app.change_generation, app.paths.clone(), review)
        }
        Event::Pruned(generation, result) if generation == app.change_generation => {
            if !matches!(
                app.change,
                Some(removal::Change::Trash(Change::Prune { .. }))
            ) {
                return Task::none();
            }
            app.change = None;
            match result {
                Ok(results) => app.trash_page.results = results,
                Err(error) => {
                    app.trash_page.error = Some(PageError::Core(error));
                }
            }
            app.reload_after_change()
        }
        _ => Task::none(),
    }
}

fn review_errors(review: &PruneReview) -> Option<PageError> {
    (!review.errors.is_empty()).then(|| PageError::Review(review.errors.clone()))
}

fn parse_days(days: &str) -> Option<u32> {
    if days.is_empty() || days.starts_with('0') || !days.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    days.parse::<u32>().ok().filter(|days| *days > 0)
}

pub(crate) fn entry_label(entry: &Entry, now: jiff::Timestamp) -> String {
    let removed = entry.removed_at.parse::<jiff::Timestamp>().map_or_else(
        |_| entry.removed_at.clone(),
        |at| wineo_l10n::shared::relative(now, at),
    );
    if entry.include_prefix && entry.prefix_present == Some(true) {
        tr!(
            "trash-entry-with-prefix",
            name = entry.name.as_str(),
            removed = removed
        )
    } else {
        tr!("trash-entry", name = entry.name.as_str(), removed = removed)
    }
}

fn hover_label(paths: &Paths, entry: &Entry) -> String {
    let mut label = entry.id.clone();
    if entry.prefix_present == Some(true)
        && let Some(prefix) = &entry.prefix_left
    {
        label.push('\n');
        label.push_str(&tr!(
            "trash-hover-prefix",
            path = prefix.display().to_string()
        ));
    }
    if let Some(snapshots) = &entry.snapshots_left {
        label.push('\n');
        label.push_str(&tr!(
            "trash-hover-snapshots",
            path = snapshots.display().to_string()
        ));
    }
    paths.contract_text(&label)
}

pub(crate) fn unreadable_label(entry: &Unreadable) -> String {
    match &entry.blocks {
        Some(name) => tr!(
            "trash-unreadable-blocks",
            id = entry.id.as_str(),
            name = name.as_str()
        ),
        None => tr!("trash-unreadable-blocks-all", id = entry.id.as_str()),
    }
}

/// Why the entry can't be read, and how to fix it when wineo can't.
pub(crate) fn unreadable_note(paths: &Paths, entry: &Unreadable) -> String {
    let reason = || language::message(&entry.reason).whole();
    match &entry.deletable {
        Ok(()) => tr!("trash-unreadable-note", reason = reason()),
        Err(why) => paths.contract_text(&language::as_one(|| {
            tr!(
                "trash-unreadable-by-hand",
                reason = reason(),
                dir = entry.dir.display().to_string(),
                why = language::message(why).whole()
            )
        })),
    }
}

pub(crate) fn prefix_note(paths: &Paths, entry: &Entry) -> Option<String> {
    if entry.prefix_present != Some(true) {
        return None;
    }
    entry.prefix_left.as_ref().map(|prefix| {
        paths.contract_text(&tr!(
            "trash-prefix-note",
            name = entry.name.as_str(),
            path = prefix.display().to_string()
        ))
    })
}

impl App {
    pub(crate) fn reload_trash_page(&mut self) -> Task<Message> {
        self.trash_generation = self.trash_generation.wrapping_add(1);
        self.shown.reloading_trash();
        self.trash_refreshing = true;
        self.trash_page.loading = true;
        trash_work::load(self.trash_generation, self.paths.clone())
    }

    pub(crate) fn trash_confirm_open(&self) -> bool {
        self.section == sidebar::Section::Trash
            && self.settings.is_none()
            && self.trash_page.review.is_some()
    }

    fn trash_action_allowed(&self) -> bool {
        self.section == sidebar::Section::Trash
            && self.trash_page.snapshot().is_some()
            && !self.management_busy()
            && !self.trash_page.reviewing
            && !self.trash_confirm_open()
            && self.removal.is_none()
            && self.flow.is_none()
            && self.settings.is_none()
            && !self.close_prompt
    }

    fn begin_trash_change(&mut self, change: Change) {
        self.change_generation = self.change_generation.wrapping_add(1);
        self.change = Some(removal::Change::Trash(change));
    }

    pub(crate) fn trash_confirm_controls(&self) -> Vec<&'static str> {
        if self.management_busy() {
            Vec::new()
        } else {
            vec![CANCEL_ID, CONFIRM_ID]
        }
    }

    pub(crate) fn trash_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let page = &self.trash_page;
        let mut content = column![page_title(tr!("sidebar-trash"), palette)].spacing(16);
        match &page.snapshot {
            Some(Err(error)) => {
                content = self.trash_feedback(content);
                return scrollable(
                    container(section(
                        content
                            .push(text(language::message(error).whole()).color(palette.danger))
                            .push(
                                secondary_button(tr!("trash-check-again"), palette)
                                    .on_press(message(Event::CheckAgain)),
                            ),
                        palette,
                    ))
                    .padding(24)
                    .width(Fill),
                )
                .wineo_style(palette)
                .height(Fill)
                .into();
            }
            None => {
                return container(content.push(section(
                    text(tr!("trash-loading")).color(palette.muted),
                    palette,
                )))
                .padding(24)
                .into();
            }
            Some(Ok(_)) => {}
        }
        let snapshot = page.snapshot().unwrap();
        let enabled = self.trash_action_allowed();
        let change = match &self.change {
            Some(removal::Change::Trash(change)) => Some(change),
            _ => None,
        };
        if !snapshot.pending.is_empty() {
            let mut recovery = column![
                section_heading(tr!("trash-interrupted"), palette),
                text(tr!("trash-interrupted-note")).color(palette.warning),
            ]
            .spacing(8);
            for entry in &snapshot.pending {
                let mut line = row![
                    text(tr!(
                        "trash-name-id",
                        name = entry.name.as_str(),
                        id = entry.id.as_str()
                    ))
                    .width(Fill),
                    accent_button(
                        tr!("trash-recover"),
                        palette.warning,
                        enabled,
                        message(Event::Recover(entry.id.clone())),
                    )
                ]
                .spacing(12)
                .align_y(Center);
                if change.is_some_and(|change| change.affects(&entry.id)) {
                    line = line.push(spinner::spinner(palette, 16.0));
                }
                recovery = recovery.push(line);
                if let Some(error) = page.recovery_errors.get(&entry.id) {
                    recovery =
                        recovery.push(text(language::message(error).whole()).color(palette.danger));
                }
            }
            content = content.push(section(recovery, palette));
        }
        let mut entries =
            column![section_heading(tr!("trash-removed-environments"), palette)].spacing(8);
        if snapshot.entries.is_empty() {
            entries = entries.push(text(tr!("trash-empty")).color(palette.muted));
        }
        let now = crate::clock::timestamp();
        for (index, entry) in snapshot.entries.iter().enumerate() {
            if index > 0 {
                entries = entries.push(crate::ui::separator(palette));
            }
            let active = enabled && page.row_enabled(&entry.id);
            let mut label = row![text(entry_label(entry, now)).width(Fill)]
                .spacing(8)
                .align_y(Center);
            if change.is_some_and(|change| change.affects(&entry.id)) {
                label = label.push(spinner::spinner(palette, 16.0));
            }
            let mut entry_view = column![
                tooltip(
                    label,
                    hover_label(&self.paths, entry),
                    |label| text(label).into(),
                    iced::widget::tooltip::Position::FollowCursor
                )
                .style(move |_| container::Style::default()
                    .background(palette.surface)
                    .border(border::rounded(8).width(1).color(palette.border)))
                .gap(6),
                row![
                    secondary_button(tr!("trash-restore"), palette)
                        .on_press_maybe(active.then(|| message(Event::Restore(entry.id.clone())))),
                    accent_button(
                        tr!("trash-delete-forever"),
                        palette.danger,
                        active,
                        message(Event::Review(Selection::Id(entry.id.clone()))),
                    )
                ]
                .spacing(8)
            ]
            .spacing(8);
            if let Some(note) = prefix_note(&self.paths, entry) {
                entry_view = entry_view.push(
                    text(note)
                        .size(13)
                        .color(palette.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                );
            }
            if let Some(error) = page.row_errors.get(&entry.id) {
                entry_view =
                    entry_view.push(text(language::message(error).whole()).color(palette.danger));
            }
            entries = entries.push(entry_view);
        }
        content = content.push(section(entries, palette));
        if !snapshot.unreadable.is_empty() {
            content = content.push(section(self.unreadable_view(snapshot, enabled), palette));
        }
        let days = text_input("30", &page.days)
            .width(80)
            .on_input_maybe(enabled.then_some(|days| message(Event::Days(days))));
        let cleanup = column![
            section_heading(tr!("trash-cleanup"), palette),
            text(tr!("trash-older-than")),
            row![days, text(tr!("trash-days"))]
                .spacing(8)
                .align_y(Center),
            accent_button(
                tr!("trash-delete"),
                palette.danger,
                enabled,
                message(Event::ReviewOlder)
            ),
            accent_button(
                tr!("trash-empty-trash"),
                palette.danger,
                enabled,
                message(Event::Review(Selection::All)),
            ),
        ]
        .spacing(12);
        content = content.push(section(cleanup, palette));
        if page.reviewing {
            content = content.push(section(
                row![
                    spinner::spinner(palette, 16.0),
                    text(tr!("trash-reviewing")).color(palette.muted)
                ]
                .spacing(8)
                .align_y(Center),
                palette,
            ));
        }
        content = self.trash_feedback(content);
        scrollable(container(content).padding(24).width(Fill))
            .wineo_style(palette)
            .height(Fill)
            .into()
    }

    fn unreadable_view<'a>(
        &'a self,
        snapshot: &'a Snapshot,
        enabled: bool,
    ) -> iced::widget::Column<'a, Message> {
        let palette = self.palette;
        let page = &self.trash_page;
        let change = match &self.change {
            Some(removal::Change::Trash(change)) => Some(change),
            _ => None,
        };
        let mut rows = column![section_heading(tr!("trash-unreadable"), palette)].spacing(8);
        for (index, entry) in snapshot.unreadable.iter().enumerate() {
            if index > 0 {
                rows = rows.push(crate::ui::separator(palette));
            }
            let mut label = row![text(unreadable_label(entry)).width(Fill)]
                .spacing(8)
                .align_y(Center);
            if change.is_some_and(|change| change.affects(&entry.id)) {
                label = label.push(spinner::spinner(palette, 16.0));
            }
            let mut view = column![
                label,
                text(unreadable_note(&self.paths, entry))
                    .size(13)
                    .color(palette.muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            ]
            .spacing(8);
            if entry.deletable.is_ok() {
                view = view.push(accent_button(
                    tr!("trash-delete-entry"),
                    palette.danger,
                    enabled && page.unreadable_enabled(&entry.id),
                    message(Event::Review(Selection::Id(entry.id.clone()))),
                ));
            }
            if let Some(error) = page.row_errors.get(&entry.id) {
                view = view.push(text(language::message(error).whole()).color(palette.danger));
            }
            rows = rows.push(view);
        }
        rows
    }

    fn trash_feedback<'a>(
        &'a self,
        mut content: iced::widget::Column<'a, Message>,
    ) -> iced::widget::Column<'a, Message> {
        for (label, error) in self.trash_page.feedback() {
            content = content.push(text(label).color(if error {
                self.palette.danger
            } else {
                self.palette.foreground
            }));
        }
        content
    }

    pub(crate) fn trash_confirm_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let review = self.trash_page.review.as_ref().unwrap();
        let mut selection = column![
            page_title(tr!("trash-confirm-title"), palette),
            text(tr!("trash-confirm-intro"))
        ]
        .spacing(12);
        for entry in &review.entries {
            selection = selection.push(text(if entry.include_prefix {
                tr!(
                    "trash-confirm-entry-with-prefix",
                    name = entry.name.as_str(),
                    id = entry.id.as_str()
                )
            } else {
                tr!(
                    "trash-confirm-entry-without-prefix",
                    name = entry.name.as_str(),
                    id = entry.id.as_str()
                )
            }));
            if let Some(note) = prefix_note(&self.paths, entry) {
                selection = selection.push(
                    text(note)
                        .size(13)
                        .color(palette.muted)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                );
            }
        }
        for entry in &review.unreadable {
            selection = selection.push(text(unreadable_label(entry)));
            selection = selection.push(
                text(tr!(
                    "trash-unreadable-note",
                    reason = language::message(&entry.reason).whole()
                ))
                .size(13)
                .color(palette.muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        }
        if let Some(errors) = review_errors(review) {
            selection = selection.push(text(errors.shown()).color(palette.danger));
        }
        let enabled = !self.management_busy();
        let controls = row![
            Space::new().width(Fill),
            focus_button::control(
                secondary_button(tr!("pages-cancel"), palette)
                    .on_press_maybe(enabled.then(|| message(Event::Dismiss)))
                    .into(),
                enabled,
                CANCEL_ID,
                message(Event::Dismiss)
            ),
            focus_button::control(
                accent_button(
                    tr!("trash-delete-forever"),
                    palette.danger,
                    enabled,
                    message(Event::Confirm),
                ),
                enabled,
                CONFIRM_ID,
                message(Event::Confirm)
            )
        ]
        .spacing(12);
        container(
            column![
                scrollable(selection)
                    .wineo_style(palette)
                    .height((self.window_size.height - 180.0).clamp(120.0, 480.0)),
                controls
            ]
            .spacing(16),
        )
        .padding(24)
        .width((self.window_size.width - 40.0).clamp(280.0, 700.0))
        .style(move |_| crate::ui::section_style(palette))
        .into()
    }
}

#[cfg(test)]
pub(crate) mod tests;
