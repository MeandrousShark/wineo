use super::*;

#[test]
fn card_titles_put_the_persons_title_first() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let wine = "prefix = '/tmp/p'\nrunner = 'wine'\narch = 'win64'\n";
    let entry = "[targets.app]\nexe = 'app'\ndefault = true\ndesktop = true\nname = 'Entry Name'\n";
    for (name, text) in [
        ("titled-wine", format!("{wine}title = 'My Title'\n{entry}")),
        (
            "titled-native",
            "kind = 'native'\ntitle = 'Native Title'\n".to_owned(),
        ),
        ("entry-only", format!("{wine}{entry}")),
        ("rimworld", "kind = 'native'\n".to_owned()),
        // Loading takes these, and the card shows what's left of them.
        (
            "padded",
            "kind = 'native'\ntitle = '  Padded  '\n".to_owned(),
        ),
        ("blank", format!("kind = 'native'\ntitle = '   '\n{entry}")),
        (
            "bg3",
            "kind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\ntitle = 'Fallback'\n"
                .to_owned(),
        ),
    ] {
        fs::write(paths.environment_config(name), text).unwrap();
    }
    let cards = load_library(&paths).unwrap();
    let title = |name: &str| {
        cards
            .iter()
            .find(|card| card.name == name)
            .unwrap()
            .display_title
            .clone()
    };
    assert_eq!(title("titled-wine"), "My Title");
    assert_eq!(title("titled-native"), "Native Title");
    assert_eq!(title("entry-only"), "Entry Name");
    assert_eq!(title("rimworld"), "rimworld");
    assert_eq!(title("padded"), "Padded");
    assert_eq!(title("blank"), "Entry Name");
    // No Steam here, so the import's fallback stands in for Steam's name.
    assert_eq!(title("bg3"), "Fallback");
}

#[test]
fn missing_stats_use_the_kind_specific_fallback() {
    let shown = |kind| {
        let played = fallback_played(kind);
        let mut card = crate::tests::card("game", State::Inactive, 0);
        card.seconds = played.seconds;
        card.playtime_unknown = played.playtime_unknown;
        card.sessions = played.sessions;
        card.last_played_at = played.last_played_at;
        card.last_played_unknown = played.last_played_unknown;
        (
            card.playtime(),
            card.sessions_label(),
            card.last_played_label(),
        )
    };
    let never = ("never played".into(), "0".into(), "never".into());
    assert_eq!(shown(Some(CardKind::Wine)), never);
    assert_eq!(shown(Some(CardKind::Native)), never);
    assert_eq!(shown(None), never);
    assert_eq!(
        shown(Some(CardKind::Proxied)),
        ("unknown".into(), "-".into(), "unknown".into())
    );
}

#[test]
fn launch_button_label_uses_the_exact_game_tag() {
    let card = |tags: Vec<&str>| Card {
        name: "env_id".into(),
        kind: None,
        display_title: "My App".into(),
        steam: None,
        store_id: None,
        app_id: None,
        genres: Vec::new(),
        state: State::Inactive,
        lost: false,
        prefix: None,
        busy: false,
        busy_holder: None,
        unresolved: false,
        error: None,
        seconds: 0,
        playtime_unknown: false,
        last_played_at: None,
        sessions: Some(0),
        last_played_unknown: false,
        playtime_text: None,
        id: None,
        added: None,
        favorite: false,
        hidden: false,
        progress: None,
        notes: None,
        source: wineo_core::source::Source::new(Default::default()),
        tags: tags.into_iter().map(str::to_owned).collect(),
        targets: Vec::new(),
        runs: std::sync::Arc::default(),
        default_target: None,
        art: None,
        panel_art: HashMap::new(),
        gog: None,
        epic: None,
        refused: None,
    };

    assert_eq!(card(vec!["game"]).launch_button_label(), "Play");
    assert_eq!(card(vec!["Game"]).launch_button_label(), "Launch");
    assert_eq!(card(vec!["work"]).launch_button_label(), "Launch");
}

/// Cards with no `game` tag, each with the facts that decide its source.
fn untagged_sources() -> [(&'static str, wineo_core::source::Facts<'static>, bool); 8] {
    use wineo_core::source::Facts;
    let facts = Facts::default;
    [
        (
            "steam",
            Facts {
                steam: true,
                ..facts()
            },
            true,
        ),
        (
            "gog",
            Facts {
                gog_id: Some("1207658924"),
                ..facts()
            },
            true,
        ),
        (
            "epic",
            Facts {
                epic_id: Some("Sugar"),
                ..facts()
            },
            true,
        ),
        (
            "heroic sideload",
            Facts {
                heroic_id: Some("abc"),
                ..facts()
            },
            true,
        ),
        (
            "heroic amazon",
            Facts {
                heroic_id: Some("abc"),
                store_hint: Some("amazon"),
                ..facts()
            },
            true,
        ),
        (
            "emulated",
            Facts {
                emulator: Some("dolphin"),
                native: true,
                ..facts()
            },
            true,
        ),
        ("plain windows", facts(), false),
        (
            "plain native",
            Facts {
                native: true,
                ..facts()
            },
            false,
        ),
    ]
}

#[test]
fn a_store_a_heroic_import_or_an_emulator_makes_a_game_without_the_tag() {
    for (name, facts, game) in untagged_sources() {
        let mut card = crate::tests::card("env", State::Inactive, 0);
        card.source = Source::new(facts);
        assert!(card.tags.is_empty(), "{name}");
        assert_eq!(card.is_game(), game, "{name}");
        assert_eq!(
            card.launch_button_label(),
            if game { "Play" } else { "Launch" },
            "{name}"
        );
    }
}

#[test]
fn cards_know_their_kind() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for (name, text) in [
        (
            "bg3",
            "kind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\n",
        ),
        ("dusk", "kind = 'native'\n"),
        (
            "notes",
            "prefix = '/tmp/notes'\nrunner = 'wine'\narch = 'win64'\n",
        ),
        ("broken", "not toml ["),
    ] {
        fs::write(paths.environment_config(name), text).unwrap();
    }
    let cards = load_library(&paths).unwrap();
    let kind = |name: &str| cards.iter().find(|card| card.name == name).unwrap().kind;
    assert_eq!(kind("bg3"), Some(CardKind::Proxied));
    assert_eq!(kind("dusk"), Some(CardKind::Native));
    assert_eq!(kind("notes"), Some(CardKind::Wine));
    assert_eq!(kind("broken"), None);
    let bg3 = cards.iter().find(|card| card.name == "bg3").unwrap();
    assert!(bg3.prefix.is_none());
    assert_eq!(bg3.default_target.as_deref(), Some("steam"));
}

#[test]
fn an_emulated_card_shows_its_emulator_and_says_play_without_a_tag() {
    use wineo_core::emulator::Emulator;
    use wineo_core::source::Platform;
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let emulated = |emulator: &str| {
        format!(
            "kind = 'native'\ntags = ['gamecube']\n[emulation]\nemulator = '{emulator}'\nrom = '/roms/a.rvz'\n"
        )
    };
    for (name, text) in [
        ("prime", emulated("dolphin")),
        ("sunshine", emulated("custom")),
        ("dusk", "kind = 'native'\n".to_owned()),
    ] {
        fs::write(paths.environment_config(name), text).unwrap();
    }
    let cards = load_library(&paths).unwrap();
    let card = |name: &str| cards.iter().find(|card| card.name == name).unwrap();
    for (name, platform, label, button) in [
        (
            "prime",
            Platform::Emulated(Emulator::Dolphin),
            "Dolphin",
            "Play",
        ),
        (
            "sunshine",
            Platform::Emulated(Emulator::Other),
            "Emulated",
            "Play",
        ),
        ("dusk", Platform::Native, "Native", "Launch"),
    ] {
        let card = card(name);
        assert_eq!(card.source.platform, Some(platform), "{name}");
        assert_eq!(card.source.label(), Some(label), "{name}");
        assert_eq!(card.launch_button_label(), button, "{name}");
    }
    assert_eq!(card("prime").tags, ["gamecube"]);
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn steam_cards_read_live_state_title_size_proton_and_implicit_art() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let steam = root.path().join(".local/share/Steam");
    let steamapps = steam.join("steamapps");
    fs::create_dir_all(&steamapps).unwrap();
    fs::create_dir_all(steam.join("config")).unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("game"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '123'\ntitle = 'Saved title'\ntags = ['game']\n").unwrap();
    fs::write(steam.join("config/config.vdf"),
        r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" { "123" { "name" "proton_experimental" } } } } } }"#).unwrap();
    let art_dir = paths.art_dir("game");
    fs::create_dir_all(&art_dir).unwrap();
    for name in ["grid.png", "hero.png", "logo.png"] {
        fs::write(art_dir.join(name), b"art").unwrap();
    }
    for (flags, state, playable, dimmed) in [
        (4, "installed", true, false),
        (1030, "updating", true, false),
        (0, "not installed", false, true),
        (2, "install queued", false, true),
    ] {
        fs::write(steamapps.join("appmanifest_123.acf"), format!(
            r#""AppState" {{ "appid" "123" "name" "Live title" "installdir" "Game" "StateFlags" "{flags}" "SizeOnDisk" "2048" }}"#)).unwrap();
        let cards = load_library(&paths).unwrap();
        let card = &cards[0];
        assert_eq!(card.display_title, "Live title");
        assert_eq!(
            card.state_word(),
            if state == "installed" {
                "inactive"
            } else {
                state
            }
        );
        assert_eq!(card.install_allows_play(), playable);
        assert_eq!(card.not_installed(), dimmed);
        assert!(card.install_warning().is_none());
        let details = card.steam.as_ref().unwrap();
        assert_eq!(details.size, Some(2048));
        // Only a game that is there shows a Proton row.
        let proton = playable.then_some("proton_experimental");
        assert_eq!(details.proton.as_deref(), proton);
        assert_eq!(card.targets, ["steam"]);
        assert!(card.art.is_some());
        assert!(card.panel_art["steam"].hero.is_some());
        assert!(card.panel_art["steam"].logo.is_some());
    }
    fs::remove_file(steamapps.join("appmanifest_123.acf")).unwrap();
    let card = load_library(&paths).unwrap().remove(0);
    assert_eq!(card.display_title, "Saved title");
    assert_eq!(card.state_word(), "not installed");
    assert!(card.not_installed());
    assert!(!card.install_allows_play());
    assert_eq!(card.steam.unwrap().size, None);

    fs::write(
        steamapps.join("libraryfolders.vdf"),
        format!(
            r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#,
            root.path().join("missing-library").display()
        ),
    )
    .unwrap();
    let card = load_library(&paths).unwrap().remove(0);
    assert_eq!(card.state_word(), "unavailable");
    assert!(!card.not_installed());
    assert!(!card.install_allows_play());
    assert!(card.install_warning().unwrap().contains("isn't available"));

    fs::write(steamapps.join("appmanifest_123.acf"), "broken {").unwrap();
    let card = load_library(&paths).unwrap().remove(0);
    assert_eq!(card.state_word(), "unknown");
    assert!(!card.not_installed());
    assert!(!card.install_allows_play());
    assert!(card.install_warning().is_some());
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn steam_cards_run_on_windows_only_when_steam_shows_proton() {
    use wineo_core::source::Platform;

    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let steam = root.path().join(".local/share/Steam");
    let steamapps = steam.join("steamapps");
    fs::create_dir_all(&steamapps).unwrap();
    fs::create_dir_all(steam.join("config")).unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    // Installed games: forced onto Proton (own), prefix on disk (pfx), only
    // the global default (default), and an empty compatdata folder (empty).
    // gone has its own entry but isn't installed anywhere, so it has no
    // platform whatever its mapping says.
    for (name, id) in [
        ("own", "100"),
        ("pfx", "200"),
        ("default", "300"),
        ("empty", "400"),
        ("gone", "500"),
    ] {
        fs::write(
            paths.environment_config(name),
            format!("kind = 'proxied'\nlauncher = 'steam'\napp_id = '{id}'\n"),
        )
        .unwrap();
        if name != "gone" {
            fs::write(
                steamapps.join(format!("appmanifest_{id}.acf")),
                format!(
                    r#""AppState" {{ "appid" "{id}" "name" "{name}" "installdir" "G" "StateFlags" "4" }}"#
                ),
            )
            .unwrap();
        }
    }
    fs::create_dir_all(steamapps.join("compatdata/200/pfx")).unwrap();
    fs::create_dir_all(steamapps.join("compatdata/400")).unwrap();
    fs::write(
        steam.join("config/config.vdf"),
        r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" {
            "0" { "name" "proton_experimental" }
            "100" { "name" "GE-Proton9-20" }
            "500" { "name" "GE-Proton9-20" }
        } } } } }"#,
    )
    .unwrap();

    let platforms = |paths: &Paths| {
        let cards = load_library(paths).unwrap();
        ["own", "pfx", "default", "empty", "gone"].map(|name| {
            cards
                .iter()
                .find(|card| card.name == name)
                .unwrap()
                .source
                .platform
        })
    };
    let windows = Some(Platform::Windows);
    assert_eq!(platforms(&paths), [windows, windows, None, None, None]);

    // An unreadable config.vdf leaves only the prefix to go on, and loading
    // doesn't fail.
    fs::remove_file(steam.join("config/config.vdf")).unwrap();
    fs::create_dir(steam.join("config/config.vdf")).unwrap();
    assert_eq!(platforms(&paths), [None, windows, None, None, None]);
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn steam_install_progress_flows_from_the_manifest_to_the_card() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let steamapps = root.path().join(".local/share/Steam/steamapps");
    fs::create_dir_all(&steamapps).unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(
        paths.environment_config("game"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '123'\ntags = ['game']\n",
    )
    .unwrap();
    let card = |flags: u32, bytes: &str| {
        fs::write(
            steamapps.join("appmanifest_123.acf"),
            format!(
                r#""AppState" {{ "appid" "123" "name" "Game" "StateFlags" "{flags}" {bytes} }}"#
            ),
        )
        .unwrap();
        load_library(&paths).unwrap().remove(0)
    };

    let installing = card(1026, r#""BytesToDownload" "200" "BytesDownloaded" "50""#);
    assert_eq!(installing.install_progress(), Some(25));
    assert_eq!(installing.state_word(), "installing");
    assert_eq!(installing.state_label(), "installing 25%");
    assert!(!installing.install_allows_play());
    assert!(!installing.installable());
    assert!(!installing.uninstallable());

    // Steam hasn't written totals yet, or the install is paused.
    let unknown = card(1026, r#""BytesToDownload" "0" "BytesDownloaded" "0""#);
    assert_eq!(unknown.install_progress(), None);
    assert_eq!(unknown.state_label(), "installing");

    let queued = card(2, "");
    assert_eq!(queued.install_progress(), None);
    assert_eq!(queued.state_label(), "install queued");
    assert!(queued.installable());
    assert!(!queued.uninstallable());

    let installed = card(4, "");
    assert_eq!(installed.install_progress(), None);
    assert_eq!(installed.state_label(), "inactive");
    assert!(!installed.installable());
    assert!(installed.uninstallable());
    assert!(card(1030, "").uninstallable());

    fs::remove_file(steamapps.join("appmanifest_123.acf")).unwrap();
    let missing = load_library(&paths).unwrap().remove(0);
    assert_eq!(missing.state_label(), "not installed");
    assert!(missing.installable());
    assert!(!missing.uninstallable());
}

#[test]
fn load_library_reads_each_trash_manifest_once() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for index in 0..5 {
        let name = format!("gone-{index}");
        fs::write(paths.environment_config(&name), "kind = 'native'\n").unwrap();
        wineo_core::trash::remove(&paths, &name, false).unwrap();
    }
    for index in 0..4 {
        fs::write(
            paths.environment_config(&format!("kept-{index}")),
            "kind = 'native'\n",
        )
        .unwrap();
    }

    wineo_core::trash::take_manifest_reads();
    let cards = load_library(&paths).unwrap();
    assert_eq!(cards.len(), 4);
    assert!(cards.iter().all(|card| card.kind == Some(CardKind::Native)));
    assert_eq!(wineo_core::trash::take_manifest_reads(), 5);
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn load_library_never_reads_the_owned_list() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let steam = root.path().join(".local/share/Steam");
    fs::create_dir_all(steam.join("steamapps")).unwrap();
    fs::create_dir_all(steam.join("config")).unwrap();
    let steam_id = 76_561_197_960_265_729_u64;
    fs::write(
        steam.join("config/loginusers.vdf"),
        format!(r#""users" {{ "{steam_id}" {{ "MostRecent" "1" }} }}"#),
    )
    .unwrap();
    // A saved key and a stale owned list naming the game. Loading the list
    // would retitle the card from it, or fetch and rewrite the cache.
    let key = wineo_core::steam::key::key_file(&paths);
    fs::create_dir_all(key.parent().unwrap()).unwrap();
    fs::write(&key, "SECRET\n").unwrap();
    let cache = paths.steam_owned_cache(steam_id);
    fs::create_dir_all(cache.parent().unwrap()).unwrap();
    let text = r#"{"fetched_at":1,"games":[{"app_id":"123","name":"From the owned list"}]}"#;
    fs::write(&cache, text).unwrap();
    let modified = fs::metadata(&cache).unwrap().modified().unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(
        paths.environment_config("game"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '123'\n",
    )
    .unwrap();

    let card = load_library(&paths).unwrap().remove(0);
    assert_eq!(card.display_title, "game");
    assert_eq!(card.state_word(), "not installed");
    assert_eq!(fs::read_to_string(&cache).unwrap(), text);
    assert_eq!(fs::metadata(&cache).unwrap().modified().unwrap(), modified);
    assert_eq!(fs::read_dir(cache.parent().unwrap()).unwrap().count(), 1);
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_steam_card_with_a_name_for_an_id_has_no_manifest_and_so_no_placement() {
    // Manifests are found by digit-only ids, so an id like this is never
    // installed. The tools map ignores case, and `place` has a test for it.
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    let steam = root.path().join(".local/share/Steam");
    fs::create_dir_all(steam.join("steamapps")).unwrap();
    fs::create_dir_all(steam.join("config")).unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(
        paths.environment_config("game"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = 'AbC'\n",
    )
    .unwrap();
    fs::write(
        steam.join("config/config.vdf"),
        r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" { "aBc" { "name" "GE-Proton" } "0" { "name" "proton_default" } } } } } }"#,
    )
    .unwrap();

    let cards = load_library(&paths).unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].steam.as_ref().unwrap().proton, None);
    assert_eq!(cards[0].source.platform, None);
}

#[test]
fn missing_art_file_has_no_identity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grid.png");
    fs::write(&path, b"first").unwrap();
    let art = ArtFile::resolve(path.clone()).unwrap();
    assert_eq!(art.identity.len, 5);
    fs::remove_file(&path).unwrap();
    assert!(ArtFile::resolve(path).is_none());
}

#[test]
fn cards_carry_raw_sort_fields_and_their_source() {
    use wineo_core::source::{Integration, Platform, Store};
    use wineo_core::stats::{self, End, Session};

    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let wine = "prefix = '/tmp/p'\nrunner = 'wine'\narch = 'win64'\n";
    for (name, text) in [
        (
            "bg3",
            "kind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\n".to_owned(),
        ),
        ("dusk", "kind = 'native'\n".to_owned()),
        (
            "native-heroic",
            "kind = 'native'\nheroic_id = 'h1'\n".to_owned(),
        ),
        ("notes", wine.to_owned()),
        ("witcher", format!("{wine}gog_id = '1207664643'\n")),
        (
            "heroic-gog",
            format!("{wine}gog_id = '1207664643'\nheroic_id = '1207664643'\n"),
        ),
        (
            "fortnite",
            format!("{wine}heroic_id = 'f'\nstore = 'egs'\n"),
        ),
        (
            "sideload",
            format!("{wine}heroic_id = 's'\nstore = 'other'\n"),
        ),
        ("broken", "not toml [".to_owned()),
    ] {
        fs::write(paths.environment_config(name), text).unwrap();
    }
    let ended: jiff::Timestamp = "2026-10-01T12:00:00Z".parse().unwrap();
    let started = ended - jiff::SignedDuration::from_secs(3600);
    stats::append(
        &paths.stats_log("dusk"),
        &Session::new("game".into(), started, ended, End::Exited),
    )
    .unwrap();
    let added: jiff::Timestamp = "2026-09-01T08:00:00Z".parse().unwrap();
    fs::write(
        paths.library_file(),
        format!(
            "[environments.dusk]\nfavorite = true\nadded = {added}\n\
             [environments.notes]\nhidden = true\n\
             [environments.broken]\nfavorite = true\n"
        ),
    )
    .unwrap();

    let cards = load_library(&paths).unwrap();
    let card = |name: &str| cards.iter().find(|card| card.name == name).unwrap();

    let dusk = card("dusk");
    assert_eq!(dusk.seconds, 3600);
    assert!(!dusk.playtime_unknown);
    assert_eq!(dusk.last_played_at, Some(started));
    assert_eq!(dusk.added, Some(added));
    assert!(dusk.favorite && !dusk.hidden);

    let notes = card("notes");
    assert_eq!((notes.seconds, notes.last_played_at), (0, None));
    assert!(!notes.playtime_unknown);
    assert_eq!(notes.playtime(), "never played");
    assert!(notes.hidden && !notes.favorite);
    assert_eq!(notes.added, None);

    // No Steam here, so its playtime is unknown, not zero.
    let bg3 = card("bg3");
    assert!(bg3.playtime_unknown);
    assert_eq!((bg3.seconds, bg3.last_played_at), (0, None));

    // A config that can't be read still gets its library.toml entry.
    assert!(card("broken").favorite);

    let source = |name: &str| {
        let source = card(name).source;
        (source.store, source.integration, source.platform)
    };
    assert_eq!(
        source("bg3"),
        (Some(Store::Steam), Integration::SteamLibrary, None)
    );
    assert_eq!(
        source("dusk"),
        (None, Integration::Plain, Some(Platform::Native))
    );
    assert_eq!(
        source("native-heroic"),
        (None, Integration::HeroicImport, Some(Platform::Native))
    );
    assert_eq!(
        source("notes"),
        (None, Integration::Plain, Some(Platform::Windows))
    );
    assert_eq!(
        source("witcher"),
        (
            Some(Store::Gog),
            Integration::GogInstall,
            Some(Platform::Windows)
        )
    );
    assert_eq!(
        source("heroic-gog"),
        (
            Some(Store::Gog),
            Integration::HeroicImport,
            Some(Platform::Windows)
        )
    );
    assert_eq!(
        source("fortnite"),
        (
            Some(Store::Epic),
            Integration::HeroicImport,
            Some(Platform::Windows)
        )
    );
    assert_eq!(
        source("sideload"),
        (None, Integration::HeroicImport, Some(Platform::Windows))
    );
    assert_eq!(
        source("broken"),
        (None, Integration::Plain, Some(Platform::Windows))
    );
}

#[test]
fn missing_stats_fall_back_to_never_played_or_unknown_raw_values() {
    for kind in [Some(CardKind::Wine), Some(CardKind::Native), None] {
        let played = fallback_played(kind);
        assert_eq!((played.seconds, played.last_played_at), (0, None));
        assert!(!played.playtime_unknown);
    }
    let steam = fallback_played(Some(CardKind::Proxied));
    assert_eq!((steam.seconds, steam.last_played_at), (0, None));
    assert!(steam.playtime_unknown);
}

#[test]
fn a_bad_library_field_falls_back_alone() {
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| root.path().as_os_str().to_owned()))
            .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    fs::write(
        paths.library_file(),
        "[environments.game]\nfavorite = \"yes\"\nhidden = true\n",
    )
    .unwrap();
    let card = load_library(&paths).unwrap().remove(0);
    assert!(!card.favorite);
    assert!(card.hidden);
}

fn trash_fixture() -> (tempfile::TempDir, Paths, std::path::PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    for name in ["game", "other"] {
        fs::write(paths.environment_config(name), "kind = 'native'\n").unwrap();
    }
    let entry = wineo_core::trash::remove(&paths, "game", false).unwrap();
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    let manifest = paths.trash_dir().join(entry.id).join("manifest.toml");
    (root, paths, manifest)
}

#[test]
fn an_unreadable_trash_entry_blocks_only_the_card_it_names() {
    let (_root, paths, manifest) = trash_fixture();
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replacen("version = 1", "version = 2", 1)).unwrap();

    let cards = load_library(&paths).unwrap();
    let card = |name: &str| cards.iter().find(|card| card.name == name).unwrap();
    assert_eq!(
        card("game").error.as_deref(),
        Some(trash_blocked().as_str())
    );
    assert_eq!(card("other").error, None);
    assert_eq!(card("other").kind, Some(CardKind::Native));

    let mut app = crate::App::boot(paths.clone()).0;
    app.trash_badge = crate::sidebar::TrashBadge::read(&paths);
    assert_eq!(
        app.trash_banner_text().as_deref(),
        Some("An unreadable trash entry blocks game.")
    );
}

#[test]
fn an_unparseable_trash_entry_blocks_every_card_and_shows_the_banner() {
    let (_root, paths, manifest) = trash_fixture();
    fs::write(&manifest, "not a manifest").unwrap();

    let cards = load_library(&paths).unwrap();
    assert_eq!(cards.len(), 2);
    for card in &cards {
        assert_eq!(
            card.error.as_deref(),
            Some(trash_blocked().as_str()),
            "{}",
            card.name
        );
    }
    let mut app = crate::App::boot(paths.clone()).0;
    assert_eq!(app.trash_banner_text(), None);
    app.trash_badge = crate::sidebar::TrashBadge::read(&paths);
    assert_eq!(
        app.trash_banner_text().as_deref(),
        Some("An unreadable trash entry blocks every environment.")
    );
    assert!(app.trash_banner().is_some());
}

#[test]
fn the_trash_strip_shows_with_no_environments_left() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(paths.environment_config("last"), "kind = 'native'\n").unwrap();
    let entry = wineo_core::trash::remove(&paths, "last", false).unwrap();
    let manifest = paths.trash_dir().join(&entry.id).join("manifest.toml");
    fs::write(&manifest, "not a manifest").unwrap();

    let mut app = crate::App::boot(paths.clone()).0;
    app.cards = load_library(&paths).unwrap();
    assert!(app.cards.is_empty());
    let badge = crate::sidebar::TrashBadge::read(&paths);
    let _ = app.update(crate::Message::TrashBadgeLoaded(badge));
    assert_eq!(
        app.trash_banner_text().as_deref(),
        Some("An unreadable trash entry blocks every environment.")
    );

    fs::write(paths.environment_config("a"), "kind = 'native'\n").unwrap();
    fs::write(paths.environment_config("b"), "kind = 'native'\n").unwrap();
    fs::remove_dir_all(manifest.parent().unwrap()).unwrap();
    for name in ["a", "b"] {
        let entry = wineo_core::trash::remove(&paths, name, false).unwrap();
        let file = paths.trash_dir().join(&entry.id).join("manifest.toml");
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replacen("version = 1", "version = 2", 1)).unwrap();
    }
    let badge = crate::sidebar::TrashBadge::read(&paths);
    let _ = app.update(crate::Message::TrashBadgeLoaded(badge));
    assert_eq!(
        app.trash_banner_text().as_deref(),
        Some("Unreadable trash entries block some environments.")
    );
}

/// Steam with a logged-in account, game 123 installed, and an hour played.
fn played_steam_library(root: &std::path::Path) -> Paths {
    let home = root.to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| home.as_os_str().to_owned()))
        .unwrap();
    let steam = root.join(".local/share/Steam");
    fs::create_dir_all(steam.join("steamapps")).unwrap();
    fs::create_dir_all(steam.join("config")).unwrap();
    fs::create_dir_all(steam.join("userdata/1/config")).unwrap();
    fs::write(
        steam.join("config/loginusers.vdf"),
        r#""users" { "76561197960265729" { "MostRecent" "1" } }"#,
    )
    .unwrap();
    fs::write(
        steam.join("userdata/1/config/localconfig.vdf"),
        r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "123" { "Playtime" "60" "LastPlayed" "5" } } } } } }"#,
    )
    .unwrap();
    fs::write(
        steam.join("steamapps/appmanifest_123.acf"),
        r#""AppState" { "appid" "123" "name" "Live title" "StateFlags" "4" "SizeOnDisk" "2048" }"#,
    )
    .unwrap();
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(
        paths.environment_config("game"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '123'\ntitle = 'Saved'\n",
    )
    .unwrap();
    paths
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_bad_global_config_is_no_install_and_unknown_playtime_on_one_card() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());

    let good = load_library(&paths).unwrap().remove(0);
    assert_eq!(good.display_title, "Live title");
    assert_eq!(good.steam.as_ref().unwrap().install.state, "installed");
    assert_eq!(good.playtime(), wineo_l10n::shared::duration_hm(3600));
    assert!(!good.playtime_unknown);

    fs::create_dir_all(paths.global_config().parent().unwrap()).unwrap();
    fs::write(paths.global_config(), "not toml [").unwrap();

    let bad = load_library(&paths).unwrap().remove(0);
    assert_eq!(bad.error, None);
    assert_eq!(bad.kind, Some(CardKind::Proxied));
    assert_eq!(bad.display_title, "Saved");
    assert_eq!(bad.install_warning().as_deref(), Some("Steam isn't found"));
    assert_eq!(bad.state_word(), "unknown");
    let details = bad.steam.as_ref().unwrap();
    assert_eq!(details.size, None);
    assert_eq!(details.proton, None);
    assert_eq!(bad.source.platform, None);
    assert_eq!(bad.playtime(), "unknown");
    assert_eq!(bad.sessions, None);
    assert_eq!(bad.last_played_label(), "never");
    assert!(bad.playtime_unknown);
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_refresh_cleans_up_a_lost_steam_run_and_shows_it_stopped() {
    use wineo_core::config::Launcher;
    use wineo_core::runtime::{RunMode, RunState, RunStatus, Runtime};

    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    let runtime = Runtime::new(&paths, "game");
    let mut run = RunState::running(
        RunMode::Detached,
        "steam".to_owned(),
        1,
        None,
        &Default::default(),
    );
    run.launcher = Some(Launcher::Steam);
    runtime.write_state(&run).unwrap();
    assert!(runtime.status().unwrap().lost);

    let card = load_library(&paths).unwrap().remove(0);

    assert_eq!(card.state, State::Stopped);
    assert!(!card.lost);
    let run = runtime.read_state().unwrap().unwrap();
    assert_eq!(run.status, RunStatus::Stopped);
    assert!(run.lost);
    assert_eq!(card.playtime(), wineo_l10n::shared::duration_hm(3600));
}

#[test]
fn a_bad_config_keeps_its_error_and_its_logged_playtime() {
    use wineo_core::stats::{self, End, Session};

    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    let started: Timestamp = "2026-09-20T19:00:00Z".parse().unwrap();
    let ended: Timestamp = "2026-09-20T20:00:00Z".parse().unwrap();
    for name in ["broken", "binary"] {
        stats::append(
            &paths.stats_log(name),
            &Session::new("app".to_owned(), started, ended, End::Exited),
        )
        .unwrap();
    }
    fs::write(paths.environment_config("broken"), "not toml [").unwrap();
    fs::write(paths.environment_config("binary"), [0xff, 0xfe]).unwrap();

    let cards = load_library(&paths).unwrap();
    assert_eq!(cards.len(), 3);
    for name in ["broken", "binary"] {
        let card = cards.iter().find(|card| card.name == name).unwrap();
        let error = wineo_core::environment::Environment::load(&paths, name).unwrap_err();
        assert_eq!(card.error, Some(Into::into(error.to_string())));
        assert_eq!(card.kind, None);
        assert_eq!(card.steam, None);
        assert_eq!(card.tags, Vec::<String>::new());
        assert_eq!(card.state, State::Inactive);
        assert_eq!(card.playtime(), wineo_l10n::shared::duration_hm(3600));
        assert_eq!(card.sessions, Some(1));
    }
}

#[test]
fn a_refused_steam_game_shows_its_error_with_steams_playtime() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    let marker = paths.restore_marker("game");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(marker, "").unwrap();

    let card = load_library(&paths).unwrap().remove(0);

    assert!(card.error.as_ref().unwrap().contains("snapshot recover"));
    assert_eq!(card.kind, None);
    assert_eq!(card.steam, None);
    assert_eq!(card.display_title, "game");
    assert_eq!(card.playtime(), wineo_l10n::shared::duration_hm(3600));
    assert_eq!(card.sessions, None);
}

#[test]
fn a_trash_blocked_steam_game_keeps_steams_playtime() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    let config = fs::read_to_string(paths.environment_config("game")).unwrap();
    let entry = wineo_core::trash::remove(&paths, "game", false).unwrap();
    fs::write(paths.environment_config("game"), config).unwrap();
    let manifest = paths.trash_dir().join(entry.id).join("manifest.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replacen("version = 1", "version = 2", 1)).unwrap();

    let card = load_library(&paths).unwrap().remove(0);

    assert_eq!(card.error.as_deref(), Some(trash_blocked().as_str()));
    assert_eq!(card.kind, None);
    assert_eq!(card.playtime(), wineo_l10n::shared::duration_hm(3600));
}

/// Reads per file name in one `load_library_on`, with and without caches.
fn refresh_reads(paths: &Paths, files: &[&str]) -> Vec<Vec<usize>> {
    let refreshes = refresh_reads_and_cards(paths, files);
    refreshes.into_iter().map(|(reads, _)| reads).collect()
}

/// `refresh_reads` with the cards each of those loads returned.
fn refresh_reads_and_cards(paths: &Paths, files: &[&str]) -> Vec<(Vec<usize>, Vec<Card>)> {
    use wineo_core::read_log;

    let saved = wineo_core::library::load(paths);
    let mut cache = stats::Cache::new();
    let appinfo = steam::AppInfoCache::new();
    let mut refreshes = Vec::new();
    for (stats, appinfo) in [(None, None), (Some(&mut cache), Some(&appinfo))] {
        read_log::clear();
        let loaded =
            load_library_on(paths, Capabilities::current(), &saved, stats, appinfo).unwrap();
        let reads = files.iter().map(|file| read_log::count(file)).collect();
        refreshes.push((reads, loaded.cards));
    }
    refreshes
}

// A Steam card's run state comes from /proc. The macOS list has its own
// test, below.
#[cfg(target_os = "linux")]
#[test]
fn a_refresh_reads_each_config_once() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    fs::write(
        paths.environment_config("second"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '456'\n",
    )
    .unwrap();
    fs::write(paths.environment_config("native"), "kind = 'native'\n").unwrap();
    fs::write(paths.environment_config("broken"), "not toml [").unwrap();
    fs::write(paths.environment_config("binary"), [0xff, 0xfe]).unwrap();
    fs::write(paths.environment_config("blocked"), "kind = 'native'\n").unwrap();
    let marker = paths.restore_marker("blocked");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(marker, "").unwrap();
    fs::create_dir_all(paths.global_config().parent().unwrap()).unwrap();
    fs::write(paths.global_config(), "").unwrap();

    // "root" counts finding the Steam install.
    let files = [
        "game.toml",
        "second.toml",
        "native.toml",
        "broken.toml",
        "binary.toml",
        "blocked.toml",
        "config.toml",
        "root",
        "loginusers.vdf",
        "localconfig.vdf",
        "appinfo.vdf",
    ];
    let refreshes = refresh_reads_and_cards(&paths, &files);
    assert_eq!(refreshes.len(), 2);
    for (reads, cards) in refreshes {
        assert_eq!(reads, vec![1; files.len()]);
        // The cards that were read are whole, so nothing was skipped.
        let whole: Vec<_> = cards
            .iter()
            .filter(|card| card.error.is_none())
            .map(|card| (card.name.as_str(), card.steam.is_some()))
            .collect();
        assert_eq!(whole, [("game", true), ("native", false), ("second", true)]);
        assert_eq!(cards.len(), 6);
    }
}

/// A library from Linux on a Mac, in its own folders or a portable root's:
/// its Steam games still get cards, from their configs alone, while Steam's
/// folder and the owned list, copied along, are left alone.
#[test]
fn on_the_macos_list_steam_games_keep_their_cards_and_steam_is_never_read() {
    use wineo_core::capabilities::Feature;
    use wineo_core::config::Launcher;
    use wineo_core::read_log;
    use wineo_core::runtime::{RunMode, RunState, RunStatus, Runtime};

    let test =
        "library::tests::on_the_macos_list_steam_games_keep_their_cards_and_steam_is_never_read";
    if !crate::test_child::is(test) {
        let root = tempfile::tempdir().unwrap();
        crate::test_child::run(test, "macos", &root.path().join("no-crossover"));
        return;
    }
    assert!(Capabilities::current().is_macos());
    for portable in [false, true] {
        let root = tempfile::tempdir().unwrap();
        // Steam, with 123 installed as "Live title".
        played_steam_library(root.path());
        write_appinfo(root.path(), &[game(123, Some("windows"))]);
        let home = root.path().to_owned();
        let folder = root.path().join("portable");
        let paths = Paths::select(
            move |key| (key == "HOME").then(|| home.as_os_str().to_owned()),
            portable.then_some(folder.as_path()),
        )
        .unwrap();
        fs::create_dir_all(paths.environments_dir()).unwrap();
        fs::write(paths.global_config(), "").unwrap();
        let steam = "kind = 'proxied'\nlauncher = 'steam'\n";
        for (name, text) in [
            (
                "game",
                format!("{steam}app_id = '123'\ntitle = 'Saved title'\n"),
            ),
            ("untitled", format!("{steam}app_id = '124'\n")),
            ("named-id", format!("{steam}app_id = 'AbC'\n")),
            ("lost", format!("{steam}app_id = '125'\n")),
            ("broken", "not toml [".to_owned()),
        ] {
            fs::write(paths.environment_config(name), text).unwrap();
        }
        let art_dir = paths.art_dir("game");
        fs::create_dir_all(&art_dir).unwrap();
        for name in ["grid.png", "hero.png", "logo.png"] {
            fs::write(art_dir.join(name), b"art").unwrap();
        }
        // A saved key and a stale owned list naming the untitled game:
        // loading the list would retitle its card, or rewrite the file.
        let key = wineo_core::steam::key::key_file(&paths);
        fs::create_dir_all(key.parent().unwrap()).unwrap();
        fs::write(&key, "SECRET\n").unwrap();
        let owned = paths.steam_owned_cache(76_561_197_960_265_729);
        fs::create_dir_all(owned.parent().unwrap()).unwrap();
        let list = r#"{"fetched_at":1,"games":[{"app_id":"124","name":"From the owned list"}]}"#;
        fs::write(&owned, list).unwrap();
        let modified = fs::metadata(&owned).unwrap().modified().unwrap();
        let runtime = Runtime::new(&paths, "lost");
        let mut run = RunState::running(
            RunMode::Detached,
            "steam".to_owned(),
            1,
            None,
            &Default::default(),
        );
        run.launcher = Some(Launcher::Steam);
        runtime.write_state(&run).unwrap();
        assert!(runtime.status().unwrap().lost);

        let steams = [
            owned.file_name().unwrap().to_str().unwrap(),
            "appinfo.vdf",
            "appmanifest_123.acf",
            "libraryfolders.vdf",
            "config.vdf",
            "loginusers.vdf",
            "localconfig.vdf",
        ];
        let load = || load_read_on(&paths, Capabilities::current()).unwrap().cards;
        read_log::clear();
        let cards = load();
        for file in steams {
            assert_eq!(read_log::count(file), 0, "{file}");
        }
        let card = |name: &str| cards.iter().find(|card| card.name == name).unwrap();
        assert_eq!(cards.len(), 5);
        for name in ["game", "untitled", "named-id", "lost"] {
            let card = card(name);
            assert_eq!(card.error, None, "{name}");
            assert_eq!(card.kind, Some(CardKind::Proxied), "{name}");
            assert_eq!(card.refused, Some(Feature::Steam), "{name}");
            let details = card.steam.as_ref().unwrap();
            assert_eq!((details.size, &details.proton), (None, &None), "{name}");
            assert_eq!(card.source.platform, None, "{name}");
        }
        let error = wineo_core::environment::Environment::load(&paths, "broken").unwrap_err();
        assert_eq!(card("broken").error, Some(Into::into(error.to_string())));
        assert_eq!(card("game").display_title, "Saved title");
        assert!(card("game").art.is_some());
        assert!(card("game").panel_art["steam"].hero.is_some());
        assert!(card("game").panel_art["steam"].logo.is_some());
        assert_eq!(card("untitled").display_title, "untitled");
        assert_eq!(card("named-id").steam.as_ref().unwrap().app_id, "AbC");

        assert_eq!(card("lost").state, State::Stopped);
        assert!(!card("lost").lost);
        let run = runtime.read_state().unwrap().unwrap();
        assert_eq!((run.status, run.lost), (RunStatus::Stopped, true));

        let configs = [
            "game.toml",
            "untitled.toml",
            "named-id.toml",
            "lost.toml",
            "broken.toml",
            "config.toml",
        ];
        let once = vec![1; configs.len()];
        assert_eq!(refresh_reads(&paths, &configs), [once.clone(), once]);
        let never = vec![0; steams.len()];
        assert_eq!(refresh_reads(&paths, &steams), [never.clone(), never]);
        assert_eq!(fs::read_to_string(&owned).unwrap(), list);
        assert_eq!(fs::metadata(&owned).unwrap().modified().unwrap(), modified);

        // A global config that can't be read costs no game its card.
        fs::write(paths.global_config(), "not toml [").unwrap();
        let cards = load();
        let card = cards.iter().find(|card| card.name == "game").unwrap();
        assert_eq!(card.error, None);
        assert_eq!(card.display_title, "Saved title");
    }
}

#[test]
fn a_refresh_with_no_steam_game_still_scans_steam_but_reads_little_else() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    write_appinfo(root.path(), &[game(123, Some("linux"))]);

    let files = [
        "game.toml",
        "config.toml",
        "root",
        "libraryfolders.vdf",
        "appmanifest_123.acf",
        "loginusers.vdf",
        "config.vdf",
        "appinfo.vdf",
    ];
    let once = vec![1, 1, 1, 1, 1, 0, 0, 0];
    assert_eq!(refresh_reads(&paths, &files), [once.clone(), once]);
}

#[test]
fn a_refresh_with_no_steam_install_only_looks_for_one() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    fs::remove_dir_all(root.path().join(".local/share/Steam")).unwrap();

    let files = ["root", "libraryfolders.vdf", "config.vdf", "appinfo.vdf"];
    let once = vec![1, 0, 0, 0];
    assert_eq!(refresh_reads(&paths, &files), [once.clone(), once]);
    let saved = wineo_core::library::load(&paths);
    let loaded = load_library_with(&paths, &saved, None, None).unwrap();
    assert_eq!(loaded.discovery, steam::Discovery::default());
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_refresh_with_imported_games_reads_each_steam_file_once() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    let steam = root.path().join(".local/share/Steam");
    fs::write(
        paths.environment_config("second"),
        "kind = 'proxied'\nlauncher = 'steam'\napp_id = '456'\n",
    )
    .unwrap();
    fs::write(
        steam.join("steamapps/appmanifest_456.acf"),
        r#""AppState" { "appid" "456" "name" "g" "StateFlags" "4" }"#,
    )
    .unwrap();
    fs::create_dir_all(steam.join("config")).unwrap();
    fs::write(
        steam.join("config/config.vdf"),
        r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" {
            "123" { "name" "GE-Proton9-20" }
        } } } } }"#,
    )
    .unwrap();

    let files = [
        "libraryfolders.vdf",
        "appmanifest_123.acf",
        "appmanifest_456.acf",
        "config.vdf",
    ];
    let once = vec![1; files.len()];
    assert_eq!(refresh_reads(&paths, &files), [once.clone(), once]);
}

#[test]
fn a_new_game_reads_appinfo_once_through_the_cache() {
    let root = tempfile::tempdir().unwrap();
    let paths = played_steam_library(root.path());
    fs::write(paths.environment_config("game"), "kind = 'native'\n").unwrap();
    write_appinfo(root.path(), &[game(123, Some("linux"))]);
    let saved = wineo_core::library::load(&paths);
    let loaded = load_library_with(&paths, &saved, None, None).unwrap();
    wineo_core::library::apply_changes(&paths, &loaded.discovery.proposed).unwrap();
    fs::write(
        root.path()
            .join(".local/share/Steam/steamapps/appmanifest_124.acf"),
        r#""AppState" { "appid" "124" "name" "new" "StateFlags" "4" }"#,
    )
    .unwrap();
    let mut stats = stats::Cache::new();
    let appinfo = steam::AppInfoCache::new();

    let reads = |stats: &mut stats::Cache| appinfo_reads(&paths, stats, &appinfo);
    assert_eq!(reads(&mut stats), 1);
    assert_eq!(reads(&mut stats), 0);
    write_appinfo(root.path(), &[game(124, Some("linux"))]);
    assert_eq!(reads(&mut stats), 1);
    assert_eq!(reads(&mut stats), 0);
}

use wineo_core::steam::appinfo_fixture::{self, App, game};

fn write_appinfo(root: &std::path::Path, apps: &[App<'_>]) {
    let file = appinfo_path(root);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, appinfo_fixture::build(apps)).unwrap();
}

fn appinfo_path(root: &std::path::Path) -> std::path::PathBuf {
    root.join(".local/share/Steam/appcache/appinfo.vdf")
}

/// Installed Steam games, each named for the case it covers, with a global
/// default tool and no mapping of their own.
fn placed_library(root: &std::path::Path) -> Paths {
    let paths = played_steam_library(root);
    let steamapps = root.join(".local/share/Steam/steamapps");
    for (name, id) in [
        ("native", 1),
        ("windows", 2),
        ("stale", 3),
        ("nolist", 4),
        ("unknown", 5),
    ] {
        fs::write(
            paths.environment_config(name),
            format!("kind = 'proxied'\nlauncher = 'steam'\napp_id = '{id}'\n"),
        )
        .unwrap();
        fs::write(
            steamapps.join(format!("appmanifest_{id}.acf")),
            format!(
                r#""AppState" {{ "appid" "{id}" "name" "{name}" "installdir" "G" "StateFlags" "4" }}"#
            ),
        )
        .unwrap();
    }
    // Steam made an empty folder for the native game and a prefix long ago
    // for the one that moved to a Linux build.
    fs::create_dir_all(steamapps.join("compatdata/1")).unwrap();
    fs::create_dir_all(steamapps.join("compatdata/3/pfx")).unwrap();
    fs::write(
        root.join(".local/share/Steam/config/config.vdf"),
        r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" {
            "0" { "name" "proton_experimental" }
        } } } } }"#,
    )
    .unwrap();
    write_appinfo(
        root,
        &[
            game(1, Some("windows,linux")),
            game(2, Some("windows")),
            game(3, Some("linux")),
            game(4, None),
        ],
    );
    paths
}

#[cfg(target_os = "linux")]
fn placements(paths: &Paths) -> Vec<(Option<wineo_core::source::Platform>, Option<String>)> {
    let cards = load_library(paths).unwrap();
    ["native", "windows", "stale", "nolist", "unknown"]
        .map(|name| {
            let card = cards.iter().find(|card| card.name == name).unwrap();
            let proton = card.steam.as_ref().unwrap().proton.clone();
            (card.source.platform, proton)
        })
        .to_vec()
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn steam_games_land_under_native_or_windows_from_appinfo() {
    use wineo_core::source::Platform::{Native, Windows};

    let root = tempfile::tempdir().unwrap();
    let paths = placed_library(root.path());
    let proton = Some("proton_experimental".to_owned());

    // Without a retained cache, as on the first load.
    assert_eq!(
        placements(&paths),
        [
            (Some(Native), None),
            (Some(Windows), proton.clone()),
            (Some(Native), None),
            (None, None),
            (None, None),
        ]
    );

    // A file that can't be read leaves the prefix rule, with no Proton row
    // for a game without a platform.
    fs::write(appinfo_path(root.path()), "broken").unwrap();
    assert_eq!(
        placements(&paths),
        [
            (None, None),
            (None, None),
            (Some(Windows), proton),
            (None, None),
            (None, None),
        ]
    );
}

fn appinfo_reads(paths: &Paths, stats: &mut stats::Cache, appinfo: &steam::AppInfoCache) -> usize {
    use wineo_core::read_log;

    let saved = wineo_core::library::load(paths);
    read_log::clear();
    load_library_with(paths, &saved, Some(stats), Some(appinfo)).unwrap();
    read_log::count("appinfo.vdf")
}

// A Steam card's run state comes from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_refresh_parses_appinfo_only_when_its_file_changes() {
    let root = tempfile::tempdir().unwrap();
    let paths = placed_library(root.path());
    let mut stats = stats::Cache::new();
    let appinfo = steam::AppInfoCache::new();

    let reads = |stats: &mut stats::Cache| appinfo_reads(&paths, stats, &appinfo);
    assert_eq!(reads(&mut stats), 1);
    assert_eq!(reads(&mut stats), 0);
    assert_eq!(reads(&mut stats), 0);

    write_appinfo(root.path(), &[game(1, Some("windows"))]);
    assert_eq!(reads(&mut stats), 1);
    assert_eq!(reads(&mut stats), 0);

    // A broken file is kept as broken, and fixed when it is rewritten.
    fs::write(appinfo_path(root.path()), "broken").unwrap();
    assert_eq!(reads(&mut stats), 1);
    assert_eq!(reads(&mut stats), 0);
    write_appinfo(root.path(), &[game(1, Some("linux"))]);
    assert_eq!(reads(&mut stats), 1);
    assert_eq!(appinfo.reads(), 4);
}

#[test]
fn appinfo_is_not_read_without_an_imported_steam_game() {
    let root = tempfile::tempdir().unwrap();
    let paths = placed_library(root.path());
    for name in ["native", "windows", "stale", "nolist", "unknown", "game"] {
        fs::remove_file(paths.environment_config(name)).unwrap();
    }
    fs::write(paths.environment_config("plain"), "kind = 'native'\n").unwrap();
    let mut stats = stats::Cache::new();
    let appinfo = steam::AppInfoCache::new();

    assert_eq!(appinfo_reads(&paths, &mut stats, &appinfo), 0);
    assert_eq!(appinfo.reads(), 0);
}

#[test]
fn appinfo_is_not_read_for_games_that_do_not_need_it() {
    let root = tempfile::tempdir().unwrap();
    let paths = placed_library(root.path());
    // Every game is either not installed or has a mapping of its own.
    let steam = root.path().join(".local/share/Steam");
    for id in 1..=5 {
        fs::remove_file(steam.join(format!("steamapps/appmanifest_{id}.acf"))).unwrap();
    }
    fs::write(
        steam.join("steamapps/appmanifest_123.acf"),
        r#""AppState" { "appid" "123" "name" "g" "StateFlags" "4" }"#,
    )
    .unwrap();
    fs::write(
        steam.join("config/config.vdf"),
        r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { "CompatToolMapping" {
            "123" { "name" "GE-Proton9-20" }
        } } } } }"#,
    )
    .unwrap();
    let mut stats = stats::Cache::new();
    let appinfo = steam::AppInfoCache::new();

    assert_eq!(appinfo_reads(&paths, &mut stats, &appinfo), 0);
}

/// The grid and the list ask for a card's words every frame, which come
/// from a cache that must still follow the language and the card.
#[test]
fn a_cards_cached_words_follow_the_language_and_the_card() {
    let mut card = crate::tests::card("game", State::Stopped, 3600);
    let words = |card: &Card| (card.state_word(), card.playtime(), card.last_played_label());
    let english = words(&card);
    assert_eq!(english.0, "stopped");
    assert_eq!(english.2, "never");
    let pirate = wineo_l10n::with_language("en-x-pirate", || words(&card));
    assert_eq!(pirate.0, "stopped", "state words are names");
    assert_eq!(pirate.2, "ne'er");
    assert_eq!(words(&card), english);

    card.state = State::Running;
    card.seconds = 7200;
    card.last_played_at = Some(Timestamp::now());
    let changed = words(&card);
    assert_eq!(changed.0, "running");
    assert_eq!(changed.1, wineo_l10n::shared::duration_hm(7200));
    assert_eq!(changed.2, "today");
}

#[test]
fn a_cards_cached_day_turns_to_yesterday_at_midnight() {
    let zone = TimeZone::system();
    let midnight = jiff::civil::date(2026, 3, 11)
        .to_zoned(zone.clone())
        .unwrap()
        .timestamp();
    let mut card = crate::tests::card("game", State::Stopped, 3600);
    card.last_played_at = Some(midnight - jiff::SignedDuration::from_hours(2));
    {
        let _wall = crate::clock::Wall::at(midnight - jiff::SignedDuration::from_mins(1));
        assert_eq!(card.last_played_label(), "today");
    }
    let _wall = crate::clock::Wall::at(midnight + jiff::SignedDuration::from_mins(1));
    assert_eq!(card.last_played_label(), "yesterday");
}
