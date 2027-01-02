mod action_bar;
mod action_menu;
mod app_art;
mod app_dock;
mod app_flow;
mod app_grid;
mod app_hide;
mod app_keys;
mod app_library;
mod app_operation;
mod app_pad;
mod app_selection;
mod app_tray;
mod app_window;
mod art_cache;
mod art_navigation;
mod art_page;
mod art_picker;
mod artwork;
mod bulk_progress;
mod bulk_tags;
mod checkup;
mod checkup_work;
mod chips;
mod clamp_text;
mod clock;
mod collapse;
mod column_resize;
mod coverflow;
mod coverflow_widget;
mod details_fade;
mod dock;
mod download_progress;
mod downloads_page;
mod downloads_work;
mod dropdown;
mod ends;
#[cfg(test)]
mod english_text;
mod epic_legendary;
mod epic_library;
mod exit_watchdog;
mod filter_control;
mod filter_tab;
mod fit_text;
mod flow;
mod focus_button;
mod fold_row;
mod fonts;
mod forward;
mod fullscreen;
#[cfg(test)]
mod galaxy_fake;
mod genre_filter;
#[cfg(test)]
mod gog_fake;
// Shared with the other crates, which include the same file.
#[cfg(all(test, target_os = "linux"))]
mod epic_fake;
mod gog_library;
mod grid;
mod grid_motion;
mod hover_fade;
mod import_toast;
mod instance;
mod keys;
mod language;
#[cfg(test)]
mod layout_probe;
mod layout_switch;
mod library;
mod library_actions;
mod library_menu;
mod library_states;
mod linux_only;
mod list_view;
mod logview;
mod menu_anchor;
mod modifiers;
mod more_menu;
mod motion;
mod multi_select;
mod notes_dialog;
mod open;
mod order;
mod pad;
mod panel;
mod panel_buttons;
mod panel_details;
mod panel_motion;
mod panel_progress;
mod picker;
mod portable_page;
mod prefix_facts;
mod presets;
mod pressed;
mod progress;
mod random_pick;
mod removal;
mod remove_work;
mod rescan;
mod runner_label;
mod runner_switch;
mod search_drop;
mod sections;
mod settings;
mod shortcuts;
mod sidebar;
mod size;
mod slot;
mod snapshots_page;
mod sort_control;
mod spinner;
mod star_pop;
mod start_warning;
mod steam_auto;
mod steam_nudge;
mod task;
#[cfg(test)]
mod test_child;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../wineo-core/tests/common/runners.rs"]
mod test_runners;
#[cfg(test)]
#[path = "../../wineo-core/tests/common/test_script.rs"]
mod test_script;
#[cfg(test)]
mod test_tasks;
mod theme;
mod tile_title;
mod tilt;
mod toolbar_squeeze;
mod tools_navigation;
mod tools_page;
mod trash_page;
mod trash_work;
mod tray;
mod ui;
mod version_picker;
mod wake;
mod wheel;
#[cfg(test)]
#[path = "../../wineo-core/tests/common/wineo_dirs.rs"]
mod wineo_dirs;
mod words;
mod worker;
mod zoom;
mod zoom_control;

use crate::language::Saying;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;

use iced::widget::{image, scrollable};
use iced::{Element, Settings, Subscription, Task, Theme, keyboard, window};
use wineo_core::cancel::Token;
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::paths::Paths;
#[cfg(test)]
use wineo_core::runtime::State;

use crate::library::{ArtFile, ArtIdentity, Card};
use crate::panel::{LOG_ID, LogBuffer, PanelError};
use crate::theme::{Appearance, Palette};

pub(crate) const CARD_WIDTH: f32 = 160.0;
pub(crate) const GAP: f32 = 16.0;
pub(crate) const SCROLL_ID: &str = "library";
/// The size text draws at when it names none, and so what a text input sizes
/// its line from.
pub(crate) const DEFAULT_TEXT_SIZE: f32 = 14.0;
const SEARCH_ID: &str = "library-search";
// iced moves 60px per wheel line, which felt too fast beside native apps.
const WHEEL_STEP_SCALE: f32 = 0.7;
const MAX_DECODES: usize = 2;
type ArtKey = (ArtFile, artwork::Kind);
/// What a message handler hands back to `update_message`. `Break` is an early
/// exit that skips the panel bookkeeping after the match.
pub(crate) type Early = ControlFlow<Task<Message>, Task<Message>>;

pub(crate) struct App {
    paths: Paths,
    /// What this platform can do, read once at start. Tests build the app
    /// with either list, so the Linux suite covers what macOS hides.
    pub(crate) capabilities: Capabilities,
    pub(crate) palette: Palette,
    /// The saved appearance. The global Settings page's base replaces it
    /// whenever that page reads `library.toml`.
    appearance: Appearance,
    /// The saved `[desktop]`, replaced like `appearance` whenever the global
    /// Settings page reads `library.toml`.
    desktop: wineo_core::library::Desktop,
    /// The saved `[input]`, replaced like `desktop`.
    input: wineo_core::library::Input,
    /// The controllers the reader reports, and what's held on them.
    pads: pad::Pads,
    /// The reader thread runs. It starts the first time the Controller
    /// switch is on and stays for the process, since it can't be woken to
    /// stop.
    pad_reading: bool,
    /// Whether pad presses count; see `app_pad::Gate`. Separate from
    /// `focused`, which stays true on compositors that never say.
    pad_gate: app_pad::Gate,
    /// What `pad_now` reads instead of the clock, so tests set the time.
    #[cfg(test)]
    pad_clock: Option<Instant>,
    /// The hint bar shows, for what the last pad pressed was taken for.
    pad_hint: Option<pad::Style>,
    /// Whether a text field has focus, by the last answer since the hints
    /// came up. None until the first.
    pad_text_focused: Option<bool>,
    /// Counts those checks, so only the newest one's answer is kept.
    pad_text_asked: u64,
    /// Counts the panel's highlights, so an answer about an earlier one is
    /// dropped.
    panel_turns: u64,
    /// A held direction's next repeat.
    pad_wake: wake::Wake,
    /// When a remap row waiting for a pad button gives up.
    capture_wake: wake::Wake,
    /// When a panel button stops asking for a second press.
    sure_wake: wake::Wake,
    /// The waiting row a press just ended, and when, so the same click's
    /// release on that row stops the wait instead of starting it again.
    capture_pressed_off: Option<(wineo_core::library::PadAction, Instant)>,
    /// A press's text field check is in flight, so a repeat waits for it
    /// rather than queueing another.
    pad_checking: bool,
    /// The controller is on the game panel's buttons.
    on_panel: Option<panel_buttons::OnPanel>,
    /// A pad press is running as the key it stands for.
    pad_acting: bool,
    /// The GameCube adapter's reader: whether it's wanted, and where it
    /// stands.
    adapter: pad::adapter::Control,
    pub(crate) tray: tray::Tray,
    /// The Dock on macOS, which takes the tray's place there.
    pub(crate) dock: dock::Dock,
    /// The session bus name this app owns for its root, which other
    /// launches call `Show` on. None in tests and without a bus.
    pub(crate) instance: Option<instance::Instance>,
    /// The first close that can't be taken back has let go of the bus.
    left: bool,
    /// The name's release and the tray's stop it started, if either was up,
    /// awaited by every exit.
    leaving: Option<iced::futures::future::Shared<iced::futures::future::BoxFuture<'static, ()>>>,
    /// The saved custom themes, replaced like `appearance`.
    themes: Vec<theme::Custom>,
    /// The last system light or dark mode the app saw.
    system_mode: iced::theme::Mode,
    /// A real light or dark mode has arrived, so a later `None` is iced's
    /// stand-in for a new window's theme rather than the system's.
    system_mode_known: bool,
    /// What `palette` was resolved from, so it's resolved again only when
    /// that changes.
    palette_from: (Appearance, Vec<theme::Custom>, iced::theme::Mode),
    search: String,
    search_focused: bool,
    cards: Vec<Card>,
    /// How the library is sorted. The open window keeps its own, whatever
    /// another window or process saves.
    query: order::Query,
    /// The library grid's zoom in whole percent, from the saved view. While
    /// a tween runs this is where it's heading, which steps count from.
    zoom: u16,
    zooming: zoom::Zoom,
    /// Titles hide until a poster is pointed at or selected.
    poster_only: bool,
    /// Posters in a grid, one row per game, or coverflow's strip.
    layout: grid_motion::ViewLayout,
    /// The list's column widths, from the saved view at start. The open
    /// window keeps its own, whatever is saved after.
    list_widths: list_view::Widths,
    /// A list column's handle being dragged.
    column_drag: Option<column_resize::Drag>,
    /// Coverflow's place along its strip.
    strip: coverflow::Strip,
    /// Coverflow's art was asked for during this update, and is requested
    /// once the strip's middle has settled after it.
    strip_art_due: bool,
    /// The display's own scale factor, under the interface size, which
    /// coverflow's large covers decode for.
    display_scale: f32,
    /// The layout segment's thumb: 0 on the list side, 1 on the grid's.
    layout_thumb: panel_motion::PanelMotion,
    /// Store, platform, and tag filters and Show hidden, which reset each launch.
    filters: order::Filters,
    /// The held modifier keys, for a wheel turn the filter tab hands to the grid.
    modifiers: keyboard::Modifiers,
    /// What the library is grouped into sections by, from the saved view.
    group: wineo_core::library::GroupBy,
    /// The sections collapsed this session. Never saved, and a key whose
    /// section is gone stays until the session ends.
    collapsed: BTreeSet<slot::SectionKey>,
    /// The shown order, rebuilt by `reorder`.
    order: order::Order,
    /// The sort menu is open.
    sort_menu: bool,
    /// Its Group by submenu is open too.
    group_menu: bool,
    sort_menu_position: iced::Point,
    view_writes: sort_control::Writes,
    /// The panel's Progress menu, open for this environment.
    progress_menu: Option<String>,
    /// The panel's progress writes in flight.
    progress_writes: panel_progress::Writes,
    /// The notes dialog's draft, while it's open.
    notes: Option<notes_dialog::Draft>,
    /// What stores say about the panel's game.
    game_details: panel_details::GameDetails,
    lookup: game_lookup::Lookup,
    /// Numbers the notes saves, so a late answer is told apart.
    notes_generation: u64,
    sort_opening: library_menu::Opening,
    /// The Filters popup is open.
    filter_menu: bool,
    filter_menu_position: iced::Point,
    filter_opening: library_menu::Opening,
    /// What the random picker draws from, and its options menu.
    random_pool: wineo_core::library::RandomPool,
    random_menu: bool,
    random_menu_position: iced::Point,
    random_opening: library_menu::Opening,
    /// The More menu is open, and the folded controls it was opened with
    /// plus any that folded since.
    more_menu: bool,
    more_rows: toolbar_squeeze::Folds,
    more_menu_position: iced::Point,
    more_opening: library_menu::Opening,
    /// The controls the toolbar folded into More as last laid out.
    toolbar_folds: toolbar_squeeze::Folds,
    /// Search is down to its icon as last laid out, and its drop-down is
    /// open.
    search_icon: bool,
    search_open: bool,
    /// The action bar's tag popup is open.
    tag_menu: bool,
    tag_popup: action_bar::Popup,
    tag_opening: library_menu::Opening,
    /// Tag, favorite, and hidden writes in flight, from one card or the
    /// action bar. They share one queue so each choice has one writer.
    tag_writes: bulk_tags::Writes,
    /// The action bar's Progress menu is open, above the button's bounds.
    bulk_progress_menu: bool,
    bulk_progress_anchor: iced::Rectangle,
    bulk_progress_opening: library_menu::Opening,
    /// Saved presets, the one applied, and what the Filters popup is doing
    /// to them.
    presets: presets::Presets,
    /// The Filters button's bounds as last laid out, which the filter tab
    /// hangs from.
    filter_button: Option<iced::Rectangle>,
    /// What `view` reads in place of the disk; see `prefix_facts`.
    facts: prefix_facts::Stored,
    pub(crate) selected: Option<String>,
    /// The copy of the selected game or the header the cursor is on.
    pub(crate) cursor: Option<app_selection::Cursor>,
    /// The cards marked for a bulk action, which only ever holds shown
    /// games. `selected` stays the panel's card.
    pub(crate) marked: BTreeSet<String>,
    mark_range: multi_select::Range,
    panel_open: bool,
    panel_motion: panel_motion::PanelMotion,
    grid_motion: grid_motion::GridMotion,
    hover_fades: hover_fade::HoverFades,
    pub(crate) star_pops: star_pop::StarPops,
    details_fade: details_fade::DetailsFade,
    /// `grid_places` for the inputs it was measured from.
    places: std::cell::RefCell<Option<(grid_motion::PlacesKey, std::rc::Rc<grid_motion::Places>)>>,
    collapse: collapse::Collapse,
    pub(crate) motion: motion::Motion,
    pub(crate) motion_reads: motion::Reads,
    /// The interface size in percent the window draws at: the Appearance
    /// draft's while Settings shows it, the saved one otherwise.
    pub(crate) interface_size: u16,
    /// The font the Appearance draft or the saved setting names, and the
    /// family sans-serif points at for it.
    font_wanted: Option<String>,
    font: &'static str,
    /// Whether `font` can draw its own name, decided when it changes.
    font_draws_name: bool,
    /// The environment the language resolves through, read at boot.
    pub(crate) language_env: language::Env,
    /// The language the Appearance draft or the saved setting resolves to,
    /// which shows.
    pub(crate) language: &'static wineo_l10n::Language,
    grid_scroll_after_settle: Option<String>,
    pub(crate) target: Option<String>,
    card_click_target: Option<(String, Option<String>)>,
    pub(crate) hovered: Option<slot::SlotId>,
    /// The card whose poster star has the pointer, which lights it up.
    pub(crate) star_hovered: Option<slot::SlotId>,
    pub(crate) images: art_cache::ArtCache<ArtKey>,
    /// Art decoding, by key and whether it is decoded dimmed.
    loading: HashSet<(ArtKey, bool)>,
    /// The grid art `load_visible_art` last found around the viewport, which
    /// eviction leaves alone.
    visible_art: HashSet<ArtKey>,
    /// The tilts coverflow's strip wants, by the flat art each warps from,
    /// which eviction keeps and a finished warp must still be among.
    visible_tilts: HashSet<(ArtKey, art_cache::Tilt)>,
    /// Tilts being warped off the UI thread.
    warping: HashSet<(ArtKey, bool, art_cache::Tilt)>,
    /// When a cover on screen got its first warp each way, so it fades in
    /// over the flat art rather than popping.
    warp_arrived: HashMap<(ArtFile, art_cache::Tilt), Instant>,
    /// Caps concurrent art decodes, since a huge source costs far more memory
    /// than its thumbnail.
    decodes: Arc<tokio::sync::Semaphore>,
    thumbnails: Arc<Mutex<art_picker::ThumbnailCache>>,
    failed_images: HashSet<ArtKey>,
    current_art: HashMap<PathBuf, ArtIdentity>,
    error: Option<Saying>,
    /// Why `library.toml` couldn't be used, as of the last read.
    library_problem: Option<wineo_core::library::Problem>,
    /// Writes of the Steam game record, which run after a scan.
    steam_record: app_library::SteamRecordWrites,
    /// The new Steam installs the banner offers.
    steam_nudge: steam_nudge::Nudge,
    /// The opt-in import of what the banner would otherwise offer.
    steam_auto: steam_auto::AutoImport,
    refreshing: bool,
    /// The first library load has answered, so an empty library is real.
    loaded: bool,
    viewport_width: f32,
    viewport_height: f32,
    scroll_offset: f32,
    scroll_visible_until: Option<Instant>,
    scroll_wake: wake::Wake,
    /// The wait for coverflow's last resize to settle, aborted by the next.
    resize_wait: Option<iced::task::Handle>,
    pub(crate) operation: Option<Operation>,
    /// The other CrossOver a runner-not-found error offers.
    runner_switch: runner_switch::Switch,
    /// The game an install or uninstall request is being handed to Steam for.
    pub(crate) steam_request: Option<String>,
    pub(crate) panel_error: Option<PanelError>,
    pub(crate) start_warning: start_warning::StartWarning,
    /// Steam numbers being written to `library.toml`.
    pub(crate) number_writes: usize,
    pub(crate) hook_stop_confirm: Option<String>,
    pub(crate) hook_stop_identity: Option<wineo_core::process::Identity>,
    /// When the panel's polite Stop may turn into Force stop, by name.
    pub(crate) force_stop_at: Option<(String, Instant)>,
    pub(crate) panel_note: Option<Saying>,
    pub(crate) log_view: bool,
    log_error: Option<Saying>,
    checkup_log_scope: Option<checkup::Scope>,
    pub(crate) log_buffer: LogBuffer,
    log_token: Option<Token>,
    log_generation: u64,
    /// True while the log view shows install.log rather than output.log.
    pub(crate) log_install: bool,
    settings: Option<settings::Page>,
    settings_generation: u64,
    steamgriddb_sequence: u64,
    steamgriddb_completed_sequence: u64,
    steamgriddb_availability_sequence: u64,
    steamgriddb_available: bool,
    /// A key was saved or removed since availability was last set.
    steamgriddb_key_changed: bool,
    steamgriddb_input_session_sequence: u64,
    steamgriddb_pending: HashSet<(u64, u64)>,
    steamgriddb_late_result: Option<settings::Event>,
    steam_key_work: settings::SteamKeyWork,
    gog_work: settings::GogWork,
    epic_work: settings::EpicWork,
    /// What the background check found, by environment. Kept here rather
    /// than on cards, which every library refresh rebuilds.
    pub(crate) gog_updates: gog_library::GogState,
    /// What the Epic check found, by environment, like `gog_updates`.
    pub(crate) epic_updates: epic_library::EpicState,
    /// The Legendary calls running outside any page.
    pub(crate) epic_calls: epic_library::Calls,
    /// The Version picker, which takes the panel's details' place like Log.
    pub(crate) version: Option<version_picker::Picker>,
    version_generation: u64,
    art_page: Option<String>,
    art_pages: HashMap<String, art_page::Page>,
    pending_art_writes: HashSet<(String, u64, u64, art_page::EnvironmentIdentity)>,
    pending_art_cancels: HashMap<(String, u64, u64, art_page::EnvironmentIdentity), Token>,
    art_generation: u64,
    snapshots_page: Option<snapshots_page::Page>,
    portable_page: Option<String>,
    portable_pages: HashMap<String, portable_page::Page>,
    tool_page: Option<(String, tools_page::Kind)>,
    tool_pages: HashMap<(String, tools_page::Kind), tools_page::Page>,
    tool_prefixes: HashMap<(String, tools_page::Kind), PathBuf>,
    section: sidebar::Section,
    pending_section: Option<sidebar::Section>,
    pending_checkup_environment: Option<String>,
    trash_badge: sidebar::TrashBadge,
    trash_refreshing: bool,
    flow: Option<flow::Page>,
    flow_generation: u64,
    action_menu: Option<String>,
    /// Set on every open: whether the menu came from the panel's Actions
    /// button, so closing it hands focus back there.
    action_menu_from_panel: bool,
    /// The panel's Actions button is being found, to open the menu under it.
    action_opening: library_menu::Opening,
    /// The cursor at the last input that could open the action menu.
    menu_anchor: iced::Point,
    action_menu_position: iced::Point,
    /// The size on screen now, which menus and pages lay out against. Full
    /// screen's size lands here too.
    window_size: iced::Size,
    /// The last size the window had while windowed, for the tray's reopen.
    windowed_size: iced::Size,
    /// Who made the window full screen; see `fullscreen`.
    fullscreen: fullscreen::Owner,
    /// `[view] coverflow_fullscreen`, as saved.
    coverflow_fullscreen: bool,
    /// `[view] advanced_settings`: Settings' Show advanced settings switch,
    /// which both settings pages read. It holds what was flipped even when
    /// the write is refused.
    advanced_settings: bool,
    /// Why the switch's last write was refused, until one lands.
    advanced_settings_error: Option<sort_control::Refused>,
    close_prompt: bool,
    /// The close prompt asks about typed notes rather than running work.
    close_notes: bool,
    /// A quit waits on the notes save in flight, and goes on only if the
    /// text is stored.
    quit_after_notes: bool,
    /// A key whose press reached an open flow, the notes dialog, or a
    /// Library menu, so its repeats are dropped even after that closes.
    flow_held_key: Option<keyboard::Key>,
    /// A close waiting only on sort writes, which shows no prompt.
    close_quietly: bool,
    closing: bool,
    removal: Option<removal::Dialog>,
    remove_generation: u64,
    change: Option<removal::Change>,
    toast: Option<removal::Toast>,
    toast_wake: wake::Wake,
    import_toast: import_toast::ImportToast,
    /// When a close waiting on sort writes gives up and exits anyway.
    close_by: Option<Instant>,
    close_wake: wake::Wake,
    /// The window chose to exit, so late results only drop. Set as soon as
    /// the close is queued, since messages still run until the loop stops.
    exiting: bool,
    /// Ends the process if work still holds it open after the window closes.
    watchdog: exit_watchdog::Watchdog,
    /// The one window the app draws; events from any other id are dropped.
    pub(crate) main_window: Option<window::Id>,
    feature_notice: Option<(Saying, Instant)>,
    change_generation: u64,
    library_generation: u64,
    trash_generation: u64,
    /// What the periodic rescan compares its reads against.
    shown: rescan::Watch,
    /// True until the window reports losing focus, since some compositors
    /// never send focus events.
    focused: bool,
    trash_page: trash_page::Page,
    downloads_page: downloads_page::Page,
    checkups: HashMap<checkup::Scope, checkup::Results>,
    check_generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperationKind {
    Start,
    Stop,
}

pub(crate) struct Operation {
    name: String,
    kind: OperationKind,
    token: Option<Token>,
    cancelled: bool,
    status: Saying,
    /// Canceled once the winetricks install phase is over. Only a start has one.
    install_done: Option<Token>,
    /// True while winetricks is installing, which is when install.log can be read.
    installing: bool,
    after_hook: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    SearchChanged(String),
    /// A press on the card in this slot, which marks with Ctrl or Shift
    /// held.
    Press(slot::SlotId),
    /// A click, Enter, or Space on a section's header.
    ToggleSection(slot::SectionKey),
    /// A press on this game's card, on the copy the cursor is on or else
    /// its first.
    Select(String),
    /// Selects a card and opens its panel whatever keys are held, for
    /// Enter and other ways in that aren't a press on the card.
    OpenCard(String),
    /// Space's answer to whether a control has keyboard focus.
    SpaceFocus(bool),
    DoubleClick(String),
    ClosePanel,
    TargetPicked(String),
    Play,
    Stop,
    CleanUp,
    CancelStart,
    LaunchProgress(String, Saying),
    LaunchNote(String, Saying),
    InstallPhase(String, bool),
    StartFinished(String, Result<wineo_core::launch::StartOutcome, PanelError>),
    /// A start that failed because the environment's CrossOver isn't usable
    /// while the other one is.
    StartNeedsSwitch(String, PanelError),
    StopFinished(String, Result<Vec<Saying>, PanelError>),
    Install,
    Uninstall(String),
    SteamRequested(String, Result<Saying, PanelError>),
    /// A start of a game that isn't the one that was pressed any more, or
    /// what was confirmed about it isn't so.
    StartChanged(Box<pressed::Start>),
    StartWarning(start_warning::Event),
    ConfirmHookStop,
    CancelHookStop,
    AfterHookPhase(String, Token),
    OpenLog,
    CloseLog,
    LogChunk(u64, String),
    LogFinished(u64, Result<(), Saying>),
    LogAction(iced::widget::text_editor::Action),
    LogScrolled(scrollable::Viewport),
    /// A controller scrolled the log.
    LogStepped(logview::Reached),
    LogFollow,
    CopyLog,
    Hover(Option<slot::SlotId>),
    /// The pointer left this card.
    Unhover(slot::SlotId),
    /// The pointer moved onto this card's poster star, or off it.
    StarHover(slot::SlotId, bool),
    Refresh,
    /// The parts of a periodic rescan that differ from what is shown.
    Rescanned(Box<rescan::Scan>),
    SettingsTick,
    /// A key or mouse button press, which counts as focus while unfocused.
    Pressed,
    /// The mouse's Back button.
    MouseBack,
    Loaded(Result<Vec<Card>, Saying>),
    LibraryReloaded(u64, Result<Vec<Card>, Saying>),
    /// An explicit reload's cards with `library.toml`'s problem from the
    /// same read.
    LibraryRead(
        u64,
        Result<Vec<Card>, Saying>,
        Option<wineo_core::library::Problem>,
    ),
    /// `LibraryRead` with what's new in Steam from the same read.
    LibraryScanned(
        u64,
        Box<wineo_core::steam::Discovery>,
        Result<Vec<Card>, Saying>,
        Option<wineo_core::library::Problem>,
    ),
    /// An explicit reload's presets and `[details]`, which a rescan would
    /// bring too, before the rest of what it read.
    LibrarySaved(Box<rescan::Scan>, Box<Message>),
    /// A write of what a scan proposed for the Steam game record finished.
    SteamRecorded(Result<(), Saying>),
    /// The banner's Import, with the app ids it showed.
    NudgeImport(Vec<String>),
    /// The banner's Dismiss, with the app ids it showed.
    NudgeDismiss(Vec<String>),
    NudgeDismissed(Vec<String>, Result<(), Saying>),
    /// An auto-import pass finished.
    AutoImported(Result<wineo_core::steam_import::auto::Report, wineo_core::text::Message>),
    /// A retry of claims a pass couldn't take back finished, with the ids it
    /// got through.
    ClaimsReleased(Result<Vec<String>, Saying>),
    TrashReloaded(u64, sidebar::TrashBadge),
    Section(sidebar::Section),
    /// A sidebar row was clicked, as opposed to a keyboard shortcut.
    SectionClicked(sidebar::Section),
    Rebuild,
    CollapseTick(u64, Instant),
    /// The desktop's animation switch says to reduce motion. Only Linux's
    /// portal sends this.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    SystemMotion(bool),
    /// What macOS's numbered read of the switch gave.
    SystemMotionRead(u64, bool),
    TrashBadgeLoaded(sidebar::TrashBadge),
    ArtLoaded(ArtKey, bool, Result<image::Handle, Saying>),
    /// A tilt of the art, gray or not, warped off the UI thread.
    ArtWarped(ArtKey, bool, art_cache::Tilt, Option<image::Handle>),
    Scrolled(scrollable::Viewport),
    GridCardLocated(slot::SlotId, u64, grid_motion::CardBounds),
    /// The scrollbar fade deadline, tagged with the wakeup that scheduled it.
    ScrollIdle(u64),
    Window(window::Id, window::Event),
    /// The window's mode as read after a resize, and that resize's size.
    WindowMode(window::Id, window::Mode, iced::Size),
    ThemeChanged(iced::theme::Mode),
    PanelTick(u64, Instant),
    GridTick(u64, Instant),
    HoverTick(u64, Instant),
    PopTick(u64, Instant),
    DetailsTick(u64, Instant),
    Key(keyboard::Key, keyboard::Modifiers, iced::event::Status),
    /// A held key's repeat, which is a `Key` unless a flow drops it.
    KeyRepeat(keyboard::Key, keyboard::Modifiers, iced::event::Status),
    Modifiers(keyboard::Modifiers),
    KeyWithFocus(
        keyboard::Key,
        keyboard::Modifiers,
        iced::event::Status,
        bool,
    ),
    SearchFocusChanged(bool),
    OpenSettings,
    Settings(settings::Event),
    SteamGridDbKeyChangedAt(u64, bool),
    SteamGridDbKeyPresenceLoaded(u64, bool),
    OpenArt,
    ContextArt(String),
    ArtPage(String, u64, art_page::Event),
    SnapshotsEnvironment(String),
    Snapshots(snapshots_page::Event),
    CopyPortable(String),
    Portable(String, portable_page::Event),
    OpenTool(String, tools_page::Kind),
    Tool(String, tools_page::Kind, tools_page::Event),
    Add,
    CloneEnvironment(String),
    /// Updates a GOG game, or finishes its interrupted update.
    GogUpdate(String),
    GogChecked(
        HashMap<String, u64>,
        Result<Option<wineo_core::gog::update::Batch>, Saying>,
    ),
    /// One game checked again after an update changed it.
    GogRechecked(
        String,
        u64,
        Result<Option<Box<wineo_core::gog::update::Status>>, Saying>,
    ),
    /// Updates an Epic game, or finishes its interrupted work.
    EpicUpdate(String),
    EpicChecked(
        HashMap<String, u64>,
        Result<Option<wineo_core::epic::update::Batch>, Saying>,
    ),
    EpicRechecked(
        String,
        u64,
        Result<Option<Box<wineo_core::epic::update::Status>>, Saying>,
    ),
    /// The Version picker in a GOG game's panel.
    Version(version_picker::Event),
    Context(String),
    /// `Context` from the panel's Actions button, so closing returns focus there.
    PanelContext(String),
    /// The panel's Actions button, found for the open request with this
    /// number.
    ActionsUnder(u64, Option<iced::Rectangle>),
    /// Where the cursor was when an input that can open the action menu arrived.
    MenuAnchor(iced::Point),
    ForceStopDue,
    OverlayInput,
    ContextSettings(String),
    CloseMenu,
    Flow(u64, flow::Event),
    FlowReturned(u64, flow::Action, Result<Vec<Card>, Saying>),
    /// `FlowReturned` with what's new in Steam from the same read.
    FlowRead(
        u64,
        flow::Action,
        Box<wineo_core::steam::Discovery>,
        Result<Vec<Card>, Saying>,
    ),
    KeepWorking,
    CancelAndClose,
    ForceCloseWork,
    Remove(String),
    RemovePrefix(bool),
    RemoveSize(u64, Result<u64, Saying>),
    LeftoverReviewed(
        u64,
        Result<Arc<wineo_core::leftover::Review>, remove_work::RemoveError>,
    ),
    ConfirmRemove,
    CancelRemove,
    RemoveProgress(u64, wineo_core::trash::RemoveEvent),
    RemoveFinished(
        u64,
        Result<wineo_core::trash::Entry, remove_work::RemoveError>,
    ),
    RemoveFocus(iced::event::Status, bool, bool),
    Undo,
    UndoFinished(
        u64,
        Result<Vec<wineo_core::text::Message>, wineo_core::text::Message>,
    ),
    /// The toast or feature notice deadline, tagged with its wakeup.
    ToastTick(u64),
    /// A click on the toast that names the one game auto-import brought in.
    ImportToast,
    /// A key came up or a finger went down, by which time any focus move it
    /// caused has happened.
    FocusRecheck,
    ToastHover(bool),
    ToastFocus(bool, Instant),
    /// A focus answer for the toast with this serial.
    ToastAnswer(u64, bool, Instant),
    Trash(trash_page::Event),
    Downloads(downloads_page::Event),
    Checkup(checkup::Event),
    Sort(sort_control::Event),
    Filter(filter_control::Event),
    /// Favoriting and hiding a card.
    Mark(library_actions::Event),
    /// The panel's Progress row.
    Progress(panel_progress::Event),
    /// The panel's Notes block and the notes dialog.
    Notes(notes_dialog::Event),
    /// The panel's details of the game, and the view of its whole summary.
    GameDetails(panel_details::Event),
    Lookup(game_lookup::Event),
    Zoom(zoom::Event),
    /// The list header's column handles.
    Columns(column_resize::Event),
    Random(random_pick::Event),
    Layout(layout_switch::Event),
    Strip(coverflow::Event),
    /// The display's scale factor, asked for when the window opens.
    DisplayScale(f32),
    /// The toolbar's More button and menu.
    More(more_menu::Event),
    /// Search's icon and drop-down, once it collapses.
    Search(search_drop::Event),
    /// The action bar and its tag popup.
    Tags(action_bar::Event),
    /// The action bar's Progress button and menu.
    BulkProgress(bulk_progress::Event),
    /// The wait for `library.toml` writes on close is over, tagged with its
    /// wakeup.
    CloseWaitOver(u64),
    /// A click in the tray, or its host coming or going.
    Tray(tray::Event),
    /// What the light poll found running, when that changed, tagged with
    /// the poll's generation.
    TrayPolled(u64, BTreeSet<String>),
    /// An environment's last play time, read after the poll saw it stop.
    TrayPlayed(String, Option<jiff::Timestamp>),
    /// The app has launched, so the Dock can be installed.
    #[cfg(target_os = "macos")]
    DockInstall,
    /// A Dock click or row, or a quit AppKit asks about.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Dock(dock::Event),
    /// The exit's last step, with the Dock installed.
    Exit,
    /// Another launch for this root asked for the window.
    Show,
    /// What the controller reader saw.
    Pad(pad::PadEvent),
    /// What the GameCube adapter's reader saw.
    Adapter(pad::adapter::Report),
    /// A held direction's repeat is due, tagged with its wakeup.
    PadRepeat(u64),
    /// The key a pad press stands for, and whether a text field had focus
    /// when it was pressed.
    PadKey(keyboard::Key, keyboard::Modifiers, bool),
    /// Whether a text field has focus, for the hints, tagged with its check.
    PadTextFocus(u64, bool),
    /// Whether a text field has focus, asked before the controller moves onto
    /// the panel's buttons, tagged with its highlight.
    PadPanel(u64, bool),
    /// The panel's highlighted button is somewhere new in what scrolls,
    /// tagged with its highlight.
    PanelPlace(u64, (f32, f32)),
    /// The panel's highlighted button was pressed, by what, what it asked
    /// about then, and whether it's in view, tagged with its highlight.
    PanelPress(
        u64,
        panel_buttons::Presser,
        Option<panel_buttons::Asks>,
        bool,
    ),
    /// The focused row or button of what's over the panel, which the
    /// controller's confirm chooses.
    PadChose(panel_buttons::Cover, Option<iced::widget::Id>),
    /// A panel button may have asked for its second press long enough,
    /// tagged with its wakeup.
    SureOver(u64),
    /// The pointer moved or pressed, which hides the controller hints and
    /// ends the panel's highlight.
    PointerMoved,
    /// The pointer's button went down, or came up, while the panel has the
    /// controller's highlight.
    PointerClick(bool),
    /// A remap row's wait for a pad button may be over, tagged with its
    /// wakeup.
    CaptureTimeout(u64),
    /// What a lookup, by its generation, found about moving to the other
    /// CrossOver.
    SwitchOffered(u64, Option<runner_switch::Found>),
    /// The runner-not-found error's button.
    SwitchRunner,
    /// What moving to the other CrossOver did.
    RunnerSwitched(Result<runner_switch::Done, Saying>),
}

/// The capability list the app runs on. Tests stay on the Linux list on
/// any host, so a macOS run checks the same things, and inject the other.
pub(crate) fn host_capabilities() -> Capabilities {
    #[cfg(test)]
    return Capabilities::LINUX;
    #[cfg(not(test))]
    Capabilities::current()
}

impl App {
    fn boot(paths: Paths) -> (Self, Task<Message>) {
        Self::boot_on(paths, host_capabilities())
    }

    fn boot_on(paths: Paths, capabilities: Capabilities) -> (Self, Task<Message>) {
        let mut app = Self {
            paths,
            capabilities,
            palette: Palette::DARK,
            appearance: Appearance::default(),
            desktop: wineo_core::library::Desktop::default(),
            input: wineo_core::library::Input::default(),
            pads: pad::Pads::default(),
            pad_reading: false,
            pad_gate: app_pad::Gate::default(),
            #[cfg(test)]
            pad_clock: None,
            pad_hint: None,
            pad_text_focused: None,
            pad_text_asked: 0,
            panel_turns: 0,
            pad_wake: wake::Wake::default(),
            capture_wake: wake::Wake::default(),
            sure_wake: wake::Wake::default(),
            capture_pressed_off: None,
            pad_checking: false,
            on_panel: None,
            pad_acting: false,
            adapter: pad::adapter::Control::default(),
            tray: tray::Tray::default(),
            dock: dock::Dock::default(),
            instance: None,
            left: false,
            leaving: None,
            themes: Vec::new(),
            system_mode: iced::theme::Mode::Dark,
            system_mode_known: false,
            palette_from: (Appearance::default(), Vec::new(), iced::theme::Mode::Dark),
            search: String::new(),
            search_focused: false,
            cards: Vec::new(),
            query: order::Query::default(),
            zoom: wineo_core::library::ZOOM_DEFAULT,
            zooming: zoom::Zoom::default(),
            poster_only: false,
            layout: grid_motion::ViewLayout::Grid,
            list_widths: list_view::Widths::default(),
            column_drag: None,
            strip: coverflow::Strip::default(),
            strip_art_due: false,
            display_scale: 1.0,
            layout_thumb: panel_motion::PanelMotion::default(),
            filters: order::Filters::default(),
            modifiers: keyboard::Modifiers::empty(),
            group: wineo_core::library::GroupBy::default(),
            collapsed: BTreeSet::new(),
            order: order::Order::default(),
            sort_menu: false,
            group_menu: false,
            sort_opening: library_menu::Opening::default(),
            filter_menu: false,
            filter_menu_position: iced::Point::ORIGIN,
            filter_opening: library_menu::Opening::default(),
            random_pool: wineo_core::library::RandomPool::default(),
            random_menu: false,
            random_menu_position: iced::Point::ORIGIN,
            random_opening: library_menu::Opening::default(),
            more_menu: false,
            more_rows: toolbar_squeeze::Folds::default(),
            more_menu_position: iced::Point::ORIGIN,
            more_opening: library_menu::Opening::default(),
            toolbar_folds: toolbar_squeeze::Folds::default(),
            search_icon: false,
            search_open: false,
            tag_menu: false,
            tag_popup: action_bar::Popup::default(),
            tag_opening: library_menu::Opening::default(),
            tag_writes: bulk_tags::Writes::default(),
            bulk_progress_menu: false,
            bulk_progress_anchor: iced::Rectangle::default(),
            bulk_progress_opening: library_menu::Opening::default(),
            presets: presets::Presets::default(),
            filter_button: None,
            sort_menu_position: iced::Point::ORIGIN,
            view_writes: sort_control::Writes::default(),
            progress_menu: None,
            progress_writes: panel_progress::Writes::default(),
            notes: None,
            notes_generation: 0,
            game_details: panel_details::GameDetails::default(),
            lookup: game_lookup::Lookup::default(),
            facts: prefix_facts::Stored::default(),
            selected: None,
            cursor: None,
            marked: BTreeSet::new(),
            mark_range: multi_select::Range::default(),
            panel_open: false,
            panel_motion: panel_motion::PanelMotion::default(),
            grid_motion: grid_motion::GridMotion::default(),
            hover_fades: hover_fade::HoverFades::default(),
            star_pops: star_pop::StarPops::default(),
            details_fade: details_fade::DetailsFade::default(),
            places: Default::default(),
            collapse: collapse::Collapse::default(),
            motion: motion::Motion::default(),
            motion_reads: motion::Reads::default(),
            interface_size: wineo_core::library::INTERFACE_SIZE_MIN,
            font_wanted: None,
            font: fonts::BUILT_IN,
            font_draws_name: true,
            language_env: language::Env::default(),
            language: wineo_l10n::EN_US,
            grid_scroll_after_settle: None,
            target: None,
            card_click_target: None,
            hovered: None,
            star_hovered: None,
            images: art_cache::ArtCache::default(),
            loading: HashSet::new(),
            visible_art: HashSet::new(),
            visible_tilts: HashSet::new(),
            warping: HashSet::new(),
            warp_arrived: HashMap::new(),
            decodes: Arc::new(tokio::sync::Semaphore::new(MAX_DECODES)),
            thumbnails: Arc::new(Mutex::new(art_picker::ThumbnailCache::default())),
            failed_images: HashSet::new(),
            current_art: HashMap::new(),
            error: None,
            library_problem: None,
            steam_record: app_library::SteamRecordWrites::default(),
            steam_nudge: steam_nudge::Nudge::default(),
            steam_auto: steam_auto::AutoImport::default(),
            refreshing: true,
            loaded: false,
            viewport_width: 1200.0 - sidebar::WIDTH,
            viewport_height: 750.0,
            scroll_offset: 0.0,
            scroll_visible_until: None,
            scroll_wake: wake::Wake::default(),
            resize_wait: None,
            operation: None,
            runner_switch: runner_switch::Switch::default(),
            steam_request: None,
            panel_error: None,
            start_warning: start_warning::StartWarning::default(),
            number_writes: 0,
            hook_stop_confirm: None,
            hook_stop_identity: None,
            force_stop_at: None,
            panel_note: None,
            log_view: false,
            log_error: None,
            checkup_log_scope: None,
            log_buffer: LogBuffer::default(),
            log_token: None,
            log_generation: 0,
            log_install: false,
            settings: None,
            settings_generation: 0,
            steamgriddb_sequence: 1,
            steamgriddb_completed_sequence: 0,
            steamgriddb_availability_sequence: 0,
            steamgriddb_available: false,
            steamgriddb_key_changed: false,
            steamgriddb_input_session_sequence: 0,
            steamgriddb_pending: HashSet::new(),
            steamgriddb_late_result: None,
            steam_key_work: settings::SteamKeyWork::default(),
            gog_work: settings::GogWork::default(),
            epic_work: settings::EpicWork::default(),
            gog_updates: gog_library::GogState::default(),
            epic_updates: epic_library::EpicState::default(),
            epic_calls: epic_library::Calls::default(),
            version: None,
            version_generation: 0,
            art_page: None,
            art_pages: HashMap::new(),
            pending_art_writes: HashSet::new(),
            pending_art_cancels: HashMap::new(),
            art_generation: 0,
            snapshots_page: None,
            portable_page: None,
            portable_pages: HashMap::new(),
            tool_page: None,
            tool_pages: HashMap::new(),
            tool_prefixes: HashMap::new(),
            section: sidebar::Section::Library,
            pending_section: None,
            pending_checkup_environment: None,
            trash_badge: sidebar::TrashBadge::default(),
            trash_refreshing: true,
            flow: None,
            flow_generation: 0,
            action_menu: None,
            action_menu_from_panel: false,
            action_opening: library_menu::Opening::default(),
            menu_anchor: iced::Point::ORIGIN,
            action_menu_position: iced::Point::ORIGIN,
            window_size: iced::Size::new(1200.0, 800.0),
            windowed_size: iced::Size::new(1200.0, 800.0),
            fullscreen: fullscreen::Owner::Nobody,
            coverflow_fullscreen: false,
            advanced_settings: false,
            advanced_settings_error: None,
            close_prompt: false,
            close_notes: false,
            quit_after_notes: false,
            flow_held_key: None,
            close_quietly: false,
            closing: false,
            removal: None,
            remove_generation: 0,
            change: None,
            toast: None,
            toast_wake: wake::Wake::default(),
            import_toast: import_toast::ImportToast::default(),
            close_by: None,
            close_wake: wake::Wake::default(),
            exiting: false,
            watchdog: exit_watchdog::Watchdog::default(),
            main_window: None,
            feature_notice: None,
            change_generation: 0,
            library_generation: 0,
            trash_generation: 0,
            shown: rescan::Watch::default(),
            focused: true,
            trash_page: trash_page::Page::default(),
            downloads_page: downloads_page::Page::default(),
            checkups: HashMap::new(),
            check_generation: 0,
        };
        app.shown.set_capabilities(capabilities);
        // Read once, here, so the first cards already show in the saved
        // order. A read takes no lock and never writes.
        let saved = wineo_core::library::load(&app.paths);
        let presets = presets::List::of(&saved);
        // Until the system mode arrives, the saved dark theme shows, as
        // Midnight did before themes.
        app.appearance = saved.appearance;
        app.desktop = saved.desktop;
        app.lookup = game_lookup::Lookup::new(saved.details);
        app.shown.show_lookup(saved.details);
        app.input = saved.input.clone();
        app.sync_input();
        app.themes = theme::customs(&wineo_core::themes::list(&app.paths));
        app.sync_palette();
        // `run` reads the system's switch once the app is built.
        let _ = app.sync_motion();
        app.sync_interface_size();
        app.sync_font();
        // Once, before the first frame, so nothing shows in a language it
        // then leaves.
        language::register();
        app.language_env = language::Env::read();
        app.sync_language();
        // The window opens the same size on screen at any interface size,
        // and these hold until its first size arrives.
        let launch = app_window::launch_size(app.interface_size);
        app.window_size = launch;
        app.windowed_size = launch;
        app.viewport_width = launch.width - sidebar::WIDTH;
        app.viewport_height = launch.height - 50.0;
        app.zoom = saved.view.zoom;
        app.poster_only = saved.view.poster_only;
        app.random_pool = saved.view.random;
        app.layout = saved.view.layout;
        app.coverflow_fullscreen = saved.view.coverflow_fullscreen;
        app.advanced_settings = saved.view.advanced_settings;
        app.fullscreen = app.fullscreen_at_start();
        app.group = saved.view.group;
        app.list_widths = list_view::Widths::saved(&saved.view.list_columns);
        app.layout_thumb.snap_to(layout_switch::stop(app.layout));
        app.query = saved.view.into();
        // The banner shows from the first frame, before the cards arrive.
        app.problem_read(saved.problem);
        app.presets_read(presets);
        app.reorder();
        let load = app.reload_library();
        let badge = app.reload_badge();
        let cache = app.paths.art_cache_dir();
        let prune = Task::future(async move {
            let _ = tokio::task::spawn_blocking(move || artwork::prune(&cache)).await;
        })
        .discard();
        let key_presence = settings::key_presence_task(app.paths.clone(), app.steamgriddb_sequence);
        let store_checks = app.store_checks();
        let (main_window, open) =
            open_main_window(launch, app.interface_size, app.fullscreen.is_set());
        app.main_window = Some(main_window);
        (
            app,
            // Batched, not chained, so the window doesn't wait on the GOG
            // check.
            Task::batch([
                open,
                load,
                badge,
                prune,
                key_presence,
                store_checks,
                iced::system::theme().map(Message::ThemeChanged),
            ]),
        )
    }
    /// Whether this platform can do `feature`, by the list read at start.
    pub(crate) fn can(&self, feature: Feature) -> bool {
        self.capabilities.has(feature)
    }

    /// The GOG and Epic update checks at start, each only where the
    /// platform has its store.
    fn store_checks(&mut self) -> Task<Message> {
        let gog = if self.can(Feature::Gog) {
            gog_library::check_task(self.paths.clone(), self.gog_updates.asked_all())
        } else {
            Task::none()
        };
        let epic = if self.can(Feature::Epic) {
            epic_library::check_task(
                self.paths.clone(),
                self.epic_updates.asked_all(),
                &self.epic_calls,
            )
        } else {
            Task::none()
        };
        Task::batch([gog, epic])
    }

    fn theme(&self) -> Theme {
        self.palette.theme()
    }

    fn title(&self, window: window::Id) -> String {
        if self.main_window == Some(window) {
            "wineo".to_owned()
        } else {
            String::new()
        }
    }

    fn window_view(&self, window: window::Id) -> Element<'_, Message> {
        if self.main_window == Some(window) {
            self.view()
        } else {
            iced::widget::space().into()
        }
    }

    /// Resolves the palette from the Appearance tab's draft while the global
    /// Settings page is open, which previews its edits, and from the saved
    /// appearance otherwise.
    fn sync_palette(&mut self) {
        if let Some(page) = &mut self.settings {
            page.system_mode = self.system_mode;
        }
        if let Some(form) = self.settings.as_ref().and_then(|page| page.appearance()) {
            if self.appearance != form.loaded {
                self.appearance = form.loaded.clone();
            }
            if self.themes != form.loaded_themes {
                self.themes = form.loaded_themes.clone();
            }
        }
        let (shown, themes) = self
            .settings
            .as_ref()
            .and_then(|page| page.appearance())
            .map_or((&self.appearance, &self.themes), |form| {
                (&form.draft, &form.themes)
            });
        let from = &self.palette_from;
        if from.0 != *shown || from.1 != *themes || from.2 != self.system_mode {
            self.palette = theme::resolve(shown, self.system_mode, themes);
            self.palette_from = (shown.clone(), themes.clone(), self.system_mode);
        }
    }

    /// Follows the Appearance draft like `sync_palette`, so the Motion
    /// dropdown previews at once. Returns whether the setting came to follow
    /// the system.
    fn sync_motion(&mut self) -> bool {
        let before = self.motion.setting;
        self.motion.setting = self
            .settings
            .as_ref()
            .and_then(|page| page.appearance())
            .map_or(self.appearance.motion, |form| form.draft.motion);
        self.grid_motion.set_reduced(self.motion.reduced());
        self.motion.setting != before && self.motion.setting == wineo_core::library::Motion::System
    }

    /// Asks macOS for its switch, if the setting in effect follows it.
    fn read_system_motion(&mut self) -> Task<Message> {
        self.motion_reads.start(self.motion.setting)
    }

    /// Follows the Appearance draft like `sync_palette`, so a font previews at
    /// once and discarding the draft puts the saved one back. A family that
    /// isn't installed falls back to the bundle and stays in the file.
    fn sync_font(&mut self) {
        let wanted = self
            .settings
            .as_ref()
            .and_then(|page| page.appearance())
            .map_or(&self.appearance.font, |form| &form.draft.font);
        // Resolving looks through every installed face, so only a new name
        // pays for it.
        if *wanted != self.font_wanted {
            self.font_wanted.clone_from(wanted);
            let family = fonts::resolve(self.font_wanted.as_deref());
            if family != self.font {
                fonts::remap(family);
                self.font = family;
                self.font_draws_name = fonts::can_draw_own_name(family);
            }
        }
        if let Some(form) = self
            .settings
            .as_mut()
            .and_then(|page| page.appearance_mut())
        {
            form.font_in_use = self.font;
            form.font_in_use_draws_name = self.font_draws_name;
        }
    }

    /// Follows the Appearance draft like `sync_font`, so a language previews
    /// at once and discarding the draft puts the saved one back. The draft
    /// resolves as the saved setting does at boot, so one this version
    /// doesn't ship falls through to the system's.
    pub(crate) fn sync_language(&mut self) {
        let shown = self
            .settings
            .as_ref()
            .and_then(|page| page.appearance())
            .map_or(&self.appearance, |form| &form.draft);
        let env = &self.language_env;
        let language = boot_language(|name| env.lookup(name), shown);
        if language != self.language {
            self.language = language;
            language::switch(language);
            // Sources and filter values sort by their shown names.
            self.reorder();
            // Cards change height with their words, so the next spring
            // starts from the new slots rather than jumping from the old.
            self.snap_grid();
            if let Some(page) = &mut self.snapshots_page {
                page.reword();
            }
            self.update_settings_work_refusal();
        }
        let overridden = self.language_env.overrides();
        if let Some(form) = self
            .settings
            .as_mut()
            .and_then(|page| page.appearance_mut())
        {
            form.language_overridden = overridden;
            form.language_unchecked = self.language.is_unchecked();
        }
    }

    /// Follows the Appearance draft like `sync_palette`. Returns whether the
    /// size changed.
    fn sync_interface_size(&mut self) -> bool {
        let size = self
            .settings
            .as_ref()
            .and_then(|page| page.appearance())
            .map_or(self.appearance.interface_size, |form| {
                form.draft.interface_size
            });
        let changed = self.interface_size != size;
        self.interface_size = size;
        changed
    }

    fn management_busy(&self) -> bool {
        self.filesystem_busy()
            || self.change.is_some()
            || self.art_busy()
            || self.flow.as_ref().is_some_and(flow::Page::busy)
            || self.settings.as_ref().is_some_and(|page| page.saving)
            || self.runner_switch_running()
    }

    // Only tests ask now: spinners animate themselves while drawn.
    #[cfg(test)]
    fn spinning(&self) -> bool {
        self.filesystem_busy()
            || self.tools_busy()
            || self.operation.is_some()
            || self.steam_request.is_some()
            || self.art_busy()
            || self.checkups.values().any(|results| results.checking)
            || self.change.is_some()
            || (self.section == sidebar::Section::Trash && self.trash_page.reviewing)
            || self
                .settings
                .as_ref()
                .is_some_and(|page| page.saving || page.key_busy())
            || self.flow.as_ref().is_some_and(flow::Page::spinning)
    }

    fn set_steamgriddb_availability(&mut self, sequence: u64, available: bool) -> Task<Message> {
        if sequence <= self.steamgriddb_availability_sequence {
            return Task::none();
        }
        self.steamgriddb_availability_sequence = sequence;
        self.steamgriddb_sequence = self.steamgriddb_sequence.max(sequence);
        let key_changed = std::mem::take(&mut self.steamgriddb_key_changed);
        let appeared = available && !self.steamgriddb_available;
        self.steamgriddb_available = available;
        if !appeared && !(available && key_changed) {
            return Task::none();
        }
        // Only the page on screen looks its game up, since each lookup reads
        // the key. A closed one does when it opens again.
        let Some(name) = self.art_page.clone() else {
            return Task::none();
        };
        let Some(page) = self.art_pages.get_mut(&name) else {
            return Task::none();
        };
        let generation = page.generation;
        let mut lookup = page.key_ready(&self.paths, true);
        if appeared {
            lookup = Task::batch([lookup, page.lookup_game(&self.paths, true)]);
        }
        lookup.map(move |event| Message::ArtPage(name.clone(), generation, event))
    }

    fn subscription(&self) -> Subscription<Message> {
        let panel_motion = if !self.panel_hidden() && self.panel_motion.active() {
            let generation = self.panel_motion.generation();
            window::frames()
                .with(generation)
                .map(|(generation, now)| Message::PanelTick(generation, now))
        } else {
            Subscription::none()
        };
        let grid_motion = if self.panel_hidden() {
            Subscription::none()
        } else {
            self.grid_motion.subscription()
        };
        let layout_thumb = if self.layout_thumb.active() {
            window::frames()
                .with(self.layout_thumb.generation())
                .map(|(generation, now)| {
                    Message::Layout(layout_switch::Event::Tick(generation, now))
                })
        } else {
            Subscription::none()
        };
        let zoom = if self.panel_hidden() {
            Subscription::none()
        } else {
            self.zooming.subscription()
        };
        // Frames only while the strip shows and moves or fades.
        let strip = if self.layout == grid_motion::ViewLayout::Coverflow && !self.panel_hidden() {
            self.strip.subscription()
        } else {
            Subscription::none()
        };
        let collapse = if !self.panel_hidden() && self.collapse.animating() {
            window::frames()
                .with(self.collapse.generation())
                .map(|(generation, now)| Message::CollapseTick(generation, now))
        } else {
            Subscription::none()
        };
        // Paused while unfocused; focus coming back reloads at once.
        let rescan = if self.focused {
            Subscription::run_with(
                rescan::Rescan {
                    paths: self.paths.clone(),
                    watch: self.shown.clone(),
                    trash_page: self.section == sidebar::Section::Trash,
                    art_page: self.art_page.clone(),
                },
                rescan::stream,
            )
        } else {
            Subscription::none()
        };
        // The settings page compares its own disk copy, and the tick also
        // keeps its busy refusal current, so it keeps a plain timer.
        let settings_tick = if self.focused && self.settings.is_some() {
            iced::time::every(rescan::INTERVAL).map(|_| Message::SettingsTick)
        } else {
            Subscription::none()
        };
        // The tray stops as a close becomes final, with the bus name.
        let tray_on = self.tray.service && self.desktop.tray && !self.closing && !self.exiting;
        let tray = if tray_on {
            Subscription::run_with(
                tray::Service {
                    menu: self.tray.menu.subscribe(),
                    running: self.tray.running.clone(),
                },
                tray::service,
            )
        } else {
            Subscription::none()
        };
        // The tray's Stop rows need what runs while the rescan is paused,
        // and the Dock's Play rows and a hidden window's return need what
        // stopped.
        let tray_poll = if self.light_poll_runs() {
            Subscription::run_with(
                tray::Poll {
                    paths: self.paths.clone(),
                    generation: self.tray.poll_generation,
                },
                tray::poll,
            )
        } else {
            Subscription::none()
        };
        let shows = match &self.instance {
            Some(instance) if !self.closing && !self.exiting => {
                Subscription::run_with(instance.shows(), instance::shows)
            }
            _ => Subscription::none(),
        };
        let dock = if self.dock_listens() {
            dock::subscription()
        } else {
            Subscription::none()
        };
        Subscription::batch([
            rescan,
            self.lookup_subscription(),
            settings_tick,
            self.start_warning_watch(),
            tray,
            tray_poll,
            dock,
            shows,
            iced::system::theme_changes().map(Message::ThemeChanged),
            motion::subscription(),
            iced::event::listen_with(|event, _, window| window_or_press(event, window)),
            iced::event::listen_with(|event, status, _| event_message(event, status)),
            panel_motion,
            grid_motion,
            self.hover_fades.subscription(),
            self.star_pops.subscription(),
            self.details_fade.subscription(),
            zoom,
            collapse,
            strip,
            layout_thumb,
            if self.pad_reading {
                pad::reader::subscription()
            } else {
                Subscription::none()
            },
            if self.adapter_subscribed() {
                pad::adapter::usb::subscription(self.adapter.link())
            } else {
                Subscription::none()
            },
            // Only the hints and the panel's highlight end with the pointer.
            if self.pointer_listened() {
                iced::event::listen_with(|event, _, _| pointer_used(&event))
            } else {
                Subscription::none()
            },
            if self.on_panel.is_some() {
                iced::event::listen_with(|event, _, _| pointer_clicked(&event))
            } else {
                Subscription::none()
            },
            // Only a toast has focus to recheck.
            if self.toast.is_some() {
                iced::event::listen_with(|event, _, _| focus_input(event))
            } else {
                Subscription::none()
            },
        ])
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        let poll_focus = self.toast_focus_may_have_changed(&message);
        let screen = self.screen_key();
        let details = self.details_request();
        let prompt_was_up = self.prompt_showing();
        let shows = self.dock.shows;
        let task = self.update_message(message);
        self.settle_switch();
        let prompt = self.show_raised_prompt(prompt_was_up || self.dock.shows != shows);
        // One place for every path that changes the theme: an Appearance
        // edit, a save, Revert, leaving Settings, or the system's mode.
        self.sync_palette();
        let motion = if self.sync_motion() {
            self.read_system_motion()
        } else {
            Task::none()
        };
        // A window that closed took its file panel along, so a page opened in
        // the next one can ask again.
        if self.main_window.is_none() {
            picker::forget();
        }
        let rescaled = self.sync_interface_size();
        self.sync_font();
        self.sync_language();
        self.sync_desktop();
        self.sync_input();
        self.sync_tool_starts();
        self.sync_adapter();
        let fullscreen = self.sync_coverflow_fullscreen();
        if self.tray.service && self.desktop.tray {
            self.sync_tray_menu();
        }
        self.sync_dock();
        // One place for every path that changes the selection.
        self.sync_cursor();
        let strip = self.sync_strip();
        // After the strip, which fades from the middle it had.
        let held = self.sync_held();
        // One place for every path that changes the hover or selection.
        self.sync_hover_fades();
        self.sync_star_pops();
        self.details_fade.sync(self.details_full());
        // One rule for every way a screen opens: see `prefix_facts`.
        if self.screen_key() != screen {
            self.refresh_facts();
        }
        self.settle_toast();
        self.settle_import_toast(Instant::now());
        // Leaving the Library or opening anything over it closes the menu,
        // so it doesn't come back on its own later.
        if self.sort_menu && !self.sort_menu_shown() {
            self.sort_menu = false;
        }
        // The submenu only ever shows with its menu.
        if self.group_menu && !self.sort_menu {
            self.group_menu = false;
        }
        if self.filter_menu && !self.filter_menu_shown() {
            self.filter_menu = false;
        }
        if self.random_menu && !self.random_menu_shown() {
            self.random_menu = false;
        }
        if self.more_menu && !self.more_menu_shown() {
            self.more_menu = false;
        }
        if self.search_open && !self.search_dropdown_shown() {
            self.search_open = false;
        }
        if self.tag_menu && !self.tag_menu_shown() {
            self.tag_menu = false;
        }
        if self.bulk_progress_menu && !self.bulk_progress_menu_shown() {
            self.bulk_progress_menu = false;
        }
        if self.progress_menu.is_some() && !self.progress_menu_shown() {
            self.progress_menu = None;
        }
        // Whichever way a close got here, once only `library.toml` writes
        // are left they get a bounded wait.
        if self.closing
            && !self.exiting
            && self.close_by.is_none()
            && !self.foreground_busy()
            && self.quiet_work_pending()
        {
            self.close_by = Some(Instant::now() + app_window::SORT_SAVE_WAIT);
        }
        let details = self.sync_game_details(details.as_ref());
        let panel_buttons = self.sync_panel_buttons();
        let lookup = self.sync_lookup();
        let focus = if poll_focus {
            self.poll_toast_focus()
        } else {
            Task::none()
        };
        // Armed after every update so each deadline change is seen.
        let wakes = Task::batch([
            self.scroll_wake
                .arm(self.scroll_visible_until, Message::ScrollIdle),
            self.toast_wake
                .arm(self.next_toast_deadline(), Message::ToastTick),
            self.close_wake.arm(self.close_by, Message::CloseWaitOver),
            self.pad_wake
                .arm(self.pads.repeat_due(), Message::PadRepeat),
            self.capture_wake
                .arm(self.capture_until(), Message::CaptureTimeout),
            self.sure_wake.arm(self.sure_until(), Message::SureOver),
        ]);
        let rescaled = if rescaled {
            self.refresh_window_size()
        } else {
            Task::none()
        };
        Task::batch([
            task,
            prompt,
            strip,
            held,
            details,
            panel_buttons,
            lookup,
            focus,
            wakes,
            rescaled,
            fullscreen,
            motion,
        ])
    }

    fn update_message(&mut self, message: Message) -> Task<Message> {
        let panel_was_open = self.panel_open;
        if self
            .feature_notice
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            self.feature_notice = None;
        }
        self.import_toast.expire(Instant::now());
        // The mouse's Back does what an Escape no widget took does, and only
        // Settings asks which it was.
        let mouse_back = matches!(message, Message::MouseBack);
        let message = if mouse_back {
            app_pad::back_message()
        } else {
            message
        };
        if let Some(task) = self.panel_key(&message, mouse_back) {
            return task;
        }
        let Some(message) = self.unrepeated(message) else {
            return Task::none();
        };
        if self.message_blocked(&message) {
            return Task::none();
        }
        let task = match self.route(message, mouse_back) {
            ControlFlow::Break(task) => task,
            ControlFlow::Continue(task) => self.settle_panel(panel_was_open, task),
        };
        // Only a task can move the focus to something behind the question.
        if self.start_warning.is_open() && task.units() > 0 {
            task.chain(self.hold_start_warning_focus())
        } else {
            task
        }
    }

    /// Messages ignored while an overlay or the card collapse owns the input.
    fn message_blocked(&self, message: &Message) -> bool {
        if self.start_warning.is_open() && start_warning::is_behind(message) {
            return true;
        }
        if self.input_covered()
            && (matches!(
                message,
                Message::SearchChanged(_)
                    | Message::Press(_)
                    | Message::ToggleSection(_)
                    | Message::Select(_)
                    | Message::OpenCard(_)
                    | Message::SpaceFocus(_)
                    | Message::ImportToast
                    | Message::DoubleClick(_)
                    | Message::ClosePanel
                    | Message::TargetPicked(_)
                    | Message::Play
                    | Message::Install
                    | Message::Uninstall(_)
                    | Message::Stop
                    | Message::CleanUp
                    | Message::SwitchRunner
                    | Message::CancelStart
                    | Message::OpenLog
                    | Message::CloseLog
                    | Message::Context(_)
                    | Message::PanelContext(_)
                    | Message::ContextSettings(_)
                    | Message::ContextArt(_)
                    | Message::OpenSettings
                    | Message::OpenArt
                    | Message::KeyWithFocus(..)
                    | Message::Scrolled(_)
                    | Message::Hover(_)
                    | Message::Unhover(_)
                    | Message::StarHover(..)
                    | Message::Add
                    | Message::NudgeImport(_)
                    | Message::NudgeDismiss(_)
                    | Message::CloneEnvironment(_)
                    | Message::GogUpdate(_)
                    | Message::EpicUpdate(_)
                    | Message::Checkup(
                        checkup::Event::Fix(_)
                            | checkup::Event::Check(_)
                            | checkup::Event::OpenInstallLog(_)
                            | checkup::Event::Environment(_)
                    )
            ) || matches!(message, Message::Version(event) if event.is_input())
                || matches!(message, Message::Sort(event) if event.is_input())
                || matches!(message, Message::Filter(event) if event.is_input())
                || matches!(message, Message::Mark(event) if event.is_input())
                || matches!(message, Message::Progress(event) if event.is_input())
                || matches!(message, Message::Notes(event) if event.is_input())
                || matches!(message, Message::GameDetails(event) if event.is_input())
                || matches!(message, Message::Lookup(event) if event.is_input())
                || matches!(message, Message::Random(event) if event.is_input())
                || matches!(message, Message::Layout(event) if event.is_input())
                || matches!(message, Message::Strip(event) if event.is_input())
                || matches!(message, Message::More(event) if event.is_input())
                || matches!(message, Message::Search(event) if event.is_input())
                || matches!(message, Message::Tags(event) if event.is_input())
                || matches!(message, Message::BulkProgress(event) if event.is_input())
                || matches!(message, Message::Zoom(event) if event.is_input())
                || matches!(message, Message::Columns(event) if event.is_input()))
        {
            return true;
        }
        // The sidebar shortcuts and Undo are taken before any key handler,
        // so they're stopped here.
        if self.library_menu_shown()
            && matches!(
                message,
                Message::Section(_) | Message::SectionClicked(_) | Message::Undo | Message::Add
            )
        {
            return true;
        }
        if !self.collapse.idle()
            && (matches!(
                message,
                Message::Press(_)
                    | Message::ToggleSection(_)
                    | Message::Select(_)
                    | Message::OpenCard(_)
                    | Message::SpaceFocus(_)
                    | Message::DoubleClick(_)
                    | Message::Context(_)
                    | Message::PanelContext(_)
                    | Message::ImportToast
            ) || matches!(&message, Message::Random(event) if event.is_input()))
        {
            return true;
        }
        false
    }

    /// A flow, dialog, or page is over the window and takes its input.
    pub(crate) fn input_covered(&self) -> bool {
        self.flow.is_some()
            || self.close_prompt
            || self.removal.is_some()
            || self.trash_confirm_open()
            || self.downloads_confirm_open()
            || self.question_open()
            || self.art_page.is_some()
            || self.tool_page.is_some()
            || self.portable_page.is_some()
            || self.panel_view_open()
    }

    /// Routes one message to its handler. `Break` skips the bookkeeping
    /// `update_message` does after a handler that ran to the end.
    fn route(&mut self, message: Message, mouse_back: bool) -> Early {
        ControlFlow::Continue(match message {
            Message::SnapshotsEnvironment(name) => self.open_snapshots(Some(name)),
            Message::Snapshots(event) => self.snapshots_update(event),
            Message::CopyPortable(name) => self.open_portable(name),
            Message::Portable(name, event) => self.portable_update(name, event),
            Message::OpenTool(name, kind) => self.open_tool(name, kind),
            Message::Tool(name, kind, event) => self.tool_update(name, kind, event),
            Message::Checkup(event) => checkup::update(self, event),
            Message::Version(event) => version_picker::update(self, event),
            Message::Trash(event) => trash_page::update(self, event),
            Message::Downloads(event) => downloads_page::update(self, event),
            Message::Sort(event) => sort_control::update(self, event),
            Message::Filter(event) => filter_control::update(self, event),
            Message::Mark(event) => library_actions::update(self, event),
            Message::Progress(event) => panel_progress::update(self, event),
            Message::Notes(event) => notes_dialog::update(self, event),
            Message::GameDetails(event) => panel_details::update(self, event),
            Message::Lookup(event) => game_lookup::update(self, event),
            Message::StartWarning(event) => start_warning::update(self, event),
            Message::Zoom(event) => zoom::update(self, event),
            Message::Columns(event) => column_resize::update(self, event),
            Message::Random(event) => random_pick::update(self, event),
            Message::Layout(event) => layout_switch::update(self, event),
            Message::Strip(event) => coverflow::update(self, event),
            Message::DisplayScale(scale) => {
                self.display_scale = scale;
                self.load_visible_art()
            }
            Message::More(event) => more_menu::update(self, event),
            Message::Search(event) => search_drop::update(self, event),
            Message::Tags(event) => action_bar::update(self, event),
            Message::BulkProgress(event) => bulk_progress::update(self, event),
            message @ (Message::Remove(_)
            | Message::RemovePrefix(_)
            | Message::RemoveSize(..)
            | Message::LeftoverReviewed(..)
            | Message::ConfirmRemove
            | Message::CancelRemove
            | Message::RemoveProgress(..)
            | Message::RemoveFinished(..)
            | Message::RemoveFocus(..)
            | Message::Undo
            | Message::UndoFinished(..)
            | Message::ToastHover(_)
            | Message::ToastTick(_)
            | Message::ToastFocus(..)
            | Message::ToastAnswer(..)) => removal::update(self, message),
            Message::SearchChanged(search) => self.search_changed(search),
            Message::Press(slot) => self.card_pressed(slot.name().to_owned(), Some(slot)),
            Message::ToggleSection(key) => self.toggle_section(key),
            Message::Select(name) => self.card_pressed(name, None),
            Message::OpenCard(name) => self.select_card(name),
            Message::SpaceFocus(focused) => {
                self.space_answered(focused);
                Task::none()
            }
            Message::ImportToast => self.import_toast_clicked(),
            Message::DoubleClick(name) => self.double_click_card(name),
            // A card hiding the panel leaves it open for the next game.
            Message::ClosePanel if self.panel_hidden_by_card() => Task::none(),
            Message::ClosePanel => {
                self.leave_panel_buttons();
                self.close_panel();
                Task::none()
            }
            Message::TargetPicked(target) => {
                self.target = Some(target);
                self.load_panel_art()
            }
            Message::Play => self.start_selected(),
            Message::Install => self.install_selected(),
            Message::Uninstall(name) => self.uninstall(name),
            Message::SteamRequested(name, result) => self.steam_requested(name, result),
            Message::Stop | Message::CleanUp => self.stop_selected(),
            Message::ConfirmHookStop => self.confirm_hook_stop(),
            Message::CancelHookStop => {
                self.hook_stop_confirm = None;
                self.hook_stop_identity = None;
                Task::none()
            }
            Message::AfterHookPhase(name, token) => self.after_hook_phase(name, token),
            Message::CancelStart => self.cancel_start(),
            Message::LaunchProgress(name, status) => self.launch_progress(name, status),
            Message::InstallPhase(name, installing) => self.install_phase(name, installing),
            Message::LaunchNote(name, note) => {
                // A start clears the note, so these pile up for one launch only.
                if self.selected.as_deref() == Some(&name) {
                    self.panel_note = Some(match self.panel_note.take() {
                        Some(earlier) => Saying::lines(vec![earlier, note]),
                        None => note,
                    });
                }
                Task::none()
            }
            Message::StartFinished(name, result) => self.start_finished(name, result),
            Message::StartChanged(start) => self.start_changed(&start),
            Message::StartNeedsSwitch(name, error) => self.start_needs_switch(name, error),
            Message::SwitchOffered(generation, found) => {
                self.switch_offered(generation, found);
                Task::none()
            }
            Message::SwitchRunner => self.switch_runner(),
            Message::RunnerSwitched(result) => self.runner_switched(result),
            Message::StopFinished(name, result) => self.stop_finished(name, result),
            Message::OpenLog => self.open_log(),
            Message::CloseLog => {
                self.close_log();
                Task::none()
            }
            Message::LogChunk(generation, chunk) => Self::follow_if(
                self.log_view && self.log_generation == generation && self.log_buffer.push(&chunk),
            ),
            Message::LogFinished(generation, result) => {
                if self.log_view
                    && self.log_generation == generation
                    && let Err(error) = result
                {
                    self.log_error = Some(error);
                }
                Task::none()
            }
            Message::LogAction(action) => {
                Self::follow_if(self.log_view && self.log_buffer.act(action))
            }
            Message::LogScrolled(viewport) => {
                Self::follow_if(self.log_view && self.log_buffer.scrolled(viewport.into()))
            }
            Message::LogStepped(reached) => {
                Self::follow_if(self.log_view && self.log_buffer.scrolled(reached))
            }
            Message::LogFollow => Self::follow_if(self.log_buffer.follow()),
            Message::CopyLog => iced::clipboard::write(self.log_buffer.copy()),
            Message::Hover(name) => {
                self.hovered = name;
                Task::none()
            }
            // Cards hear a pointer move last to first, so a jump from one
            // card straight onto a later one can leave the first after
            // entering the second.
            Message::Unhover(name) => {
                if self.hovered.as_ref() == Some(&name) {
                    self.hovered = None;
                }
                Task::none()
            }
            Message::StarHover(name, true) => {
                self.star_hovered = Some(name);
                Task::none()
            }
            // Cards hear a pointer move last to first, so a quick sweep
            // from one star onto a later one can leave the first after
            // entering the second.
            Message::StarHover(name, false) => {
                if self.star_hovered.as_ref() == Some(&name) {
                    self.star_hovered = None;
                }
                Task::none()
            }
            Message::Refresh => self.refresh(),
            // One already on its way when the focus went. The reload on focus
            // finds it all again.
            Message::Rescanned(_) if !self.focused => Task::none(),
            Message::Rescanned(scan) => self.rescanned(*scan),
            Message::SettingsTick => self.settings_tick(),
            Message::Window(window, _) if self.main_window != Some(window) => Task::none(),
            // A closed window's last presses still arrive.
            Message::Pressed if self.main_window.is_none() => Task::none(),
            Message::Pressed | Message::Window(_, window::Event::Focused) => {
                if matches!(message, Message::Pressed) {
                    self.pad_gate.press(self.pad_now());
                    self.pad_hint = None;
                    self.press_ends_capture();
                } else {
                    self.pad_gate.focus();
                }
                if self.focused {
                    Task::none()
                } else {
                    self.focused = true;
                    let refresh = self.update(Message::Refresh);
                    let motion = self.read_system_motion();
                    Task::batch([refresh, self.release_held_error(), motion])
                }
            }
            // From a key, where the sidebar's click is `SectionClicked`.
            Message::Section(section) => self.by_key(|app| app.navigate_section(section)),
            Message::SectionClicked(section) => {
                let task = self.navigate_section(section);
                if section == sidebar::Section::Library
                    && self.collapse.clicks.record(Instant::now())
                {
                    self.start_collapse(Instant::now());
                    task
                } else {
                    task
                }
            }
            Message::Rebuild => {
                if self.collapse.restorable() {
                    self.collapse.restore(Instant::now());
                }
                Task::none()
            }
            Message::CollapseTick(generation, now) => {
                if self.section == sidebar::Section::Library {
                    self.collapse.tick(generation, now);
                }
                Task::none()
            }
            Message::SystemMotion(reduced) => {
                self.motion.system_reduced = reduced;
                Task::none()
            }
            Message::SystemMotionRead(sequence, reduced) => {
                if self.motion_reads.is_newest(sequence) {
                    self.motion.system_reduced = reduced;
                }
                Task::none()
            }
            Message::LibrarySaved(scan, rest) => {
                // Nothing read before a write here takes it back.
                let scan = self.shown.current(*scan);
                self.saved_read(scan.lookup, scan.presets);
                self.update(*rest)
            }
            Message::LibraryScanned(generation, discovery, result, problem) => {
                let recording = if generation == self.library_generation {
                    self.discovery_read(*discovery)
                } else {
                    Task::none()
                };
                let read = self.update(Message::LibraryRead(generation, result, problem));
                Task::batch([recording, read])
            }
            Message::SteamRecorded(result) => self.steam_recorded(result),
            Message::NudgeImport(ids) => self.nudge_import(ids)?,
            Message::NudgeDismiss(ids) => self.nudge_dismiss(ids)?,
            Message::NudgeDismissed(ids, result) => self.nudge_dismissed(&ids, result),
            Message::AutoImported(result) => self.auto_imported(result),
            Message::ClaimsReleased(result) => self.claims_released(result),
            Message::LibraryRead(generation, result, problem) => {
                if generation == self.library_generation {
                    self.problem_read(problem);
                }
                self.update(Message::LibraryReloaded(generation, result))
            }
            Message::LibraryReloaded(generation, result) => {
                if generation == self.library_generation {
                    self.update(Message::Loaded(result))
                } else {
                    Task::none()
                }
            }
            Message::TrashReloaded(generation, badge) => {
                if generation == self.trash_generation {
                    self.update(Message::TrashBadgeLoaded(badge))
                } else {
                    Task::none()
                }
            }
            Message::TrashBadgeLoaded(badge) => {
                self.trash_refreshing = false;
                self.shown.show_badge(badge.clone());
                self.trash_badge = badge;
                Task::none()
            }
            Message::Loaded(Ok(cards)) => self.cards_loaded(cards),
            Message::Loaded(Err(error)) => {
                self.refreshing = false;
                self.loaded = true;
                self.shown.show_library(Err(error.clone()));
                self.error = Some(error);
                Task::none()
            }
            Message::ArtLoaded(key, dimmed, result) => self.art_result(key, dimmed, result)?,
            Message::ArtWarped(key, dimmed, tilt, warped) => {
                self.art_warped(key, dimmed, tilt, warped)
            }
            Message::Scrolled(viewport) => self.grid_scrolled(viewport),
            Message::GridCardLocated(slot, generation, bounds) => {
                self.grid_card_located(slot, generation, bounds)?
            }
            // Handled in `update`, which polls the toast's focus for it.
            Message::FocusRecheck => Task::none(),
            Message::ScrollIdle(generation) => {
                if self.scroll_wake.fired(generation)
                    && self
                        .scroll_visible_until
                        .is_some_and(|until| Instant::now() >= until)
                {
                    self.scroll_visible_until = None;
                }
                Task::none()
            }
            Message::Window(id, window::Event::Resized(size)) => {
                let resized = self.window_resized(size);
                Task::batch([resized, self.read_window_mode(id, size)])
            }
            // The mode isn't read here: a window opening full screen may not
            // have been configured yet, and would read as windowed.
            Message::Window(id, window::Event::Opened { size, .. }) => Task::batch([
                self.window_resized(size),
                window::scale_factor(id).map(Message::DisplayScale),
            ]),
            Message::WindowMode(id, mode, size) => {
                self.window_mode_read(id, mode, size);
                Task::none()
            }
            Message::Window(_, window::Event::Rescaled(scale)) => {
                self.display_scale = scale;
                self.load_visible_art()
            }
            Message::Window(_, window::Event::CloseRequested) => self.close_requested(),
            Message::CloseWaitOver(generation) => {
                if self.close_wake.fired(generation) && self.close_by.is_some() {
                    if self.quit_after_notes {
                        // Never leaves on its own with notes unstored: the
                        // prompt says what's still running and offers Force.
                        self.close_by = None;
                        self.close_quietly = false;
                        self.show_window()
                    } else {
                        self.exit_now()
                    }
                } else {
                    Task::none()
                }
            }
            Message::Window(_, window::Event::Unfocused) => {
                self.focused = false;
                self.close_pad_gate();
                if let Some(page) = &mut self.settings {
                    page.capture = None;
                }
                // Keys released elsewhere never report here, so Ctrl
                // can't be trusted to still be down.
                self.modifiers = keyboard::Modifiers::empty();
                self.zooming.modifiers_changed(self.modifiers);
                // The release may never arrive, so a drag ends here.
                let zoom = self.end_zoom_drag();
                Task::batch([zoom, self.end_column_drag()])
            }
            Message::Window(..) => Task::none(),
            Message::ThemeChanged(mode) => {
                // iced_winit replaces the system theme with each new window's
                // own, which is none on Wayland and X11, so reopening from the
                // tray would turn a light desktop dark (iced-rs/iced#3540).
                // Drop this once that's fixed.
                if mode != iced::theme::Mode::None || !self.system_mode_known {
                    self.system_mode_known = mode != iced::theme::Mode::None;
                    self.system_mode = mode;
                }
                Task::none()
            }
            Message::PanelTick(generation, now) => {
                if self.section == sidebar::Section::Library {
                    self.panel_motion.tick(generation, now);
                }
                Task::none()
            }
            Message::GridTick(generation, now) => self.grid_tick(generation, now)?,
            Message::HoverTick(generation, now) => {
                self.hover_fades.tick(generation, now);
                Task::none()
            }
            Message::PopTick(generation, now) => {
                self.star_pops.tick(generation, now);
                Task::none()
            }
            Message::DetailsTick(generation, now) => {
                self.details_fade.tick(generation, now);
                Task::none()
            }
            Message::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                self.zooming.modifiers_changed(modifiers);
                Task::none()
            }
            Message::Key(key, modifiers, _) if self.close_prompt && self.close_notes => {
                notes_dialog::quit_key(self, &key, modifiers)
            }
            Message::Key(key, _, _) if self.close_prompt => {
                if key == keyboard::Key::Named(keyboard::key::Named::Escape)
                    && !self.closing
                    && !self.close_quietly
                    && !self.quit_after_notes
                {
                    self.close_prompt = false;
                    self.notes_refocus()
                } else {
                    Task::none()
                }
            }
            // A global key: no page or menu sees it, and the close prompt
            // above has already taken the input.
            Message::Key(keyboard::Key::Named(keyboard::key::Named::F11), modifiers, _)
                if !(modifiers.control() || modifiers.alt() || modifiers.logo()) =>
            {
                self.toggle_fullscreen()
            }
            // The editor's bindings only swallow the dialog's keys, so this
            // acts on them captured or not, and nothing falls through to the
            // Library's.
            Message::Key(key, modifiers, _) if self.notes.is_some() => {
                notes_dialog::key(self, &key, modifiers)
            }
            Message::Key(key, _, _) if self.summary_open() => panel_details::key(self, &key),
            Message::Key(key, modifiers, _) if self.hook_stop_confirm.is_some() => {
                self.hook_stop_key(&key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.start_warning.is_open() => {
                self.start_warning_key(&key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.removal.is_some() => {
                removal::dialog_key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.downloads_confirm_open() => {
                downloads_page::key(self, &key, modifiers, false)
            }
            Message::Key(key, modifiers, _) if self.trash_confirm_open() => {
                trash_page::key(self, &key, modifiers)
            }
            // Esc closes the search drop-down; every other key is the
            // field's, as when it's in the toolbar.
            Message::Key(keyboard::Key::Named(keyboard::key::Named::Escape), _, _)
                if self.search_dropdown_shown() =>
            {
                self.close_search()
            }
            // Only the menu's own keys work while it's open.
            Message::Key(key, modifiers, _) if self.sort_menu_shown() => {
                sort_control::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.filter_menu_shown() => {
                filter_control::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.random_menu_shown() => {
                random_pick::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.more_menu_shown() => {
                more_menu::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.tag_menu_shown() => {
                action_bar::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.bulk_progress_menu_shown() => {
                bulk_progress::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, _) if self.progress_menu_shown() => {
                panel_progress::key(self, &key, modifiers)
            }
            Message::Key(key, modifiers, status) if self.flow.is_some() => {
                self.flow_key(key, modifiers, status)?
            }
            Message::Key(..) if mouse_back && self.settings.is_some() => self.settings_escape(true),
            Message::Key(key, modifiers, status) => self.page_key(key, modifiers, status)?,
            Message::Pad(event) => self.pad_event(event),
            Message::Adapter(report) => self.adapter_report(report),
            Message::PadRepeat(generation) => self.pad_repeat(generation),
            Message::PadKey(key, modifiers, text_focused) => {
                self.pad_key(key, modifiers, text_focused)
            }
            Message::PadTextFocus(asked, focused) => {
                self.text_focus_answered(asked, focused);
                Task::none()
            }
            Message::PadPanel(turn, focused) => self.panel_entered(turn, focused),
            Message::PanelPlace(turn, place) => self.highlight_placed(turn, place),
            Message::PanelPress(turn, by, asks, in_view) => {
                self.panel_pressed(turn, by, asks, in_view)
            }
            Message::PadChose(cover, id) => self.pad_chose(cover, id),
            Message::SureOver(generation) => {
                // `sync_panel_buttons` does the rest.
                self.sure_wake.fired(generation);
                Task::none()
            }
            Message::CaptureTimeout(generation) => self.capture_timeout(generation),
            Message::PointerMoved => {
                self.pad_hint = None;
                self.pointer_leaves_panel();
                Task::none()
            }
            Message::PointerClick(down) => {
                self.pointer_clicks(down);
                Task::none()
            }
            // `update_message` turns these into a `Key` or drops them.
            Message::KeyRepeat(..) | Message::MouseBack => Task::none(),
            Message::KeyWithFocus(key, modifiers, status, focused) => self.handle_key(
                key,
                modifiers,
                focused,
                status == iced::event::Status::Captured,
            ),
            Message::SearchFocusChanged(focused) => {
                self.search_focused = focused;
                Task::none()
            }
            Message::OpenSettings => self.open_settings(),
            Message::Settings(event) => self.settings_update(event),
            Message::SteamGridDbKeyChangedAt(sequence, available) => {
                if sequence != self.steamgriddb_completed_sequence {
                    return ControlFlow::Break(Task::none());
                }
                self.set_steamgriddb_availability(sequence, available)
            }
            Message::SteamGridDbKeyPresenceLoaded(sequence, available) => {
                if sequence <= self.steamgriddb_completed_sequence {
                    return ControlFlow::Break(Task::none());
                }
                self.steamgriddb_sequence = self.steamgriddb_sequence.max(sequence);
                self.steamgriddb_completed_sequence = sequence;
                self.set_steamgriddb_availability(sequence, available)
            }
            Message::OpenArt => match self.selected.clone() {
                Some(name) => self.open_art(name),
                None => Task::none(),
            },
            Message::ContextArt(name) => self.open_art(name),
            Message::ArtPage(name, generation, event) => self.art_update(name, generation, event),
            Message::Add => self.add_environment()?,
            Message::GogChecked(asked, result) => {
                gog_library::checked_since(self, &asked, result);
                Task::none()
            }
            Message::GogRechecked(name, generation, result) => {
                gog_library::rechecked(self, name, generation, result);
                Task::none()
            }
            Message::GogUpdate(name) => self.gog_update_requested(name)?,
            Message::EpicChecked(asked, result) => {
                epic_library::checked_since(self, &asked, result);
                Task::none()
            }
            Message::EpicRechecked(name, generation, result) => {
                epic_library::rechecked(self, name, generation, result);
                Task::none()
            }
            Message::EpicUpdate(name) => self.epic_update_requested(name)?,
            Message::CloneEnvironment(name) => self.clone_environment(name)?,
            Message::Context(name) => {
                self.action_menu_from_panel = false;
                let open = self.action_menu.take();
                self.close_library_menus();
                self.action_menu = open;
                self.action_menu_position = self.menu_anchor;
                self.action_menu = if self.action_menu.as_deref() == Some(&name) {
                    None
                } else {
                    Some(name)
                };
                // A focused panel button would still take Enter behind the menu,
                // and publish for its own game.
                if self.action_menu.is_some() {
                    iced::advanced::widget::operate(
                        iced::advanced::widget::operation::focusable::unfocus(),
                    )
                } else {
                    Task::none()
                }
            }
            Message::ForceStopDue => Task::none(),
            Message::MenuAnchor(position) => {
                self.menu_anchor = position;
                Task::none()
            }
            Message::OverlayInput => Task::none(),
            Message::PanelContext(name) => self.open_panel_actions(name),
            Message::ActionsUnder(request, bounds) => self.actions_under(request, bounds),
            Message::CloseMenu => self.close_action_menu(),
            Message::ContextSettings(name) => {
                self.action_menu = None;
                if self.selected.as_deref() != Some(&name) {
                    self.close_checkup();
                }
                self.select_game(name);
                self.open_settings()
            }
            Message::Flow(generation, event) => self.flow_update(generation, event),
            Message::FlowReturned(generation, action, result)
                if generation == self.flow_generation =>
            {
                self.flow_returned(action, result)
            }
            Message::FlowReturned(..) => Task::none(),
            Message::FlowRead(generation, action, discovery, result)
                if generation == self.flow_generation =>
            {
                // A closing window would only race the exit with the Steam
                // record write. The next read proposes the same record.
                let recording = if self.closing {
                    Task::none()
                } else {
                    self.discovery_read(*discovery)
                };
                let returned = self.flow_returned(action, result);
                Task::batch([recording, returned])
            }
            Message::FlowRead(..) => Task::none(),
            Message::KeepWorking => {
                self.close_prompt = false;
                self.notes_refocus()
            }
            event @ (Message::CancelAndClose | Message::ForceCloseWork) => {
                self.cancel_and_close(event)
            }
            Message::Tray(event) => self.tray_event(event),
            Message::Show => self.bus_show(),
            Message::TrayPolled(generation, running) => self.tray_polled(generation, running),
            Message::TrayPlayed(name, played) => {
                self.tray_played(name, played);
                Task::none()
            }
            #[cfg(target_os = "macos")]
            Message::DockInstall => self.install_dock(),
            Message::Dock(event) => self.dock_event(event),
            Message::Exit => self.exit_answering(),
        })
    }

    /// Keeps the panel, grid, and collapse animations consistent with where
    /// the handler left the panel.
    fn settle_panel(&mut self, panel_was_open: bool, task: Task<Message>) -> Task<Message> {
        if !panel_was_open && self.panel_open {
            self.panel_motion.open(Instant::now());
        }
        let task = if panel_was_open != self.panel_open {
            let waited = self.move_grid();
            let hold = self.anchor_dock();
            task.chain(hold)
                .chain(self.load_visible_art())
                .chain(waited)
        } else {
            task
        };
        if self.panel_motion.active() && self.panel_hidden() {
            self.panel_motion.snap(self.panel_open);
        }
        if self.grid_motion.active() && self.panel_hidden() {
            self.snap_grid();
        }
        // Whatever covers the grid takes the pointer, so a drag ends here,
        // and with every motion snapped a waiting scroll has nothing to do.
        let task = if self.panel_hidden() {
            let stopped = self.stop_zoom();
            let resized = self.end_column_drag();
            let _ = self.motion_ended(false);
            task.chain(stopped).chain(resized)
        } else {
            task
        };
        // A question's scrim covers the header without hiding the
        // panel, and takes the release, so a column drag ends here too.
        let task = if self.question_open() && self.column_drag.is_some() {
            let resized = self.end_column_drag();
            task.chain(resized)
        } else {
            task
        };
        // So does the notes dialog's, or an open summary's.
        let task = if self.panel_view_open() && self.column_drag.is_some() {
            let resized = self.end_column_drag();
            task.chain(resized)
        } else {
            task
        };
        // The zoom slider's release goes to the scrim too.
        let task = if (self.question_open() || self.panel_view_open()) && self.zooming.dragging() {
            let zoomed = self.end_zoom_drag();
            task.chain(zoomed)
        } else {
            task
        };
        // Leaving the Library, an overlay, or the panel opening by any path
        // puts the cards back at once.
        if !self.collapse.idle() && (self.panel_hidden() || self.panel_open) {
            self.collapse.reset();
        }
        // The notes dialog keeps its focus when a rescan drops the card.
        let task = if panel_was_open && !self.panel_open && self.notes.is_none() {
            task.chain(iced::advanced::widget::operate(
                iced::advanced::widget::operation::focusable::unfocus(),
            ))
        } else {
            task
        };
        // The exit waits behind `task`, so the watchdog starts when the exit
        // runs: a slow task ahead of it would otherwise spend the bound with
        // the window still open. Nothing is named here either way, since
        // reaching this branch means nothing that `abandoned_work` names is
        // left.
        if self.closing && !self.exiting && !self.exit_waits() {
            self.exiting = true;
            let watchdog = self.watchdog.clone();
            let work = self.abandoned_work();
            let exit = Task::future(async move {
                watchdog.start(&work);
            })
            .discard()
            .chain(self.close_then_exit());
            task.chain(exit)
        } else {
            task
        }
    }
    fn follow_if(snap: bool) -> Task<Message> {
        if snap {
            logview::snap_to_end(LOG_ID)
        } else {
            Task::none()
        }
    }
    /// What closing the window waits for: foreground work, and
    /// `library.toml` writes that haven't reached the file yet.
    fn exit_waits(&self) -> bool {
        self.foreground_busy() || self.quiet_work_pending()
    }

    /// What a close waits for without asking: `library.toml` writes, and
    /// background Legendary calls, which the close has already canceled.
    fn quiet_work_pending(&self) -> bool {
        self.library_writes_pending() || self.epic_calls.running()
    }

    /// A sort, favorite, hidden, tag, progress, or notes write is in flight, or an
    /// auto-import pass, whose claims are writes too: one left behind keeps
    /// its game from being offered again.
    fn library_writes_pending(&self) -> bool {
        self.view_writes.pending()
            || self.tag_writes.pending()
            || self.progress_writes.pending()
            || self.notes_saving()
            || self.presets.writing.is_some()
            || self.lookup.writing()
            || self.start_warning.saving()
            || self.number_writes > 0
            || self.steam_auto.running()
    }

    fn foreground_busy(&self) -> bool {
        self.filesystem_busy()
            || self.tools_busy()
            || self.change.is_some()
            || self.art_busy()
            || self.operation.is_some()
            || self.flow.as_ref().is_some_and(flow::Page::busy)
            || self.settings.as_ref().is_some_and(|page| page.saving)
            || self.runner_switch_running()
    }

    /// Rereads the disk facts `view` shows reasons from. Cheap enough to run
    /// per user action: one lstat and one canonicalize per environment.
    pub(crate) fn refresh_facts(&mut self) {
        self.facts = prefix_facts::Stored::read(&self.paths, &self.cards);
    }

    /// Records a new scroll offset. Scrolling moves the heap out of view, so
    /// the cards go back at once rather than leaving nothing to click.
    fn on_scroll_offset(&mut self, offset: f32) {
        if offset != self.scroll_offset {
            self.collapse.reset();
        }
        self.scroll_offset = offset;
    }
    /// Drops the visible cards, or fades them with reduced motion. The panel
    /// closes without animating so the cards fall from their closed slots.
    fn start_collapse(&mut self, now: Instant) {
        // The grid's posters fall; the list and the strip have no grid.
        if !self.collapse.idle()
            || self.layout != grid_motion::ViewLayout::Grid
            || self.section != sidebar::Section::Library
            || self.panel_hidden()
            || self.filtered().is_empty()
        {
            return;
        }
        if self.panel_open {
            self.close_panel();
        }
        self.panel_motion.snap(false);
        self.snap_grid();
        let _ = self.motion_ended(false);
        self.action_menu = None;
        self.hovered = None;
        self.star_hovered = None;
        self.star_pops.clear();
        if self.motion.reduced() {
            self.collapse.fade(now);
        } else {
            let layout = self.grid_layout();
            // The slots as drawn, sections and all, with the panel shut.
            let places = self.grid_places();
            let tallest = places
                .slots
                .iter()
                .map(|slot| slot.height)
                .fold(0.0, f32::max);
            let columns = grid_motion::columns_for_viewport(
                self.viewport_width,
                false,
                layout,
                grid_motion::ViewLayout::Grid,
            );
            let floor = self.scroll_offset + self.viewport_height;
            let visible = places.between(self.scroll_offset, floor);
            // Nothing in view would leave only hidden cards and nothing to click.
            if visible.is_empty() {
                return;
            }
            // 2x3 so it keeps the poster's shape when fit into the frame.
            let placeholder =
                image::Handle::from_rgba(2, 3, self.palette.surface.into_rgba8().repeat(6));
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos() as u64);
            let count = places.slots.len();
            self.collapse.fall(
                now,
                count,
                visible,
                collapse::Area {
                    floor,
                    width: self.viewport_width,
                    columns,
                    half_poster: {
                        let frame = layout.art_frame();
                        iced::Vector::new(frame.width / 2.0, frame.height / 2.0)
                    },
                    // A partly visible top row can start a card height above.
                    drop: self.viewport_height + tallest,
                },
                placeholder,
                seed,
            );
        }
    }
    /// The shown cards in shown order, from the cache `reorder` keeps.
    pub(crate) fn filtered(&self) -> Vec<&Card> {
        self.order.shown(self.order_inputs())
    }

    /// What the shown order is built from.
    pub(crate) fn order_inputs(&self) -> order::Of<'_> {
        order::Of {
            cards: &self.cards,
            search: &self.search,
            query: self.query,
            filters: &self.filters,
            group: self.group,
            collapsed: &self.collapsed,
        }
    }

    /// Rebuilds the shown order after the cards, search, sort, or filters
    /// changed.
    pub(crate) fn reorder(&mut self) {
        self.drop_stale_held();
        let of = order::Of {
            cards: &self.cards,
            search: &self.search,
            query: self.query,
            filters: &self.filters,
            group: self.group,
            collapsed: &self.collapsed,
        };
        self.order.rebuild(of);
        self.prune_marks();
    }
    fn columns(&self) -> usize {
        grid_motion::columns_for_viewport(
            self.viewport_width,
            self.panel_open,
            self.grid_layout(),
            self.layout,
        )
    }
    fn grid_shift(&self) -> f32 {
        grid_motion::shift_for_viewport(
            self.viewport_width,
            self.panel_open,
            self.grid_layout(),
            self.layout,
        )
    }
    /// Every slot's width: a poster's, or a list row's.
    pub(crate) fn slot_width(&self) -> f32 {
        grid_motion::width_for_viewport(
            self.viewport_width,
            self.panel_open,
            self.grid_layout(),
            self.layout,
        )
    }
    pub(crate) fn grid_layout(&self) -> grid_motion::GridLayout {
        match self.zooming.shown() {
            Some(zoom) => grid_motion::GridLayout::at(zoom),
            None => grid_motion::GridLayout::new(self.zoom),
        }
        // From the zoom the grid is heading to, not the frame shown.
        .with_text(grid_motion::CardText::of(self.poster_only, self.zoom))
    }
    /// Changes whenever the cards' drawn places may have: the dock's motion
    /// or the zoom. Both counters only grow, so their sum does too, and a
    /// card's location measured under an older one is stale.
    pub(crate) fn grid_revision(&self) -> u64 {
        self.grid_motion
            .generation()
            .wrapping_add(self.zooming.revision())
    }
    fn panel_reserved(&self) -> bool {
        self.section == sidebar::Section::Library && self.panel_motion.reserved()
    }
    fn panel_hidden(&self) -> bool {
        self.section != sidebar::Section::Library
            || self.settings.is_some()
            || self.art_page.is_some()
            || self.tool_page.is_some()
            || self.portable_page.is_some()
            || self.flow.is_some()
            || self.removal.is_some()
            || self.close_prompt
    }
}

/// The language the app opens in, from `env` and the saved appearance.
fn boot_language(
    env: impl Fn(&str) -> Option<std::ffi::OsString>,
    appearance: &Appearance,
) -> &'static wineo_l10n::Language {
    wineo_l10n::resolve(env, appearance.language.as_deref())
}

// One value, because `Application::settings` replaces everything set before it.
fn app_settings() -> Settings {
    Settings {
        fonts: vec![fonts::REGULAR.into(), fonts::SEMIBOLD.into()],
        default_font: iced::Font::DEFAULT,
        default_text_size: DEFAULT_TEXT_SIZE.into(),
        ..Settings::default()
    }
}

fn run() -> anyhow::Result<()> {
    let paths = Paths::from_env(None)?;
    // Before anything else, so a second launch never opens a window.
    let instance = match instance::claim(&paths) {
        instance::Claim::Owner(instance) => Some(instance),
        instance::Claim::Shown => return Ok(()),
        instance::Claim::Alone => None,
    };
    fonts::install();
    iced::daemon(
        move || {
            let (mut app, task) = App::boot(paths.clone());
            app.tray.service = tray_service();
            app.instance = instance.clone();
            // Here, not in `boot`, so a test that runs boot never starts it.
            let motion = app.read_system_motion();
            (app, Task::batch([task, motion, dock::boot()]))
        },
        App::update,
        App::window_view,
    )
    .title(App::title)
    .theme(|app: &App, _| app.theme())
    .scale_factor(App::scale_factor)
    .settings(app_settings())
    .subscription(App::subscription)
    .run()?;
    Ok(())
}

/// Whether the app serves a tray icon. macOS has the Dock instead (plan
/// 0078, Q18).
fn tray_service() -> bool {
    cfg!(target_os = "linux")
}

fn app_icon() -> Option<window::Icon> {
    let (rgba, width, height) = icon_rgba(None)?;
    window::icon::from_rgba(rgba, width, height).ok()
}

/// The tray's pixmaps at 32 and 64 px, ARGB32 in network order, for a build
/// that isn't installed and has no `wineo-gui` icon to find by name.
#[cfg(target_os = "linux")]
pub(crate) fn tray_icons() -> Vec<ksni::Icon> {
    [32, 64]
        .into_iter()
        .filter_map(|size| {
            let (rgba, width, height) = icon_rgba(Some(size))?;
            let data = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|[red, green, blue, alpha]| [*alpha, *red, *green, *blue])
                .collect();
            Some(ksni::Icon {
                width: i32::try_from(width).ok()?,
                height: i32::try_from(height).ok()?,
                data,
            })
        })
        .collect()
}

/// The app icon as straight RGBA, at its own size or scaled to `size` px
/// square.
fn icon_rgba(size: Option<u32>) -> Option<(Vec<u8>, u32, u32)> {
    let svg = include_bytes!("../assets/wineo-gui.svg");
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
    let natural = tree.size();
    let (width, height, transform) = match size {
        None => {
            let size = natural.to_int_size();
            (
                size.width(),
                size.height(),
                resvg::tiny_skia::Transform::default(),
            )
        }
        Some(size) => (
            size,
            size,
            resvg::tiny_skia::Transform::from_scale(
                size as f32 / natural.width(),
                size as f32 / natural.height(),
            ),
        ),
    };
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let rgba = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = u16::from(pixel[3]);
            if alpha == 0 {
                [0, 0, 0, 0]
            } else {
                let straight =
                    |channel: u8| ((u16::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                [
                    straight(pixel[0]),
                    straight(pixel[1]),
                    straight(pixel[2]),
                    pixel[3],
                ]
            }
        })
        .collect();
    Some((rgba, width, height))
}

/// Opens the main window. The id is known at once, before the window
/// exists, so events can be matched to it from the first one.
pub(crate) fn open_main_window(
    size: iced::Size,
    interface_size: u16,
    fullscreen: bool,
) -> (window::Id, Task<Message>) {
    let (id, open) = window::open(window::Settings {
        fullscreen,
        ..window_settings(size, interface_size)
    });
    (id, open.discard())
}

fn window_settings(size: iced::Size, interface_size: u16) -> window::Settings {
    window::Settings {
        size,
        min_size: Some(app_window::open_min_size(interface_size)),
        exit_on_close_request: false,
        icon: app_icon(),
        // Wayland's app id, which matches the desktop entry.
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: "wineo-gui".to_owned(),
            ..window::settings::PlatformSpecific::default()
        },
        ..window::Settings::default()
    }
}

fn main() -> ExitCode {
    if let Some(result) = wineo_core::supervisor::dispatch_if_supervise() {
        return if result.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The log, which is English like the rest of it.
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Maps a runtime event to an app message. The mouse Back button becomes an
/// uncaptured Escape so every page's existing Escape handling runs unchanged.
/// Window events and presses share one subscription so focus changes and
/// input arrive in the order they happened. X11 maps windows unfocused, and
/// without a window manager no Focused follows, so a press counts as focus.
pub(crate) fn window_or_press(event: iced::Event, window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Window(event) => Some(Message::Window(window, event)),
        iced::Event::Keyboard(keyboard::Event::KeyPressed { .. })
        | iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => Some(Message::Pressed),
        _ => None,
    }
}

/// Focus moves by key (Tab, a dialog opening) finish before the key comes up,
/// unlike at the press, so this is when the toast re-checks its Undo focus.
/// A touch is the other way focus leaves it, and the widgets have handled the
/// press by the time a listener sees it.
fn focus_input(event: iced::Event) -> Option<Message> {
    matches!(
        event,
        iced::Event::Keyboard(keyboard::Event::KeyReleased { .. })
            | iced::Event::Touch(iced::touch::Event::FingerPressed { .. })
    )
    .then_some(Message::FocusRecheck)
}

/// The pointer's button, or a finger, went down or came up.
fn pointer_clicked(event: &iced::Event) -> Option<Message> {
    use iced::{Event, mouse, touch};
    match event {
        Event::Mouse(mouse::Event::ButtonPressed(_))
        | Event::Touch(touch::Event::FingerPressed { .. }) => Some(true),
        Event::Mouse(mouse::Event::ButtonReleased(_))
        | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
            Some(false)
        }
        _ => None,
    }
    .map(Message::PointerClick)
}

/// The mouse moved or was clicked, or a finger came down.
fn pointer_used(event: &iced::Event) -> Option<Message> {
    matches!(
        event,
        iced::Event::Mouse(
            iced::mouse::Event::CursorMoved { .. } | iced::mouse::Event::ButtonPressed(_)
        ) | iced::Event::Touch(iced::touch::Event::FingerPressed { .. })
    )
    .then_some(Message::PointerMoved)
}

pub(crate) fn event_message(event: iced::Event, status: iced::event::Status) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) => Some(if repeat {
            Message::KeyRepeat(key, modifiers, status)
        } else {
            Message::Key(key, modifiers, status)
        }),
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::Modifiers(modifiers))
        }
        // Whatever its status: a text input or button that saw the click
        // must not turn Back into a captured key that pages skip.
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Back)) => {
            Some(Message::MouseBack)
        }
        _ => None,
    }
}

#[cfg(test)]
mod capability_tests;
mod game_lookup;
#[cfg(test)]
mod tests;
