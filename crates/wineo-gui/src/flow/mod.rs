pub(crate) mod artwork;
mod clone;
mod emulated;
mod epic;
pub(crate) mod epic_install;
pub(crate) mod epic_update;
mod frame;
mod gog;
mod gog_install;
pub(crate) mod gog_update;
mod heroic;
mod import_grid;
pub(crate) mod new;
mod posters;
mod prefix;
mod review_card;
mod steam;
mod store_posters;

pub(crate) use gog_install::Offer;
pub(crate) use gog_update::logged_out;

use iced::widget::{column, container, scrollable, text};
use iced::{Element, Fill, Task, keyboard};
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::paths::Paths;

use crate::focus_button::ListRows;
use crate::language::{self, tr};
use crate::theme::Palette;
use crate::ui::{ListRow, ScrollStyle, list_group, list_row, list_row_text, secondary_button};

const CHOICE_LIST: &str = "add";

/// The rows a store install's review adds for its new environment: the
/// builds it downloads first, and gamemode when it is left off.
fn store_rows(downloads: Vec<&str>, gamemode_off: bool) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !downloads.is_empty() {
        rows.push((tr!("store-row-downloads"), language::list(&downloads)));
    }
    if gamemode_off {
        rows.push((tr!("store-row-gamemode"), tr!("store-gamemode-off")));
    }
    rows
}

/// The Add choices' row ids, in order.
const CHOICE_IDS: [&str; 7] = [
    "add-new",
    "add-prefix",
    "add-heroic",
    "add-steam",
    "add-gog",
    "add-epic",
    "add-emulated",
];

/// What each Add choice needs, in `CHOICE_IDS` order. Where it's missing,
/// the choice, its digit key, and its focus row are gone.
const CHOICE_NEEDS: [Option<Feature>; 7] = [
    None,
    None,
    Some(Feature::HeroicImport),
    Some(Feature::Steam),
    Some(Feature::Gog),
    Some(Feature::Epic),
    Some(Feature::Emulators),
];

/// The Add choices with their place in `CHOICE_IDS`, that `capabilities`
/// has.
fn choices_shown(capabilities: Capabilities) -> impl Iterator<Item = usize> {
    (0..CHOICE_IDS.len())
        .filter(move |index| CHOICE_NEEDS[*index].is_none_or(|feature| capabilities.has(feature)))
}

/// The Add choice an event opens, if it is one.
fn choice_index(event: &Event) -> Option<usize> {
    Some(match event {
        Event::New => 0,
        Event::Prefix => 1,
        Event::Heroic => 2,
        Event::Steam => 3,
        Event::Gog => 4,
        Event::Epic => 5,
        Event::Emulated => 6,
        _ => return None,
    })
}

/// The Add choices, before one is picked.
pub(crate) struct Chooser {
    paths: Paths,
    capabilities: Capabilities,
}

impl Chooser {
    /// Whether `event` is a choice this platform offers.
    pub(crate) fn offers(&self, event: &Event) -> bool {
        choice_index(event)
            .is_some_and(|index| choices_shown(self.capabilities).any(|shown| shown == index))
    }
}

/// One Add choice: its name, with what it does underneath.
fn choice<'a>(
    id: &'static str,
    title: String,
    detail: String,
    event: Event,
    palette: Palette,
) -> ListRow<'a, Event> {
    ListRow::new(
        id,
        list_row(
            column![
                list_row_text(title),
                text(detail).size(12).color(palette.muted)
            ]
            .spacing(2),
            palette,
        ),
        event,
    )
}

#[derive(Debug, Clone)]
pub(crate) enum Action {
    Choose,
    Library {
        name: Option<String>,
        launch: bool,
    },
    Settings {
        name: String,
        launch: bool,
    },
    /// Leaves the dialog for Settings, at the Steam Web API key row.
    SteamKey,
    /// Leaves for the library and opens the Art page for `name`.
    Art {
        name: String,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    New,
    Prefix,
    Heroic,
    Steam,
    Gog,
    Emulated,
    Epic,
    Back,
    AfterSubmit,
    Create(Box<new::Event>),
    Import(Box<prefix::Event>),
    Copy(Box<clone::Event>),
    HeroicMessage(Box<heroic::Event>),
    SteamMessage(Box<steam::Event>),
    GogMessage(Box<gog::Event>),
    UpdateMessage(Box<gog_update::Event>),
    EmulatedMessage(Box<emulated::Event>),
    EpicMessage(Box<epic::Event>),
    EpicUpdateMessage(Box<epic_update::Event>),
}

impl Event {
    /// The update page's planning answering that the game is up to date.
    #[cfg(test)]
    pub(crate) fn update_message_planned_up_to_date(generation: u64) -> Self {
        gog_update::Event::Planned(generation, Ok(gog_update::Planned::UpToDate)).into()
    }
}

/// Boxes each page's own event into the flow's, so `.map(Event::from)` replaces
/// a closure per page.
macro_rules! wrap_events {
    ($($event:ty => $variant:ident),* $(,)?) => {$(
        impl From<$event> for Event {
            fn from(event: $event) -> Self {
                Self::$variant(Box::new(event))
            }
        }
    )*};
}

wrap_events! {
    new::Event => Create,
    prefix::Event => Import,
    clone::Event => Copy,
    heroic::Event => HeroicMessage,
    steam::Event => SteamMessage,
    gog::Event => GogMessage,
    gog_update::Event => UpdateMessage,
    emulated::Event => EmulatedMessage,
    epic::Event => EpicMessage,
    epic_update::Event => EpicUpdateMessage,
}

/// Runs `$body` with `$page` bound to whichever page is open. The pages' event
/// types differ, so one match has to be spelled out per call; this spells it
/// once. `Choose` has no page and takes `$choose`.
macro_rules! on_page {
    ($flow:expr, $page:ident => $body:expr, Choose => $choose:expr) => {
        match $flow {
            Self::New($page) => $body,
            Self::Prefix($page) => $body,
            Self::Clone($page) => $body,
            Self::Heroic($page) => $body,
            Self::Steam($page) => $body,
            Self::Gog($page) => $body,
            Self::GogUpdate($page) => $body,
            Self::Emulated($page) => $body,
            Self::Epic($page) => $body,
            Self::EpicUpdate($page) => $body,
            Self::Choose(_) => $choose,
        }
    };
}

pub(crate) enum Page {
    Choose(Chooser),
    New(Box<new::Page>),
    Prefix(Box<prefix::Page>),
    Clone(Box<clone::Page>),
    Heroic(Box<heroic::Page>),
    Steam(Box<steam::Page>),
    Gog(Box<gog::Page>),
    GogUpdate(Box<gog_update::Page>),
    Emulated(Box<emulated::Page>),
    Epic(Box<epic::Page>),
    EpicUpdate(Box<epic_update::Page>),
}

impl Page {
    /// The Add choices with the Linux list, as tests build them.
    #[cfg(test)]
    pub(crate) fn choose(paths: Paths) -> Self {
        Self::choose_on(paths, Capabilities::LINUX)
    }

    pub(crate) fn choose_on(paths: Paths, capabilities: Capabilities) -> Self {
        Self::Choose(Chooser {
            paths,
            capabilities,
        })
    }

    pub(crate) fn clone(paths: Paths, name: String) -> (Self, Task<Event>) {
        let (page, task) = clone::Page::new(paths, name);
        (Self::Clone(Box::new(page)), task.map(Event::from))
    }

    /// The prefix import, on the prefix at `source` where it is. `name` is
    /// empty when its folder's won't do.
    pub(crate) fn use_prefix(
        paths: Paths,
        capabilities: Capabilities,
        source: &std::path::Path,
        name: &str,
    ) -> (Self, Task<Event>) {
        let (page, task) = prefix::Page::in_place(paths, capabilities, source, name);
        (Self::Prefix(Box::new(page)), task.map(Event::from))
    }

    /// The Steam review limited to `ids`, which the library's banner offered.
    pub(crate) fn steam_games(paths: Paths, ids: Vec<String>) -> (Self, Task<Event>) {
        let (page, task) = steam::Page::only(paths, ids);
        (Self::Steam(Box::new(page)), task.map(Event::from))
    }

    /// Updates `name`'s GOG game, or finishes its interrupted update.
    pub(crate) fn gog_update(paths: Paths, name: String) -> (Self, Task<Event>) {
        let (page, task) = gog_update::Page::new(paths, name);
        (Self::GogUpdate(Box::new(page)), task.map(Event::from))
    }

    /// Changes `name`'s GOG game as `options` ask, from the Version picker:
    /// a branch or build, a repair, or a move to the other track.
    pub(crate) fn gog_update_with(
        paths: Paths,
        name: String,
        options: wineo_core::gog::update::Options,
    ) -> (Self, Task<Event>) {
        let (page, task) = gog_update::Page::with_options(paths, name, options);
        (Self::GogUpdate(Box::new(page)), task.map(Event::from))
    }

    /// Finishes the interrupted install of the game `offer` names, on the
    /// install page.
    pub(crate) fn gog_finish_install(paths: Paths, offer: Offer) -> (Self, Task<Event>) {
        let (page, task) = gog::Page::finish_install(paths, offer);
        (Self::Gog(Box::new(page)), task.map(Event::from))
    }

    /// Updates `name`'s Epic game, or finishes its interrupted work.
    pub(crate) fn epic_update(paths: Paths, name: String) -> (Self, Task<Event>) {
        let (page, task) = epic_update::Page::new(paths, name);
        (Self::EpicUpdate(Box::new(page)), task.map(Event::from))
    }

    /// Finishes the interrupted install of `name`'s Epic game, on the
    /// install page.
    pub(crate) fn epic_finish_install(
        paths: Paths,
        name: String,
        game: epic_install::Game,
    ) -> (Self, Task<Event>) {
        let (page, task) = epic::Page::finish_install(paths, name, game);
        (Self::Epic(Box::new(page)), task.map(Event::from))
    }

    /// The environment an Epic update just finished for, once.
    pub(crate) fn take_epic_updated(&mut self) -> Option<String> {
        match self {
            Self::EpicUpdate(page) => page.take_updated(),
            Self::Epic(page) => page.take_updated(),
            _ => None,
        }
    }

    /// The environment a GOG update just finished for, once.
    pub(crate) fn take_updated(&mut self) -> Option<String> {
        match self {
            Self::GogUpdate(page) => page.take_updated(),
            _ => None,
        }
    }

    /// The page a Choose event opens, with its first task.
    fn open(
        paths: &Paths,
        capabilities: Capabilities,
        event: &Event,
    ) -> Option<(Self, Task<Event>)> {
        let paths = paths.clone();
        Some(match event {
            Event::New => {
                let (page, task) = new::Page::new_on(paths, capabilities);
                (Self::New(Box::new(page)), task.map(Event::from))
            }
            Event::Prefix => {
                let (page, task) = prefix::Page::new_on(paths, capabilities);
                (Self::Prefix(Box::new(page)), task.map(Event::from))
            }
            Event::Heroic => {
                let (page, task) = heroic::Page::new(paths);
                (Self::Heroic(Box::new(page)), task.map(Event::from))
            }
            Event::Steam => {
                let (page, task) = steam::Page::new(paths);
                (Self::Steam(Box::new(page)), task.map(Event::from))
            }
            Event::Gog => {
                let (page, task) = gog::Page::new(paths);
                (Self::Gog(Box::new(page)), task.map(Event::from))
            }
            Event::Emulated => {
                let (page, task) = emulated::Page::new(paths);
                (Self::Emulated(Box::new(page)), task.map(Event::from))
            }
            Event::Epic => {
                let (page, task) = epic::Page::new(paths);
                (Self::Epic(Box::new(page)), task.map(Event::from))
            }
            _ => return None,
        })
    }

    pub(crate) fn update(&mut self, event: Event, key_available: bool) -> Task<Event> {
        if let Self::Choose(chooser) = self
            && chooser.offers(&event)
            && let Some((next, task)) = Self::open(&chooser.paths, chooser.capabilities, &event)
        {
            *self = next;
            return task;
        }
        match (self, event) {
            (page, Event::Back) => page.back(),
            (Self::New(page), Event::Create(event)) => page
                .update_with_key_availability(*event, key_available)
                .map(Event::from),
            (Self::Prefix(page), Event::Import(event)) => page
                .update_with_key_availability(*event, key_available)
                .map(Event::from),
            (Self::Clone(page), Event::Copy(event)) => page.update(*event).map(Event::from),
            (Self::Heroic(page), Event::HeroicMessage(event)) => page
                .update_with_key_availability(*event, key_available)
                .map(Event::from),
            (Self::Steam(page), Event::SteamMessage(event)) => page.update(*event).map(Event::from),
            (Self::Gog(page), Event::GogMessage(event)) => page.update(*event).map(Event::from),
            (Self::GogUpdate(page), Event::UpdateMessage(event)) => {
                page.update(*event).map(Event::from)
            }
            (Self::Emulated(page), Event::EmulatedMessage(event)) => {
                page.update(*event, key_available).map(Event::from)
            }
            (Self::Epic(page), Event::EpicMessage(event)) => page.update(*event).map(Event::from),
            (Self::EpicUpdate(page), Event::EpicUpdateMessage(event)) => {
                page.update(*event).map(Event::from)
            }
            _ => Task::none(),
        }
    }

    /// Background work that should show the spinner.
    #[cfg(test)]
    pub(crate) fn spinning(&self) -> bool {
        match self {
            Self::Heroic(page) => page.waiting(),
            Self::Steam(page) => page.spinning(),
            Self::Gog(page) => page.waiting(),
            Self::GogUpdate(page) => page.waiting(),
            Self::Emulated(page) => page.waiting(),
            Self::Epic(page) => page.waiting(),
            Self::EpicUpdate(page) => page.waiting(),
            _ => false,
        }
    }

    /// The app ids a banner-opened Steam review is limited to.
    #[cfg(test)]
    pub(crate) fn steam_ids(&self) -> Option<&[String]> {
        match self {
            Self::Steam(page) => page.only_ids(),
            _ => None,
        }
    }

    /// Whether New's Details shows the fetch checkbox, and it's on.
    #[cfg(test)]
    pub(crate) fn fetch_checked(&self, key_available: bool) -> bool {
        matches!(self, Self::New(page) if page.fetch_checked(key_available))
    }

    #[cfg(test)]
    pub(crate) fn new_leave_prompt_open(&self) -> bool {
        matches!(self, Self::New(page) if page.leave_prompt_open())
    }

    /// `width` is the dialog's width, for pages that lay out by it.
    pub(crate) fn view(
        &self,
        palette: Palette,
        width: f32,
        key_available: bool,
    ) -> Element<'_, Event> {
        match self {
            Self::New(page) => page
                .view_with_key_availability(palette, key_available)
                .map(Event::from),
            Self::Prefix(page) => page
                .view_with_key_availability(palette, key_available)
                .map(Event::from),
            Self::Clone(page) => page.view(palette).map(Event::from),
            Self::Heroic(page) => page
                .view_with_key_availability(palette, width, key_available)
                .map(Event::from),
            Self::Steam(page) => page.view(palette, width).map(Event::from),
            Self::Gog(page) => page.view_at(palette, width).map(Event::from),
            Self::GogUpdate(page) => page.view(palette).map(Event::from),
            Self::Emulated(page) => page.view(palette, width, key_available).map(Event::from),
            Self::Epic(page) => page.view_at(palette, width).map(Event::from),
            Self::EpicUpdate(page) => page.view(palette).map(Event::from),
            Self::Choose(chooser) => container(
                column![
                    secondary_button(tr!("flows-back"), palette).on_press(Event::Back),
                    text(tr!("flows-add-title")).size(28),
                    scrollable(list_group(
                        CHOICE_LIST,
                        choices_shown(chooser.capabilities).map(|index| {
                            let (title, detail, event) = match index {
                                0 => (
                                    tr!("flows-add-new"),
                                    tr!("flows-add-new-detail"),
                                    Event::New,
                                ),
                                1 => (
                                    tr!("flows-add-prefix"),
                                    tr!("flows-add-prefix-detail"),
                                    Event::Prefix,
                                ),
                                2 => (
                                    tr!("flows-add-heroic"),
                                    tr!("flows-add-heroic-detail"),
                                    Event::Heroic,
                                ),
                                3 => (
                                    tr!("flows-add-steam"),
                                    tr!("flows-add-steam-detail"),
                                    Event::Steam,
                                ),
                                4 => (
                                    tr!("flows-add-gog"),
                                    tr!("flows-add-gog-detail"),
                                    Event::Gog,
                                ),
                                5 => (
                                    tr!("flows-add-epic"),
                                    tr!("flows-add-epic-detail"),
                                    Event::Epic,
                                ),
                                _ => (
                                    tr!("flows-add-emulated"),
                                    tr!("flows-add-emulated-detail"),
                                    Event::Emulated,
                                ),
                            };
                            choice(CHOICE_IDS[index], title, detail, event, palette)
                        }),
                        palette,
                    ))
                    .wineo_style(palette),
                ]
                .spacing(16),
            )
            .padding(24)
            .width(Fill)
            .height(Fill)
            .into(),
        }
    }

    /// A key the page handles itself, before the flow's shared keys. `width`
    /// is the dialog's width, as passed to `view`.
    pub(crate) fn key(
        &mut self,
        key: &keyboard::Key,
        modifiers: keyboard::Modifiers,
        width: f32,
    ) -> Option<Task<Event>> {
        match self {
            Self::Heroic(page) => page.key(key, modifiers, width).map(|t| t.map(Event::from)),
            Self::Steam(page) => page.key(key, modifiers, width).map(|t| t.map(Event::from)),
            Self::Gog(page) => page.key(key, modifiers, width).map(|t| t.map(Event::from)),
            Self::Emulated(page) => page.key(key, modifiers, width).map(|t| t.map(Event::from)),
            Self::Epic(page) => page.key(key, modifiers, width).map(|t| t.map(Event::from)),
            _ => None,
        }
    }

    /// The choice list the page shows, if any, for where focus lands.
    pub(crate) fn rows(&self) -> Option<ListRows> {
        match self {
            Self::Choose(chooser) => Some(ListRows {
                list: CHOICE_LIST,
                ids: choices_shown(chooser.capabilities)
                    .map(|index| CHOICE_IDS[index].to_owned())
                    .collect(),
                focus: None,
            }),
            Self::New(page) => page.rows(),
            Self::Heroic(page) => page.rows(),
            Self::Gog(page) => page.rows(),
            Self::Emulated(page) => page.rows(),
            _ => None,
        }
    }

    pub(crate) fn busy(&self) -> bool {
        on_page!(self, page => page.busy(), Choose => false)
    }

    /// What the page does while busy, as the exit line names it when it gives up.
    pub(crate) fn work(&self) -> &'static str {
        match self {
            Self::Choose(_) => "nothing",
            Self::New(_) => "a new environment",
            Self::Prefix(_) => "a prefix import",
            Self::Clone(_) => "a clone",
            Self::Heroic(_) => "a Heroic import",
            Self::Steam(_) => "a Steam import",
            Self::Gog(_) => "a GOG import",
            Self::GogUpdate(_) => "a GOG update",
            Self::Emulated(_) => "an emulated games import",
            Self::Epic(_) => "an Epic install",
            Self::EpicUpdate(_) => "an Epic update",
        }
    }

    pub(crate) fn cancel(&mut self, force: bool) {
        on_page!(self, page => page.cancel(force), Choose => {})
    }

    /// Stops an art fetch that doesn't count as busy, as the window closes.
    pub(crate) fn cancel_fetch(&self) {
        match self {
            Self::New(page) => page.cancel_fetch(),
            Self::Prefix(page) => page.cancel_fetch(),
            Self::Epic(page) => page.cancel_jobs(),
            _ => {}
        }
    }

    pub(crate) fn submit(&mut self, key_available: bool) -> Task<Event> {
        match self {
            Self::New(page) => page.submit(key_available).map(Event::from),
            Self::Prefix(page) => page.submit(key_available).map(Event::from),
            Self::Clone(page) => page.submit().map(Event::from),
            Self::Heroic(page) => page.submit().map(Event::from),
            Self::Steam(page) => page.submit().map(Event::from),
            Self::Gog(page) => page.submit().map(Event::from),
            Self::GogUpdate(page) => page.submit().map(Event::from),
            Self::Emulated(page) => page.submit(key_available).map(Event::from),
            Self::Epic(page) => page.submit().map(Event::from),
            Self::EpicUpdate(page) => page.submit().map(Event::from),
            Self::Choose(_) => self.update(Event::New, key_available),
        }
    }

    pub(crate) fn back(&mut self) -> Task<Event> {
        on_page!(self, page => page.back().map(Event::from), Choose => Task::none())
    }

    pub(crate) fn take_action(&mut self) -> Option<Action> {
        on_page!(self, page => page.take_action(), Choose => None)
    }
}

#[cfg(test)]
mod focus_tests;

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[test]
    fn a_store_review_lists_its_downloads_and_gamemode_only_when_there_are_any() {
        assert!(store_rows(Vec::new(), false).is_empty());
        assert_eq!(
            store_rows(vec!["dxvk-2.7.1", "vkd3d-proton-2.14.1"], true),
            [
                (
                    "Downloads".to_owned(),
                    "dxvk-2.7.1, vkd3d-proton-2.14.1".to_owned()
                ),
                ("Gamemode".to_owned(), "Off (not installed)".to_owned()),
            ]
        );
    }

    #[test]
    fn add_choices_fit_or_scroll_in_small_and_narrow_dialogs() {
        use crate::layout_probe::probe;
        let root = tempfile::tempdir().unwrap();
        let paths =
            Paths::from_lookup(|key| (key == "HOME").then(|| OsString::from(root.path()))).unwrap();
        let page = Page::choose(paths);
        assert!(matches!(page, Page::Choose(_)));
        // The smallest dialog the window allows, a small one, and the widest.
        for (width, height) in [(280.0, 240.0), (360.0, 280.0), (680.0, 560.0)] {
            let inset = iced::Rectangle::new(
                iced::Point::new(24.0, 24.0),
                iced::Size::new(width - 48.0, height - 48.0),
            );
            let mut view = page.view(Palette::DARK, width, false);
            let probe = probe(&mut view, iced::Size::new(width, height));
            assert_eq!(probe.scrollables.len(), 1, "one scrolling region");
            let spilled = probe.outside(inset);
            assert!(spilled.is_empty(), "{width}x{height}: {spilled:?}");
        }
    }

    #[test]
    fn the_add_choices_read_in_pirate_english() {
        use crate::layout_probe::texts;
        let root = tempfile::tempdir().unwrap();
        let paths =
            Paths::from_lookup(|key| (key == "HOME").then(|| OsString::from(root.path()))).unwrap();
        let page = Page::choose(paths);
        let shown = wineo_l10n::with_language("en-x-pirate", || {
            texts(
                page.view(Palette::DARK, 680.0, false),
                iced::Size::new(680.0, 560.0),
            )
        });
        for expected in [
            "Back out",
            "Add to yer library",
            "1 - New environment",
            "Steam games ye've installed an' own",
        ] {
            assert!(
                shown.iter().any(|text| text == expected),
                "{expected}: {shown:?}"
            );
        }
    }

    #[test]
    fn all_six_add_choices_fit_the_add_dialog_without_scrolling() {
        use crate::layout_probe::probe;
        let root = tempfile::tempdir().unwrap();
        let paths =
            Paths::from_lookup(|key| (key == "HOME").then(|| OsString::from(root.path()))).unwrap();
        let page = Page::choose(paths);
        // The Add dialog is 560 px high; its details wrap below about 520 px,
        // where seven rows scroll.
        for width in [520.0, 680.0] {
            let mut view = page.view(Palette::DARK, width, false);
            let probe = probe(&mut view, iced::Size::new(width, 560.0));
            let (viewport, content) = probe.scrollables[0];
            assert!(
                content.height <= viewport.height,
                "{width}: {content:?} in {viewport:?}"
            );
        }
    }
}
