//! The settings page, which replaces the library while open.

pub(crate) mod appearance;
mod choice;
mod editor;
mod emulator;
pub(crate) mod epic;
pub(crate) mod form;
mod global;
pub(crate) mod gog;
mod handle;
mod key_settings;
pub(crate) mod load;
mod press;
mod runner_picker;
pub(crate) mod steam_key;
mod steam_number;
pub(crate) mod steamgriddb;
mod switch;
mod tabs;
mod theme_colors;
mod view;

use iced::Task;
use iced::keyboard::{Key, Modifiers, key::Named};
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::components::Component;
use wineo_core::config::{Arch, ArtFetch};
use wineo_core::paths::Paths;

use crate::language::{Saying, tr};
use crate::{App, Message, theme};
use choice::{Menu, MenuEvent};
pub(crate) use editor::{Editor, NewTarget};
pub(crate) use form::component_label;
use form::{Build, Choice, Field, Hook, List, Switch, Values};
use key_settings::KeyStatus;
pub(crate) use load::desktop_line;
use load::{ProgramChoice, Report, RunnerChoice, Scan, Snapshot, Texts};
use tabs::Tab;

/// A remap row waiting for a pad button, from when it started until the
/// time it gives up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Capture {
    pub(crate) action: wineo_core::library::PadAction,
    pub(crate) started: std::time::Instant,
    pub(crate) until: std::time::Instant,
}

/// How long a capture waits for a press.
pub(crate) const CAPTURE_FOR: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// Another event that a key sent by pressing a button, and where focus
    /// goes after, or None for nowhere.
    Keyed(Box<Event>, Option<iced::widget::Id>),
    Back,
    /// Shows a tab of the global page, which only changes the view.
    Tab(Tab),
    /// The page's scroll offset after it moved, and the tab it showed.
    Scrolled(Tab, f32),
    /// Down went from the tabs into the page: scrolls to where focus is.
    ShowFocus,
    Discard,
    KeepEditing,
    Save,
    /// Throws edits away for what's on disk, once the file changed under them.
    Reload,
    Revert,
    RunnerPicked(RunnerChoice),
    Switch(Switch, bool),
    Reset(Switch),
    Gamescope(bool),
    FieldText(Field, String),
    FieldChoice(Field, Choice),
    GrabCursor(bool),
    ArgsInput(String),
    ArgsAdd,
    ArgsRemove(usize),
    BuildPicked(Component, Build),
    BuildRemoved(Component),
    ListInput(List, String),
    ListAdd(List),
    ListRemove(List, usize),
    Title(String),
    ProxiedDesktop(bool),
    EnvKey(usize, String),
    EnvValue(usize, String),
    EnvRemove(usize),
    NewEnvKey(String),
    NewEnvValue(String),
    EnvAdd,
    /// An edit to an emulated game's own settings.
    Emulator(emulator::Edit),
    /// Typed into a hook's field.
    Hook(Hook, String),
    Prefix(String),
    GameId(String),
    Store(String),
    GlobalSwitch(Switch, bool),
    GlobalRunner(RunnerChoice),
    GlobalArch(Arch),
    GlobalField(global::Field, String),
    GlobalArt(ArtFetch),
    GlobalArtKind(wineo_core::art::Kind, bool),
    GlobalExternalRunners(bool),
    /// RetroArch's Quit RetroArch when its game closes.
    GlobalRetroArchQuit(bool),
    GlobalAutoImport(bool),
    /// Coverflow's Open coverflow in full screen.
    GlobalCoverflowFullscreen(bool),
    /// Game details' Look them up online.
    GlobalLookup(bool),
    /// Desktop's Show a tray icon.
    GlobalTray(bool),
    /// Desktop's Closing the window.
    GlobalClose(wineo_core::library::CloseWindow),
    /// Desktop's When something starts.
    GlobalOnStart(wineo_core::library::OnStart),
    /// Desktop's When everything stops.
    GlobalOnStop(wineo_core::library::OnStop),
    /// Controller's switch.
    GlobalController(bool),
    /// Controller's Show button hints switch.
    GlobalHintBar(bool),
    /// Controller's GameCube adapter switch.
    GlobalGamecubeAdapter(bool),
    /// Controller's type dropdown; None is Automatic.
    GlobalPadType(Option<wineo_core::library::PadType>),
    /// Controller's switch that has the bottom button confirm on Nintendo.
    GlobalNintendoSwap(bool),
    /// A remap row: waits for the next pad button for that action, or
    /// stops waiting when it already is.
    CaptureButton(wineo_core::library::PadAction),
    /// Every controller action back on its default button.
    ResetButtons,
    /// An edit on the Appearance tab, which the app previews at once.
    Appearance(appearance::Edit),
    /// Opens a folder picker for the Games folder.
    BrowseGamesRoot,
    /// The page's generation, the field when the picker opened, and the pick.
    PickedGamesRoot(u64, String, Result<Option<std::path::PathBuf>, Saying>),
    SteamGridDbKeySetOpen,
    SteamGridDbKeySetCancel,
    SteamGridDbKeyText(steamgriddb::Secret),
    SteamGridDbKeySet,
    SteamGridDbKeyRemove,
    SteamGridDbKeyStatusLoaded(u64, u64, Result<steamgriddb::Status, Saying>),
    SteamGridDbKeySaved(u64, u64, Option<u64>, Result<steamgriddb::Saved, Saying>),
    SteamGridDbKeyRemoved(u64, u64, Option<u64>, Result<steamgriddb::Removed, Saying>),
    SteamKeySetOpen,
    SteamKeySetCancel,
    SteamKeyText(steamgriddb::Secret),
    SteamKeySet,
    SteamKeyRemove,
    SteamKeyStatusLoaded(u64, u64, Result<steam_key::Status, Saying>),
    SteamKeySaved(u64, u64, Option<u64>, Result<steam_key::Saved, Saying>),
    SteamKeyRemoved(u64, u64, Option<u64>, Result<steam_key::Removed, Saying>),
    /// Where the Steam key row is, to scroll it into view.
    SteamKeyLocated(u64, crate::grid_motion::CardBounds),
    /// Where the SteamGridDB key row is, to scroll it into view.
    SteamGridDbKeyLocated(u64, crate::grid_motion::CardBounds),
    /// The Advanced tab's Show advanced settings switch, which the app
    /// writes at once, outside the draft.
    AdvancedSettings(bool),
    /// The environment page's Show advanced settings button, which turns
    /// the switch on and puts focus on Prefix.
    ShowAdvanced,
    /// The GOG login row.
    Gog(gog::Event),
    /// The Epic section.
    Epic(epic::Event),
    /// The Steam number field, which is written at once, outside the draft.
    Number(steam_number::Event),
    /// An edit on one target's card.
    Target(String, TargetEdit),
    /// Opens or closes a target's card, which only changes the view.
    Card(String, bool),
    /// Backs out of removing a target.
    KeepTarget,
    /// Opens or closes the add target form, scanning the prefix on opening.
    AddOpen(bool),
    /// Shows programs held back as noise, like uninstallers.
    ShowHeldBack(bool),
    Scanned(u64, u64, Scan),
    ProgramPicked(ProgramChoice),
    NewTargetName(String),
    NewTargetPath(String),
    BrowsePath(Option<String>, bool),
    PickedPath(
        u64,
        u64,
        Option<String>,
        bool,
        String,
        Result<Option<std::path::PathBuf>, Saying>,
    ),
    TargetAdd,
    /// The page's generation, the check's sequence, and the typed exe as a
    /// target holds it.
    Resolved(u64, u64, Result<String, Saying>),
    /// A dropdown's list opening, moving its highlight, or closing.
    Menu(MenuEvent),
    OpenConfig,
    /// Opens an address in the browser.
    OpenLink(&'static str),
    Opened(Result<(), Saying>),
    LinkOpened(Result<(), Saying>),
    Loaded(u64, Snapshot),
    /// The page's generation and the check's sequence number.
    Checked(u64, u64, Texts),
    CheckFailed(u64, u64),
    Saved(u64, Result<Report, Saying>),
}

/// An edit to one target.
#[derive(Debug, Clone)]
pub(crate) enum TargetEdit {
    Exe(String),
    Cwd(String),
    Name(String),
    Desktop(bool),
    Default(bool),
    Switch(Switch, bool),
    Reset(Switch),
    Gamescope(bool),
    GamescopeReset,
    /// Copies the environment's gamescope fields in, to edit them here.
    GamescopeHere,
    FieldText(Field, String),
    FieldChoice(Field, Choice),
    GrabCursor(bool),
    GamescopeArgsInput(String),
    GamescopeArgsAdd,
    GamescopeArgsRemove(usize),
    ArgsInput(String),
    ArgsAdd,
    ArgsRemove(usize),
    /// Shows what goes with the target before removing it.
    AskRemove,
    Remove,
}

impl Event {
    /// Results and background answers, which leave a capture waiting.
    /// Everything the user does ends it.
    pub(crate) fn keeps_capture(&self) -> bool {
        matches!(
            self,
            Event::Scrolled(..)
                | Event::PickedGamesRoot(..)
                | Event::SteamGridDbKeyStatusLoaded(..)
                | Event::SteamGridDbKeySaved(..)
                | Event::SteamGridDbKeyRemoved(..)
                | Event::SteamKeyStatusLoaded(..)
                | Event::SteamKeySaved(..)
                | Event::SteamKeyRemoved(..)
                | Event::SteamKeyLocated(..)
                | Event::SteamGridDbKeyLocated(..)
                | Event::Gog(
                    gog::Event::StatusLoaded(..)
                        | gog::Event::LoginReady(..)
                        | gog::Event::LoggedIn(..)
                        | gog::Event::LoggedOut(..)
                )
                | Event::Epic(
                    epic::Event::StatusLoaded(..)
                        | epic::Event::LoginReady(..)
                        | epic::Event::LoggedIn(..)
                        | epic::Event::LoggedOut(..)
                        | epic::Event::Offer(
                            _,
                            crate::epic_legendary::Event::Progress(..)
                                | crate::epic_legendary::Event::Done(..)
                        )
                )
                | Event::Number(
                    steam_number::Event::Checked(..) | steam_number::Event::Written(..)
                )
                | Event::Scanned(..)
                | Event::PickedPath(..)
                | Event::Resolved(..)
                | Event::Opened(_)
                | Event::LinkOpened(_)
                | Event::Loaded(..)
                | Event::Checked(..)
                | Event::CheckFailed(..)
                | Event::Saved(..)
        )
    }
    fn steamgriddb_token(&self) -> Option<(u64, u64)> {
        match self {
            Event::SteamGridDbKeyStatusLoaded(generation, sequence, _)
            | Event::SteamGridDbKeySaved(generation, sequence, _, _)
            | Event::SteamGridDbKeyRemoved(generation, sequence, _, _) => {
                Some((*generation, *sequence))
            }
            _ => None,
        }
    }

    fn rebind_steamgriddb(&self, generation: u64) -> Option<Self> {
        match self {
            Event::SteamGridDbKeyStatusLoaded(_, sequence, result) => Some(
                Event::SteamGridDbKeyStatusLoaded(generation, *sequence, result.clone()),
            ),
            Event::SteamGridDbKeySaved(_, sequence, session, result) => Some(
                Event::SteamGridDbKeySaved(generation, *sequence, *session, result.clone()),
            ),
            Event::SteamGridDbKeyRemoved(_, sequence, session, result) => Some(
                Event::SteamGridDbKeyRemoved(generation, *sequence, *session, result.clone()),
            ),
            _ => None,
        }
    }

    /// The sequence of a finished Steam key save or remove.
    fn steam_key_operation(&self) -> Option<u64> {
        match self {
            Event::SteamKeySaved(_, sequence, _, _) | Event::SteamKeyRemoved(_, sequence, _, _) => {
                Some(*sequence)
            }
            _ => None,
        }
    }

    fn rebind_steam_key(self, generation: u64) -> Self {
        match self {
            Event::SteamKeySaved(_, sequence, session, result) => {
                Event::SteamKeySaved(generation, sequence, session, result)
            }
            Event::SteamKeyRemoved(_, sequence, session, result) => {
                Event::SteamKeyRemoved(generation, sequence, session, result)
            }
            other => other,
        }
    }

    fn steamgriddb_input_session(&self) -> Option<u64> {
        match self {
            Event::SteamGridDbKeySaved(_, _, session, _)
            | Event::SteamGridDbKeyRemoved(_, _, session, _) => *session,
            _ => None,
        }
    }

    /// Whether this changes the draft, as opposed to moving the page along.
    fn edits(&self) -> bool {
        matches!(
            self,
            Event::RunnerPicked(_)
                | Event::Switch(..)
                | Event::Reset(_)
                | Event::Gamescope(_)
                | Event::FieldText(..)
                | Event::FieldChoice(..)
                | Event::GrabCursor(_)
                | Event::ArgsInput(_)
                | Event::ArgsAdd
                | Event::ArgsRemove(_)
                | Event::BuildPicked(..)
                | Event::BuildRemoved(_)
                | Event::ListInput(..)
                | Event::ListAdd(_)
                | Event::ListRemove(..)
                | Event::Title(_)
                | Event::ProxiedDesktop(_)
                | Event::EnvKey(..)
                | Event::EnvValue(..)
                | Event::EnvRemove(_)
                | Event::NewEnvKey(_)
                | Event::NewEnvValue(_)
                | Event::EnvAdd
                | Event::Emulator(_)
                | Event::Hook(..)
                | Event::Prefix(_)
                | Event::GameId(_)
                | Event::Store(_)
                | Event::GlobalSwitch(..)
                | Event::GlobalRunner(_)
                | Event::GlobalArch(_)
                | Event::GlobalField(..)
                | Event::GlobalArt(_)
                | Event::GlobalArtKind(_, _)
                | Event::GlobalExternalRunners(_)
                | Event::GlobalRetroArchQuit(_)
                | Event::GlobalAutoImport(_)
                | Event::GlobalCoverflowFullscreen(_)
                | Event::GlobalLookup(_)
                | Event::GlobalTray(_)
                | Event::GlobalClose(_)
                | Event::GlobalOnStart(_)
                | Event::GlobalOnStop(_)
                | Event::GlobalController(_)
                | Event::GlobalHintBar(_)
                | Event::GlobalGamecubeAdapter(_)
                | Event::GlobalPadType(_)
                | Event::GlobalNintendoSwap(_)
                | Event::ResetButtons
                | Event::Appearance(_)
                | Event::Target(..)
                | Event::ProgramPicked(_)
                | Event::NewTargetName(_)
                | Event::NewTargetPath(_)
                | Event::TargetAdd
        )
    }
    /// Edits to keys a native environment can't have.
    fn wine_only(&self) -> bool {
        matches!(
            self,
            Event::BuildPicked(..)
                | Event::BuildRemoved(_)
                | Event::Switch(Switch::Wayland, _)
                | Event::Reset(Switch::Wayland)
                | Event::ListInput(List::Winetricks, _)
                | Event::ListAdd(List::Winetricks)
                | Event::ListRemove(List::Winetricks, _)
                | Event::Prefix(_)
                | Event::GameId(_)
                | Event::Store(_)
                | Event::ProgramPicked(_)
                | Event::Target(
                    _,
                    TargetEdit::Switch(Switch::Wayland, _) | TargetEdit::Reset(Switch::Wayland)
                )
        )
    }
}

pub(crate) enum View {
    Loading,
    Form(Box<Editor>),
    Global(Box<global::Editor>),
    Error(Saying),
}

/// How a finished load lands on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The file becomes the page, unless it was edited while loading.
    Replace,
    /// What a successful save wrote becomes the page. The controls are
    /// locked until then, so there are no edits to keep.
    AfterSave,
    /// The file becomes the base the edits are compared with, and the edits
    /// stay. For a save that failed partway and for global config changes.
    Rebase,
}

/// The file that changed under the page's edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangedFile {
    Config,
    Library,
    Theme,
}

impl ChangedFile {
    /// What changed between what the page read and `texts`, the config
    /// files first.
    fn between(disk: &Texts, texts: &Texts) -> Self {
        if disk.environment != texts.environment || disk.global != texts.global {
            Self::Config
        } else if disk.appearance != texts.appearance
            || disk.auto_import != texts.auto_import
            || disk.desktop != texts.desktop
            || disk.coverflow_fullscreen != texts.coverflow_fullscreen
            || disk.details_lookup != texts.details_lookup
            || disk.input != texts.input
        {
            Self::Library
        } else if disk.themes != texts.themes {
            Self::Theme
        } else {
            Self::Config
        }
    }
}

struct Pending {
    mode: Mode,
    /// The draft when the load started, to tell edits made since.
    draft: Option<Values>,
    global_draft: Option<global::Values>,
    appearance_draft: Option<(theme::Appearance, Vec<theme::Custom>)>,
    /// Follows a save, so the controls stay locked until it lands.
    after_save: bool,
}

pub(crate) struct Page {
    pub(crate) name: String,
    global: bool,
    /// The app's capability list, which decides the sections and rows the
    /// page shows.
    pub(crate) capabilities: Capabilities,
    /// Which tab of the global page shows. The page is new each time it
    /// opens, so it starts on General, or on the revealed row's tab; a reload
    /// keeps it.
    tab: Tab,
    /// Where each tab is scrolled to, by `Tab::index`. A reload keeps them.
    scroll: [f32; Tab::ALL.len()],
    /// Tells this page's worker results from those of a page closed earlier.
    generation: u64,
    pub(crate) view: View,
    /// The files the shown state was read from, `None` before the first load.
    disk: Option<Texts>,
    pending: Option<Pending>,
    checking: bool,
    /// Bumped by every check, load, and save, so a check that was reading
    /// while one of those ran can't land on top of it with stale text.
    check_sequence: u64,
    pub(crate) saving: bool,
    pub(crate) work_refusal: Option<String>,
    pub(crate) changed_on_disk: bool,
    /// Which file `changed_on_disk` is about, for the status.
    pub(crate) changed_file: ChangedFile,
    /// The system's light or dark mode, which the app keeps current. The
    /// Appearance tab needs it to tell which theme shows.
    pub(crate) system_mode: iced::theme::Mode,
    pub(crate) leave_prompt: bool,
    /// The dropdown whose list is open, besides Font's, which the
    /// Appearance form holds with its search.
    menu: Option<Menu>,
    /// What the last save did.
    pub(crate) notes: Vec<Saying>,
    pub(crate) error: Option<Saying>,
    /// The error is `library.toml` refusing a write that Checkup can
    /// repair, so the bar offers Open Checkup beside it.
    pub(crate) error_checkup: bool,
    /// Bumped by every typed exe check, so only the latest one lands.
    resolve_sequence: u64,
    /// Bumped by every scan, so an earlier prefix's result cannot replace it.
    scan_sequence: u64,
    steamgriddb_sequence: u64,
    steamgriddb_input_session_sequence: u64,
    steamgriddb_input_session: Option<u64>,
    steamgriddb_input_session_touched: bool,
    steamgriddb_busy_sequence: Option<u64>,
    steamgriddb: steamgriddb::Settings,
    /// Only the latest Steam key status lands. Saves and removes belong to
    /// the app (`SteamKeyWork`), which hands their results to this page.
    steam_key_sequence: u64,
    steam_key_busy_sequence: Option<u64>,
    steam_key_input_session: Option<u64>,
    steam_key: steam_key::Settings,
    number: steam_number::Field,
    gog: gog::Settings,
    epic: epic::Settings,
    /// The row to show once the page loads.
    pub(crate) reveal: Option<Reveal>,
    /// The controllers connected, by name, which the app keeps current.
    pub(crate) pads: Vec<Saying>,
    /// How far looking game details up is, which the app keeps current.
    pub(crate) lookup: crate::game_lookup::Status,
    /// What the last pad pressed was taken for, else the first connected,
    /// else Xbox. The draft's type applies on top.
    pub(crate) pad_style: crate::pad::Style,
    /// The last button pressed with the page open and its switch on, as the
    /// reader gave it, while that pad stays.
    pub(crate) last_press: Option<(
        crate::pad::PadId,
        wineo_core::library::PadButton,
        crate::pad::Style,
    )>,
    /// Where the GameCube adapter stands, which the app keeps current.
    pub(crate) adapter: crate::pad::adapter::State,
    /// The remap row waiting for a pad button.
    pub(crate) capture: Option<Capture>,
    /// The add target form as it was sent to be checked.
    resolving: Option<NewTarget>,
    pub(crate) open_add_after_load: bool,
    /// Show advanced settings as the app has it, set when the page opens
    /// and whenever it's flipped. It isn't part of the draft, so Revert
    /// and Reload leave it alone.
    pub(crate) advanced_settings: bool,
    /// Why the switch's last write was refused, which the app keeps.
    pub(crate) advanced_error: Option<crate::sort_control::Refused>,
}

/// Why the switch can't turn off while Advanced holds edits or a problem.
pub(crate) fn hold_edits() -> String {
    tr!("settings-hold-edits")
}
/// Why it can't while a new variable is typed but not added.
pub(crate) fn hold_new_env() -> String {
    tr!("settings-hold-new-env")
}

/// A key row another page opens the global page to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reveal {
    SteamKey,
    SteamGridDbKey,
}

impl Reveal {
    /// The tab the row is on: the Steam key with the stores, the art key
    /// with the art settings.
    fn tab(self) -> Tab {
        match self {
            Reveal::SteamKey => Tab::Stores,
            Reveal::SteamGridDbKey => Tab::General,
        }
    }
}

/// The Steam key save or remove the app owns, so it outlives the page that
/// started it. Its result lands on whichever global page is open, or waits
/// for the next one, and no second operation starts while it runs.
#[derive(Default)]
pub(crate) struct SteamKeyWork {
    /// The highest sequence any page used, so pages never reuse one.
    sequence: u64,
    pending: Option<(u64, steamgriddb::Busy)>,
    late: Option<Event>,
}

impl SteamKeyWork {
    #[cfg(test)]
    pub(crate) fn pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The GOG login or logout the app owns, like `SteamKeyWork`.
#[derive(Default)]
pub(crate) struct GogWork {
    sequence: u64,
    pending: Option<(u64, gog::Busy)>,
    late: Option<gog::Event>,
}

impl GogWork {
    #[cfg(test)]
    pub(crate) fn pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The Epic login, logout, or Legendary download the app owns, like
/// `GogWork`, so it lands when Settings is opened again.
#[derive(Default)]
pub(crate) struct EpicWork {
    sequence: u64,
    pending: Option<(u64, epic::Busy)>,
    late: Option<epic::Event>,
}

impl EpicWork {
    #[cfg(test)]
    pub(crate) fn pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// What the app does after the page handles an event.
pub(crate) struct Step {
    task: Task<Message>,
    close: bool,
    /// Show advanced settings was flipped to this, which the app writes.
    advanced: Option<bool>,
    /// The task writes the game's Steam number.
    writes_number: bool,
}

impl Step {
    fn none() -> Self {
        Self::task(Task::none())
    }
    fn task(task: Task<Message>) -> Self {
        Self {
            task,
            close: false,
            advanced: None,
            writes_number: false,
        }
    }
    fn close() -> Self {
        Self {
            close: true,
            ..Self::none()
        }
    }
}

fn unfocus() -> Task<Message> {
    iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus::<()>())
        .discard()
}

/// Room for the focus ring and a little of the page past it.
const FOCUS_ROOM: f32 = 8.0;

/// Scrolls the page to the control with focus, if it isn't in view.
fn reveal_page() -> Task<Message> {
    iced::advanced::widget::operate(crate::library_menu::reveal_focused_with(
        view::SCROLL_ID,
        FOCUS_ROOM,
    ))
    .discard()
}

/// Puts focus on `id`, in view.
fn focus_shown(id: impl Into<iced::widget::Id>) -> Task<Message> {
    iced::widget::operation::focus(id.into()).chain(reveal_page())
}

impl Page {
    /// The Linux list's page, as tests build it.
    #[cfg(test)]
    fn new(name: String, generation: u64) -> Self {
        Self::new_on(name, generation, Capabilities::LINUX)
    }
    #[cfg(test)]
    fn new_global(generation: u64) -> Self {
        Self::new_global_on(generation, Capabilities::LINUX)
    }
    fn new_on(name: String, generation: u64, capabilities: Capabilities) -> Self {
        Self {
            name,
            global: false,
            capabilities,
            tab: Tab::General,
            scroll: [0.0; Tab::ALL.len()],
            generation,
            view: View::Loading,
            disk: None,
            pending: None,
            checking: false,
            check_sequence: 0,
            saving: false,
            work_refusal: None,
            changed_on_disk: false,
            changed_file: ChangedFile::Config,
            system_mode: iced::theme::Mode::Dark,
            leave_prompt: false,
            menu: None,
            notes: Vec::new(),
            error: None,
            error_checkup: false,
            resolve_sequence: 0,
            scan_sequence: 0,
            steamgriddb_sequence: 0,
            steamgriddb_input_session_sequence: 0,
            steamgriddb_input_session: None,
            steamgriddb_input_session_touched: false,
            steamgriddb_busy_sequence: None,
            steamgriddb: steamgriddb::Settings::default(),
            steam_key_sequence: 0,
            steam_key_busy_sequence: None,
            steam_key_input_session: None,
            steam_key: steam_key::Settings::default(),
            number: steam_number::Field::default(),
            gog: gog::Settings::default(),
            epic: epic::Settings::default(),
            reveal: None,
            lookup: crate::game_lookup::Status::default(),
            pads: Vec::new(),
            pad_style: crate::pad::Style::default(),
            last_press: None,
            adapter: crate::pad::adapter::State::default(),
            capture: None,
            resolving: None,
            open_add_after_load: false,
            advanced_settings: false,
            advanced_error: None,
        }
    }
    fn new_global_on(generation: u64, capabilities: Capabilities) -> Self {
        // No environment's, and its title is worded in `view`.
        let mut page = Self::new_on(String::new(), generation, capabilities);
        page.global = true;
        page
    }
    pub(crate) fn is_global(&self) -> bool {
        self.global
    }
    /// The Stores tab and its status checks, which macOS has none of.
    pub(crate) fn stores_shown(&self) -> bool {
        [Feature::Steam, Feature::Gog, Feature::Epic]
            .into_iter()
            .any(|feature| self.capabilities.has(feature))
    }
    pub(crate) fn resolving(&self) -> bool {
        self.resolving.is_some()
    }
    fn editor(&self) -> Option<&Editor> {
        match &self.view {
            View::Form(editor) => Some(editor),
            _ => None,
        }
    }
    fn editor_mut(&mut self) -> Option<&mut Editor> {
        match &mut self.view {
            View::Form(editor) => Some(editor),
            _ => None,
        }
    }
    pub(crate) fn loading(&self) -> bool {
        self.pending.is_some()
    }
    /// A save and the reload after it are in flight, so the controls take no
    /// edits: the reload would otherwise count them as already saved.
    pub(crate) fn locked(&self) -> bool {
        self.saving
            || self
                .pending
                .as_ref()
                .is_some_and(|pending| pending.after_save)
    }
    /// Any check reading now is stale by the time it lands.
    fn drop_checks(&mut self) {
        self.check_sequence = self.check_sequence.wrapping_add(1);
        self.checking = false;
    }
    fn bump_steamgriddb_sequence(&mut self) -> u64 {
        self.steamgriddb_sequence = self
            .steamgriddb_sequence
            .checked_add(1)
            .expect("SteamGridDB sequence exhausted");
        self.steamgriddb_sequence
    }
    fn bump_steamgriddb_input_session(&mut self) -> u64 {
        self.steamgriddb_input_session_sequence = self
            .steamgriddb_input_session_sequence
            .checked_add(1)
            .expect("SteamGridDB input session sequence exhausted");
        self.steamgriddb_input_session_sequence
    }
    fn refresh_steamgriddb(&mut self, paths: &Paths) -> Task<Message> {
        if !self.global || !matches!(self.view, View::Global(_)) {
            return Task::none();
        }
        let sequence = self.bump_steamgriddb_sequence();
        steamgriddb::status_task(paths.clone(), self.generation, sequence)
    }
    fn bump_steam_key_sequence(&mut self) -> u64 {
        self.steam_key_sequence = self.steam_key_sequence.wrapping_add(1);
        self.steam_key_sequence
    }
    fn refresh_steam_key(&mut self, paths: &Paths) -> Task<Message> {
        if !self.global || !matches!(self.view, View::Global(_)) || !self.stores_shown() {
            return Task::none();
        }
        let sequence = self.bump_steam_key_sequence();
        steam_key::status_task(paths.clone(), self.generation, sequence)
    }
    /// A key is being checked, saved, or removed, which spins the spinner.
    #[cfg(test)]
    pub(crate) fn key_busy(&self) -> bool {
        self.steamgriddb.busy.is_some()
            || self.steam_key.busy.is_some()
            || self.gog.busy.is_some()
            || self.epic.busy.is_some()
    }
    fn refresh_gog(&mut self, paths: &Paths) -> Task<Message> {
        if !self.global || !matches!(self.view, View::Global(_)) || !self.stores_shown() {
            return Task::none();
        }
        self.gog.refresh(paths, self.generation)
    }
    fn refresh_epic(&mut self, paths: &Paths) -> Task<Message> {
        if !self.global || !matches!(self.view, View::Global(_)) || !self.stores_shown() {
            return Task::none();
        }
        self.epic.refresh(paths, self.generation)
    }
    fn epic_context(&self) -> epic::Context {
        epic::Context {
            generation: self.generation,
            idle: self.global && !self.locked() && !self.loading(),
        }
    }
    fn gog_context(&self) -> gog::Context {
        gog::Context {
            generation: self.generation,
            idle: self.global && !self.locked() && !self.loading(),
        }
    }
    fn steam_key_idle(&self) -> bool {
        self.global && !self.locked() && !self.loading() && self.steam_key.busy.is_none()
    }
    pub(crate) fn is_dirty(&self) -> bool {
        match &self.view {
            View::Form(editor) => editor.form.is_dirty(),
            View::Global(editor) => editor.form.is_dirty() || editor.appearance.is_dirty(),
            _ => false,
        }
    }
    fn steam_found(&self) -> bool {
        matches!(&self.view, View::Global(editor) if editor.steam_found)
    }
    /// The Appearance tab's saved settings and draft, on a loaded global page.
    pub(crate) fn appearance(&self) -> Option<&appearance::Form> {
        match &self.view {
            View::Global(editor) => Some(&editor.appearance),
            _ => None,
        }
    }
    /// `[view] coverflow_fullscreen` as the global page last read it.
    pub(crate) fn coverflow_fullscreen(&self) -> Option<bool> {
        match &self.view {
            View::Global(editor) => Some(editor.form.loaded.coverflow_fullscreen),
            _ => None,
        }
    }
    /// `[details] lookup` as the global page last read it.
    pub(crate) fn details_lookup(&self) -> Option<Option<bool>> {
        match &self.view {
            View::Global(editor) => Some(editor.form.loaded.details_lookup),
            _ => None,
        }
    }
    /// `[desktop]` as the global page last read it.
    pub(crate) fn desktop(&self) -> Option<wineo_core::library::Desktop> {
        match &self.view {
            View::Global(editor) => Some(editor.form.loaded.desktop),
            _ => None,
        }
    }
    /// The Controller switch as the draft has it, on the global page.
    pub(crate) fn draft_controller(&self) -> Option<bool> {
        match &self.view {
            View::Global(editor) => Some(editor.form.draft.input.controller),
            _ => None,
        }
    }
    /// The GameCube adapter switch as the draft has it, on the global page.
    pub(crate) fn draft_gamecube_adapter(&self) -> Option<bool> {
        match &self.view {
            View::Global(editor) => Some(editor.form.draft.input.gamecube_adapter),
            _ => None,
        }
    }
    /// `[input]` as the draft has it, on the global page.
    pub(crate) fn draft_input(&self) -> Option<&wineo_core::library::Input> {
        match &self.view {
            View::Global(editor) => Some(&editor.form.draft.input),
            _ => None,
        }
    }
    /// The action whose row waits for a pad button.
    pub(crate) fn capturing(&self) -> Option<wineo_core::library::PadAction> {
        self.capture.map(|capture| capture.action)
    }
    /// Starts waiting on `action`'s row until `until`, or stops when that
    /// row already waits. Only the global page's Controller tab has the rows.
    pub(crate) fn toggle_capture(
        &mut self,
        action: wineo_core::library::PadAction,
        until: std::time::Instant,
    ) {
        if self.capturing() == Some(action)
            || self.draft_controller() != Some(true)
            || self.locked()
            || !matches!(self.view, View::Global(_))
            || self.tab != Tab::Controller
        {
            self.capture = None;
        } else {
            self.capture = Some(Capture {
                action,
                started: until - CAPTURE_FOR,
                until,
            });
        }
    }
    /// Puts the pad's `button` on the waiting row's action, if one waits.
    pub(crate) fn take_capture(&mut self, button: wineo_core::library::PadButton) -> bool {
        let Some(capture) = self.capture.take() else {
            return false;
        };
        if let View::Global(editor) = &mut self.view {
            editor.form.assign(capture.action, button);
            self.edited();
        }
        true
    }
    pub(crate) fn input(&self) -> Option<wineo_core::library::Input> {
        match &self.view {
            View::Global(editor) => Some(editor.form.loaded.input.clone()),
            _ => None,
        }
    }
    pub(crate) fn appearance_mut(&mut self) -> Option<&mut appearance::Form> {
        match &mut self.view {
            View::Global(editor) => Some(&mut editor.appearance),
            _ => None,
        }
    }
    /// Whether a dropdown's list is open, which holds Escape and the
    /// sidebar.
    fn any_menu_open(&self) -> bool {
        self.menu.is_some() || self.font_open()
    }
    fn font_open(&self) -> bool {
        self.appearance()
            .is_some_and(|form| form.font_picker.is_some())
    }
    /// Closes whichever dropdown is open, so no path leaves its list where
    /// it doesn't show or over a prompt.
    pub(crate) fn close_menu(&mut self) {
        self.menu = None;
        if let Some(form) = self.appearance_mut() {
            form.font_picker = None;
        }
    }
    pub(crate) fn navigation_blocked(&self) -> bool {
        self.leave_prompt || self.any_menu_open() || self.locked()
    }
    /// Why Show advanced settings can't be turned off now, if it can't:
    /// the Advanced tab holds something unsaved that hiding would put out
    /// of sight.
    pub(crate) fn advanced_hold(&self) -> Option<String> {
        let View::Global(editor) = &self.view else {
            return None;
        };
        let form = &editor.form;
        // A duplicate row with the same value edits nothing, so only its
        // problem tells.
        if form.advanced_changes() != 0 || form.draft.env_problems().iter().any(Option::is_some) {
            Some(hold_edits())
        } else if !editor.new_env.key.is_empty() || !editor.new_env.value.is_empty() {
            // Save and Revert leave it, so it gets its own way out.
            Some(hold_new_env())
        } else {
            None
        }
    }
    pub(crate) fn advanced_held(&self) -> bool {
        self.advanced_hold().is_some()
    }
    /// Whether the switch takes a flip now. Turning it on always works,
    /// except while a save is in flight or the leave prompt is up.
    pub(crate) fn advanced_switch_enabled(&self) -> bool {
        self.global
            && matches!(self.view, View::Global(_))
            && !self.locked()
            && !self.leave_prompt
            && !(self.advanced_settings && self.advanced_held())
    }
    pub(crate) fn changes(&self) -> usize {
        match &self.view {
            View::Form(editor) => editor.form.changes(),
            View::Global(editor) => editor.form.changes() + editor.appearance.changes(),
            _ => 0,
        }
    }
    pub(crate) fn has_file(&self) -> bool {
        self.disk.as_ref().is_some_and(|texts| {
            if self.global {
                texts.global.is_some()
            } else {
                texts.environment.is_some()
            }
        })
    }
    /// Why Save is off even though there are changes.
    pub(crate) fn problem(&self) -> Option<String> {
        if let Some(reason) = &self.work_refusal {
            return Some(reason.clone());
        }
        if let View::Global(editor) = &self.view {
            return editor.form.problem();
        }
        let editor = self.editor()?;
        // On Proton the builds can only be removed, so that reason comes
        // before one that points at a disabled picker.
        Component::ALL
            .into_iter()
            .filter(|component| editor.form.draft.build(*component).is_some())
            .find_map(|component| editor.build_refusal(&self.name, component))
            .or_else(|| {
                (!editor.proton())
                    .then(|| editor.form.protonfixes_problem())
                    .flatten()
            })
            .or_else(|| editor.form.problem(editor.draft_runner().is_some()))
            .or_else(|| editor.form.targets_problem(editor.info.portable))
    }
    pub(crate) fn can_save(&self) -> bool {
        !self.saving
            && !self.loading()
            && !self.changed_on_disk
            && self.is_dirty()
            && self.problem().is_none()
    }
    pub(crate) fn can_reload(&self) -> bool {
        !self.saving && !self.loading() && self.changed_on_disk
    }
    pub(crate) fn global_warning(&self) -> Option<&Saying> {
        self.editor()
            .and_then(|editor| editor.info.global_warning.as_ref())
    }
    fn reload(&mut self, paths: &Paths, mode: Mode) -> Task<Message> {
        self.reload_after(paths, mode, false)
    }
    fn reload_after(&mut self, paths: &Paths, mode: Mode, after_save: bool) -> Task<Message> {
        if self.loading() {
            return Task::none();
        }
        self.drop_checks();
        self.close_menu();
        self.pending = Some(Pending {
            mode,
            draft: self.editor().map(|editor| editor.form.draft.clone()),
            global_draft: match &self.view {
                View::Global(editor) => Some(editor.form.draft.clone()),
                _ => None,
            },
            appearance_draft: self.appearance().map(appearance::Form::drafts),
            after_save,
        });
        load::load_task(
            paths.clone(),
            self.name.clone(),
            self.global,
            self.generation,
        )
    }
    /// A stale save report would describe edits that are no longer there.
    fn edited(&mut self) {
        self.notes.clear();
        self.error = None;
        self.error_checkup = false;
    }
    fn draft(&mut self) -> Option<&mut Values> {
        self.editor_mut().map(|editor| &mut editor.form.draft)
    }
    fn tick(&mut self, paths: &Paths) -> Task<Message> {
        if self.loading() || self.saving || self.checking || self.disk.is_none() {
            return Task::none();
        }
        self.check_sequence = self.check_sequence.wrapping_add(1);
        self.checking = true;
        load::check_task(
            paths.clone(),
            self.name.clone(),
            self.global,
            self.generation,
            self.check_sequence,
        )
    }
    fn update(&mut self, paths: &Paths, event: Event) -> Step {
        // Anything the user does on the page ends a capture: a click
        // elsewhere, a tab, Save, Revert, or Reload.
        if !event.keeps_capture() {
            self.capture = None;
        }
        let step = self.handle(paths, event);
        if !self.is_dirty() {
            self.leave_prompt = false;
        }
        step
    }
}

impl App {
    fn track_steamgriddb(&mut self, generation: u64, sequence: u64) {
        self.steamgriddb_pending.insert((generation, sequence));
    }

    pub(crate) fn open_settings(&mut self) -> Task<Message> {
        let Some(name) = self.selected.clone() else {
            return Task::none();
        };
        self.leave_art();
        self.tool_page = None;
        self.portable_page = None;
        self.trash_page.cancel_review();
        self.downloads_page.cancel_review();
        self.section = crate::sidebar::Section::Library;
        self.settings_generation = self.settings_generation.wrapping_add(1);
        let mut page = Page::new_on(name, self.settings_generation, self.capabilities);
        let task = page.reload(&self.paths, Mode::Replace);
        self.settings = Some(page);
        self.sync_advanced_settings();
        task
    }
    pub(crate) fn open_global_settings(&mut self) -> Task<Message> {
        self.leave_art();
        self.tool_page = None;
        self.portable_page = None;
        self.trash_page.cancel_review();
        self.downloads_page.cancel_review();
        self.section = crate::sidebar::Section::Library;
        self.settings_generation = self.settings_generation.wrapping_add(1);
        let mut page = Page::new_global_on(self.settings_generation, self.capabilities);
        page.epic.calls = self.epic_calls.clone();
        page.steamgriddb_sequence = self.steamgriddb_sequence;
        page.steamgriddb_input_session_sequence = self.steamgriddb_input_session_sequence;
        let mut task = page.reload(&self.paths, Mode::Replace);
        page.steam_key_sequence = self.steam_key_work.sequence;
        if let Some((sequence, busy)) = self.steam_key_work.pending {
            page.steam_key.busy = Some(busy);
            page.steam_key_busy_sequence = Some(sequence);
        }
        if let Some(event) = self.steam_key_work.late.take()
            && let Some(sequence) = event.steam_key_operation()
        {
            page.steam_key_busy_sequence = Some(sequence);
            let step = page.update(&self.paths, event.rebind_steam_key(page.generation));
            task = Task::batch([task, step.task]);
        }
        self.steam_key_work.sequence = self.steam_key_work.sequence.max(page.steam_key_sequence);
        page.gog.sequence = self.gog_work.sequence;
        page.pads = self.pads.names();
        page.lookup = self.lookup_status();
        page.pad_style = self.pads.recent_style();
        page.adapter = self.adapter.shown;
        if let Some((sequence, busy)) = self.gog_work.pending {
            page.gog.busy = Some(busy);
            page.gog.busy_sequence = Some(sequence);
        }
        if let Some(event) = self.gog_work.late.take()
            && let Some(sequence) = event.operation()
        {
            page.gog.busy_sequence = Some(sequence);
            let step = page.update(&self.paths, Event::Gog(event.rebind(page.generation)));
            task = Task::batch([task, step.task]);
        }
        self.gog_work.sequence = self.gog_work.sequence.max(page.gog.sequence);
        page.epic.sequence = self.epic_work.sequence;
        if let Some((sequence, busy)) = self.epic_work.pending {
            page.epic.busy = Some(busy);
            page.epic.busy_sequence = Some(sequence);
        }
        if let Some(event) = self.epic_work.late.take()
            && let Some(sequence) = event.operation()
        {
            page.epic.busy_sequence = Some(sequence);
            let step = page.update(&self.paths, Event::Epic(event.rebind(page.generation)));
            task = Task::batch([task, step.task]);
        }
        self.epic_work.sequence = self.epic_work.sequence.max(page.epic.sequence);
        if let Some(event) = self.steamgriddb_late_result.take() {
            if !page.steamgriddb_input_session_touched
                && let Some(session) = event.steamgriddb_input_session()
            {
                page.steamgriddb_input_session = Some(session);
                page.steamgriddb_input_session_touched = true;
            }
            if let Some(event) = event.rebind_steamgriddb(page.generation) {
                let step = page.update(&self.paths, event);
                task = Task::batch([task, step.task]);
            }
        }
        self.steamgriddb_sequence = self.steamgriddb_sequence.max(page.steamgriddb_sequence);
        self.steamgriddb_input_session_sequence = self
            .steamgriddb_input_session_sequence
            .max(page.steamgriddb_input_session_sequence);
        self.settings = Some(page);
        self.sync_advanced_settings();
        task
    }
    /// Hands the switch and its error to the open page.
    fn sync_advanced_settings(&mut self) {
        if let Some(page) = &mut self.settings {
            page.advanced_settings = self.advanced_settings;
            page.advanced_error = self.advanced_settings_error.clone();
        }
    }
    /// The switch's write landed, or was refused with `error`, which shows
    /// until a later write lands.
    pub(crate) fn advanced_settings_saved(&mut self, error: Option<crate::sort_control::Refused>) {
        self.advanced_settings_error = error;
        self.sync_advanced_settings();
    }
    /// Global settings, scrolled to the Steam Web API key row once loaded.
    pub(crate) fn open_steam_key_settings(&mut self) -> Task<Message> {
        self.open_settings_at(Reveal::SteamKey)
    }
    /// Global settings, scrolled to `reveal`'s row once loaded.
    pub(crate) fn open_settings_at(&mut self, reveal: Reveal) -> Task<Message> {
        let task = self.navigate_section(crate::sidebar::Section::Settings);
        if let Some(page) = self
            .settings
            .as_mut()
            .filter(|page| page.is_global() && page.tab_shown(reveal.tab()))
        {
            page.reveal = Some(reveal);
        }
        task
    }
    /// Notes an Epic login, logout, or download the open page runs, so its
    /// result lands if the page is left first.
    fn record_epic_work(&mut self) {
        let Some(page) = self.settings.as_ref().filter(|page| page.is_global()) else {
            return;
        };
        self.epic_work.sequence = self.epic_work.sequence.max(page.epic.sequence);
        // Opening the login page ends with the page, so only logging in or
        // out and a download outlive it.
        if let (
            Some(sequence),
            Some(busy @ (epic::Busy::LoggingIn | epic::Busy::LoggingOut | epic::Busy::Downloading)),
        ) = (page.epic.busy_sequence, page.epic.busy)
        {
            self.epic_work.pending = Some((sequence, busy));
        }
    }
    pub(crate) fn settings_update(&mut self, event: Event) -> Task<Message> {
        if let Event::Keyed(event, focus) = event {
            return self.settings_keyed(*event, focus);
        }
        if let Event::CaptureButton(action) = event {
            return self.toggle_capture(action);
        }
        // The page that wrote it may be closed by now.
        let written = match &event {
            Event::Number(steam_number::Event::Written(generation, _, result)) => {
                self.number_writes = self.number_writes.saturating_sub(1);
                let is_open = |page: &Page| page.generation == *generation;
                if !self.settings.as_ref().is_some_and(is_open)
                    && let Some(why) = steam_number::unsaved(result)
                {
                    self.flag_notice(why);
                }
                if result.is_ok() {
                    self.number_written()
                } else {
                    Task::none()
                }
            }
            Event::Saved(
                _,
                Ok(Report {
                    targets: Some(targets),
                    ..
                }),
            ) => self.targets_saved(targets),
            _ => Task::none(),
        };
        let handled = self.settings_event(event);
        Task::batch([written, handled])
    }
    /// The card has what was saved at once, or Play would be about what it
    /// ran before until the library is read again.
    fn targets_saved(&mut self, saved: &crate::library::Targets) -> Task<Message> {
        if let Some(card) = self.cards.iter_mut().find(|card| card.name == saved.name) {
            saved.show_on(card);
        }
        self.outdate_reads()
    }
    /// A game was given another Steam number, or none.
    fn number_written(&mut self) -> Task<Message> {
        self.look_up_again();
        let (paths, watch) = (self.paths.clone(), self.shown.clone());
        let refresh = crate::task::blocking_value(
            move || watch.refresh_library(&paths),
            |_| Message::OverlayInput,
        );
        Task::batch([refresh, self.reload_library_once()])
    }
    fn settings_event(&mut self, event: Event) -> Task<Message> {
        self.update_settings_work_refusal();
        if matches!(event, Event::SteamKeySet | Event::SteamKeyRemove)
            && self.steam_key_work.pending.is_some()
        {
            return Task::none();
        }
        if let Event::Gog(gog_event) = &event {
            if matches!(gog_event, gog::Event::Login | gog::Event::Logout)
                && self.gog_work.pending.is_some()
            {
                return Task::none();
            }
            if let Some(sequence) = gog_event.operation() {
                if self
                    .gog_work
                    .pending
                    .is_some_and(|(pending, _)| pending == sequence)
                {
                    self.gog_work.pending = None;
                }
                let Event::Gog(gog_event) = event else {
                    unreachable!()
                };
                return match self.settings.as_mut().filter(|page| page.is_global()) {
                    Some(page) => {
                        let event = Event::Gog(gog_event.rebind(page.generation));
                        let step = page.update(&self.paths, event);
                        self.gog_work.sequence = self.gog_work.sequence.max(page.gog.sequence);
                        step.task
                    }
                    None => {
                        self.gog_work.late = Some(gog_event);
                        Task::none()
                    }
                };
            }
        }
        if let Event::Epic(epic_event) = &event {
            if matches!(epic_event, epic::Event::Login | epic::Event::Logout)
                && self.epic_work.pending.is_some()
            {
                return Task::none();
            }
            if let Some(sequence) = epic_event.operation() {
                if self
                    .epic_work
                    .pending
                    .is_some_and(|(pending, _)| pending == sequence)
                {
                    self.epic_work.pending = None;
                }
                let Event::Epic(epic_event) = event else {
                    unreachable!()
                };
                return match self.settings.as_mut().filter(|page| page.is_global()) {
                    Some(page) => {
                        let event = Event::Epic(epic_event.rebind(page.generation));
                        let step = page.update(&self.paths, event);
                        self.epic_work.sequence = self.epic_work.sequence.max(page.epic.sequence);
                        self.record_epic_work();
                        step.task
                    }
                    None => {
                        self.epic_work.late = Some(epic_event);
                        Task::none()
                    }
                };
            }
        }
        if let Some(sequence) = event.steam_key_operation() {
            if self
                .steam_key_work
                .pending
                .is_some_and(|(pending, _)| pending == sequence)
            {
                self.steam_key_work.pending = None;
            }
            match self.settings.as_mut().filter(|page| page.is_global()) {
                Some(page) => {
                    let event = event.rebind_steam_key(page.generation);
                    let step = page.update(&self.paths, event);
                    self.steam_key_work.sequence =
                        self.steam_key_work.sequence.max(page.steam_key_sequence);
                    return step.task;
                }
                None => {
                    self.steam_key_work.late = Some(event);
                    return Task::none();
                }
            }
        }
        if matches!(
            event,
            Event::SteamGridDbKeySaved(.., Ok(_)) | Event::SteamGridDbKeyRemoved(.., Ok(_))
        ) {
            self.steamgriddb_key_changed = true;
        }
        if let Some((generation, sequence)) = event.steamgriddb_token() {
            let same_generation = self
                .settings
                .as_ref()
                .is_some_and(|page| page.generation == generation);
            let status_result = matches!(event, Event::SteamGridDbKeyStatusLoaded(..));
            if !same_generation && !self.steamgriddb_pending.remove(&(generation, sequence)) {
                return Task::none();
            }
            if same_generation {
                self.steamgriddb_pending.remove(&(generation, sequence));
            }
            if status_result {
                if sequence <= self.steamgriddb_completed_sequence {
                    return Task::none();
                }
                self.steamgriddb_completed_sequence = sequence;
            } else {
                self.steamgriddb_completed_sequence =
                    self.steamgriddb_completed_sequence.max(sequence);
            }
            if self
                .steamgriddb_late_result
                .as_ref()
                .and_then(Event::steamgriddb_token)
                .is_some_and(|(_, late_sequence)| late_sequence < sequence)
            {
                self.steamgriddb_late_result = None;
            }
            if !same_generation {
                if let Some(page) = self.settings.as_mut().filter(|page| page.is_global()) {
                    if !page.steamgriddb_input_session_touched
                        && let Some(session) = event.steamgriddb_input_session()
                    {
                        page.steamgriddb_input_session = Some(session);
                        page.steamgriddb_input_session_touched = true;
                    }
                    if let Some(rebound) = event.rebind_steamgriddb(page.generation) {
                        let previous_sequence = page.steamgriddb_sequence;
                        let step = page.update(&self.paths, rebound);
                        let page_generation = page.generation;
                        let current_sequence = page.steamgriddb_sequence;
                        self.steamgriddb_sequence = self.steamgriddb_sequence.max(current_sequence);
                        self.steamgriddb_input_session_sequence = self
                            .steamgriddb_input_session_sequence
                            .max(page.steamgriddb_input_session_sequence);
                        if current_sequence != previous_sequence {
                            self.track_steamgriddb(page_generation, current_sequence);
                        }
                        return step.task;
                    }
                }
                self.steamgriddb_late_result = Some(event.clone());
                if status_result {
                    let available = match &event {
                        Event::SteamGridDbKeyStatusLoaded(_, _, Ok(status)) => status.available(),
                        Event::SteamGridDbKeyStatusLoaded(_, _, Err(_)) => false,
                        _ => unreachable!("status result was checked above"),
                    };
                    return Task::done(Message::SteamGridDbKeyChangedAt(sequence, available));
                }
                self.steamgriddb_sequence = self
                    .steamgriddb_sequence
                    .checked_add(1)
                    .expect("SteamGridDB sequence exhausted");
                return key_presence_task(self.paths.clone(), self.steamgriddb_sequence);
            }
        }
        let (mut step, generation, previous_sequence, current_sequence, leave_prompt) = {
            let Some(page) = &mut self.settings else {
                return Task::none();
            };
            let previous_sequence = page.steamgriddb_sequence;
            let generation = page.generation;
            let step = page.update(&self.paths, event);
            (
                step,
                generation,
                previous_sequence,
                page.steamgriddb_sequence,
                page.leave_prompt,
            )
        };
        // Only the app reaches the `[view]` writes, so the flip is written
        // here.
        if let Some(on) = step.advanced.take() {
            self.advanced_settings = on;
            let write = self.save_field(crate::sort_control::Field::AdvancedSettings(on));
            step.task = Task::batch([std::mem::replace(&mut step.task, Task::none()), write]);
        }
        self.number_writes += usize::from(step.writes_number);
        if current_sequence != previous_sequence {
            self.steamgriddb_sequence = self.steamgriddb_sequence.max(current_sequence);
            self.track_steamgriddb(generation, current_sequence);
        }
        if let Some(page) = self.settings.as_ref().filter(|page| page.is_global()) {
            self.steam_key_work.sequence =
                self.steam_key_work.sequence.max(page.steam_key_sequence);
            if let (Some(sequence), Some(busy)) =
                (page.steam_key_busy_sequence, page.steam_key.busy)
            {
                self.steam_key_work.pending = Some((sequence, busy));
            }
            self.gog_work.sequence = self.gog_work.sequence.max(page.gog.sequence);
            // Opening the login page ends with the page, so only logging
            // in or out outlives it.
            if let (Some(sequence), Some(busy @ (gog::Busy::LoggingIn | gog::Busy::LoggingOut))) =
                (page.gog.busy_sequence, page.gog.busy)
            {
                self.gog_work.pending = Some((sequence, busy));
            }
        }
        self.record_epic_work();
        if let Some(page) = &self.settings {
            self.steamgriddb_input_session_sequence = self
                .steamgriddb_input_session_sequence
                .max(page.steamgriddb_input_session_sequence);
        }
        if step.close {
            self.settings = None;
            if let Some(name) = self.pending_checkup_environment.take() {
                self.pending_section = None;
                return Task::batch([
                    step.task,
                    crate::checkup::update(self, crate::checkup::Event::Environment(name)),
                ]);
            }
            if let Some(section) = self.pending_section.take() {
                return Task::batch([step.task, self.switch_section(section)]);
            }
        } else if !leave_prompt {
            self.pending_section = None;
            self.pending_checkup_environment = None;
        }
        step.task
    }
    pub(crate) fn settings_tick(&mut self) -> Task<Message> {
        self.update_settings_work_refusal();
        match &mut self.settings {
            Some(page) => page.tick(&self.paths),
            None => Task::none(),
        }
    }
    pub(crate) fn settings_key(
        &mut self,
        key: &Key,
        modifiers: Modifiers,
        captured: bool,
    ) -> Task<Message> {
        let Some(page) = &mut self.settings else {
            return Task::none();
        };
        let prompt = page.leave_prompt;
        if page.capture.is_some() && *key == Key::Named(Named::Escape) {
            page.capture = None;
            return Task::none();
        }
        match key.as_ref() {
            Key::Character(character)
                if crate::modifiers::primary(modifiers) && character.eq_ignore_ascii_case("s") =>
            {
                self.settings_update(Event::Save)
            }
            // The Font dropdown moves its highlight with Tab instead.
            Key::Named(Named::Tab) if page.font_open() => Task::none(),
            Key::Named(Named::Tab) if prompt => {
                iced::advanced::widget::operate(crate::focus_button::cycle(
                    &[press::KEEP_EDITING_ID, press::DISCARD_ID],
                    modifiers.shift(),
                ))
                .discard()
            }
            Key::Named(Named::Tab) => {
                let step = if modifiers.shift() {
                    iced::widget::operation::focus_previous()
                } else {
                    iced::widget::operation::focus_next()
                };
                // Out of an open list, Tab goes on from its control, which
                // has no focus while the list is open.
                match page.menu.take() {
                    Some(menu) => iced::widget::operation::focus(menu.into_id()).chain(step),
                    None => step,
                }
                .chain(reveal_page())
            }
            // A focused field uses Escape to let go of focus first, so it
            // isn't taken as leaving.
            Key::Named(Named::Escape) if !captured => self.settings_escape(false),
            _ => Task::none(),
        }
    }

    /// Escape on the page, or the mouse's Back button when `mouse`.
    pub(crate) fn settings_escape(&mut self, mouse: bool) -> Task<Message> {
        let Some(page) = &mut self.settings else {
            return Task::none();
        };
        if page.capture.take().is_some() {
            Task::none()
        } else if page.any_menu_open() {
            // An open list captures the keyboard's Escape, so this is the
            // mouse's, which only closes it.
            page.close_menu();
            Task::none()
        } else if page.leave_prompt {
            self.settings_update(Event::KeepEditing)
        } else if page.is_global() {
            // Like Trash and Checkup, a sidebar section isn't left with Escape.
            Task::none()
        } else if mouse {
            self.settings_update(Event::Back)
        } else {
            self.settings_keyed(Event::Back, None)
        }
    }
}

pub(crate) fn key_presence_task(paths: Paths, sequence: u64) -> Task<Message> {
    steamgriddb::key_presence_task(paths, sequence)
}

/// Opens the global page and lands its first load the way the worker
/// would, for tests outside this module.
#[cfg(test)]
pub(crate) fn open_global_loaded(app: &mut App) {
    let _ = app.open_global_settings();
    let generation = app.settings.as_ref().unwrap().generation;
    let _ = app.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot_global(&app.paths),
    )));
}

/// Opens `name`'s page and lands its first load the way the worker would,
/// for tests outside this module.
#[cfg(test)]
pub(crate) fn open_loaded(app: &mut App, name: &str) {
    let _ = app.update(Message::ContextSettings(name.to_owned()));
    let generation = app.settings.as_ref().unwrap().generation;
    let _ = app.update(Message::Settings(Event::Loaded(
        generation,
        load::snapshot(&app.paths, name),
    )));
}

/// Shows each tab of the open page in turn, handing `look` its name.
#[cfg(test)]
pub(crate) fn each_tab(app: &mut App, mut look: impl FnMut(&App, &str)) {
    for tab in Tab::ALL {
        let _ = app.update(Message::Settings(Event::Tab(tab)));
        look(app, &format!("{tab:?}"));
    }
}

#[cfg(test)]
mod tests;
