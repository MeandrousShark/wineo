//! The buttons from the keyboard and the mouse, and a walk of each page,
//! driven through the whole window as the dropdowns are.

use iced::event::Status;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::mouse::{self, Button, Cursor};
use iced::widget::Id;
use iced::{Point, Rectangle, Size};
use wineo_core::capabilities::Capabilities;
use wineo_core::key_store::KeySource;

use super::choice::{WINDOW, Window, busy, environment_window, key_pressed};
use super::*;
use crate::settings::epic as account;
use crate::sidebar::Section;
use appearance::{Edit, Slot};
use load::{ProgramChoice, Scan};
use press::{DISCARD_ID, KEEP_EDITING_ID};
use view::{BACK_ID, RELOAD_ID, REVERT_ID, SAVE_ID};

/// Tall enough to show a whole page, so a click reaches every button.
pub(super) const TALL: Size = Size::new(1200.0, 6000.0);
/// The narrowest window the app allows.
const NARROW: Size = Size::new(500.0, 6000.0);

const FULL: &str = "schema_version = 1
prefix = '~/prefixes/game'
runner = 'wine-tkg'
arch = 'win64'
gamemode = true
tags = ['one', 'two']
winetricks = ['corefonts']
[gamescope]
args = ['-a', '-a']
[env]
A = '1'
B = '2'
[targets.game]
exe = '/bin/game'
default = true
args = ['-x', '-x']
mangohud = true
[targets.game.gamescope]
args = ['-t']
[targets.game-gamescope]
exe = '/bin/other'
args = ['-y']
";

fn name(id: Option<&Id>) -> String {
    let Some(id) = id else {
        return "field".to_owned();
    };
    let text = format!("{id:?}");
    text.split('"').nth(1).unwrap_or(&text).to_owned()
}

/// Presses Tab until focus goes past the last control, and returns what it
/// landed on, with "field" for a text field that has no id.
fn walk(window: &mut Window, modifiers: Modifiers) -> Vec<String> {
    let mut seen = Vec::new();
    loop {
        window.event(key_pressed(Key::Named(Named::Tab), modifiers, false));
        let focused: Vec<_> = window.look().into_iter().filter(|stop| stop.2).collect();
        assert!(focused.len() <= 1, "{focused:?}");
        let Some((id, ..)) = focused.first() else {
            return seen;
        };
        seen.push(name(id.as_ref()));
        assert!(seen.len() < 200, "{seen:?}");
    }
}

/// Walks the page both ways, checks it's `expected`, and that no two
/// controls share an id.
pub(super) fn walks(window: &mut Window, expected: &[&str]) {
    let mut seen = walk(window, Modifiers::empty());
    assert_eq!(seen, expected);
    let mut back = walk(window, Modifiers::SHIFT);
    back.reverse();
    assert_eq!(back, expected);
    seen.retain(|id| id != "field");
    let unique: std::collections::HashSet<_> = seen.iter().collect();
    assert_eq!(unique.len(), seen.len(), "{seen:?}");
}

/// What the widgets send for `events`, without the app acting on it.
fn sends(window: &mut Window, events: &[iced::Event], cursor: Cursor) -> Vec<String> {
    window.with_ui(|ui, renderer| {
        let mut messages = Vec::new();
        let _ = ui.update(
            events,
            cursor,
            renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        messages
            .iter()
            .map(|message| format!("{message:?}"))
            .filter(|message| message.starts_with("Se"))
            .collect()
    })
}

/// Checks that each of `ids` sends the same for Enter, Space, and a click,
/// and that the click shows no ring.
fn presses(window: &mut Window, ids: &[&str]) {
    for id in ids {
        let key = |named| [key_pressed(Key::Named(named), Modifiers::empty(), false)];
        window.focus((*id).to_owned());
        let enter = sends(window, &key(Named::Enter), Cursor::Unavailable);
        let space = sends(window, &key(Named::Space), Cursor::Unavailable);
        assert_eq!(enter.len(), 1, "{id} {enter:?}");
        assert_eq!(enter, space, "{id}");
        let at = window.bounds((*id).to_owned()).center();
        let clicked = sends(
            window,
            &[
                iced::Event::Mouse(mouse::Event::CursorMoved { position: at }),
                iced::Event::Mouse(mouse::Event::ButtonPressed(Button::Left)),
                iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
            ],
            Cursor::Available(at),
        );
        assert_eq!(clicked.len(), 1, "{id}");
        let keyed = clicked[0].replacen("Settings(", "Settings(Keyed(", 1);
        let keyed = keyed.strip_suffix(')').unwrap();
        assert!(
            enter == clicked || enter[0].starts_with(keyed),
            "{id}: {enter:?} {clicked:?}"
        );
        assert_eq!(window.focused(), None, "{id} clicked");
    }
}

fn click_on(window: &mut Window, id: impl Into<Id>) {
    let at = window.bounds(id).center();
    window.click(at);
    window.cursor = Cursor::Unavailable;
}

/// Presses `id` from the keyboard and checks where that leaves focus.
pub(super) fn lands(window: &mut Window, id: &str, expected: Option<&str>) {
    window.focus(id.to_owned());
    window.key(Named::Enter);
    let expected = expected.map(|id| Id::from(id.to_owned()));
    assert_eq!(window.focused(), expected, "{id}");
}

pub(super) fn clicks(window: &mut Window, id: &str) {
    click_on(window, id.to_owned());
    assert_eq!(window.focused(), None, "{id} clicked");
}

fn settings(window: &mut Window, event: Event) {
    window.update(Message::Settings(event));
}

fn full_window(size: Size) -> (tempfile::TempDir, Paths, Window) {
    let (root, paths, mut window) = environment_window(FULL, size);
    for target in ["game", "game-gamescope"] {
        settings(&mut window, Event::Card(target.to_owned(), true));
    }
    (root, paths, window)
}

fn global_window(capabilities: Capabilities) -> (tempfile::TempDir, Paths, Window) {
    let (root, paths) = setup();
    steam_install(&root);
    let mut app = open_global_app(&paths);
    let page = app.settings.as_mut().unwrap();
    page.capabilities = capabilities;
    let _ = show_advanced(page, &paths);
    app.advanced_settings = true;
    (root, paths, Window::new(app, TALL))
}

#[test]
fn tab_walks_a_wine_environment_with_several_targets() {
    let (_root, _paths, mut window) = full_window(TALL);
    settings(&mut window, Event::NewEnvKey("NEW".into()));
    settings(&mut window, Event::Title("Dusk".into()));
    let mut expected = vec![
        BACK_ID,
        "field",
        "settings-steam-number",
        "settings-runner",
        "settings-gamemode",
        "settings-gamemode-reset",
        "settings-mangohud",
        "settings-wayland",
        "settings-gamescope",
    ];
    expected.extend([
        "settings-gamescope-width",
        "settings-gamescope-height",
        "settings-gamescope-output_width",
        "settings-gamescope-output_height",
        "settings-gamescope-filter",
        "settings-gamescope-scaler",
        "settings-gamescope-window",
        "settings-gamescope-fps_limit",
        "settings-gamescope-fps_limit_unfocused",
        "settings-gamescope-grab_cursor",
        "settings-gamescope-args-remove-0",
        "settings-gamescope-args-remove-1",
        "settings-gamescope-args-input",
        "settings-build-dxvk",
        "settings-winetricks-remove-0",
        "settings-winetricks-input",
        "settings-tags-remove-0",
        "settings-tags-remove-1",
        "settings-tags-input",
        "settings-env-0-name",
        "field",
        "settings-env-0-remove",
        "settings-env-1-name",
        "field",
        "settings-env-1-remove",
        "settings-env-new-name",
        "field",
        "settings-env-add",
        // The hooks.
        "field",
        "field",
        "field",
        "settings-target-game-header",
        "field",
        "settings-target-game-browse-exe",
        "settings-target-game-arguments-remove-0",
        "settings-target-game-arguments-remove-1",
        "settings-target-game-arguments-input",
        "field",
        "settings-target-game-browse-cwd",
        "settings-target-game-default",
        "settings-target-game-desktop",
        "field",
        "settings-target-game-gamemode",
        "settings-target-game-mangohud",
        "settings-target-game-mangohud-reset",
        "settings-target-game-wayland",
        "settings-target-game-gamescope",
        "settings-target-game-gamescope-reset",
    ]);
    expected.extend([
        "settings-target-game-gamescope-width",
        "settings-target-game-gamescope-height",
        "settings-target-game-gamescope-output_width",
        "settings-target-game-gamescope-output_height",
        "settings-target-game-gamescope-filter",
        "settings-target-game-gamescope-scaler",
        "settings-target-game-gamescope-window",
        "settings-target-game-gamescope-fps_limit",
        "settings-target-game-gamescope-fps_limit_unfocused",
        "settings-target-game-gamescope-grab_cursor",
        "settings-target-game-gamescope-args-remove-0",
        "settings-target-game-gamescope-args-input",
        "settings-target-game-remove",
        "settings-target-game-gamescope-header",
        "field",
        "settings-target-game-gamescope-browse-exe",
        "settings-target-game-gamescope-arguments-remove-0",
        "settings-target-game-gamescope-arguments-input",
        "field",
        "settings-target-game-gamescope-browse-cwd",
        "settings-target-game-gamescope-default",
        "settings-target-game-gamescope-desktop",
        "field",
        "settings-target-game-gamescope-gamemode",
        "settings-target-game-gamescope-mangohud",
        "settings-target-game-gamescope-wayland",
        "settings-target-game-gamescope-gamescope",
        "settings-target-game-gamescope-edit-here",
        "settings-target-game-gamescope-remove",
        "settings-add-target",
        view::SHOW_ADVANCED_ID,
        REVERT_ID,
        SAVE_ID,
    ]);
    walks(&mut window, &expected);
    presses(
        &mut window,
        &[
            BACK_ID,
            "settings-gamemode-reset",
            "settings-gamescope-args-remove-1",
            "settings-winetricks-remove-0",
            "settings-tags-remove-0",
            "settings-env-1-remove",
            "settings-env-add",
            "settings-target-game-header",
            "settings-target-game-browse-exe",
            "settings-target-game-arguments-remove-0",
            "settings-target-game-browse-cwd",
            "settings-target-game-gamescope-reset",
            "settings-target-game-gamescope-edit-here",
            "settings-target-game-remove",
            "settings-add-target",
            REVERT_ID,
            SAVE_ID,
        ],
    );
}

#[test]
fn tab_walks_the_other_environments() {
    let (_root, _paths, mut window) = environment_window(NATIVE_GAME, TALL);
    walks(
        &mut window,
        &[
            BACK_ID,
            "field",
            "settings-gamemode",
            "settings-mangohud",
            "settings-gamescope",
            "settings-tags-input",
            "settings-env-new-name",
            "field",
            "field",
            "field",
            "field",
            "settings-add-target",
        ],
    );
    let proxied = "kind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\ntags = ['one']\n";
    let (_root, _paths, mut window) = environment_window(proxied, TALL);
    walks(
        &mut window,
        &[
            BACK_ID,
            "settings-desktop",
            "settings-tags-remove-0",
            "settings-tags-input",
            "field",
            "field",
            "field",
        ],
    );
    let (_root, _paths, mut window) = environment_window("nonsense", TALL);
    walks(&mut window, &[BACK_ID, "settings-open-config"]);
    presses(&mut window, &["settings-open-config"]);
}

#[test]
fn tab_skips_a_locked_environments_fields_and_buttons() {
    let (_root, _paths, mut window) = full_window(TALL);
    settings(&mut window, Event::NewEnvKey("NEW".into()));
    settings(&mut window, Event::AddOpen(true));
    window.app.settings.as_mut().unwrap().advanced_settings = true;
    window.app.settings.as_mut().unwrap().saving = true;
    walks(
        &mut window,
        &[
            "settings-target-game-header",
            "settings-target-game-gamescope-header",
            "settings-add-cancel",
        ],
    );
}

#[test]
fn a_field_that_locks_with_focus_keeps_it_until_tab() {
    let (_root, _paths, mut window) = environment_window(GAME, WINDOW);
    settings(&mut window, Event::ShowAdvanced);
    let prefix = Some(Id::new(view::PREFIX_ID));
    assert_eq!(window.focused(), prefix);
    window.app.settings.as_mut().unwrap().saving = true;
    assert_eq!(window.focused(), prefix);
    window.app.settings.as_mut().unwrap().saving = false;
    window.letter("x", Modifiers::empty());
    assert!(window.page().is_dirty(), "typing goes on after a save");
    window.app.settings.as_mut().unwrap().saving = true;
    window.event(key_pressed(Key::Named(Named::Tab), Modifiers::SHIFT, false));
    assert_eq!(window.focused(), Some(Id::new("settings-add-target")));
}

const TABS: [&str; 5] = [
    "settings-tab-general",
    "settings-tab-appearance",
    "settings-tab-controller",
    "settings-tab-stores",
    "settings-tab-advanced",
];

fn remaps() -> Vec<String> {
    wineo_core::library::PadAction::ALL
        .map(view::remap_id)
        .to_vec()
}

/// Walks `tab`, whose `body` comes between the tabs in `bar` and `footer`.
fn walks_tab(window: &mut Window, bar: &[&str], tab: Tab, body: &[&str], footer: &[&str]) {
    settings(window, Event::Tab(tab));
    walks(window, &[bar, body, footer].concat());
}

const ART: [&str; 6] = [
    "settings-art-icon",
    "settings-art-grid",
    "settings-art-hero",
    "settings-art-logo",
    "settings-steamgriddb-key-set",
    "settings-steamgriddb-key-remove",
];

#[test]
fn tab_walks_each_global_tab() {
    let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
    let general = [
        &[
            "settings-tray",
            "settings-closing-window",
            "settings-when-starts",
            "settings-when-stops",
            "settings-coverflow-fullscreen",
            "settings-gamemode",
            "settings-mangohud",
            "settings-wayland",
        ][..],
        &ART,
        &["settings-lookup", "settings-retroarch-quit"],
    ]
    .concat();
    walks_tab(&mut window, &TABS, Tab::General, &general, &[]);
    presses(&mut window, &ART[4..]);

    let footer = [REVERT_ID, SAVE_ID];
    use wineo_core::library::{PadAction, PadButton};
    let View::Global(editor) = &mut window.app.settings.as_mut().unwrap().view else {
        unreachable!()
    };
    editor.form.draft.input.controller = true;
    editor.form.assign(PadAction::Random, PadButton::Rs);
    let remaps = remaps();
    let mut controller = vec![
        "settings-controller",
        "settings-hint-bar",
        "settings-gamecube-adapter",
        "settings-pad-type",
        "settings-nintendo-swap",
    ];
    controller.extend(remaps.iter().map(String::as_str));
    controller.push("settings-reset-buttons");
    walks_tab(&mut window, &TABS, Tab::Controller, &controller, &footer);
    presses(&mut window, &["settings-reset-buttons"]);

    let stores = [
        "settings-auto-import",
        "settings-steam-key-set",
        "settings-steam-key-remove",
        "field",
        "settings-gog-browse",
        "field",
        "settings-gog-log-in",
        "settings-epic-log-in",
        "settings-epic-log-out",
    ];
    let page = window.app.settings.as_mut().unwrap();
    page.gog.status = Some(gog::Status::LoggedOut);
    page.epic.status = Some(account::Status {
        account: account::Account::Unread,
        legendary: account::Program::Missing,
    });
    walks_tab(&mut window, &TABS, Tab::Stores, &stores, &footer);
    presses(&mut window, &stores[1..3]);
    presses(&mut window, &stores[6..]);
    presses(&mut window, &["settings-gog-browse"]);

    let page = window.app.settings.as_mut().unwrap();
    page.gog.status = Some(gog::Status::LoggedIn {
        user_id: 1,
        username: None,
        plain_text: None,
    });
    presses(&mut window, &["settings-gog-log-out"]);

    settings(&mut window, Event::NewEnvKey("NEW".into()));
    let advanced = [
        view::ADVANCED_SWITCH_ID,
        "settings-default-runner",
        "settings-default-arch",
        "field",
        "field",
        "field",
        "field",
        "settings-external-runners",
        "field",
        "field",
        "settings-env-new-name",
        "field",
        "settings-env-add",
    ];
    // Typing a variable holds the switch on.
    walks_tab(&mut window, &TABS, Tab::Advanced, &advanced[1..], &footer);
}

#[test]
fn tab_walks_the_macs_shorter_pages() {
    let (_root, _paths, mut window) = global_window(Capabilities::MACOS);
    let bar = [&TABS[..3], &TABS[4..]].concat();
    let dock = [
        "settings-when-starts",
        "settings-when-stops",
        "settings-coverflow-fullscreen",
    ];
    let general = [&dock[..], &ART, &["settings-lookup"]].concat();
    walks_tab(&mut window, &bar, Tab::General, &general, &[]);
    let remaps = remaps();
    let mut controller = vec![
        "settings-controller",
        "settings-hint-bar",
        "settings-pad-type",
        "settings-nintendo-swap",
    ];
    controller.extend(remaps.iter().map(String::as_str));
    walks_tab(&mut window, &bar, Tab::Controller, &controller, &[]);
    let advanced = [
        view::ADVANCED_SWITCH_ID,
        "settings-default-runner",
        "settings-default-arch",
        "field",
        "field",
        "field",
        "settings-env-new-name",
        "field",
    ];
    walks_tab(&mut window, &bar, Tab::Advanced, &advanced, &[]);

    let (_root, _paths, mut window) = environment_window(GAME, TALL);
    window.app.settings.as_mut().unwrap().capabilities = Capabilities::MACOS;
    walks(
        &mut window,
        &[
            BACK_ID,
            "field",
            "settings-steam-number",
            "settings-runner",
            "settings-tags-input",
            "settings-env-new-name",
            "field",
            "field",
            "field",
            "field",
            "settings-add-target",
            view::SHOW_ADVANCED_ID,
        ],
    );
}

fn scan() -> Scan {
    let program = |name: &str| ProgramChoice {
        name: name.to_owned(),
        exe: format!("C:\\{name}.exe"),
    };
    Scan::Programs {
        programs: vec![program("One"), program("Two")],
        held_back: vec![program("Uninstall")],
        unreadable: vec!["A shortcut couldn't be read".into()],
    }
}

/// Lands the scan that opening the add target form started.
fn scanned(window: &mut Window) {
    let page = window.page();
    let (generation, sequence) = (page.generation, page.scan_sequence);
    settings(window, Event::Scanned(generation, sequence, scan()));
}

#[test]
fn the_forms_that_open_on_the_page_are_stops_too() {
    let (_root, _paths, mut window) = full_window(TALL);
    settings(&mut window, Event::AddOpen(true));
    scanned(&mut window);
    settings(&mut window, Event::NewTargetName("new".into()));
    settings(&mut window, Event::NewTargetPath("/bin/new".into()));
    settings(
        &mut window,
        Event::Target("game".to_owned(), TargetEdit::AskRemove),
    );
    let seen = walk(&mut window, Modifiers::empty());
    let remove = [
        "settings-target-game-keep",
        "settings-target-game-confirm",
        "settings-target-game-gamescope-header",
    ];
    assert!(seen.windows(3).any(|ids| ids == remove), "{seen:?}");
    let add = [
        "settings-pick-0",
        "settings-pick-1",
        "settings-held-back",
        "settings-add-name",
        "field",
        "settings-add-browse",
        "settings-add-cancel",
        "settings-add-confirm",
    ];
    assert!(seen.windows(8).any(|ids| ids == add), "{seen:?}");
    presses(&mut window, &remove);
    presses(&mut window, &add[..3]);
    presses(&mut window, &add[5..]);

    // A build that core refuses has a Remove button.
    let refused = FULL
        .replace("wine-tkg", "GE-Proton9-20")
        .replace("[gamescope]", "dxvk = 'latest'\n[gamescope]");
    let (_root, _paths, mut window) = environment_window(&refused, TALL);
    presses(&mut window, &["settings-build-dxvk-remove"]);

    let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
    settings(&mut window, Event::Tab(Tab::Stores));
    let page = window.app.settings.as_mut().unwrap();
    page.steam_key.input_open = true;
    page.steam_key.input = steamgriddb::Secret::new("typed".to_owned());
    page.gog.input_open = true;
    page.gog.login_url = Some("https://example.com".to_owned());
    page.gog.input = steamgriddb::Secret::new("typed".to_owned());
    page.epic.input_open = true;
    page.epic.input = steamgriddb::Secret::new("typed".to_owned());
    let seen = walk(&mut window, Modifiers::empty());
    let forms = [
        "settings-steam-key-save",
        "settings-steam-key-cancel",
        "settings-gog-browse",
        "settings-gog-copy-link",
        "settings-gog-submit",
        "settings-gog-cancel",
        "settings-epic-copy-link",
        "settings-epic-submit",
        "settings-epic-cancel",
    ];
    let found: Vec<_> = seen
        .iter()
        .filter(|id| forms.contains(&id.as_str()))
        .collect();
    assert_eq!(found, forms);
    presses(&mut window, &forms);
}

#[test]
fn reset_from_the_keyboard_moves_to_its_switch() {
    let (_root, _paths, mut window) = full_window(TALL);
    for switch in [
        "settings-gamemode",
        "settings-target-game-mangohud",
        "settings-target-game-gamescope",
    ] {
        lands(&mut window, &format!("{switch}-reset"), Some(switch));
        assert!(!window.stops().contains_id(&format!("{switch}-reset")));
    }
    settings(&mut window, Event::Revert);
    for switch in [
        "settings-gamemode",
        "settings-target-game-mangohud",
        "settings-target-game-gamescope",
    ] {
        clicks(&mut window, &format!("{switch}-reset"));
        assert!(!window.stops().contains_id(&format!("{switch}-reset")));
    }
}

trait Contains {
    fn contains_id(&self, id: &str) -> bool;
}

impl Contains for Vec<(Option<Id>, Rectangle)> {
    fn contains_id(&self, id: &str) -> bool {
        let id = Some(Id::from(id.to_owned()));
        self.iter().any(|(found, _)| *found == id)
    }
}

#[test]
fn adding_and_removing_a_variable_moves_focus_along_the_list() {
    let (_root, paths) = setup();
    fake_runners(&paths);
    write(&paths, FULL);
    write_global(&paths, "[env]\nA = '1'\nB = '2'\n");
    let mut global = open_global_app(&paths);
    let _ = show_advanced(global.settings.as_mut().unwrap(), &paths);
    for app in [open_app(&paths), global] {
        let mut window = Window::new(app, TALL);
        let names = |window: &Window| -> Vec<String> {
            let env = match &window.page().view {
                View::Form(editor) => &editor.form.draft.env,
                View::Global(editor) => &editor.form.draft.env,
                _ => unreachable!(),
            };
            env.iter().map(|row| row.key.clone()).collect()
        };
        let add = |window: &mut Window| settings(window, Event::NewEnvKey("C".into()));
        // The new row takes the place of the one with the +.
        add(&mut window);
        lands(&mut window, "settings-env-add", Some("settings-env-2-name"));
        assert_eq!(names(&window), ["A", "B", "C"]);
        // The next one's x takes the place of the one pressed.
        let first = "settings-env-0-remove";
        lands(&mut window, first, Some(first));
        assert_eq!(names(&window), ["B", "C"]);
        lands(
            &mut window,
            "settings-env-1-remove",
            Some("settings-env-new-name"),
        );
        assert_eq!(names(&window), ["B"]);
        settings(&mut window, Event::Revert);
        add(&mut window);
        clicks(&mut window, "settings-env-add");
        clicks(&mut window, first);
        clicks(&mut window, "settings-env-1-remove");
        assert_eq!(names(&window), ["B"]);
    }
}

#[test]
fn a_problem_under_a_variable_leaves_the_focus_below_it_alone() {
    let (_root, _paths, mut window) = full_window(TALL);
    let below = "settings-env-1-remove";
    window.focus(below);
    for name in ["B", "A"] {
        settings(&mut window, Event::EnvKey(0, name.into()));
        assert_eq!(window.focused(), Some(Id::new(below)), "{name}");
    }
}

#[test]
fn adding_and_removing_a_chip_moves_focus_along_the_list() {
    let (_root, _paths, mut window) = full_window(TALL);
    let game = |edit| Event::Target("game".to_owned(), edit);
    // Each is two equal arguments but the tags.
    for (chips, input) in [
        ("settings-gamescope-args", Event::ArgsInput("new".into())),
        (
            "settings-target-game-arguments",
            game(TargetEdit::ArgsInput("new".into())),
        ),
        (
            "settings-tags",
            Event::ListInput(List::Tags, "three".into()),
        ),
    ] {
        let id = |suffix: &str| format!("{chips}-{suffix}");
        let count = |window: &mut Window| {
            let start = id("remove-");
            window
                .stops()
                .iter()
                .filter(|(stop, _)| name(stop.as_ref()).starts_with(&start))
                .count()
        };
        settings(&mut window, input.clone());
        lands(&mut window, &id("add"), Some(&id("input")));
        assert_eq!(count(&mut window), 3, "{chips}");
        lands(&mut window, &id("remove-0"), Some(&id("remove-0")));
        assert_eq!(count(&mut window), 2, "{chips}");
        lands(&mut window, &id("remove-1"), Some(&id("input")));
        assert_eq!(count(&mut window), 1, "{chips}");
        settings(&mut window, input);
        clicks(&mut window, &id("add"));
        clicks(&mut window, &id("remove-0"));
        clicks(&mut window, &id("remove-0"));
        assert_eq!(count(&mut window), 0, "{chips}");
    }
}

#[test]
fn save_and_revert_leave_focus_nowhere_so_tab_starts_over() {
    for id in [REVERT_ID, SAVE_ID] {
        let (_root, _paths, mut window) = full_window(TALL);
        settings(&mut window, Event::Title("Dusk".into()));
        lands(&mut window, id, None);
        assert_eq!(window.page().saving, id == SAVE_ID);
        window.app.settings.as_mut().unwrap().saving = false;
        window.key(Named::Tab);
        assert_eq!(window.focused(), Some(Id::new(BACK_ID)));
        settings(&mut window, Event::Title("Dawn".into()));
        clicks(&mut window, id);
    }
    // The file changed, so Revert stays on while the page reads it again.
    let (_root, _paths, mut window) = full_window(TALL);
    window.app.settings.as_mut().unwrap().changed_on_disk = true;
    lands(&mut window, REVERT_ID, None);
    assert!(window.page().loading());
}

/// Another program writes `text`, and the page checks the file.
fn rewritten(window: &mut Window, paths: &Paths, text: &str) {
    write(paths, text);
    let page = window.app.settings.as_mut().unwrap();
    let (sequence, generation) = (start_check(page), page.generation);
    let texts = Texts::read(paths, "game");
    settings(window, Event::Checked(generation, sequence, texts));
}

#[test]
fn reload_doesnt_take_saves_focus() {
    let (_root, paths, mut window) = full_window(TALL);
    settings(&mut window, Event::Title("Dusk".into()));
    window.focus(SAVE_ID);
    rewritten(&mut window, &paths, &FULL.replace("'one'", "'uno'"));
    assert!(window.stops().contains_id(RELOAD_ID));
    assert_eq!(window.focused(), None);
    window.key(Named::Enter);
    assert!(window.page().is_dirty() && !window.page().loading());
    presses(&mut window, &[RELOAD_ID]);
}

#[test]
fn a_line_above_the_save_buttons_leaves_their_focus_alone() {
    let (_root, _paths, mut window) = full_window(TALL);
    settings(&mut window, Event::Title("Dusk".into()));
    window.focus(REVERT_ID);
    settings(&mut window, Event::EnvKey(0, "B".into()));
    assert!(window.page().problem().is_some());
    assert_eq!(window.focused(), Some(Id::new(REVERT_ID)));
    settings(&mut window, Event::EnvKey(0, "A".into()));
    assert_eq!(window.focused(), Some(Id::new(REVERT_ID)));
}

#[test]
fn a_keys_status_arriving_never_gives_remove_key_the_focus_of_set_key() {
    let (set, remove) = (
        "settings-steamgriddb-key-set",
        "settings-steamgriddb-key-remove",
    );
    let status = |source| steamgriddb::Status {
        source,
        override_note: source == Some(KeySource::Variable),
    };
    for (on, source, kept) in [
        (set, Some(KeySource::Keyring), false),
        (remove, None, false),
        // Its note and warning come above a button that stays.
        (set, None, true),
        (set, Some(KeySource::Variable), true),
        (remove, Some(KeySource::Variable), true),
    ] {
        let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
        settings(&mut window, Event::Tab(Tab::General));
        window.focus(on);
        let page = window.app.settings.as_mut().unwrap();
        page.steamgriddb.status = Some(status(source));
        page.steamgriddb.result = Some("A line above".into());
        assert_eq!(
            window.focused(),
            kept.then(|| Id::new(on)),
            "{on} {source:?}"
        );
        if !kept {
            window.sent.clear();
            window.key(Named::Enter);
            assert_eq!(window.sent, [""; 0], "{on} {source:?}");
        }
    }
}

#[test]
fn a_target_added_above_doesnt_take_a_headers_or_an_xs_focus() {
    for on in [
        "settings-target-game-header",
        "settings-target-game-arguments-remove-0",
        "settings-target-game-remove",
    ] {
        let (_root, paths, mut window) = full_window(TALL);
        settings(&mut window, Event::Card("early".to_owned(), true));
        window.focus(on);
        let early = "[targets.early]\nexe = '/bin/early'\nargs = ['-e', '-e']\n";
        rewritten(&mut window, &paths, &format!("{FULL}{early}"));
        let generation = window.page().generation;
        let snapshot = load::snapshot(&paths, "game");
        settings(&mut window, Event::Loaded(generation, snapshot));
        assert!(window.bounds("settings-target-early-header").y < window.bounds(on).y);
        assert_eq!(window.focused(), None, "{on}");
        window.key(Named::Enter);
        assert!(!window.page().is_dirty(), "{on}");
        assert_eq!(editor(window.page()).removing, None, "{on}");
    }
}

#[test]
fn a_scan_landing_leaves_the_add_forms_focus_alone() {
    let (_root, _paths, mut window) = full_window(TALL);
    settings(&mut window, Event::AddOpen(true));
    window.focus("settings-add-cancel");
    scanned(&mut window);
    assert_eq!(window.focused(), Some(Id::new("settings-add-cancel")));
    // The list above the button grows and shrinks.
    for shown in [true, false] {
        let button = "settings-held-back";
        lands(&mut window, button, Some(button));
        assert_eq!(editor(window.page()).show_held_back, shown);
    }
}

/// The prompt's Tab order, and that nothing behind it is in reach.
fn assert_prompt_holds_tab(window: &mut Window) {
    for (shift, expected) in [
        (false, KEEP_EDITING_ID),
        (false, DISCARD_ID),
        (false, KEEP_EDITING_ID),
        (true, DISCARD_ID),
        (true, KEEP_EDITING_ID),
    ] {
        let modifiers = if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        };
        window.event(key_pressed(Key::Named(Named::Tab), modifiers, false));
        assert_eq!(window.focused(), Some(Id::new(expected)));
    }
}

fn prompted(open: impl FnOnce(&mut Window)) -> Window {
    let (_root, _paths, mut window) = full_window(WINDOW);
    settings(&mut window, Event::Title("Dusk".into()));
    window.focus("settings-gamemode");
    open(&mut window);
    assert!(window.page().leave_prompt);
    window
}

#[test]
fn the_leave_prompt_opened_from_the_keyboard_starts_on_keep_editing() {
    let opens: [fn(&mut Window); 3] = [
        |window| {
            window.focus(BACK_ID);
            window.key(Named::Enter);
        },
        |window| {
            window.key(Named::Escape);
        },
        |window| {
            window.letter("2", Modifiers::COMMAND);
        },
    ];
    for open in opens {
        let mut window = prompted(open);
        assert_eq!(window.focused(), Some(Id::new(KEEP_EDITING_ID)));
        window.key(Named::Enter);
        assert!(!window.page().leave_prompt);
        assert!(window.page().is_dirty());
        // The page's keys work again, from the top.
        window.key(Named::Tab);
        assert_eq!(window.focused(), Some(Id::new(BACK_ID)));
    }
    let mut window = prompted(opens[1]);
    window.key(Named::Tab);
    window.key(Named::Space);
    assert!(window.app.settings.is_none(), "Discard leaves");
}

#[test]
fn the_leave_prompt_opened_by_the_mouse_shows_no_ring() {
    let opens: [fn(&mut Window); 3] = [
        |window| click_on(window, BACK_ID),
        |window| click_on(window, Section::Trash.label()),
        |window| {
            window.click_with(Point::new(600.0, 400.0), Button::Back);
            window.cursor = Cursor::Unavailable;
        },
    ];
    for open in opens {
        let mut window = prompted(open);
        assert_eq!(window.focused(), None);
        assert_prompt_holds_tab(&mut window);
        click_on(&mut window, KEEP_EDITING_ID);
        assert!(!window.page().leave_prompt);
        assert_eq!(window.focused(), None);
        // The next Escape is the keyboard's again.
        window.key(Named::Escape);
        assert_eq!(window.focused(), Some(Id::new(KEEP_EDITING_ID)));
    }
}

#[test]
fn open_checkup_beside_an_error_tells_a_click_from_a_key() {
    for keyboard in [true, false] {
        let mut window = prompted(|window| {
            let page = window.app.settings.as_mut().unwrap();
            page.error = Some("library.toml".to_owned().into());
            page.error_checkup = true;
            if keyboard {
                window.focus(view::CHECKUP_ID);
                window.key(Named::Enter);
            } else {
                click_on(window, view::CHECKUP_ID);
            }
        });
        let expected = keyboard.then(|| Id::new(KEEP_EDITING_ID));
        assert_eq!(window.focused(), expected);
        settings(&mut window, Event::Discard);
        assert_eq!(window.app.section, Section::Checkup);
    }
}

#[test]
fn the_quit_prompt_takes_the_keys_from_settings_buttons() {
    let press_all = |window: &mut Window| {
        busy(&mut window.app);
        let close = window.app.window_event(iced::window::Event::CloseRequested);
        window.update(close);
        assert!(window.app.close_prompt);
        assert_eq!(window.focused(), None);
        for key in [Named::Enter, Named::Space, Named::Tab, Named::Enter] {
            window.key(key);
        }
        assert!(window.page().is_dirty());
    };
    let (_root, _paths, mut window) = full_window(WINDOW);
    settings(&mut window, Event::Title("Dusk".into()));
    window.focus(REVERT_ID);
    press_all(&mut window);
    // The leave prompt under it lets go too, and stays up.
    let mut window = prompted(|window| {
        window.key(Named::Escape);
    });
    press_all(&mut window);
    assert!(window.page().leave_prompt);
}

#[test]
fn reset_moves_under_its_switch_in_the_narrowest_window() {
    assert_eq!(crate::app_window::live_min_size().width, NARROW.width);
    let (_root, _paths, mut wide) = full_window(TALL);
    let (_root, _paths, mut narrow) = full_window(NARROW);
    for switch in ["settings-gamemode", "settings-target-game-mangohud"] {
        let reset = format!("{switch}-reset");
        let (on, off) = (wide.bounds(switch), wide.bounds(reset.clone()));
        assert!((on.center_y() - off.center_y()).abs() < 1.0, "{switch}");
        assert!(off.x > on.x + on.width, "{switch}");
        let (under, folded) = (narrow.bounds(switch), narrow.bounds(reset.clone()));
        assert_eq!(folded.size(), off.size(), "{switch}");
        if switch == "settings-gamemode" {
            assert!(folded.y >= under.y + under.height, "{folded:?}");
        } else {
            // A card is so narrow that the label takes a line, and there is
            // room for both under it.
            assert!(folded.x > under.x + under.width, "{folded:?}");
        }
        assert!(folded.x + folded.width <= NARROW.width, "{switch}");
        clicks(&mut narrow, &reset);
        assert!(!narrow.stops().contains_id(&reset), "{switch}");
    }
}

#[test]
fn control_enter_presses_nothing_on_a_chip() {
    let (_root, _paths, mut window) = full_window(TALL);
    window.focus("settings-tags-remove-0");
    let enter = key_pressed(Key::Named(Named::Enter), Modifiers::COMMAND, false);
    assert_eq!(window.event(enter), Status::Ignored);
    assert!(!window.page().is_dirty());
}

/// A custom theme with its name field open, on the Appearance tab.
fn themed_window() -> (tempfile::TempDir, Paths, Window) {
    let (root, paths, mut window) = global_window(Capabilities::LINUX);
    settings(&mut window, Event::Tab(Tab::Appearance));
    settings(&mut window, Event::Appearance(Edit::Copy(Slot::Dark)));
    (root, paths, window)
}

fn theme_id(window: &Window) -> String {
    let View::Global(editor) = &window.page().view else {
        unreachable!()
    };
    editor.appearance.themes[0].id.clone()
}

#[test]
fn tab_skips_a_locked_global_pages_fields_and_buttons() {
    let (_root, _paths, mut window) = themed_window();
    let theme = theme_id(&window);
    settings(
        &mut window,
        Event::Appearance(Edit::RenameOpen(theme.clone())),
    );
    settings(&mut window, Event::Appearance(Edit::AskDelete(theme)));
    settings(&mut window, Event::NewEnvKey("NEW".into()));
    window.app.settings.as_mut().unwrap().saving = true;
    for (tab, body) in [
        // The keys and the stores' logins save on their own.
        (Tab::General, &ART[4..]),
        (Tab::Appearance, &[]),
        (Tab::Controller, &[]),
        (
            Tab::Stores,
            &["settings-steam-key-set", "settings-steam-key-remove"],
        ),
        (Tab::Advanced, &[]),
    ] {
        walks_tab(&mut window, &TABS, tab, body, &[]);
    }
}

#[test]
fn a_key_opening_a_form_goes_into_it_and_its_cancel_comes_back() {
    let (_root, _paths, mut window) = full_window(TALL);
    let target = "settings-target-game-gamescope";
    for (open, first, close) in [
        (
            "settings-add-target".to_owned(),
            "settings-add-name".to_owned(),
            "settings-add-cancel".to_owned(),
        ),
        (
            format!("{target}-remove"),
            format!("{target}-keep"),
            format!("{target}-keep"),
        ),
    ] {
        lands(&mut window, &open, Some(&first));
        lands(&mut window, &close, Some(&open));
        clicks(&mut window, &open);
        clicks(&mut window, &close);
    }
    // Edit here copies the environment's fields, and the first takes focus.
    let here = format!("{target}-edit-here");
    lands(
        &mut window,
        &here,
        Some(&format!("{target}-gamescope-width")),
    );
    settings(&mut window, Event::Revert);
    clicks(&mut window, &here);
    // Removing the target for good leaves focus nowhere.
    settings(
        &mut window,
        Event::Target("game".to_owned(), TargetEdit::AskRemove),
    );
    lands(&mut window, "settings-target-game-confirm", None);
}

#[test]
fn set_key_goes_into_its_field_and_cancel_comes_back() {
    let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
    for (tab, key) in [
        (Tab::General, "settings-steamgriddb-key"),
        (Tab::Stores, "settings-steam-key"),
    ] {
        settings(&mut window, Event::Tab(tab));
        let (set, cancel) = (format!("{key}-set"), format!("{key}-cancel"));
        lands(&mut window, &set, Some(&format!("{key}-field")));
        lands(&mut window, &cancel, Some(&set));
        clicks(&mut window, &set);
        clicks(&mut window, &cancel);
    }
}

#[test]
fn canceling_a_login_comes_back_to_log_in() {
    let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
    settings(&mut window, Event::Tab(Tab::Stores));
    let open = |window: &mut Window| {
        let page = window.app.settings.as_mut().unwrap();
        page.gog.status = Some(gog::Status::LoggedOut);
        page.gog.input_open = true;
        page.epic.status = Some(account::Status {
            account: account::Account::LoggedOut,
            legendary: account::Program::Missing,
        });
        page.epic.input_open = true;
    };
    for store in ["gog", "epic"] {
        let cancel = format!("settings-{store}-cancel");
        open(&mut window);
        lands(
            &mut window,
            &cancel,
            Some(&format!("settings-{store}-log-in")),
        );
        open(&mut window);
        clicks(&mut window, &cancel);
    }
}

#[test]
fn a_themes_name_field_and_question_take_focus_from_a_key_and_give_it_back() {
    use theme_colors::{DELETE_ID, KEEP_ID, NAME_ID, RENAME_APPLY_ID, RENAME_CANCEL_ID, RENAME_ID};
    let (_root, _paths, mut window) = themed_window();
    lands(&mut window, RENAME_ID, Some(NAME_ID));
    lands(&mut window, RENAME_CANCEL_ID, Some(RENAME_ID));
    lands(&mut window, RENAME_ID, Some(NAME_ID));
    lands(&mut window, RENAME_APPLY_ID, Some(RENAME_ID));
    // The Enter that opened the field, still held, doesn't submit it. A new
    // one does.
    lands(&mut window, RENAME_ID, Some(NAME_ID));
    window.hold(Named::Enter);
    assert_eq!(window.focused(), Some(Id::new(NAME_ID)));
    window.key(Named::Enter);
    assert_eq!(window.focused(), Some(Id::new(RENAME_ID)));
    lands(&mut window, DELETE_ID, Some(KEEP_ID));
    lands(&mut window, KEEP_ID, Some(DELETE_ID));

    // A name that another theme has leaves the field open.
    settings(&mut window, Event::Appearance(Edit::Copy(Slot::Dark)));
    let View::Global(editor) = &window.page().view else {
        unreachable!()
    };
    let shown = editor.appearance.draft.dark.clone();
    let other = editor
        .appearance
        .themes
        .iter()
        .find(|theme| theme.id != shown)
        .unwrap()
        .name
        .clone();
    lands(&mut window, RENAME_ID, Some(NAME_ID));
    settings(&mut window, Event::Appearance(Edit::RenameText(other)));
    lands(&mut window, RENAME_APPLY_ID, Some(NAME_ID));

    // A click moves focus into neither.
    settings(&mut window, Event::Appearance(Edit::RenameCancel));
    for (button, inside) in [(RENAME_ID, NAME_ID), (DELETE_ID, KEEP_ID)] {
        click_on(&mut window, button);
        assert!(window.stops().contains_id(inside));
        assert_ne!(window.focused(), Some(Id::new(inside)));
    }
}

#[test]
fn revert_is_no_stop_while_the_page_reloads_after_a_save() {
    let (_root, paths, mut window) = full_window(TALL);
    let page = window.app.settings.as_mut().unwrap();
    let _ = page.reload_after(&paths, Mode::Replace, true);
    page.changed_on_disk = true;
    assert!(page.locked() && !page.saving);
    assert!(!window.stops().contains_id(REVERT_ID));
    // Any other reload takes a Revert.
    let page = window.app.settings.as_mut().unwrap();
    page.pending = None;
    let _ = page.reload(&paths, Mode::Replace);
    assert!(window.stops().contains_id(REVERT_ID));
}

#[test]
fn the_mouses_back_shows_no_ring_whatever_key_comes_with_it() {
    let back = iced::Event::Mouse(mouse::Event::ButtonPressed(Button::Back));
    let shift = key_pressed(Key::Named(Named::Shift), Modifiers::SHIFT, false);
    for events in [[shift.clone(), back.clone()], [back, shift]] {
        let mut window = prompted(|window| {
            window.batch(events.to_vec());
        });
        assert_eq!(window.focused(), None, "{events:?}");
        window.key(Named::Escape);
        window.key(Named::Escape);
        assert_eq!(window.focused(), Some(Id::new(KEEP_EDITING_ID)));
    }
}

#[test]
fn escape_is_the_keyboards_after_back_closed_the_quit_prompt() {
    let window = prompted(|window| {
        busy(&mut window.app);
        let close = window.app.window_event(iced::window::Event::CloseRequested);
        window.update(close);
        assert!(window.app.close_prompt);
        window.event(iced::Event::Mouse(mouse::Event::ButtonPressed(
            Button::Back,
        )));
        assert!(!window.app.close_prompt && !window.page().leave_prompt);
        window.key(Named::Escape);
    });
    let mut window = window;
    assert_eq!(window.focused(), Some(Id::new(KEEP_EDITING_ID)));
}

#[test]
fn reset_keeps_its_whole_label_in_the_narrowest_window_in_every_language() {
    let mut widths = Vec::new();
    for language in wineo_l10n::listed() {
        wineo_l10n::with_language(language.tag, || {
            let (_root, _paths, mut wide) = full_window(TALL);
            let (_root, _paths, mut narrow) = full_window(NARROW);
            for switch in ["settings-gamemode", "settings-target-game-mangohud"] {
                let reset = format!("{switch}-reset");
                let (whole, folded) = (wide.bounds(reset.clone()), narrow.bounds(reset));
                assert_eq!(folded.size(), whole.size(), "{} {switch}", language.tag);
                let card = narrow.bounds("settings-scroll");
                assert!(
                    folded.x >= card.x && folded.x + folded.width <= card.x + card.width,
                    "{} {switch} {folded:?} {card:?}",
                    language.tag
                );
                widths.push(whole.width);
            }
        });
    }
    // The languages say it in different lengths, so each was really shown.
    assert!(widths.iter().any(|width| *width != widths[0]), "{widths:?}");
}

/// The first control after the tabs, as Tab finds it.
fn first_control(window: &mut Window) -> Option<Id> {
    window.focus(TABS[4]);
    window.key(Named::Tab);
    window.focused()
}

#[test]
fn down_goes_from_the_tabs_into_the_page_and_up_comes_back() {
    let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
    for tab in Tab::ALL {
        settings(&mut window, Event::Tab(tab));
        let first = first_control(&mut window);
        assert!(first.is_some(), "{tab:?}");
        let selected = Some(Id::new(tab.id()));
        // From any tab, into the one that shows and back to it.
        for from in TABS {
            window.focus(from);
            assert_eq!(window.key(Named::ArrowDown), Status::Captured, "{tab:?}");
            assert_eq!(window.focused(), first, "{tab:?}");
            assert_eq!(window.key(Named::ArrowUp), Status::Captured, "{tab:?}");
            assert_eq!(window.focused(), selected, "{tab:?}");
            assert!(!window.page().any_menu_open(), "{tab:?}");
        }
        window.key(Named::ArrowUp);
        assert_eq!(window.focused(), selected, "{tab:?}: nowhere above");
        assert_eq!(window.page().tab, tab);
    }
}

#[test]
fn up_and_down_past_the_first_control_stay_with_the_control() {
    let (_root, _paths, mut window) = global_window(Capabilities::LINUX);
    // Not the first control, so Up still opens it.
    settings(&mut window, Event::Tab(Tab::Appearance));
    window.focus(appearance::MOTION_ID);
    window.key(Named::ArrowUp);
    assert!(window.page().any_menu_open());
    window.key(Named::Escape);
    settings(&mut window, Event::Tab(Tab::General));
    let below = "settings-gamemode";
    for key in [Named::ArrowUp, Named::ArrowDown] {
        window.focus(below);
        assert_eq!(window.key(key), Status::Ignored);
        assert_eq!(window.focused(), Some(Id::new(below)));
    }
    let tab = TABS[0];
    window.focus(tab);
    window.event(key_pressed(
        Key::Named(Named::ArrowDown),
        Modifiers::CTRL,
        false,
    ));
    assert_eq!(window.focused(), Some(Id::new(tab)), "with Ctrl");
    // Nor does either reach the page under the leave prompt.
    window.app.settings.as_mut().unwrap().leave_prompt = true;
    window.key(Named::ArrowDown);
    assert_eq!(window.focused(), Some(Id::new(tab)), "under the prompt");
}

#[test]
fn a_dropdown_as_the_first_control_opens_on_down_and_leaves_on_up() {
    // Only a Mac's General starts with one.
    let (_root, _paths, mut window) = global_window(Capabilities::MACOS);
    settings(&mut window, Event::Tab(Tab::General));
    let list = Some(Id::new("settings-when-starts"));
    window.focus(TABS[0]);
    window.key(Named::ArrowDown);
    assert_eq!(window.focused(), list);
    window.hold(Named::ArrowDown);
    assert!(!window.page().any_menu_open(), "still held");
    window.key(Named::ArrowDown);
    assert!(window.page().any_menu_open());
    window.key(Named::ArrowUp);
    assert!(window.page().any_menu_open(), "Up moves in the open list");
    window.key(Named::Escape);
    window.hold(Named::ArrowUp);
    assert_eq!(window.focused(), list, "still held");
    window.key(Named::ArrowUp);
    assert!(!window.page().any_menu_open());
    assert_eq!(window.focused(), Some(Id::new(TABS[0])));
}

#[test]
fn down_into_a_scrolled_page_scrolls_back_to_its_first_control() {
    let (_root, paths) = setup();
    let mut window = Window::new(open_global_app(&paths), WINDOW);
    let first = first_control(&mut window).unwrap();
    let top = window.bounds("settings-tray");
    assert_eq!(first, Id::new("settings-tray"));
    window.run(iced::widget::operation::scroll_to(
        Id::new(view::SCROLL_ID),
        iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 400.0 },
    ));
    assert!(window.bounds("settings-tray").y < top.y);
    window.focus(TABS[0]);
    window.key(Named::ArrowDown);
    assert_eq!(window.focused(), Some(first));
    let header = window.bounds(TABS[0]);
    assert!(window.bounds("settings-tray").y > header.y + header.height);
}
