//! What Settings shows on each capability list: the macOS list hides what
//! it lacks, and the Linux list keeps everything.

use super::*;
use wineo_core::capabilities::Capabilities;

fn global_on(paths: &Paths, capabilities: Capabilities) -> Page {
    let mut page = Page::new_global_on(1, capabilities);
    let _ = page.reload(paths, Mode::Replace);
    let _ = page.update(paths, Event::Loaded(1, load::snapshot_global(paths)));
    page
}

fn tab_texts(page: &mut Page, paths: &Paths, tab: Tab) -> Vec<String> {
    page.tab = tab;
    page_texts(page, paths)
}

/// The global page's texts on each tab, Advanced shown.
fn all_global_texts(paths: &Paths, capabilities: Capabilities) -> Vec<String> {
    let mut page = global_on(paths, capabilities);
    page.advanced_settings = true;
    Tab::ALL
        .into_iter()
        .flat_map(|tab| tab_texts(&mut page, paths, tab))
        .collect()
}

fn global_hidden() -> Vec<String> {
    vec![
        tr!("settings-tray-icon"),
        tr!("settings-closing-window"),
        tr!("settings-section-launch-defaults"),
        Switch::Gamemode.label(),
        tr!("settings-section-retroarch"),
        tr!("settings-tab-stores"),
        tr!("settings-section-steam"),
        tr!("settings-section-gog"),
        tr!("settings-section-epic"),
        tr!("settings-external-runners"),
        global::Field::RunnerRoot.label(),
        global::Field::DxvkRoot.label(),
        global::Field::Vkd3dRoot.label(),
        view::gamecube_adapter_switch(),
    ]
}

#[test]
fn the_macos_list_hides_global_sections_the_linux_list_shows() {
    let (_root, paths) = setup();
    let mac = all_global_texts(&paths, Capabilities::MACOS);
    let linux = all_global_texts(&paths, Capabilities::LINUX);
    for label in global_hidden() {
        assert!(!mac.contains(&label), "{label} shows on macOS: {mac:?}");
        assert!(linux.contains(&label), "{label} missing on Linux");
    }
    // The arch picker shows only the chosen one until it opens.
    assert_eq!(view::global_arches(Capabilities::MACOS), [Arch::Win64]);
    assert_eq!(
        view::global_arches(Capabilities::LINUX),
        [Arch::Win64, Arch::Win32]
    );
    // What both platforms have stays.
    for label in [
        tr!("settings-section-coverflow"),
        tr!("settings-section-art"),
        global::Field::PrefixRoot.label(),
        view::controller_switch(),
    ] {
        assert!(mac.contains(&label), "{label} missing on macOS");
    }
}

/// The General tab of a global page whose file says `desktop`.
fn general_texts(capabilities: Capabilities, desktop: &str) -> Vec<String> {
    let (_root, paths) = setup();
    fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
    fs::write(paths.library_file(), desktop).unwrap();
    let mut page = global_on(&paths, capabilities);
    tab_texts(&mut page, &paths, Tab::General)
}

#[test]
fn macos_keeps_the_start_and_stop_rows_without_a_tray() {
    let file = "[desktop]\ntray = false\non_start = \"hide\"\n";
    let mac = general_texts(Capabilities::MACOS, file);
    for label in [
        tr!("settings-section-desktop"),
        tr!("settings-when-starts"),
        tr!("settings-when-stops"),
    ] {
        assert!(mac.contains(&label), "{label} missing on macOS: {mac:?}");
    }
    for label in [
        tr!("settings-tray-icon"),
        tr!("settings-closing-window"),
        // A locked choice shows as text; an open one doesn't.
        tr!("settings-on-start-hide-dock"),
        view::needs_tray_note(),
    ] {
        assert!(!mac.contains(&label), "{label} shows on macOS: {mac:?}");
    }
    let linux = general_texts(Capabilities::LINUX, file);
    for label in [
        tr!("settings-tray-icon"),
        tr!("settings-closing-window"),
        tr!("settings-on-start-hide"),
        view::needs_tray_note(),
    ] {
        assert!(
            linux.contains(&label),
            "{label} missing on Linux: {linux:?}"
        );
    }
    assert!(!linux.contains(&tr!("settings-on-start-hide-dock")));
}

#[test]
fn the_dock_rows_take_choices_with_the_tray_off() {
    use wineo_core::library::{OnStart, OnStop};
    for (capabilities, takes) in [(Capabilities::MACOS, true), (Capabilities::LINUX, false)] {
        let (_root, paths) = setup();
        fs::create_dir_all(paths.library_file().parent().unwrap()).unwrap();
        fs::write(paths.library_file(), "[desktop]\ntray = false\n").unwrap();
        let mut page = global_on(&paths, capabilities);
        let _ = page.update(&paths, Event::GlobalOnStart(OnStart::Hide));
        let _ = page.update(&paths, Event::GlobalOnStop(OnStop::Show));
        let desktop = global_editor(&page).form.draft.desktop;
        assert!(!desktop.tray);
        assert_eq!(desktop.on_start == OnStart::Hide, takes);
        assert_eq!(desktop.on_stop == OnStop::Show, takes);
    }
    assert_eq!(
        view::DockStartChoice::ALL.map(|choice| choice.to_string()),
        ["Keep the window open", "Hide to the Dock"]
    );
}

#[test]
fn the_stores_tab_cant_be_selected_or_revealed_on_macos() {
    let (_root, paths) = setup();
    let mut mac = global_on(&paths, Capabilities::MACOS);
    let _ = mac.update(&paths, Event::Tab(Tab::Stores));
    assert_eq!(mac.tab, Tab::General);
    assert_eq!(
        mac.shown_tabs(),
        [
            Tab::General,
            Tab::Appearance,
            Tab::Controller,
            Tab::Advanced
        ]
    );
    assert!(mac.refresh_steam_key(&paths).units() == 0);
    assert!(mac.refresh_gog(&paths).units() == 0);
    assert!(mac.refresh_epic(&paths).units() == 0);
    let mut linux = global_on(&paths, Capabilities::LINUX);
    let _ = linux.update(&paths, Event::Tab(Tab::Stores));
    assert_eq!(linux.tab, Tab::Stores);
    assert_eq!(linux.shown_tabs(), Tab::ALL);
    assert!(linux.refresh_gog(&paths).units() > 0);

    let mut app = App::boot_on(paths.clone(), Capabilities::MACOS).0;
    let _ = app.open_steam_key_settings();
    assert!(app.settings.as_ref().unwrap().reveal.is_none());
    let mut app = App::boot_on(paths.clone(), Capabilities::LINUX).0;
    let _ = app.open_steam_key_settings();
    assert_eq!(
        app.settings.as_ref().unwrap().reveal,
        Some(Reveal::SteamKey)
    );
}

#[test]
fn the_global_runner_picker_offers_only_crossover_on_macos() {
    let runners = [
        RunnerChoice {
            name: "system".into(),
            launcher: None,
            proton: Some(false),
        },
        RunnerChoice {
            name: "GE-Proton10-1".into(),
            launcher: None,
            proton: Some(true),
        },
        RunnerChoice {
            name: "crossover".into(),
            launcher: None,
            proton: Some(false),
        },
        RunnerChoice {
            name: "crossover-preview".into(),
            launcher: None,
            proton: Some(false),
        },
    ];
    let names = |selected: &str, capabilities| {
        runner_picker::offered(&runners, selected, capabilities)
            .map(|choice| choice.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names("crossover", Capabilities::MACOS),
        ["crossover", "crossover-preview"]
    );
    // What a shared config names now stays in the list, so it shows.
    assert_eq!(
        names("system", Capabilities::MACOS),
        ["system", "crossover", "crossover-preview"]
    );
    assert_eq!(names("crossover", Capabilities::LINUX).len(), 4);
}

/// A Wine environment with a target, its settings open on that target.
fn environment_texts(paths: &Paths, capabilities: Capabilities, config: &str) -> Vec<String> {
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("game"), config).unwrap();
    let mut page = Page::new_on("game".into(), 1, capabilities);
    let _ = page.reload(paths, Mode::Replace);
    let _ = page.update(paths, Event::Loaded(1, load::snapshot(paths, "game")));
    let _ = page.update(paths, Event::Card("app".into(), true));
    page_texts(&page, paths)
}

#[test]
fn the_macos_list_hides_environment_settings_it_cant_use() {
    let (_root, paths) = setup();
    let config = "prefix = '/tmp/p'\nrunner = 'wine'\narch = 'win64'\n\
        [targets.app]\nexe = 'app'\ndefault = true\n";
    let mac = environment_texts(&paths, Capabilities::MACOS, config);
    let linux = environment_texts(&paths, Capabilities::LINUX, config);
    for label in [
        tr!("settings-section-launch"),
        Switch::Mangohud.label(),
        tr!("settings-gamescope"),
        tr!("settings-section-components"),
        tr!("settings-section-winetricks"),
        tr!("settings-desktop-entry"),
    ] {
        assert!(!mac.contains(&label), "{label} shows on macOS: {mac:?}");
        assert!(linux.contains(&label), "{label} missing on Linux");
    }
    for label in [tr!("settings-section-tags"), tr!("settings-entry-name")] {
        assert!(mac.contains(&label), "{label} missing on macOS");
    }

    // A Steam game's own desktop entry switch goes the same way.
    let steam = "kind = 'proxied'\nlauncher = 'steam'\napp_id = '10'\n";
    let label = tr!("settings-desktop-entry");
    assert!(!environment_texts(&paths, Capabilities::MACOS, steam).contains(&label));
    assert!(environment_texts(&paths, Capabilities::LINUX, steam).contains(&label));
}

/// Runs `test` in a child on the macOS list, which core reads for itself,
/// with a fake CrossOver `change` may break. False in the child, so the
/// caller runs the test itself.
fn handed_to_a_child(test: &str, change: impl FnOnce(&std::path::Path)) -> bool {
    let test = format!("settings::tests::capabilities::{test}");
    if crate::test_child::is(&test) {
        return false;
    }
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("CrossOver.app");
    crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
    change(&app);
    crate::test_child::run(&test, "macos", &app);
    true
}

fn choice_names(page: &Page, selected: &str) -> Vec<String> {
    runner_picker::offered(
        &global_editor(page).runners,
        selected,
        Capabilities::current(),
    )
    .map(|choice| choice.name.clone())
    .collect()
}

/// A `config.toml` shared with Linux keeps its Linux runner through a save
/// of anything else, and picking CrossOver replaces it.
#[test]
fn an_unrelated_global_save_leaves_the_runner_unwritten() {
    if handed_to_a_child(
        "an_unrelated_global_save_leaves_the_runner_unwritten",
        |_| {},
    ) {
        return;
    }
    let (_root, paths) = setup();
    let shared = "[defaults]\nrunner = \"GE-Proton9-20\" # Linux's\n";
    write_global(&paths, shared);
    let read = || fs::read_to_string(paths.global_config()).unwrap();
    let mac = Capabilities::current();

    let mut page = global_on(&paths, mac);
    // Shown as the file has it, like `wineo config`.
    let texts = |page: &mut Page| {
        page.advanced_settings = true;
        page.saving = true;
        let texts = tab_texts(page, &paths, Tab::Advanced);
        page.saving = false;
        texts
    };
    assert!(texts(&mut page).contains(&"GE-Proton9-20".to_owned()));
    // Its own list offers it too, though it isn't one core lists.
    let offered = choice_names(&page, "GE-Proton9-20");
    assert!(offered.contains(&"GE-Proton9-20".to_owned()), "{offered:?}");
    let field = Event::GlobalField(global::Field::StopTimeout, "30".into());
    let _ = page.update(&paths, field);
    let report = load::save_global(&paths, &global_editor(&page).form.edits()).unwrap();
    assert_eq!(report.failed, None);
    assert!(read().contains("runner = \"GE-Proton9-20\" # Linux's"));
    assert!(read().contains("stop_timeout = 30"));

    let mut page = global_on(&paths, mac);
    let crossover = global_editor(&page)
        .runners
        .iter()
        .find(|choice| choice.name == "crossover")
        .unwrap()
        .clone();
    let _ = page.update(&paths, Event::GlobalRunner(crossover));
    assert_eq!(page.changes(), 1);
    let report = load::save_global(&paths, &global_editor(&page).form.edits()).unwrap();
    assert_eq!(report.failed, None);
    assert!(read().contains("runner = \"crossover\""), "{}", read());
    let global = GlobalConfig::load(&paths).unwrap();
    assert_eq!(global.defaults.ignored_runner, None);
}

#[test]
fn the_runner_picker_leaves_out_a_crossover_app_that_cant_be_used() {
    let test = "the_runner_picker_leaves_out_a_crossover_app_that_cant_be_used";
    let break_it = |app: &std::path::Path| {
        fs::remove_file(app.join(wineo_core::crossover::LOADER)).unwrap();
    };
    if handed_to_a_child(test, break_it) {
        return;
    }
    let (_root, paths) = setup();
    write_global(&paths, "[defaults]\nrunner = \"crossover-preview\"\n");
    let page = global_on(&paths, Capabilities::current());
    // Both are found, and what's set now still shows.
    assert!(global_editor(&page).runners.len() >= 2);
    assert_eq!(
        choice_names(&page, "crossover-preview"),
        ["crossover-preview"]
    );
    assert!(
        !choice_names(&page, "system")
            .iter()
            .any(|name| wineo_core::crossover::is_name(name))
    );
}

#[test]
fn a_target_added_on_macos_saves_without_a_desktop_entry() {
    if handed_to_a_child(
        "a_target_added_on_macos_saves_without_a_desktop_entry",
        |_| {},
    ) {
        return;
    }
    let (_root, paths) = setup();
    write(
        &paths,
        "kind = \"native\"\n[targets.game]\nexe = \"/bin/sh\"\ndefault = true\n",
    );
    let mut page = Page::new_on("game".into(), 1, Capabilities::current());
    let _ = page.reload(&paths, Mode::Replace);
    land(&mut page, &paths);
    let _ = page.update(&paths, Event::NewTargetName("extra".into()));
    let _ = page.update(&paths, Event::NewTargetPath("/bin/sh".into()));
    add(&mut page, &paths);
    assert_eq!(editor(&page).add_error, None);
    let report = load::save(&paths, "game", &editor(&page).form.edits()).unwrap();
    assert_eq!(report.failed, None);
    let environment = wineo_core::environment::Environment::load(&paths, "game").unwrap();
    let extra = &environment.config.targets["extra"];
    assert_eq!(extra.exe, "/bin/sh");
    assert!(!extra.desktop && extra.name.is_none(), "{extra:?}");
}

#[test]
fn removing_a_target_warns_of_its_desktop_entry_only_where_there_are_any() {
    let (_root, paths) = setup();
    let config = "prefix = '/tmp/p'\nrunner = 'wine'\narch = 'win64'\n\
        [targets.app]\nexe = 'app'\ndesktop = true\n";
    let texts = |capabilities| {
        write(&paths, config);
        let mut page = Page::new_on("game".into(), 1, capabilities);
        let _ = page.reload(&paths, Mode::Replace);
        land(&mut page, &paths);
        let _ = page.update(&paths, Event::Card("app".into(), true));
        target(&mut page, &paths, "app", TargetEdit::AskRemove);
        page_texts(&page, &paths)
    };
    let ask = tr!("settings-remove-target-ask", target = "app", name = "game");
    let entry = tr!("settings-remove-target-entry", entry = "app");
    let mac = texts(Capabilities::MACOS);
    assert!(mac.contains(&ask) && !mac.contains(&entry), "{mac:?}");
    let linux = texts(Capabilities::LINUX);
    assert!(linux.contains(&ask) && linux.contains(&entry), "{linux:?}");
}

#[test]
fn protons_own_fields_are_hidden_on_macos_and_a_save_keeps_them() {
    let (_root, paths) = setup();
    let page_on = |capabilities| {
        let mut page = Page::new_on("game".into(), 1, capabilities);
        let _ = page.reload(&paths, Mode::Replace);
        land(&mut page, &paths);
        page.advanced_settings = true;
        page
    };
    write(
        &paths,
        "prefix = '/tmp/p'\nrunner = 'wine'\narch = 'win64'\ngameid = 'umu-1'\nstore = 'gog'\n",
    );
    let fields = [tr!("settings-game-id"), tr!("settings-store")];
    let linux = page_texts(&page_on(Capabilities::LINUX), &paths);
    let mut page = page_on(Capabilities::MACOS);
    let mac = page_texts(&page, &paths);
    for field in fields {
        assert!(!mac.contains(&field), "{field} shows on macOS: {mac:?}");
        assert!(linux.contains(&field), "{field} missing on Linux");
    }
    assert!(mac.contains(&tr!("settings-prefix")));
    let _ = page.update(&paths, Event::GameId(String::new()));
    assert!(!page.is_dirty());

    let _ = page.update(&paths, Event::ListInput(List::Tags, "mine".into()));
    let _ = page.update(&paths, Event::ListAdd(List::Tags));
    assert_eq!(page.problem(), None);
    let applied = apply(&page, &paths);
    assert!(applied.failed.is_none(), "{:?}", applied.failed);
    let text = fs::read_to_string(paths.environment_config("game")).unwrap();
    for kept in ["gameid = 'umu-1'", "store = 'gog'", "mine"] {
        assert!(text.contains(kept), "{kept}: {text}");
    }
}
