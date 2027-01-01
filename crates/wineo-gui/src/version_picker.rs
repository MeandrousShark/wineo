//! The Version picker in a GOG Windows game's panel: the builds GOG lists
//! for each branch, a private branch's password, and Repair or a move to
//! the other track. Each action ends on the update page's review.

use crate::ui::{pick_list, text_input};
use std::fmt;
use std::time::Instant;

use iced::widget::{Space, column, row, text};
use iced::{Center, Element, Fill, Task};
use wineo_core::gog::account::Session;
use wineo_core::gog::api::{Client, Secret};
use wineo_core::gog::folder::{Platform, Track};
use wineo_core::gog::migrate::MigrateError;
use wineo_core::gog::update::galaxy::listing::{self, Listed, Listing};
use wineo_core::gog::update::galaxy::record::Follow;
use wineo_core::gog::update::galaxy::{self as core_galaxy, Choice, GalaxyError};
use wineo_core::gog::update::install::Request;
use wineo_core::gog::update::{Options, Status, UpdateError};
use wineo_core::key_store::Keyring;
use wineo_core::paths::Paths;

use crate::focus_button::ListRows;
use crate::language::{self, Saying, tr};
use crate::library::{Card, CardKind};
use crate::prefix_facts::Facts;
use crate::progress::Delayed;
use crate::ui::{
    ListRow, PickListStyle, accent_base, list_group, list_row, list_row_text, secondary_button,
};
use crate::{App, Message};

/// What the view found when it opened.
#[derive(Debug, Clone)]
pub(crate) enum Loaded {
    Galaxy(Box<Listing>),
    /// The game updates from offline installers. `galaxy` says whether GOG
    /// has a Galaxy build to move it to.
    Installer {
        galaxy: bool,
    },
}

/// A branch in the dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Branch {
    /// None for the default branch.
    pub(crate) name: Option<String>,
    pub(crate) private: bool,
}

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.name, self.private) {
            (None, _) => formatter.write_str(&tr!("version-branch-default")),
            (Some(name), true) => {
                formatter.write_str(&tr!("version-branch-private", name = name.as_str()))
            }
            (Some(name), false) => formatter.write_str(name),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Open(String),
    Back,
    /// A listing answered, for the generation it was asked in, with the
    /// private branch entered for it.
    Loaded(u64, Option<String>, Result<Loaded, Saying>),
    /// The loading indicator's wakeup.
    Reveal(u64),
    Branch(Branch),
    /// A build row, by its id.
    Pick(String),
    Review,
    Repair,
    MoveToInstallers,
    MoveToGalaxy,
    EnterPrivate,
    PrivateBranch(String),
    PrivatePassword(Secret),
    ListBuilds,
}

impl Event {
    /// Whether it comes from the person, so an open overlay stops it.
    pub(crate) fn is_input(&self) -> bool {
        !matches!(self, Self::Loaded(..) | Self::Reveal(_))
    }
}

pub(crate) struct Picker {
    pub(crate) name: String,
    generation: u64,
    /// The game's shared generation when the current request was asked.
    asked: u64,
    loading: Delayed<Message>,
    busy: bool,
    loaded: Option<Loaded>,
    error: Option<Saying>,
    /// Why the view offers nothing, said instead of loading.
    note: Option<Saying>,
    branch: Option<String>,
    picked: Option<String>,
    private_open: bool,
    private_branch: String,
    private_password: Secret,
    private_error: Option<Saying>,
}

const BUILD_LIST: &str = "version-builds";

/// A build row's id.
fn build_id(build: &str) -> String {
    format!("version-build:{build}")
}

fn send(event: Event) -> Message {
    Message::Version(event)
}

fn reveal(generation: u64) -> Message {
    Message::Version(Event::Reveal(generation))
}

impl Picker {
    #[cfg(test)]
    pub(crate) fn for_test(name: String) -> Self {
        Self::new(name)
    }
    fn new(name: String) -> Self {
        Self {
            name,
            generation: 0,
            asked: 0,
            loading: Delayed::new(reveal),
            busy: false,
            loaded: None,
            error: None,
            note: None,
            branch: None,
            picked: None,
            private_open: false,
            private_branch: String::new(),
            private_password: Secret::new(""),
            private_error: None,
        }
    }

    fn listing(&self) -> Option<&Listing> {
        match &self.loaded {
            Some(Loaded::Galaxy(listing)) => Some(listing),
            _ => None,
        }
    }

    /// The build rows of the branch shown.
    fn rows(&self) -> Vec<&Listed> {
        self.listing()
            .map(|listing| {
                listing
                    .builds
                    .iter()
                    .filter(|build| build.branch == self.branch)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The build list, empty until GOG answers.
    fn list_rows(&self) -> ListRows {
        ListRows {
            list: BUILD_LIST,
            ids: self.rows().iter().map(|row| build_id(&row.build)).collect(),
            focus: None,
        }
    }

    fn picked_row(&self) -> Option<&Listed> {
        let picked = self.picked.as_deref()?;
        self.rows().into_iter().find(|row| row.build == picked)
    }

    /// The choice the picked row makes, when it changes something.
    pub(crate) fn choice(&self) -> Option<Choice> {
        let listing = self.listing()?;
        let row = self.picked_row()?;
        (!is_current(listing, row)).then(|| choice_for(listing, row))
    }
}

/// The branches GOG lists builds on, in its order, default first.
pub(crate) fn branches(listing: &Listing) -> Vec<Branch> {
    let mut branches: Vec<Branch> = Vec::new();
    for build in &listing.builds {
        if !branches.iter().any(|branch| branch.name == build.branch) {
            branches.push(Branch {
                name: build.branch.clone(),
                private: build.private,
            });
        }
    }
    branches
}

/// What picking `row` asks core for: the newest build on a branch follows
/// it, and an older one pins it.
pub(crate) fn choice_for(listing: &Listing, row: &Listed) -> Choice {
    if !row.latest {
        return Choice::Build(row.build.clone());
    }
    if row.branch == listing.follow.branch && listing.follow.pinned.is_some() {
        return Choice::Latest;
    }
    match &row.branch {
        None => Choice::DefaultBranch,
        Some(branch) => Choice::Branch(branch.clone()),
    }
}

/// Whether picking `row` leaves the game as it is: its build installed,
/// followed the way that row would follow it.
pub(crate) fn is_current(listing: &Listing, row: &Listed) -> bool {
    let after = Follow {
        branch: row.branch.clone(),
        pinned: (!row.latest).then(|| row.build.clone()),
    };
    row.installed && after == listing.follow
}

/// Loads what the view shows for `name`: its builds on the Galaxy track,
/// else whether GOG has a Galaxy build to move it to. `entered` lists a
/// private branch with its password, which core saves once GOG lists the
/// branch with it.
pub(crate) fn load_with(
    paths: &Paths,
    keyring: &dyn Keyring,
    client: Client,
    name: &str,
    gog_id: u64,
    entered: Option<(&str, &Secret)>,
) -> Result<Loaded, Saying> {
    if paths.portable_root().is_some() {
        return Err(Saying::top(&MigrateError::Portable));
    }
    let Some(mut session) =
        Session::open(paths, keyring, client).map_err(|error| Saying::top(&error))?
    else {
        return Err(Saying::said(crate::flow::logged_out));
    };
    match listing::list(paths, &mut session, name, entered, false, false) {
        Ok(listing) => Ok(Loaded::Galaxy(Box::new(listing))),
        Err(error)
            if matches!(
                error.downcast_ref::<UpdateError>(),
                Some(UpdateError::NotGalaxy { .. })
            ) =>
        {
            let request = Request {
                name: name.to_owned(),
                gog_id,
                platform: Some(Platform::Windows),
                ..Request::default()
            };
            let track = core_galaxy::track_for(paths, &mut session, &request, None)
                .map_err(|error| Saying::of(&error))?;
            Ok(Loaded::Installer {
                galaxy: track == Track::Galaxy,
            })
        }
        Err(error) => Err(Saying::of(&error)),
    }
}

/// The marks that apply to a build, in the order core lists them.
fn marks(build: &Listed) -> Vec<String> {
    [
        (build.installed, tr!("version-mark-installed")),
        (build.latest, tr!("version-mark-latest")),
        (build.pinned, tr!("version-mark-pinned")),
        (build.followed, tr!("version-mark-followed")),
        (build.private, tr!("version-mark-private")),
    ]
    .into_iter()
    .filter_map(|(on, mark)| on.then_some(mark))
    .collect()
}

/// Whether `card` gets a Version row: a GOG game that runs on Wine, since
/// Galaxy has no Linux builds.
pub(crate) fn has_version(card: &Card) -> bool {
    card.error.is_none()
        && card.kind == Some(CardKind::Wine)
        && card.gog_here().is_some_and(|gog| gog.gog_id.is_some())
}

/// A build as the Version row shows it, with its pin or branch.
pub(crate) fn described(version: String, branch: Option<&str>, pinned: bool) -> String {
    match (pinned, branch) {
        (true, _) => tr!("version-pinned", version = version),
        (false, Some(branch)) => tr!("version-on-branch", version = version, branch = branch),
        (false, None) => version,
    }
}

/// The Version row's value from a background check.
pub(crate) fn status_value(status: &Status) -> Option<String> {
    if status.track != Track::Galaxy {
        return status.installed.clone();
    }
    let installed = status.installed.as_deref()?;
    let version = core_galaxy::present::version(status.installed_name.as_deref(), installed);
    Some(described(
        version,
        status.branch.as_deref(),
        status.pinned.is_some(),
    ))
}

/// The Version row's value from a listing.
pub(crate) fn listing_value(listing: &Listing) -> Option<String> {
    let installed = listing.installed.as_deref()?;
    let name = listing
        .builds
        .iter()
        .find(|build| build.build == installed)
        .and_then(|build| build.version.as_deref());
    Some(described(
        core_galaxy::present::version(name, installed),
        listing.follow.branch.as_deref(),
        listing.follow.pinned.is_some(),
    ))
}

impl App {
    /// Shows the picker's focused build, if one has focus.
    pub(crate) fn version_reveal(&self) -> Task<Message> {
        match self.version.as_ref().filter(|_| self.version_visible()) {
            Some(picker) => crate::focus_button::reveal(picker.list_rows().ids),
            None => Task::none(),
        }
    }

    pub(crate) fn version_visible(&self) -> bool {
        self.panel_open
            && !self.panel_hidden_by_card()
            && self
                .version
                .as_ref()
                .is_some_and(|picker| self.selected.as_deref() == Some(picker.name.as_str()))
    }

    pub(crate) fn close_version(&mut self) {
        if self.version.take().is_some() {
            self.version_generation = self.version_generation.wrapping_add(1);
        }
    }

    /// What the panel's Version row says for `card`: the latest listing,
    /// else the background check, else what its folder records.
    pub(crate) fn version_value(&self, card: &Card) -> String {
        self.gog_updates
            .listed_version(&card.name)
            .map(str::to_owned)
            .or_else(|| self.gog_updates.status(&card.name).and_then(status_value))
            .or_else(|| card.gog.as_ref()?.version.clone())
            .unwrap_or_else(|| tr!("panel-version-unknown"))
    }

    fn version_card(&self, name: &str) -> Option<&Card> {
        self.cards
            .iter()
            .find(|card| card.name == name)
            .filter(|card| has_version(card))
    }

    fn version_load(&mut self, entered: Option<(String, Secret)>) -> Task<Message> {
        let Some(picker) = self.version.as_mut() else {
            return Task::none();
        };
        let Some(gog_id) = self
            .cards
            .iter()
            .find(|card| card.name == picker.name)
            .and_then(|card| card.gog.as_ref()?.gog_id.as_deref()?.parse::<u64>().ok())
        else {
            return Task::none();
        };
        self.version_generation = self.version_generation.wrapping_add(1);
        let generation = self.version_generation;
        picker.generation = generation;
        picker.asked = self.gog_updates.asked(&picker.name);
        picker.busy = true;
        picker.loading.reset();
        let reveal = picker.loading.add(1, Instant::now());
        let (paths, name) = (self.paths.clone(), picker.name.clone());
        let branch = entered.as_ref().map(|(branch, _)| branch.clone());
        let load = crate::task::blocking(
            move || {
                let client =
                    wineo_core::gog::client_from_env().map_err(|error| Saying::top(&error))?;
                let keyring = wineo_core::key_store::SystemKeyring::gog();
                let entered = entered
                    .as_ref()
                    .map(|(branch, secret)| (branch.as_str(), secret));
                load_with(&paths, &keyring, client, &name, gog_id, entered)
            },
            move |result| Message::Version(Event::Loaded(generation, branch, result)),
        );
        Task::batch([reveal, load])
    }

    /// Opens the update page with `options` from the picker.
    fn version_review(&mut self, options: Options) -> Task<Message> {
        let Some(name) = self.version.as_ref().map(|picker| picker.name.clone()) else {
            return Task::none();
        };
        let enabled = self
            .version_card(&name)
            .is_some_and(|card| !card.finish_update() && self.gog_update_enabled(card));
        if !enabled {
            return Task::none();
        }
        self.open_gog_update(name, Some(options))
    }

    /// Whether the picker's actions can start for its game, as the view
    /// draws them from `facts`.
    fn version_actions_enabled(&self, facts: &dyn Facts, picker: &Picker) -> bool {
        !picker.busy
            && self.version_card(&picker.name).is_some_and(|card| {
                !card.finish_update() && self.gog_update_enabled_with(facts, card)
            })
    }
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    let before = app.version.as_ref().map(Picker::list_rows);
    let task = handle(app, event);
    let after = app.version.as_ref().map(Picker::list_rows);
    match crate::focus_button::land(before.as_ref(), after.as_ref()) {
        Some(focus) => Task::batch([task, focus]),
        None => task,
    }
}

fn handle(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Open(name) => {
            if app.flow.is_some()
                || app.removal.is_some()
                || app.trash_confirm_open()
                || app.downloads_confirm_open()
                || app.settings.is_some()
                || app.art_page.is_some()
                || app.close_prompt
                || app.panel_view_open()
            {
                return Task::none();
            }
            let Some(card) = app.version_card(&name) else {
                return Task::none();
            };
            let unfinished = card.finish_update();
            let target = card.default_target.clone();
            app.close_log();
            app.action_menu = None;
            if app.selected.as_deref() != Some(&name) {
                app.close_checkup();
                app.target = target;
                app.panel_error = None;
                app.panel_note = None;
            } else {
                app.close_checkup();
            }
            app.select_game(name.clone());
            if !app.panel_open {
                app.panel_open = true;
                app.panel_motion.open(Instant::now());
            }
            let mut picker = Picker::new(name.clone());
            // A branch or build waits for the unfinished operation, which
            // Finish update completes.
            if unfinished {
                picker.note = Some(Saying::top(&GalaxyError::Unfinished { name: name.clone() }));
            }
            app.version = Some(picker);
            let art = app.load_panel_art();
            if unfinished {
                return art;
            }
            Task::batch([art, app.version_load(None)])
        }
        Event::Back => {
            app.close_version();
            Task::none()
        }
        Event::Loaded(generation, entered, result) => {
            let Some(picker) = app
                .version
                .as_mut()
                .filter(|picker| picker.generation == generation)
            else {
                return Task::none();
            };
            picker.busy = false;
            picker.loading.finish_all();
            if entered.is_some() {
                picker.private_password = Secret::new("");
            }
            match result {
                Ok(loaded) => {
                    picker.error = None;
                    // Something newer about the game may have landed since
                    // this was asked; then only the picker shows it, which is
                    // what GOG said when asked. Learning the game is on the
                    // installer track is an answer about it too.
                    let value = match &loaded {
                        Loaded::Galaxy(listing) => listing_value(listing),
                        Loaded::Installer { .. } => None,
                    };
                    app.gog_updates
                        .accept_listing(&picker.name, picker.asked, value);
                    if let Loaded::Galaxy(listing) = &loaded {
                        let listed = |name: &Option<String>| {
                            listing.builds.iter().any(|build| &build.branch == name)
                        };
                        match entered {
                            Some(branch) if listed(&Some(branch.clone())) => {
                                picker.branch = Some(branch);
                                picker.picked = None;
                                picker.private_open = false;
                                picker.private_branch.clear();
                                picker.private_error = None;
                            }
                            Some(branch) => {
                                picker.private_error = Some(Saying::top(&GalaxyError::Refused {
                                    title: listing.title.clone(),
                                    branch,
                                }));
                            }
                            None => {
                                let followed = listing.follow.branch.clone();
                                picker.branch = if listed(&followed) {
                                    followed
                                } else {
                                    branches(listing)
                                        .first()
                                        .and_then(|branch| branch.name.clone())
                                };
                                picker.picked = None;
                            }
                        }
                        if !listed(&picker.branch) {
                            picker.branch = None;
                            picker.picked = None;
                        }
                    }
                    picker.loaded = Some(loaded);
                }
                Err(error) if entered.is_some() => picker.private_error = Some(error),
                Err(error) => {
                    picker.loaded = None;
                    picker.error = Some(error);
                }
            }
            Task::none()
        }
        Event::Reveal(generation) => {
            if let Some(picker) = app.version.as_mut() {
                picker.loading.reveal(generation);
            }
            Task::none()
        }
        Event::Branch(branch) => {
            if let Some(picker) = app.version.as_mut()
                && picker.branch != branch.name
            {
                picker.branch = branch.name;
                picker.picked = None;
            }
            Task::none()
        }
        Event::Pick(build) => {
            if let Some(picker) = app.version.as_mut()
                && picker.rows().iter().any(|row| row.build == build)
            {
                picker.picked = Some(build);
            }
            Task::none()
        }
        Event::Review => {
            let Some(choice) = app.version.as_ref().and_then(Picker::choice) else {
                return Task::none();
            };
            app.version_review(Options {
                choice,
                ..Options::default()
            })
        }
        Event::Repair => {
            if app.version.as_ref().and_then(Picker::listing).is_none() {
                return Task::none();
            }
            app.version_review(Options {
                repair: true,
                ..Options::default()
            })
        }
        Event::MoveToInstallers => {
            if app.version.as_ref().and_then(Picker::listing).is_none() {
                return Task::none();
            }
            app.version_review(Options {
                reinstall: true,
                track: Some(Track::Installer),
                ..Options::default()
            })
        }
        Event::MoveToGalaxy => {
            if !matches!(
                app.version
                    .as_ref()
                    .and_then(|picker| picker.loaded.as_ref()),
                Some(Loaded::Installer { galaxy: true })
            ) {
                return Task::none();
            }
            app.version_review(Options {
                reinstall: true,
                track: Some(Track::Galaxy),
                ..Options::default()
            })
        }
        Event::EnterPrivate => {
            if let Some(picker) = app.version.as_mut()
                && picker
                    .listing()
                    .is_some_and(|listing| listing.private_branches)
            {
                picker.private_open = true;
            }
            Task::none()
        }
        // The form waits while a request is out, so nothing typed then
        // outlives it.
        Event::PrivateBranch(branch) => {
            if let Some(picker) = app.version.as_mut()
                && !picker.busy
            {
                picker.private_branch = branch;
            }
            Task::none()
        }
        Event::PrivatePassword(password) => {
            if let Some(picker) = app.version.as_mut()
                && !picker.busy
            {
                picker.private_password = password;
            }
            Task::none()
        }
        Event::ListBuilds => {
            let Some(picker) = app.version.as_mut() else {
                return Task::none();
            };
            let branch = picker.private_branch.trim().to_owned();
            if !picker.private_open
                || picker.busy
                || branch.is_empty()
                || picker.private_password.expose().is_empty()
            {
                return Task::none();
            }
            // Kept only for this one request.
            let password = std::mem::replace(&mut picker.private_password, Secret::new(""));
            picker.private_error = None;
            app.version_load(Some((branch, password)))
        }
    }
}

impl App {
    /// The Version view, in the panel in place of the details.
    pub(crate) fn version_content(&self) -> Element<'_, Message> {
        let palette = self.palette;
        let Some(picker) = self.version.as_ref() else {
            return Space::new().into();
        };
        let mut body = column![
            row![
                secondary_button(tr!("flows-back"), palette).on_press(send(Event::Back)),
                text(tr!("store-row-version")).size(14).color(palette.muted),
            ]
            .spacing(8)
            .align_y(Center)
        ]
        .spacing(12)
        .width(Fill);
        if picker.loading.shown().is_some() {
            body = body.push(
                row![
                    crate::spinner::spinner(palette, 16.0),
                    text(tr!("version-checking")).size(14).color(palette.muted)
                ]
                .spacing(8)
                .align_y(Center),
            );
        }
        if let Some(note) = &picker.note {
            body = body.push(text(note).size(14).color(palette.warning));
        }
        if let Some(error) = &picker.error {
            body = body.push(text(error).size(14).color(palette.danger));
        }
        let enabled = self.version_actions_enabled(&self.facts, picker);
        match &picker.loaded {
            Some(Loaded::Galaxy(listing)) => {
                body = self.galaxy_view(body, picker, listing, enabled);
            }
            Some(Loaded::Installer { galaxy }) => {
                let title = self
                    .cards
                    .iter()
                    .find(|card| card.name == picker.name)
                    .map_or(picker.name.as_str(), |card| card.display_title.as_str());
                body = body.push(text(tr!("version-installers-only", title = title)).size(14));
                if *galaxy {
                    body = body.push(
                        secondary_button(tr!("version-move-galaxy"), palette)
                            .on_press_maybe(enabled.then_some(send(Event::MoveToGalaxy))),
                    );
                }
            }
            None => {}
        }
        body.into()
    }

    fn galaxy_view<'a>(
        &'a self,
        mut body: iced::widget::Column<'a, Message>,
        picker: &'a Picker,
        listing: &'a Listing,
        enabled: bool,
    ) -> iced::widget::Column<'a, Message> {
        let palette = self.palette;
        let branches = branches(listing);
        let shown = branches
            .iter()
            .find(|branch| branch.name == picker.branch)
            .cloned();
        if branches.is_empty() {
            body = body.push(
                text(Saying::top(&GalaxyError::NoBuild {
                    title: listing.title.clone(),
                }))
                .size(14)
                .color(palette.muted),
            );
        } else {
            body = body.push(
                row![
                    text(tr!("version-branch-label")).size(14),
                    pick_list(branches, shown, |branch| send(Event::Branch(branch)))
                        .wineo_style(palette)
                        .width(Fill),
                ]
                .spacing(12)
                .align_y(Center),
            );
            body = body.push(list_group(
                BUILD_LIST,
                picker.rows().into_iter().map(|build| {
                    let chosen = picker.picked.as_deref() == Some(build.build.as_str());
                    let mut details: Vec<String> = Vec::new();
                    if let Some(date) = build.published_date() {
                        details.push(date.to_owned());
                    }
                    if chosen {
                        details.push(tr!("version-selected"));
                    }
                    details.extend(marks(build));
                    let version =
                        core_galaxy::present::version(build.version.as_deref(), &build.build);
                    let mut line = column![list_row_text(version).color(if chosen {
                        palette.primary
                    } else {
                        palette.foreground
                    })]
                    .spacing(2);
                    if !details.is_empty() {
                        line =
                            line.push(text(language::list(&details)).size(12).color(palette.muted));
                    }
                    ListRow::new(
                        build_id(&build.build),
                        list_row(line, palette),
                        send(Event::Pick(build.build.clone())),
                    )
                }),
                palette,
            ));
        }
        for warning in listing
            .warnings
            .iter()
            .filter(|warning| match &picker.private_error {
                Some(Saying::Core(error)) => error != *warning,
                _ => true,
            })
        {
            body = body.push(
                text(language::message(warning).whole())
                    .size(13)
                    .color(palette.warning),
            );
        }
        if listing.private_branches {
            body = body.push(
                text(tr!("version-private-branches"))
                    .size(13)
                    .color(palette.muted),
            );
            if picker.private_open {
                let ready = !picker.busy
                    && !picker.private_branch.trim().is_empty()
                    && !picker.private_password.expose().is_empty();
                body = body.push(
                    text_input(&tr!("version-branch-name"), &picker.private_branch)
                        .on_input_maybe(
                            (!picker.busy).then_some(|value| send(Event::PrivateBranch(value))),
                        )
                        .on_submit_maybe(ready.then(|| send(Event::ListBuilds)))
                        .padding([6, 10])
                        .width(Fill)
                        .style(move |_, status| crate::chips::input_style(palette, status)),
                );
                body =
                    body.push(
                        text_input(&tr!("store-password"), picker.private_password.expose())
                            .secure(true)
                            .on_input_maybe((!picker.busy).then_some(|value| {
                                send(Event::PrivatePassword(Secret::new(value)))
                            }))
                            .on_submit_maybe(ready.then(|| send(Event::ListBuilds)))
                            .padding([6, 10])
                            .width(Fill)
                            .style(move |_, status| crate::chips::input_style(palette, status)),
                    );
                body = body.push(
                    secondary_button(tr!("version-list-builds"), palette)
                        .on_press_maybe(ready.then_some(send(Event::ListBuilds))),
                );
                if let Some(error) = &picker.private_error {
                    body = body.push(text(error).size(13).color(palette.danger));
                }
            } else {
                body = body.push(
                    secondary_button(tr!("version-enter-private"), palette)
                        .on_press(send(Event::EnterPrivate)),
                );
            }
        }
        body.push(crate::ui::separator(palette)).push(
            row![
                secondary_button(tr!("version-repair"), palette)
                    .on_press_maybe(enabled.then_some(send(Event::Repair))),
                secondary_button(tr!("version-move-installers"), palette)
                    .on_press_maybe(enabled.then_some(send(Event::MoveToInstallers))),
                accent_base(tr!("version-review"), palette.primary).on_press_maybe(
                    (enabled && picker.choice().is_some()).then_some(send(Event::Review)),
                ),
            ]
            .spacing(8)
            .align_y(Center)
            .wrap()
            .vertical_spacing(8),
        )
    }
}

#[cfg(test)]
mod tests;
