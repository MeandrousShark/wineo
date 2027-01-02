use crate::ui::pick_list;
use std::collections::HashMap;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{Space, column, container, row, scrollable, text};
use iced::{Center, Element, Fill, Task};
use wineo_core::build_lock::Kind;
use wineo_core::cancel::Token;
use wineo_core::download::{Provider, Release};
use wineo_core::external_runners::Source;

use crate::language::{self, Saying, tr};
use crate::ui::{
    PickListStyle, ScrollStyle, accent_button, page_title, secondary_button, section,
    section_heading,
};
use crate::{App, Message, downloads_work, focus_button, removal, sidebar, spinner};

const CANCEL_ID: &str = "downloads-cancel";
const CONFIRM_ID: &str = "downloads-confirm";

#[derive(Debug, Clone)]
pub(crate) struct Build {
    pub(crate) kind: Kind,
    pub(crate) name: String,
    pub(crate) users: Vec<Saying>,
    pub(crate) error: Option<Saying>,
    /// Set for another launcher's build, which wineo never deletes.
    pub(crate) launcher: Option<Source>,
    /// Lower priority sources with a different build under the same name.
    pub(crate) different: Vec<Source>,
}

impl Build {
    pub(crate) fn new(kind: Kind, name: &str) -> Self {
        Self {
            kind,
            name: name.into(),
            users: Vec::new(),
            error: None,
            launcher: None,
            different: Vec::new(),
        }
    }

    fn id(&self) -> String {
        format!("{}/{}", build_key(self.kind), self.name)
    }

    fn unused(&self) -> bool {
        self.users.is_empty()
            && self.error.is_none()
            && !(self.kind == Kind::Runner && self.name == "wine")
    }

    fn deletable(&self) -> bool {
        self.unused() && self.launcher.is_none()
    }

    fn uses_label(&self) -> String {
        if self.users.is_empty() {
            tr!("downloads-unused")
        } else {
            tr!(
                "downloads-used-by",
                users = language::list(&self.users.iter().map(Saying::whole).collect::<Vec<_>>())
            )
        }
    }

    /// The muted line under the name: where it's from when that isn't
    /// wineo, what uses it, and any different build its name hides.
    fn detail(&self) -> String {
        let mut parts = Vec::new();
        if let Some(launcher) = self.launcher {
            parts.push(launcher.to_string());
        }
        parts.push(self.uses_label());
        match self.different.as_slice() {
            [] => {}
            [source] => parts.push(tr!("downloads-different-one", source = source.to_string())),
            sources => parts.push(tr!(
                "downloads-different-many",
                sources = language::list(
                    &sources
                        .iter()
                        .map(|source| source.as_str().to_owned())
                        .collect::<Vec<_>>()
                )
            )),
        }
        language::list(&parts)
    }
}

fn external_heading() -> String {
    tr!("downloads-external")
}

/// What a build's id starts with, which no language changes.
fn build_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Runner => "Runners",
        Kind::Dxvk => "DXVK",
        Kind::Vkd3d => "vkd3d-proton",
    }
}

fn heading(kind: Kind) -> String {
    match kind {
        Kind::Runner => tr!("downloads-runners"),
        Kind::Dxvk => tr!("downloads-dxvk"),
        Kind::Vkd3d => tr!("downloads-vkd3d"),
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Snapshot {
    pub(crate) builds: Vec<Build>,
    pub(crate) skipped: Vec<Saying>,
    pub(crate) warnings: Vec<Saying>,
}

#[derive(Debug, Clone)]
pub(crate) struct ReleasePage {
    pub(crate) releases: Vec<Release>,
    pub(crate) has_more: bool,
}

/// A newer build the check found, with the newest one installed now.
#[derive(Debug, Clone)]
pub(crate) struct Offer {
    pub(crate) installed: String,
    pub(crate) release: Release,
}

/// What an update check found, ready to show.
#[derive(Debug, Clone, Default)]
pub(crate) struct Checked {
    pub(crate) offers: Vec<Offer>,
    pub(crate) errors: Vec<Saying>,
    /// How many families were installed, to tell nothing installed from
    /// nothing newer.
    pub(crate) families: usize,
    pub(crate) canceled: bool,
}

impl Checked {
    pub(crate) fn failed(error: Saying) -> Self {
        Self {
            errors: vec![error],
            ..Self::default()
        }
    }
}

/// What a batch of updates did, by folder name.
#[derive(Debug, Clone, Default)]
pub(crate) struct Applied {
    pub(crate) installed: Vec<String>,
    pub(crate) already: Vec<String>,
    pub(crate) errors: Vec<Saying>,
    pub(crate) canceled: bool,
}

impl Applied {
    pub(crate) fn failed(error: Saying) -> Self {
        Self {
            errors: vec![error],
            ..Self::default()
        }
    }

    fn notice(&self) -> Option<Saying> {
        let Self {
            installed,
            already,
            canceled,
            ..
        } = self.clone();
        (canceled || !installed.is_empty() || !already.is_empty()).then(|| {
            Saying::said(move || {
                let mut parts = Vec::new();
                if !installed.is_empty() {
                    parts.push(tr!("downloads-installed", names = join(&installed)));
                }
                if !already.is_empty() {
                    parts.push(tr!("downloads-already", names = join(&already)));
                }
                if canceled {
                    parts.push(tr!("downloads-update-canceled"));
                }
                parts.join(" ")
            })
        })
    }
}

/// "a", "a and b", or "a, b, and c", as the terminal's summary reads.
pub(crate) fn join(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => tr!(
            "pages-list-two",
            first = first.as_str(),
            second = second.as_str()
        ),
        [rest @ .., last] => tr!(
            "pages-list-many",
            rest = language::list(rest),
            last = last.as_str()
        ),
    }
}

/// The page's one dialog: deleting a build, or downloading newer ones.
#[derive(Debug, Clone)]
pub(crate) enum Review {
    Delete(Build, Option<u64>),
    Update(Vec<Offer>),
}

#[derive(Default)]
pub(crate) struct Page {
    pub(crate) snapshot: Option<Result<Snapshot, Saying>>,
    pub(crate) loading: bool,
    generation: u64,
    review_generation: u64,
    review: Option<Review>,
    row_errors: HashMap<String, Saying>,
    notice: Option<Saying>,
    error: Option<Saying>,
    choosing: bool,
    provider: Option<Provider>,
    releases: Vec<Release>,
    selected: Option<String>,
    release_generation: u64,
    listing: bool,
    page: u32,
    has_more: bool,
    status: Option<Saying>,
}

impl Page {
    fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()?.as_ref().ok()
    }

    fn feedback(&self) -> Vec<(String, bool)> {
        self.row_errors
            .iter()
            .filter(|(id, _)| {
                self.snapshot()
                    .is_none_or(|snapshot| !snapshot.builds.iter().any(|build| &build.id() == *id))
            })
            .map(|(id, error)| {
                let error =
                    error.within(|error| tr!("pages-id-error", id = id.as_str(), error = error));
                (error, true)
            })
            .collect()
    }

    pub(crate) fn cancel_review(&mut self) {
        self.review = None;
        self.review_generation = self.review_generation.wrapping_add(1);
    }
}

pub(crate) enum Change {
    Delete(Build),
    Download {
        name: String,
        token: Token,
    },
    Check(Token),
    /// A batch of updates, with the build it is downloading now.
    Update {
        name: String,
        token: Token,
    },
}

impl Change {
    /// What it's doing, for `removal::Change::work`. English on purpose: the
    /// only reader is the exit watchdog's stderr line.
    pub(crate) fn work(&self) -> String {
        match self {
            Self::Delete(build) => format!("deleting {}", build.name),
            Self::Download { name, .. } | Self::Update { name, .. } => {
                format!("downloading {name}")
            }
            Self::Check(_) => "checking for newer builds".into(),
        }
    }

    /// The token that stops this change, when it can be stopped.
    pub(crate) fn token(&self) -> Option<&Token> {
        match self {
            Self::Delete(_) => None,
            Self::Download { token, .. } | Self::Update { token, .. } | Self::Check(token) => {
                Some(token)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Loaded(u64, Result<Snapshot, Saying>),
    Refresh,
    Review(String),
    Measured(u64, Result<u64, Saying>),
    Dismiss,
    Confirm,
    Deleted(u64, Result<u64, Saying>),
    Choose,
    Provider(Provider),
    Listed(u64, u32, Result<ReleasePage, Saying>),
    More,
    Select(String),
    Install,
    Progress(u64, Saying),
    Cancel,
    Downloaded(u64, Result<Option<Saying>, Saying>),
    UpdateAll,
    Checked(u64, Checked),
    /// The build a batch is downloading now, and its status line.
    Stepped(u64, String, Saying),
    Updated(u64, Applied),
}

impl Event {
    pub(crate) fn is_input(&self) -> bool {
        !matches!(
            self,
            Self::Loaded(..)
                | Self::Measured(..)
                | Self::Deleted(..)
                | Self::Listed(..)
                | Self::Progress(..)
                | Self::Downloaded(..)
                | Self::Checked(..)
                | Self::Stepped(..)
                | Self::Updated(..)
        )
    }
}

fn message(event: Event) -> Message {
    Message::Downloads(event)
}

pub(crate) fn key(app: &mut App, key: &Key, modifiers: Modifiers, captured: bool) -> Task<Message> {
    if app.downloads_confirm_open() {
        return match key {
            Key::Named(Named::Escape) => update(app, Event::Dismiss),
            Key::Named(Named::Tab) => iced::advanced::widget::operate(focus_button::cycle(
                &app.downloads_confirm_controls(),
                modifiers.shift(),
            ))
            .discard(),
            _ => Task::none(),
        };
    }
    if captured {
        return Task::none();
    }
    match key {
        Key::Named(Named::Escape) => update(app, Event::Dismiss),
        Key::Named(Named::Tab) if modifiers.shift() => iced::widget::operation::focus_previous(),
        Key::Named(Named::Tab) => iced::widget::operation::focus_next(),
        _ => Task::none(),
    }
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Loaded(generation, result) if generation == app.downloads_page.generation => {
            app.downloads_page.loading = false;
            app.downloads_page.snapshot = Some(result);
            Task::none()
        }
        Event::Refresh
            if app.section == sidebar::Section::Downloads
                && !app.management_busy()
                && !app.close_prompt
                && !app.downloads_confirm_open()
                && app.flow.is_none()
                && app.settings.is_none()
                && app.removal.is_none() =>
        {
            app.reload_downloads_page()
        }
        Event::Review(id) if app.downloads_action_allowed() => {
            let Some(build) = app
                .downloads_page
                .snapshot()
                .and_then(|snapshot| {
                    snapshot
                        .builds
                        .iter()
                        .find(|build| build.id() == id && build.deletable())
                })
                .cloned()
            else {
                return Task::none();
            };
            let page = &mut app.downloads_page;
            page.review_generation = page.review_generation.wrapping_add(1);
            page.row_errors.remove(&id);
            page.review = Some(Review::Delete(build.clone(), None));
            Task::batch([
                downloads_work::measure(page.review_generation, app.paths.clone(), build),
                iced::advanced::widget::operate(
                    iced::advanced::widget::operation::focusable::unfocus(),
                ),
            ])
        }
        Event::Measured(generation, result)
            if generation == app.downloads_page.review_generation =>
        {
            if let Some(Review::Delete(build, size)) = &mut app.downloads_page.review {
                match result {
                    Ok(bytes) => *size = Some(bytes),
                    Err(error) => {
                        app.downloads_page.row_errors.insert(build.id(), error);
                        app.downloads_page.cancel_review();
                    }
                }
            }
            Task::none()
        }
        Event::Dismiss if !app.management_busy() => {
            if app.downloads_confirm_open() {
                app.downloads_page.cancel_review();
            } else {
                app.downloads_page.choosing = false;
                app.downloads_page.release_generation =
                    app.downloads_page.release_generation.wrapping_add(1);
                app.downloads_page.listing = false;
            }
            Task::none()
        }
        Event::Confirm
            if app.downloads_confirm_open() && !app.management_busy() && !app.close_prompt =>
        {
            match app.downloads_page.review.clone() {
                Some(Review::Delete(build, Some(_))) => {
                    app.downloads_page.cancel_review();
                    app.begin_downloads_change(Change::Delete(build.clone()));
                    downloads_work::delete(app.change_generation, app.paths.clone(), build)
                }
                Some(Review::Update(offers)) => {
                    app.downloads_page.cancel_review();
                    let token = Token::new();
                    app.downloads_page.error = None;
                    app.downloads_page.notice = None;
                    app.downloads_page.status = Some(Saying::said(|| tr!("downloads-starting")));
                    app.begin_downloads_change(Change::Update {
                        name: offers[0].release.installed_name.clone(),
                        token: token.clone(),
                    });
                    downloads_work::update(app.change_generation, app.paths.clone(), offers, token)
                }
                _ => Task::none(),
            }
        }
        Event::Deleted(generation, result)
            if generation == app.change_generation
                && matches!(
                    app.change,
                    Some(removal::Change::Downloads(Change::Delete(_)))
                ) =>
        {
            let Some(removal::Change::Downloads(Change::Delete(build))) = app.change.take() else {
                unreachable!()
            };
            match result {
                Ok(bytes) => {
                    app.downloads_page.notice = Some({
                        let name = build.name.clone();
                        Saying::said(move || {
                            tr!(
                                "downloads-deleted",
                                name = name.as_str(),
                                size = crate::size::format_bytes(bytes)
                            )
                        })
                    });
                }
                Err(error) => {
                    app.downloads_page.row_errors.insert(build.id(), error);
                }
            }
            Task::batch([app.reload_after_change(), app.reload_downloads_page()])
        }
        Event::Choose if app.downloads_action_allowed() => {
            app.downloads_page.choosing = true;
            app.downloads_page.error = None;
            Task::none()
        }
        Event::Provider(provider)
            if app.downloads_action_allowed() && app.downloads_page.choosing =>
        {
            let page = &mut app.downloads_page;
            page.provider = Some(provider);
            page.releases.clear();
            page.selected = None;
            page.page = 0;
            page.has_more = false;
            page.error = None;
            page.release_generation = page.release_generation.wrapping_add(1);
            page.listing = true;
            downloads_work::releases(page.release_generation, provider, 1)
        }
        Event::Listed(generation, number, result)
            if generation == app.downloads_page.release_generation
                && app.downloads_page.listing
                && number == app.downloads_page.page + 1 =>
        {
            let page = &mut app.downloads_page;
            page.listing = false;
            match result {
                Ok(catalog) => {
                    page.page = number;
                    page.has_more = catalog.has_more;
                    page.releases.extend(catalog.releases);
                    if page.selected.is_none() {
                        page.selected = page.releases.first().map(|release| release.tag.clone());
                    }
                    // Match core's latest selection when upstream's first page has no supported builds.
                    if page.releases.is_empty() && page.has_more && number < 1000 {
                        page.listing = true;
                        return downloads_work::releases(
                            page.release_generation,
                            page.provider.unwrap(),
                            number + 1,
                        );
                    }
                    if page.releases.is_empty() && !page.has_more {
                        page.error = Some(Saying::said(|| tr!("downloads-no-releases")));
                    }
                }
                Err(error) => page.error = Some(error),
            }
            Task::none()
        }
        Event::More
            if app.downloads_action_allowed()
                && app.downloads_page.choosing
                && app.downloads_page.has_more
                && !app.downloads_page.listing =>
        {
            let page = &mut app.downloads_page;
            page.listing = true;
            page.error = None;
            downloads_work::releases(
                page.release_generation,
                page.provider.unwrap(),
                page.page + 1,
            )
        }
        Event::Select(tag) if app.downloads_action_allowed() && app.downloads_page.choosing => {
            if app
                .downloads_page
                .releases
                .iter()
                .any(|release| release.tag == tag)
            {
                app.downloads_page.selected = Some(tag);
            }
            Task::none()
        }
        Event::Install
            if app.downloads_action_allowed()
                && app.downloads_page.choosing
                && !app.downloads_page.listing =>
        {
            let Some(release) = app
                .downloads_page
                .releases
                .iter()
                .find(|release| Some(&release.tag) == app.downloads_page.selected.as_ref())
                .cloned()
            else {
                return Task::none();
            };
            let token = Token::new();
            app.downloads_page.error = None;
            app.downloads_page.notice = None;
            app.downloads_page.status = Some(Saying::said(|| tr!("downloads-starting")));
            app.begin_downloads_change(Change::Download {
                name: release.installed_name.clone(),
                token: token.clone(),
            });
            downloads_work::download(app.change_generation, app.paths.clone(), release, token)
        }
        Event::Progress(generation, status)
            if generation == app.change_generation
                && matches!(
                    app.change,
                    Some(removal::Change::Downloads(Change::Download { .. }))
                ) =>
        {
            app.downloads_page.status = Some(status.contracted(&app.paths));
            Task::none()
        }
        Event::Cancel => {
            if let Some(removal::Change::Downloads(change)) = &app.change
                && let Some(token) = change.token()
            {
                token.cancel();
                app.downloads_page.status = Some(if matches!(change, Change::Check(_)) {
                    Saying::said(|| tr!("downloads-canceling-check"))
                } else {
                    Saying::said(|| tr!("downloads-canceling-download"))
                });
            }
            Task::none()
        }
        Event::Downloaded(generation, result)
            if generation == app.change_generation
                && matches!(
                    app.change,
                    Some(removal::Change::Downloads(Change::Download { .. }))
                ) =>
        {
            app.change = None;
            app.downloads_page.status = None;
            match result {
                Ok(notice) => {
                    app.downloads_page.notice =
                        Some(notice.unwrap_or_else(|| Saying::said(|| tr!("downloads-canceled"))))
                }
                Err(error) => app.downloads_page.error = Some(error),
            }
            Task::batch([app.reload_after_change(), app.reload_downloads_page()])
        }
        Event::UpdateAll if app.downloads_action_allowed() => {
            let token = Token::new();
            let page = &mut app.downloads_page;
            page.error = None;
            page.notice = None;
            page.status = Some(Saying::said(|| tr!("downloads-checking")));
            app.begin_downloads_change(Change::Check(token.clone()));
            downloads_work::check(app.change_generation, app.paths.clone(), token)
        }
        Event::Checked(generation, checked)
            if generation == app.change_generation
                && matches!(
                    app.change,
                    Some(removal::Change::Downloads(Change::Check(_)))
                ) =>
        {
            app.change = None;
            app.downloads_page.status = None;
            let page = &mut app.downloads_page;
            // Kept even when the page is hidden, so a failure isn't lost; it
            // shows when the user comes back.
            let failed = !checked.errors.is_empty();
            if failed {
                page.error = Some(Saying::lines(checked.errors));
            }
            // Nobody is looking at the page to answer a dialog or read a notice.
            if !app.downloads_showing() {
                return Task::none();
            }
            let page = &mut app.downloads_page;
            if checked.canceled {
                page.notice = Some(Saying::said(|| tr!("downloads-check-canceled")));
                return Task::none();
            }
            if checked.offers.is_empty() {
                if !failed {
                    page.notice = Some(if checked.families == 0 {
                        Saying::said(|| tr!("downloads-nothing-to-update"))
                    } else {
                        Saying::said(|| tr!("downloads-up-to-date"))
                    });
                }
                return Task::none();
            }
            page.review_generation = page.review_generation.wrapping_add(1);
            page.review = Some(Review::Update(checked.offers));
            iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus())
        }
        Event::Stepped(generation, name, line)
            if generation == app.change_generation
                && matches!(
                    app.change,
                    Some(removal::Change::Downloads(Change::Update { .. }))
                ) =>
        {
            if let Some(removal::Change::Downloads(Change::Update {
                name: current,
                token,
            })) = &mut app.change
            {
                *current = name;
                // A step that lands after Cancel mustn't hide that it's stopping.
                if !token.is_canceled() {
                    app.downloads_page.status = Some(line);
                }
            }
            Task::none()
        }
        Event::Updated(generation, applied)
            if generation == app.change_generation
                && matches!(
                    app.change,
                    Some(removal::Change::Downloads(Change::Update { .. }))
                ) =>
        {
            app.change = None;
            let page = &mut app.downloads_page;
            page.status = None;
            page.notice = applied.notice();
            page.error = (!applied.errors.is_empty()).then(|| Saying::lines(applied.errors));
            Task::batch([app.reload_after_change(), app.reload_downloads_page()])
        }
        _ => Task::none(),
    }
}

impl App {
    pub(crate) fn reload_downloads_page(&mut self) -> Task<Message> {
        let page = &mut self.downloads_page;
        page.generation = page.generation.wrapping_add(1);
        page.loading = true;
        downloads_work::load(page.generation, self.paths.clone())
    }

    pub(crate) fn downloads_confirm_open(&self) -> bool {
        self.section == sidebar::Section::Downloads
            && self.settings.is_none()
            && self.downloads_page.review.is_some()
    }

    /// The page is on screen with nothing over it but the close prompt.
    fn downloads_showing(&self) -> bool {
        self.section == sidebar::Section::Downloads
            && self.settings.is_none()
            && self.flow.is_none()
            && self.removal.is_none()
    }

    fn downloads_action_allowed(&self) -> bool {
        self.section == sidebar::Section::Downloads
            && self.downloads_page.snapshot().is_some()
            && !self.downloads_page.loading
            && !self.management_busy()
            && !self.downloads_confirm_open()
            && self.removal.is_none()
            && self.flow.is_none()
            && self.settings.is_none()
            && !self.close_prompt
    }

    fn begin_downloads_change(&mut self, change: Change) {
        self.change_generation = self.change_generation.wrapping_add(1);
        self.change = Some(removal::Change::Downloads(change));
    }

    fn downloads_confirm_controls(&self) -> Vec<&'static str> {
        let mut controls = vec![CANCEL_ID];
        if matches!(
            self.downloads_page.review,
            Some(Review::Delete(_, Some(_)) | Review::Update(_))
        ) && !self.management_busy()
        {
            controls.push(CONFIRM_ID);
        }
        controls
    }

    pub(crate) fn downloads_confirm_view(&self) -> Element<'_, Message> {
        match self.downloads_page.review.as_ref().unwrap() {
            Review::Delete(build, size) => self.delete_confirm_view(build, *size),
            Review::Update(offers) => self.update_confirm_view(offers),
        }
    }

    /// The dialog's Cancel and its main action, at the right.
    fn confirm_buttons(
        &self,
        label: String,
        color: iced::Color,
        ready: bool,
    ) -> Element<'static, Message> {
        let palette = self.palette;
        row![
            Space::new().width(Fill),
            focus_button::control(
                secondary_button(tr!("pages-cancel"), palette)
                    .on_press(message(Event::Dismiss))
                    .into(),
                true,
                CANCEL_ID,
                message(Event::Dismiss)
            ),
            focus_button::control(
                accent_button(label, color, ready, message(Event::Confirm)),
                ready,
                CONFIRM_ID,
                message(Event::Confirm)
            ),
        ]
        .spacing(12)
        .into()
    }

    /// The tallest the list gets, bounded as the Trash confirm's is, so the
    /// buttons stay in reach in a short window.
    fn update_list_height(&self) -> f32 {
        (self.window_size.height - 180.0).clamp(120.0, 480.0)
    }

    fn update_confirm_view<'a>(&'a self, offers: &'a [Offer]) -> Element<'a, Message> {
        let palette = self.palette;
        let mut list = column![].spacing(8);
        for (index, offer) in offers.iter().enumerate() {
            if index > 0 {
                list = list.push(crate::ui::separator(palette));
            }
            list = list.push(column![
                text(tr!(
                    "downloads-offer-name",
                    name = offer.release.installed_name.as_str(),
                    size = crate::size::format_bytes(offer.release.size)
                )),
                text(tr!(
                    "downloads-offer-replacing",
                    provider = offer.release.provider.label(),
                    installed = offer.installed.as_str()
                ))
                .size(13)
                .color(palette.muted),
            ]);
        }
        let content = column![
            page_title(tr!("downloads-update-title"), palette),
            text(tr!("downloads-update-ask", count = offers.len())),
            container(
                scrollable(list)
                    .wineo_style(palette)
                    .height(iced::Length::Shrink)
            )
            .max_height(self.update_list_height()),
            text(tr!("downloads-older-kept"))
                .size(13)
                .color(palette.muted),
            self.confirm_buttons(
                tr!("downloads-download"),
                palette.primary,
                !self.management_busy()
            ),
        ]
        .spacing(16);
        container(content)
            .padding(24)
            .width((self.window_size.width - 40.0).clamp(280.0, 600.0))
            .style(move |_| crate::ui::section_style(palette))
            .into()
    }

    fn delete_confirm_view<'a>(&self, build: &'a Build, size: Option<u64>) -> Element<'a, Message> {
        let palette = self.palette;
        let mut content = column![page_title(tr!("downloads-delete-title"), palette)].spacing(16);
        content = content.push(text(tr!(
            "downloads-delete-ask",
            name = build.name.as_str()
        )));
        content = content.push(text(match size {
            Some(bytes) => tr!("downloads-frees", size = crate::size::format_bytes(bytes)),
            None => tr!("downloads-measuring"),
        }));
        content = content.push(self.confirm_buttons(
            tr!("downloads-delete"),
            palette.danger,
            size.is_some(),
        ));
        container(content)
            .padding(24)
            .width((self.window_size.width - 40.0).clamp(280.0, 600.0))
            .style(move |_| crate::ui::section_style(palette))
            .into()
    }

    pub(crate) fn downloads_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let page = &self.downloads_page;
        let enabled = self.downloads_action_allowed();
        let mut content = column![crate::ends::ends(
            page_title(tr!("sidebar-downloads"), palette),
            row![
                secondary_button(tr!("downloads-refresh"), palette)
                    .on_press_maybe(enabled.then_some(message(Event::Refresh))),
                secondary_button(tr!("downloads-update-all"), palette)
                    .on_press_maybe(enabled.then_some(message(Event::UpdateAll))),
                accent_button(
                    tr!("downloads-choose"),
                    palette.primary,
                    enabled,
                    message(Event::Choose)
                ),
            ]
            .spacing(12)
            .align_y(Center)
            .wrap()
            .vertical_spacing(8),
            12.0,
            crate::ends::MIN_LEFT,
        )]
        .spacing(16);
        let mut feedback = column![].spacing(8);
        if page.loading {
            feedback = feedback.push(text(tr!("downloads-loading")).color(palette.muted));
        }
        if let Some(error) = &page.error {
            feedback = feedback.push(text(error).color(palette.danger));
        }
        if let Some(notice) = &page.notice {
            feedback = feedback.push(text(notice).color(palette.foreground));
        }
        if let Some(status) = &page.status {
            feedback = feedback.push(
                row![
                    spinner::spinner(palette, 16.0),
                    text(status).width(Fill),
                    secondary_button(tr!("pages-cancel"), palette).on_press(message(Event::Cancel))
                ]
                .spacing(12)
                .align_y(Center),
            );
        }
        if page.loading || page.error.is_some() || page.notice.is_some() || page.status.is_some() {
            content = content.push(section(feedback, palette));
        }
        if page.choosing {
            let tags = page
                .releases
                .iter()
                .map(|release| release.tag.clone())
                .collect::<Vec<_>>();
            content = content.push(section(
                column![
                    section_heading(tr!("downloads-choose-title"), palette),
                    row![
                        text(tr!("downloads-provider")),
                        pick_list(Provider::ALL, page.provider, |provider| message(
                            Event::Provider(provider)
                        ))
                        .wineo_style(palette)
                    ]
                    .spacing(12)
                    .align_y(Center),
                    row![
                        text(tr!("downloads-release")),
                        pick_list(tags, page.selected.clone(), |tag| message(Event::Select(
                            tag
                        )))
                        .wineo_style(palette)
                    ]
                    .spacing(12)
                    .align_y(Center),
                    row![
                        secondary_button(tr!("downloads-load-more"), palette).on_press_maybe(
                            (enabled && page.has_more && !page.listing)
                                .then_some(message(Event::More)),
                        ),
                        accent_button(
                            tr!("downloads-install"),
                            palette.primary,
                            enabled && page.selected.is_some() && !page.listing,
                            message(Event::Install),
                        ),
                    ]
                    .spacing(12)
                    .align_y(Center),
                    secondary_button(tr!("pages-back"), palette)
                        .on_press_maybe(enabled.then_some(message(Event::Dismiss))),
                ]
                .spacing(12),
                palette,
            ));
            if page.listing {
                content = content.push(section(
                    text(tr!("downloads-loading-releases")).color(palette.muted),
                    palette,
                ));
            }
        }
        match &page.snapshot {
            Some(Ok(snapshot)) => {
                // The read already sorts and dedups these.
                if !snapshot.warnings.is_empty() {
                    let notices = snapshot.warnings.iter().fold(
                        column![section_heading(tr!("downloads-warnings"), palette)].spacing(8),
                        |rows, warning| rows.push(text(warning).color(palette.warning)),
                    );
                    content = content.push(section(notices, palette));
                }
                let external = snapshot
                    .builds
                    .iter()
                    .filter(|build| build.launcher.is_some())
                    .collect::<Vec<_>>();
                for kind in [Kind::Runner, Kind::Dxvk, Kind::Vkd3d] {
                    let builds = snapshot
                        .builds
                        .iter()
                        .filter(|build| build.kind == kind && build.launcher.is_none())
                        .collect::<Vec<_>>();
                    content =
                        content.push(build_section(heading(kind), builds, page, enabled, palette));
                    if kind == Kind::Runner && !external.is_empty() {
                        content = content.push(build_section(
                            external_heading(),
                            external.clone(),
                            page,
                            enabled,
                            palette,
                        ));
                    }
                }
                if !snapshot.skipped.is_empty() {
                    let skipped = snapshot.skipped.iter().fold(
                        column![section_heading(tr!("downloads-not-usable"), palette)].spacing(8),
                        |rows, item| rows.push(text(item).color(palette.muted)),
                    );
                    content = content.push(section(skipped, palette));
                }
            }
            Some(Err(error)) => {
                content = content.push(section(
                    column![
                        text(error).color(palette.danger),
                        secondary_button(tr!("downloads-try-again"), palette)
                            .on_press(message(Event::Refresh))
                    ]
                    .spacing(8),
                    palette,
                ));
            }
            None => {}
        }
        let notices = page.feedback();
        if !notices.is_empty() {
            let notices = notices
                .into_iter()
                .fold(column![].spacing(8), |rows, (label, error)| {
                    rows.push(text(label).color(if error {
                        palette.danger
                    } else {
                        palette.foreground
                    }))
                });
            content = content.push(section(notices, palette));
        }
        scrollable(container(content).padding(24).width(Fill))
            .wineo_style(palette)
            .height(Fill)
            .into()
    }
}

fn build_section<'a>(
    title: String,
    builds: Vec<&'a Build>,
    page: &'a Page,
    enabled: bool,
    palette: crate::theme::Palette,
) -> Element<'a, Message> {
    let mut rows = column![section_heading(title, palette)].spacing(8);
    if builds.is_empty() {
        rows = rows.push(text(tr!("downloads-none-installed")).color(palette.muted));
    }
    for (index, build) in builds.into_iter().enumerate() {
        let mut line = row![
            column![
                text(&build.name).color(palette.foreground),
                text(build.detail()).size(13).color(palette.muted)
            ]
            .width(Fill),
        ]
        .align_y(Center);
        if build.deletable() {
            line = line.push(
                secondary_button(tr!("downloads-delete"), palette)
                    .on_press_maybe(enabled.then(|| message(Event::Review(build.id())))),
            );
        }
        if index > 0 {
            rows = rows.push(crate::ui::separator(palette));
        }
        rows = rows.push(line);
        if let Some(error) = page.row_errors.get(&build.id()).or(build.error.as_ref()) {
            rows = rows.push(text(error).color(palette.danger));
        }
    }
    section(rows, palette).into()
}

#[cfg(test)]
pub(crate) mod tests;
