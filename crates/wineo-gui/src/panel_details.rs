//! What a store says about a game, in the panel between its tags and notes,
//! and the view that takes the panel's place for a longer summary (plan
//! 0094). All of it comes from what's saved, which is read away from the
//! window. News for a game already shown goes through the same path as its
//! first read, so whatever brings it moves nothing under the focus.

use std::cell::Cell;
use std::collections::HashSet;

use iced::advanced::widget::operation::{Focusable, Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation};
use iced::keyboard::{Key, key::Named};
use iced::widget::text::Wrapping;
use iced::widget::{Space, column, container, row, text};
use iced::{Element, Fill, Rectangle, Task, Vector};
use jiff::Timestamp;
use wineo_core::capabilities::Capabilities;
use wineo_core::config::EnvironmentConfig;
use wineo_core::details::{
    self, AntiCheat, Day, Details, Game, Genre, Language, Rating, Shown, Tier,
};
use wineo_core::environment::Environment;
use wineo_core::library::{self, AppId, NoAppId, PadAction};
use wineo_core::paths::Paths;
use wineo_core::source::{Platform, Store};

use crate::keys::Direction;
use crate::language::{self, Saying, tr};
use crate::library::Card;
use crate::pad::{self, Input};
use crate::panel_buttons::{REVEAL_ROOM, Spot};
use crate::theme::Palette;
use crate::ui::ScrollStyle;
use crate::{App, Message, focus_button, panel, task, ui};

pub(crate) const MORE_ID: &str = "panel-about-more";
pub(crate) const STORE_PAGE_ID: &str = "panel-store-page";
pub(crate) const PROTONDB_ID: &str = "panel-protondb";
pub(crate) const WIKI_ID: &str = "panel-pcgamingwiki";
pub(crate) const ANTICHEAT_ID: &str = "panel-anticheat-details";
pub(crate) const BACK_ID: &str = "about-back";
pub(crate) const SCROLL_ID: &str = "about-scroll";

/// The panel shows this many lines of a summary before cutting them.
const LINES: usize = 4;
const TEXT_SIZE: f32 = 14.0;
/// Those lines at the default line height.
const TEXT_HEIGHT: f32 = LINES as f32 * TEXT_SIZE * 1.3;
const SPACING: f32 = 8.0;
/// The mark beside a rating.
const MARK: f32 = 8.0;
/// `ui::section`'s padding, on both sides.
const PANEL_INSET: f32 = 2.0 * 16.0;
/// The view covers the panel and its rail, as the notes do.
const VIEW_WIDTH: f32 = crate::grid_motion::DOCK_WIDTH;
const VIEW_PADDING: f32 = 16.0;
const VIEW_SPACING: f32 = 12.0;
/// How far an arrow or one push of the stick scrolls.
const STEP: f32 = 60.0;
/// Past either end of any summary.
const ALL: f32 = 1.0e6;

/// What a read is for: the open panel's game, and the language to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) language: Language,
    pub(crate) capabilities: Capabilities,
    /// What a Steam game runs on, when Steam shows it.
    pub(crate) platform: Option<Platform>,
}

/// What's saved about a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Read {
    pub(crate) request: Request,
    /// Whose page `shown`'s store link is.
    pub(crate) store: Option<Store>,
    pub(crate) shown: Shown,
    pub(crate) rating: Option<Rating>,
    /// Its page on ProtonDB or a search there, for a game that can be rated.
    pub(crate) protondb: Option<String>,
    pub(crate) anticheat: Option<AntiCheat>,
    pub(crate) given: Option<Given>,
}

/// The Steam number someone gave a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    pub(crate) app_id: AppId,
    /// What Steam calls it, once Steam has said.
    pub(crate) title: Option<String>,
}

impl Given {
    pub(crate) fn words(&self) -> String {
        let title = self.title.clone();
        let title = title.unwrap_or_else(|| self.app_id.to_string());
        tr!("panel-number-given", title = title)
    }
}

/// The number `entry` gives a game with this config, and its title.
pub(crate) fn given(
    paths: &Paths,
    config: &EnvironmentConfig,
    entry: &library::Entry,
    language: Language,
) -> Option<Given> {
    let app_id = entry.app_id.filter(|_| NoAppId::of(config).is_none())?;
    let title = details::steam_title(paths, app_id, language);
    Some(Given { app_id, title })
}

/// Reads files, so never while drawing.
pub(crate) fn read(paths: &Paths, request: &Request) -> Read {
    let environment = Environment::load(paths, &request.name).ok();
    let entry = library::load(paths)
        .environments
        .remove(&request.name)
        .unwrap_or_default();
    let game = environment
        .as_ref()
        .map(|environment| Game::new(&environment.config, entry.app_id));
    let (capabilities, platform) = (request.capabilities, request.platform);
    let rated = game.and_then(|game| details::rated_on(capabilities, paths, game, platform));
    let protondb = environment
        .as_ref()
        .filter(|it| details::can_be_rated_on(capabilities, &it.config, platform))
        .map(|_| {
            let app_id = rated.as_ref().map(|rated| rated.app_id);
            details::protondb_page(app_id, &request.title)
        });
    let anticheat = environment.as_ref().and_then(|environment| {
        let title = || request.title.clone();
        details::warned_on(capabilities, paths, environment, &entry, title, || platform)
            .map(|warning| warning.anticheat)
    });
    let given = environment
        .as_ref()
        .and_then(|it| given(paths, &it.config, &entry, request.language));
    let shown = match game {
        Some(game) => details::show(
            paths,
            game,
            &request.title,
            request.language,
            Timestamp::now(),
        ),
        None => Shown {
            details: None,
            only_genres: None,
            links: details::Links {
                store: None,
                pcgamingwiki: details::pcgamingwiki(&request.title),
            },
        },
    };
    let store = game
        .and_then(|game| game.store_id())
        .map(|id| match id.store() {
            details::Store::Steam => Store::Steam,
            details::Store::Gog => Store::Gog,
            details::Store::Epic => Store::Epic,
        });
    Read {
        request: request.clone(),
        store,
        shown,
        rating: rated.and_then(|rated| rated.rating).map(|copy| copy.rating),
        protondb,
        anticheat,
        given,
    }
}

#[derive(Debug, Default)]
pub(crate) struct GameDetails {
    /// What the panel draws, for as long as it shows that game.
    read: Option<Read>,
    /// The last read asked for.
    asked: Option<Request>,
    /// What that brought, or is about to, may be about another id.
    stale: bool,
    generation: u64,
    /// The game whose whole summary is open.
    more: Option<String>,
    /// Whether the summary is cut, at a width and with the fonts of a
    /// generation, so a redraw doesn't shape it again.
    cut: Cell<Option<(u32, u64, bool)>>,
}

/// A control of the panel's, and how far down the window it is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Anchor {
    id: Id,
    at: f32,
    /// It has the keyboard's focus.
    focused: bool,
    /// The links and where they are, for when it goes.
    links: Vec<(Id, f32)>,
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Read(u64, Box<Read>),
    /// `Read` again, with what has to stay where it is.
    Placed(u64, Box<Read>, Option<Anchor>),
    More(String),
    Close,
    /// Opens an address in the browser.
    Open(String),
    Opened(Result<(), Saying>),
}

impl Event {
    /// Input from the panel, which an overlay or dialog blocks. The rest are
    /// the view's own, or an answer.
    pub(crate) fn is_input(&self) -> bool {
        matches!(self, Self::More(_) | Self::Open(_))
    }
}

pub(crate) fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Read(generation, read) => app.details_read(generation, read),
        Event::Placed(generation, read, anchor) => app.details_placed(generation, *read, anchor),
        Event::More(name) => app.open_summary(name),
        Event::Close => app.close_summary(),
        Event::Open(url) => open(&url),
        Event::Opened(Ok(())) => Task::none(),
        Event::Opened(Err(error)) => {
            app.flag_notice(error.framed(|error| tr!("panel-link-failed", error = error)));
            Task::none()
        }
    }
}

/// Keys while the whole summary is open. Nothing reaches the Library behind
/// it.
pub(crate) fn key(app: &mut App, key: &Key) -> Task<Message> {
    let page = (app.window_size.height - 120.0).max(STEP);
    match key {
        Key::Named(Named::Escape) => app.close_summary(),
        Key::Named(Named::ArrowUp) => scroll(-STEP),
        Key::Named(Named::ArrowDown) => scroll(STEP),
        Key::Named(Named::PageUp) => scroll(-page),
        Key::Named(Named::PageDown) => scroll(page),
        Key::Named(Named::Home) => scroll(-ALL),
        Key::Named(Named::End) => scroll(ALL),
        // Its only stop.
        Key::Named(Named::Tab) => iced::widget::operation::focus(Id::new(BACK_ID)),
        _ => Task::none(),
    }
}

fn scroll(y: f32) -> Task<Message> {
    iced::advanced::widget::operate(crate::logview::scroll_by(SCROLL_ID, y)).discard()
}

/// Asks the browser for `url`. A test only notes it.
fn open(url: &str) -> Task<Message> {
    #[cfg(test)]
    {
        tests::OPENED.with_borrow_mut(|opened| opened.push(url.to_owned()));
        Task::none()
    }
    #[cfg(not(test))]
    ask_opener(crate::open::command(url))
}

fn ask_opener(opener: std::process::Command) -> Task<Message> {
    wait_on_opener(opener, |opened| Message::GameDetails(Event::Opened(opened)))
}

/// Runs `opener` and has `answer` say when it didn't work. It can run the browser itself
/// and not return until that closes, so a thread of its own waits on it: one
/// of the runtime's would hold up the app's exit.
pub(crate) fn wait_on_opener(
    mut opener: std::process::Command,
    answer: fn(Result<(), Saying>) -> Message,
) -> Task<Message> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        opener
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let _ = sender.send(crate::settings::load::run_opener(opener));
    });
    Task::perform(receiver, move |opened| answer(opened.unwrap_or(Ok(()))))
}

impl App {
    /// The notes or a game's whole summary has the panel's place, over
    /// everything else.
    pub(crate) fn panel_view_open(&self) -> bool {
        self.notes.is_some() || self.game_details.more.is_some()
    }

    pub(crate) fn summary_open(&self) -> bool {
        self.game_details.more.is_some()
    }

    /// Reads what's saved again, for a library that was read again: the
    /// game may have another id now.
    pub(crate) fn reread_details(&mut self) {
        self.game_details.stale = true;
    }

    /// The read the panel needs for what it shows.
    pub(crate) fn details_request(&self) -> Option<Request> {
        self.panel_card()
            .filter(|card| card.error.is_none())
            .map(|card| Request {
                name: card.name.clone(),
                title: card.display_title.clone(),
                language: Language::for_tag(wineo_l10n::active().tag),
                capabilities: self.capabilities,
                platform: card.source.platform,
            })
    }

    /// Starts a read whenever the panel shows another game, title, or
    /// language, and closes a summary that has nothing to show. Asked after
    /// every update, with what `details_request` was before it.
    pub(crate) fn sync_game_details(&mut self, before: Option<&Request>) -> Task<Message> {
        let request = self.details_request();
        let closed = if self.game_details.more.is_some() && self.summary_shown().is_none() {
            self.close_summary()
        } else {
            Task::none()
        };
        let stale = std::mem::take(&mut self.game_details.stale);
        // An update inside this one may have asked already.
        let changed = request.as_ref() != before && request != self.game_details.asked;
        if !stale && !changed {
            return closed;
        }
        self.game_details.asked = request.clone();
        self.game_details.generation += 1;
        self.shown.want_details(request.clone());
        let Some(request) = request else {
            return closed;
        };
        let (paths, generation) = (self.paths.clone(), self.game_details.generation);
        let reading = task::blocking(
            move || Ok(Box::new(read(&paths, &request))),
            move |result| {
                result.map_or(Message::OverlayInput, |read| {
                    Message::GameDetails(Event::Read(generation, read))
                })
            },
        );
        Task::batch([closed, reading])
    }

    /// What a rescan found changed.
    pub(crate) fn details_rescanned(&mut self, read: Box<Read>) -> Task<Message> {
        self.details_read(self.game_details.generation, read)
    }

    /// Looks where things are before `read` moves them.
    fn details_read(&mut self, generation: u64, read: Box<Read>) -> Task<Message> {
        if !self.wants(generation, &read) {
            return Task::none();
        }
        if self.game_details.read.as_ref() == Some(&*read) {
            self.shown.show_details(*read);
            return Task::none();
        }
        let known = self.details_of(&read.request.name).is_some();
        let held = if self.summary_open() {
            Some(Id::new(MORE_ID))
        } else if self.notes.is_some() {
            Some(Id::new(crate::notes_dialog::PANEL_BUTTON_ID))
        } else {
            self.highlighted_id()
        };
        iced::advanced::widget::operate(FindAnchor {
            held,
            scrolled_too: known,
            entering: false,
            depth: 0,
            view: None,
            focused: None,
            first: None,
            links: Vec::new(),
        })
        .map(move |anchor| Message::GameDetails(Event::Placed(generation, read.clone(), anchor)))
    }

    fn details_placed(
        &mut self,
        generation: u64,
        read: Read,
        anchor: Option<Anchor>,
    ) -> Task<Message> {
        if !self.wants(generation, &read) {
            return Task::none();
        }
        self.shown.show_details(read.clone());
        self.game_details.read = Some(read);
        self.game_details.cut.set(None);
        anchor.map_or_else(Task::none, |anchor| self.hold(anchor))
    }

    /// Keeps `anchor` where it was. If the news took it away, that goes for
    /// the nearest link still there, which takes its focus too.
    fn hold(&self, anchor: Anchor) -> Task<Message> {
        let mut gone = Vec::new();
        if let Some(card) = self.panel_card() {
            for (id, is_gone) in [
                (MORE_ID, !self.summary_cut(card)),
                (ANTICHEAT_ID, self.anticheat_shown(card).is_none()),
                (STORE_PAGE_ID, self.store_page(card).is_none()),
                (PROTONDB_ID, self.protondb_page(card).is_none()),
            ] {
                if is_gone {
                    gone.push(Id::new(id));
                }
            }
        }
        let is_gone = |id: &Id| gone.contains(id);
        let scroll = panel::PANEL_SCROLL_ID;
        let next = is_gone(&anchor.id)
            .then(|| anchor.links.into_iter().find(|(id, _)| !is_gone(id)))
            .flatten();
        let Some((id, at)) = next else {
            let hold = crate::library_menu::hold_control(scroll, anchor.id, anchor.at);
            return iced::advanced::widget::operate(hold).discard();
        };
        // Closing the summary gives it the focus.
        if !anchor.focused && !self.summary_open() {
            let hold = crate::library_menu::hold_control(scroll, id, at);
            return iced::advanced::widget::operate(hold).discard();
        }
        let hold = crate::library_menu::hold_in_view(scroll, id.clone(), at, REVEAL_ROOM);
        let hold = iced::advanced::widget::operate(hold).discard();
        if anchor.focused {
            focus_button::focus_if_idle(id).chain(hold)
        } else {
            hold
        }
    }

    fn wants(&self, generation: u64, read: &Read) -> bool {
        self.game_details.generation == generation
            && self.game_details.asked.as_ref() == Some(&read.request)
    }

    /// What's been read about the game `name`. Its title and the language may
    /// have changed since, and then this shows until the next read is back.
    fn details_of(&self, name: &str) -> Option<&Read> {
        self.game_details
            .read
            .as_ref()
            .filter(|read| read.request.name == name)
    }

    fn known_details(&self, name: &str) -> Option<&Details> {
        self.details_of(name)?.shown.known()
    }

    /// The open summary, while the panel is still that game's.
    fn summary_shown(&self) -> Option<(&Card, &str)> {
        let name = self.game_details.more.as_ref()?;
        let card = self.panel_card().filter(|card| &card.name == name)?;
        let summary = self.known_details(name)?.summary.as_deref()?;
        card.error.is_none().then_some((card, summary))
    }

    fn open_summary(&mut self, name: String) -> Task<Message> {
        let shown = self.panel_card().is_some_and(|card| card.name == name)
            && self
                .known_details(&name)
                .is_some_and(|details| details.summary.is_some());
        if !shown || self.panel_view_open() || self.closing || self.exiting {
            return Task::none();
        }
        self.game_details.more = Some(name);
        self.close_library_menus();
        // Held, the stick that got here would scroll it.
        self.pads.stop_repeat();
        self.focus_summary()
    }

    pub(crate) fn focus_summary(&self) -> Task<Message> {
        iced::widget::operation::focus(Id::new(BACK_ID))
    }

    fn close_summary(&mut self) -> Task<Message> {
        if self.game_details.more.take().is_none() {
            return Task::none();
        }
        // Held, it would go on in the library.
        self.pads.stop_repeat();
        // Without the panel, or with its game's config broken, nothing gets
        // the focus.
        let Some(card) = self.panel_card().filter(|card| card.error.is_none()) else {
            return Task::none();
        };
        let id = if self.summary_cut(card) {
            MORE_ID
        } else {
            WIKI_ID
        };
        // News or a longer title can have moved it out of view.
        let reveal = crate::library_menu::reveal_focused(panel::PANEL_SCROLL_ID);
        self.refocus(id)
            .chain(iced::advanced::widget::operate(reveal).discard())
    }

    /// A controller's press while the whole summary is open, whatever opened
    /// it. None leaves Back and the rest to do what they always do there.
    pub(crate) fn pad_on_summary(&mut self, input: Input) -> Option<Task<Message>> {
        if !self.summary_open()
            || self.close_prompt
            || self.question_open()
            || self.flow.is_some()
            || self.removal.is_some()
        {
            return None;
        }
        match input {
            Input::Move(direction, _) | Input::Right(direction, _) => Some(match direction {
                Direction::Up => scroll(-STEP),
                Direction::Down => scroll(STEP),
                Direction::Left | Direction::Right => Task::none(),
            }),
            // Its one button has the focus.
            Input::Button(button, detected) => {
                let button = pad::bound(&self.input, button, detected);
                (self.input.bindings().action(button) == Some(PadAction::Confirm))
                    .then(|| self.close_summary())
            }
        }
    }

    /// How wide the panel's text is in this window.
    fn details_width(&self) -> f32 {
        (self.window_size.width - crate::sidebar::WIDTH).min(crate::grid_motion::PANEL_WIDTH)
            - PANEL_INSET
    }

    /// The panel cuts `card`'s summary, so there's more of it.
    pub(crate) fn summary_cut(&self, card: &Card) -> bool {
        let Some(summary) = self
            .known_details(&card.name)
            .and_then(|details| details.summary.as_deref())
        else {
            return false;
        };
        let width = self.details_width();
        let fonts = crate::fonts::generation();
        if let Some((at, with, cut)) = self.game_details.cut.get()
            && at == width.to_bits()
            && with == fonts
        {
            return cut;
        }
        let cut = crate::tile_title::clamp(summary, width, TEXT_SIZE, iced::Font::DEFAULT, LINES)
            .is_some();
        self.game_details
            .cut
            .set(Some((width.to_bits(), fonts, cut)));
        cut
    }

    /// The page `card` has in its store.
    pub(crate) fn store_page(&self, card: &Card) -> Option<(Store, &str)> {
        let read = self.details_of(&card.name)?;
        Some((read.store?, read.shown.links.store.as_deref()?))
    }

    /// ProtonDB's page about `card`, for a game that can be rated.
    pub(crate) fn protondb_page(&self, card: &Card) -> Option<&str> {
        self.details_of(&card.name)?.protondb.as_deref()
    }

    /// The anti-cheat problem the panel names, only after a yes to looking
    /// games up.
    pub(crate) fn anticheat_shown(&self, card: &Card) -> Option<&AntiCheat> {
        let read = self.details_of(&card.name)?;
        read.anticheat.as_ref().filter(|_| self.lookup_allowed())
    }

    /// The Anti-cheat row: what's wrong, and where to read about it.
    fn anticheat_row(&self, card: &Card) -> Option<Element<'_, Message>> {
        let palette = self.palette;
        let anticheat = self.anticheat_shown(card)?;
        let words = if anticheat.names.is_empty() {
            tr!("panel-anticheat-broken")
        } else {
            let names = language::list(&anticheat.names);
            tr!("panel-anticheat-broken-named", names = names)
        };
        let open = Message::GameDetails(Event::Open(anticheat.url.clone()));
        let button = button(tr!("panel-anticheat-details"), palette, ANTICHEAT_ID, open);
        let value = row![
            text(words)
                .color(palette.foreground)
                .wrapping(Wrapping::WordOrGlyph),
            self.at_spot(button, Spot::AntiCheat),
        ]
        .spacing(SPACING)
        .align_y(iced::Center)
        .wrap()
        .vertical_spacing(SPACING);
        Some(labeled(tr!("panel-anticheat"), value, palette))
    }

    /// ProtonDB's row, and whose number it goes by when someone gave it.
    fn rating_rows(&self, card: &Card) -> [Option<Element<'_, Message>>; 2] {
        let palette = self.palette;
        let Some(read) = self.details_of(&card.name) else {
            return [None, None];
        };
        let rating = read.rating.and_then(|rating| rating_value(rating, palette));
        let given = read.given.as_ref().map(|given| {
            text(given.words())
                .size(13)
                .color(palette.muted)
                .wrapping(Wrapping::WordOrGlyph)
                .into()
        });
        [
            rating.map(|value| labeled(tr!("panel-protondb"), value, palette)),
            given,
        ]
    }

    /// What the store says about `card`, and its links. The parts keep their
    /// places in the tree whichever are there, so one that comes or goes
    /// takes no other's focus.
    pub(crate) fn details_block<'a>(&'a self, card: &'a Card) -> Element<'a, Message> {
        let palette = self.palette;
        let known = self.known_details(&card.name);
        let summary = known.and_then(|details| details.summary.as_deref());
        let about = summary.map(|summary| {
            column![
                text(tr!("panel-about")).color(palette.muted),
                container(crate::clamp_text::clamp_text(
                    summary,
                    TEXT_SIZE,
                    LINES,
                    palette.foreground,
                ))
                .width(Fill)
                .max_height(TEXT_HEIGHT)
                .clip(true),
            ]
            .spacing(SPACING)
            .into()
        });
        let more = self.summary_cut(card).then(|| {
            let message = Message::GameDetails(Event::More(card.name.clone()));
            let button = button(tr!("panel-about-more"), palette, MORE_ID, message);
            container(self.at_spot(button, Spot::About))
                .align_right(Fill)
                .into()
        });
        let names = |label: String, names: &[String]| {
            (!names.is_empty()).then(|| value_row(label, language::list(names), palette))
        };
        let developers = known.and_then(|known| names(tr!("panel-developer"), &known.developers));
        let publishers = known.and_then(|known| names(tr!("panel-publisher"), &known.publishers));
        let genres = known.and_then(|known| names(tr!("panel-genres"), &genre_names(known)));
        let day = known.and_then(|known| known.day).map(|day| {
            let (label, day) = match day {
                Day::Released(day) => (tr!("panel-released"), day),
                Day::OnSteamSince(day) => (tr!("panel-on-steam-since"), day),
            };
            value_row(label, wineo_l10n::shared::date(day), palette)
        });
        let mut block = column![].width(Fill);
        let anticheat = self.anticheat_row(card);
        let [rating, given] = self.rating_rows(card);
        for part in [
            about, more, developers, publishers, genres, day, anticheat, rating, given,
        ] {
            block = block.push(match part {
                Some(part) => container(part)
                    .width(Fill)
                    .padding(iced::Padding::default().bottom(SPACING))
                    .into(),
                None => Element::from(Space::new()),
            });
        }
        block.push(self.links_row(card)).into()
    }

    /// The wiki's link needs nothing that's saved, so it's there from the
    /// panel's first frame.
    fn links_row(&self, card: &Card) -> Element<'_, Message> {
        let palette = self.palette;
        let open = |url: &str| Message::GameDetails(Event::Open(url.to_owned()));
        let store: Element<'_, Message> = match self.store_page(card) {
            Some((store, url)) => {
                let label = tr!("panel-store-page", store = crate::words::store(store));
                let link = button(label, palette, STORE_PAGE_ID, open(url));
                container(self.at_spot(link, Spot::StorePage))
                    .padding(iced::Padding::default().right(SPACING))
                    .into()
            }
            None => Space::new().into(),
        };
        let protondb: Element<'_, Message> = match self.protondb_page(card) {
            Some(url) => {
                let link = button(tr!("panel-protondb"), palette, PROTONDB_ID, open(url));
                container(self.at_spot(link, Spot::ProtonDb))
                    .padding(iced::Padding::default().right(SPACING))
                    .into()
            }
            None => Space::new().into(),
        };
        let wiki = button(
            tr!("panel-pcgamingwiki"),
            palette,
            WIKI_ID,
            open(&details::pcgamingwiki(&card.display_title)),
        );
        crate::ends::ends(
            text(tr!("panel-links")).color(palette.muted),
            row![store, protondb, self.at_spot(wiki, Spot::Wiki)]
                .wrap()
                .vertical_spacing(SPACING),
            SPACING,
            // Under the label before they'd squeeze it.
            f32::INFINITY,
        )
    }

    /// The whole summary, docked over the panel like the notes.
    pub(crate) fn summary_view(&self) -> Option<Element<'_, Message>> {
        let (card, summary) = self.summary_shown()?;
        let palette = self.palette;
        let back = button(
            tr!("panel-log-back"),
            palette,
            BACK_ID,
            Message::GameDetails(Event::Close),
        );
        let heading = crate::ends::ends(
            ui::section_heading(&card.display_title, palette)
                .wrapping(Wrapping::WordOrGlyph)
                .width(Fill),
            back,
            VIEW_SPACING,
            0.0,
        );
        let content = column![
            // The scrollbar is at the view's edge, and the button isn't.
            container(heading).padding(iced::Padding::default().right(VIEW_PADDING)),
            iced::widget::scrollable(
                container(
                    text(summary)
                        .size(TEXT_SIZE)
                        .color(palette.foreground)
                        .wrapping(Wrapping::WordOrGlyph)
                )
                .width(Fill)
                .padding(iced::Padding::default().right(VIEW_PADDING)),
            )
            .id(Id::new(SCROLL_ID))
            .wineo_style(palette)
            .height(Fill),
        ]
        .spacing(VIEW_SPACING);
        Some(
            container(content)
                .padding(iced::Padding::from(VIEW_PADDING).right(0.0))
                .width(VIEW_WIDTH)
                .height(Fill)
                .style(move |_| panel::panel_style(palette))
                .into(),
        )
    }
}

/// Its genres as the player reads them, each once: a source's own can come
/// out the same as one of wineo's.
fn genre_names(details: &Details) -> Vec<String> {
    let known = details
        .genres
        .known
        .iter()
        .map(|genre: &Genre| language::text(&genre.name()));
    let mut seen = HashSet::new();
    known
        .chain(details.genres.others.iter().cloned())
        .filter(|name| seen.insert(name.to_lowercase()))
        .collect()
}

pub(crate) fn tier_word(tier: Tier) -> String {
    match tier {
        Tier::Platinum => tr!("rating-platinum"),
        Tier::Gold => tr!("rating-gold"),
        Tier::Silver => tr!("rating-silver"),
        Tier::Bronze => tr!("rating-bronze"),
        Tier::Borked => tr!("rating-borked"),
    }
}

pub(crate) fn tier_color(tier: Tier, palette: Palette) -> iced::Color {
    match tier {
        Tier::Platinum | Tier::Gold => palette.success,
        Tier::Silver | Tier::Bronze => palette.warning,
        Tier::Borked => palette.danger,
    }
}

/// What ProtonDB says, or None for a tier wineo doesn't know.
fn rating_value(rating: Rating, palette: Palette) -> Option<Element<'static, Message>> {
    let line = |words| {
        text(words)
            .color(palette.foreground)
            .wrapping(Wrapping::WordOrGlyph)
    };
    Some(match rating {
        Rating::Rated {
            tier,
            recent,
            reports,
        } => {
            let words = match recent.filter(|recent| *recent != tier) {
                Some(recent) => tr!(
                    "panel-rating-lately",
                    tier = tier_word(tier),
                    recent = tier_word(recent)
                ),
                None => tier_word(tier),
            };
            let color = tier_color(tier, palette);
            let mark = container(Space::new().width(MARK).height(MARK)).style(move |_| {
                container::Style::default()
                    .background(color)
                    .border(iced::border::rounded(MARK / 2.0))
            });
            let count = text(tr!(
                "panel-rating-reports",
                count = reports,
                reports = wineo_l10n::shared::count(reports.into())
            ))
            .color(palette.muted);
            let rating = row![mark, line(words)]
                .spacing(SPACING)
                .align_y(iced::Center);
            row![rating, count]
                .spacing(2.0 * SPACING)
                .wrap()
                .vertical_spacing(SPACING / 2.0)
                .into()
        }
        Rating::Pending { .. } => line(tr!("panel-rating-pending")).into(),
        Rating::NoReports => line(tr!("panel-rating-none")).into(),
        Rating::OtherTier => return None,
    })
}

/// A row whose value goes under its label when the two don't fit side by
/// side.
fn labeled<'a>(
    label: String,
    value: impl Into<Element<'a, Message>>,
    palette: Palette,
) -> Element<'a, Message> {
    let label = text(label).color(palette.muted);
    crate::ends::ends(label, value, SPACING, f32::INFINITY)
}

/// A row like the panel's others, for a value that can be long or have
/// nowhere to break.
fn value_row(label: String, value: String, palette: Palette) -> Element<'static, Message> {
    row![
        text(label).color(palette.muted),
        Space::new().width(Fill),
        text(value)
            .color(palette.foreground)
            .wrapping(Wrapping::WordOrGlyph),
    ]
    .spacing(SPACING)
    .width(Fill)
    .into()
}

fn button(
    label: String,
    palette: Palette,
    id: &'static str,
    message: Message,
) -> Element<'static, Message> {
    let content = ui::secondary_button(label, palette)
        .on_press(message.clone())
        .into();
    focus_button::control(content, true, id, message)
}

/// Finds what has to stay where it is in the panel: the control that's held
/// or has the focus, or in a panel someone scrolled, the first that shows.
/// Always answers.
struct FindAnchor {
    held: Option<Id>,
    /// Without a focus, a scrolled panel counts too. A game that was only
    /// just opened starts from wherever the last one's panel was.
    scrolled_too: bool,
    /// The next traversal is into the panel's scrollable.
    entering: bool,
    /// How deep inside it the traversal is.
    depth: usize,
    /// What it shows, and how far down.
    view: Option<(Rectangle, f32)>,
    focused: Option<Anchor>,
    first: Option<Anchor>,
    links: Vec<(Id, f32)>,
}

impl Operation<Option<Anchor>> for FindAnchor {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Anchor>>)) {
        let inside = std::mem::take(&mut self.entering) || self.depth > 0;
        self.depth += usize::from(inside);
        operate(self);
        self.depth -= usize::from(inside);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new(panel::PANEL_SCROLL_ID)) {
            self.view = Some((bounds, translation.y));
            self.entering = true;
        }
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        let (Some(id), Some((view, offset))) = (id, self.view) else {
            return;
        };
        if self.depth == 0 {
            return;
        }
        let anchor = Anchor {
            id: id.clone(),
            at: bounds.y - offset,
            focused: state.is_focused(),
            links: Vec::new(),
        };
        if [STORE_PAGE_ID, PROTONDB_ID, WIKI_ID]
            .map(Id::new)
            .contains(id)
        {
            self.links.push((id.clone(), anchor.at));
        }
        if self.held.as_ref() == Some(id) || (self.held.is_none() && state.is_focused()) {
            self.focused = Some(anchor);
        } else if self.first.is_none() && anchor.at >= view.y {
            self.first = Some(anchor);
        }
    }

    fn finish(&self) -> Outcome<Option<Anchor>> {
        let scrolled = self.scrolled_too && self.view.is_some_and(|(_, offset)| offset > 0.0);
        Outcome::Some(
            self.focused
                .clone()
                .or_else(|| self.first.clone().filter(|_| scrolled))
                .map(|anchor| Anchor {
                    links: self.links.clone(),
                    ..anchor
                }),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests;
