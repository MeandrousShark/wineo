//! What New environment offers on each capability list.

use std::ffi::OsString;

use super::*;
use crate::theme::Palette;

const SIZE: iced::Size = iced::Size::new(900.0, 3000.0);

fn paths(root: &std::path::Path) -> Paths {
    let home = root.to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(&home))).unwrap()
}

fn element_texts(element: Element<'_, Event>) -> Vec<String> {
    crate::layout_probe::texts(element, SIZE)
}

fn details_texts(
    root: &std::path::Path,
    capabilities: Capabilities,
    source: Source,
) -> Vec<String> {
    let mut page = Page::new_on(paths(root), capabilities).0;
    let _ = page.update(Event::Start(Kind::Windows, source));
    element_texts(page.view_with_key_availability(Palette::DARK, false))
}

#[test]
fn the_desktop_entry_checkbox_is_gone_on_macos() {
    let root = tempfile::tempdir().unwrap();
    let label = tr!("flows-create-desktop-entry");
    let mac = details_texts(root.path(), Capabilities::MACOS, Source::Executable);
    assert!(!mac.contains(&label), "{mac:?}");
    let linux = details_texts(root.path(), Capabilities::LINUX, Source::Executable);
    assert!(linux.contains(&label), "{linux:?}");
}

/// A native environment runs the platform's own programs, so what New says
/// about one names the platform: the choice page, Details, and the Summary.
#[test]
fn native_is_named_for_the_platform() {
    let root = tempfile::tempdir().unwrap();
    let texts = |capabilities, start: Option<Source>| {
        let mut page = Page::new_on(paths(root.path()), capabilities).0;
        if let Some(source) = start {
            let _ = page.update(Event::Start(Kind::Native, source));
        }
        element_texts(page.view_with_key_availability(Palette::DARK, false))
    };
    for (capabilities, own, detail, other) in [
        (
            Capabilities::MACOS,
            "Native Mac",
            "A Mac program already on disk.",
            "Linux",
        ),
        (
            Capabilities::LINUX,
            "Native Linux",
            "A Linux program already on disk.",
            "Mac",
        ),
    ] {
        let choose = texts(capabilities, None);
        let existing = texts(capabilities, Some(Source::Executable));
        let empty = texts(capabilities, Some(Source::Empty));
        for (shown, expected) in [
            (&choose, own.to_owned()),
            (&choose, detail.to_owned()),
            (
                &existing,
                format!("New environment - {own} existing install"),
            ),
            (&empty, format!("New environment - Empty {own}")),
        ] {
            assert!(shown.contains(&expected), "{expected}: {shown:?}");
        }
        for shown in [&choose, &existing, &empty] {
            assert!(!shown.iter().any(|text| text.contains(other)), "{shown:?}");
        }
        let draft = Draft {
            kind: Kind::Native,
            ..Draft::default()
        };
        let review = Review {
            runner: None,
            runner_row: None,
            template: None,
            arch: Arch::Win64,
            prefix: None,
            adopted: false,
            omitted_components: false,
            dropped: None,
            prerequisite: None,
        };
        let summary = summary_groups(&draft, &review, capabilities);
        assert!(
            summary
                .iter()
                .flat_map(|(_, fields)| fields)
                .any(|(_, value)| value == own),
            "{summary:?}"
        );
    }
}

#[test]
fn win32_is_offered_only_where_linux_runners_are() {
    let root = tempfile::tempdir().unwrap();
    let picks = |capabilities| {
        Page::new_on(paths(root.path()), capabilities)
            .0
            .arch_picks()
    };
    assert!(!picks(Capabilities::MACOS).contains(&ArchPick::Arch(Arch::Win32)));
    assert!(picks(Capabilities::MACOS).contains(&ArchPick::Arch(Arch::Win64)));
    assert!(picks(Capabilities::LINUX).contains(&ArchPick::Arch(Arch::Win32)));
}

#[test]
fn macos_offers_only_crossover_runners_and_never_other_launchers() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let mac = read_options_on(&paths, Capabilities::MACOS).unwrap();
    assert!(!mac.offer);
    assert!(
        mac.runners
            .iter()
            .all(|choice| wineo_core::crossover::is_name(&choice.name)),
        "{:?}",
        mac.runners
    );
    let linux = read_options_on(&paths, Capabilities::LINUX).unwrap();
    assert!(linux.offer);
    assert!(
        linux
            .runners
            .iter()
            .any(|choice| choice.name == Runner::SYSTEM)
    );
}

#[test]
fn template_effects_leave_out_what_macos_lacks() {
    let template = Template {
        runner: Some("proton".into()),
        dxvk: Some("2.7".into()),
        gamemode: Some(true),
        winetricks: vec!["vcrun2022".into()],
        ..Template::default()
    };
    let draft = Draft::default();
    let mac = template_effects_on(&template, &draft, Capabilities::MACOS);
    let linux = template_effects_on(&template, &draft, Capabilities::LINUX);
    for effect in [
        tr!("new-sets-runner-proton"),
        tr!("new-sets-graphics", list = "DXVK 2.7"),
        tr!("new-sets-feature", feature = "GameMode", on = "yes"),
        tr!("new-sets-winetricks", list = "vcrun2022"),
    ] {
        assert!(!mac.contains(&effect), "{effect} on macOS: {mac:?}");
        assert!(
            linux.contains(&effect),
            "{effect} missing on Linux: {linux:?}"
        );
    }
    // A CrossOver runner the template names still shows.
    let crossover = Template {
        runner: Some("crossover".into()),
        ..Template::default()
    };
    assert_eq!(
        template_effects_on(&crossover, &draft, Capabilities::MACOS),
        [tr!("new-sets-runner", runner = "crossover")]
    );
}

#[test]
fn a_crossover_review_names_what_the_template_loses() {
    let mut review = Review {
        runner: None,
        runner_row: None,
        template: None,
        arch: Arch::Win64,
        prefix: None,
        adopted: false,
        omitted_components: false,
        dropped: Some((
            "crossover-preview".into(),
            vec!["dxvk", "winetricks", "gamemode"],
        )),
        prerequisite: None,
    };
    assert_eq!(
        consequences(&review),
        [
            "crossover-preview can't use the template's DXVK, winetricks, GameMode, so they're left out."
        ]
    );
    assert_eq!(
        pinned_consequences(&review),
        ["Left out for crossover-preview: DXVK, winetricks, GameMode."]
    );
    review.dropped = None;
    assert!(consequences(&review).is_empty());
}

#[test]
fn downloads_are_offered_only_where_the_platform_has_them() {
    let root = tempfile::tempdir().unwrap();
    let runner = Prerequisite::Runner("GE-Proton-Latest".into());
    let component = Prerequisite::Component {
        provider: Provider::Dxvk,
        version: None,
    };
    for (prerequisite, label) in [
        (&runner, tr!("new-download-ge-proton")),
        (&component, tr!("new-download-dxvk")),
    ] {
        let mac = Page::new_on(paths(root.path()), Capabilities::MACOS).0;
        let shown = element_texts(mac.prerequisite_note(prerequisite, Palette::DARK));
        assert!(!shown.contains(&label), "{shown:?}");
        let linux = Page::new_on(paths(root.path()), Capabilities::LINUX).0;
        let shown = element_texts(linux.prerequisite_note(prerequisite, Palette::DARK));
        assert!(shown.contains(&label), "{shown:?}");
    }
}

#[test]
fn the_target_step_has_no_desktop_entry_checkbox_on_macos() {
    let root = tempfile::tempdir().unwrap();
    let label = tr!("flows-create-desktop-entry");
    let shown = |capabilities| {
        let mut page = Page::new_on(paths(root.path()), capabilities).0;
        page.stage = Stage::Target;
        element_texts(page.view_with_key_availability(Palette::DARK, false))
    };
    let mac = shown(Capabilities::MACOS);
    assert!(!mac.contains(&label), "{mac:?}");
    let linux = shown(Capabilities::LINUX);
    assert!(linux.contains(&label), "{linux:?}");
}

/// Which fake CrossOver app the child below uses.
const CHILD: &str = "WINEO_GUI_NEW_CROSSOVER_CHILD";

/// Runs in a child on the macOS list with a fake CrossOver, which a test
/// process can't set for itself while other tests share it.
#[test]
fn crossover_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let options = read_options_on(&paths(root.path()), Capabilities::MACOS).unwrap();
    let names: Vec<_> = options
        .runners
        .iter()
        .map(|choice| choice.name.as_str())
        .collect();
    assert_eq!(names, ["crossover", "crossover-preview"]);
}

#[test]
fn macos_offers_the_crossover_apps_it_finds() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("CrossOver.app");
    crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "flow::new::capability_tests::crossover_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env(wineo_core::crossover::TEST_SWITCH, &app)
        .env(wineo_core::capabilities::TEST_SWITCH, "macos")
        .env_remove("WINEO_TEST_LINUX_RUNNERS")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = crate::test_script::KillOnDrop::new(child);
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the child never ended"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Runs `test` in a child on the macOS list with a fake CrossOver, and
/// returns false there, so the caller runs the test itself.
fn handed_to_a_child(test: &str) -> bool {
    let test = format!("flow::new::capability_tests::{test}");
    if crate::test_child::is(&test) {
        return false;
    }
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("CrossOver.app");
    crate::test_runners::write_fake_crossover(&app, "27.0.0.41303");
    crate::test_child::run(&test, "macos", &app);
    true
}

/// Paths whose config defaults to `win32`, with a template that does too and
/// that names only what CrossOver leaves out besides.
fn win32_paths(root: &std::path::Path) -> Paths {
    let paths = paths(root);
    fs::create_dir_all(paths.templates_dir()).unwrap();
    fs::write(paths.global_config(), "[defaults]\narch = \"win32\"\n").unwrap();
    fs::write(
        paths.templates_dir().join("old.toml"),
        "arch = \"win32\"\nwinetricks = [\"vcrun2022\"]\n",
    )
    .unwrap();
    paths
}

fn crossover_draft(root: &std::path::Path) -> Draft {
    let exe = root.join("game.exe");
    fs::write(&exe, "").unwrap();
    Draft {
        title: "Game".into(),
        path: exe.display().to_string(),
        desktop: false,
        ..Draft::default()
    }
}

#[test]
fn crossover_is_win64_whatever_the_template_or_default_says() {
    if handed_to_a_child("crossover_is_win64_whatever_the_template_or_default_says") {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let paths = win32_paths(root.path());
    let draft = crossover_draft(root.path());
    assert_eq!(prepare(&paths, &draft).unwrap().arch, Arch::Win64);
    let options = read_options_on(&paths, Capabilities::current()).unwrap();
    assert_eq!(options.arch, Arch::Win64);

    // And it's made that way, its log naming CrossOver and not Proton.
    let draft = Draft {
        template: "old".into(),
        ..draft
    };
    let review = prepare(&paths, &draft).unwrap();
    assert_eq!(review.arch, Arch::Win64);
    let mut log = Vec::new();
    let report = perform(
        &paths,
        draft,
        review,
        Token::new(),
        |line| log.push(line.whole()),
        |_| {},
    );
    assert!(report.registered, "{:?}", report.notes);
    let environment = Environment::load(&paths, "game").unwrap();
    assert_eq!(environment.wine().unwrap().arch, Arch::Win64);
    assert!(
        log.contains(&tr!("new-settings-omitted", runner = "crossover")),
        "{log:?}"
    );
    assert!(!log.iter().any(|line| line.contains("Proton")), "{log:?}");
}

#[test]
fn the_review_refuses_a_folder_crossover_cant_use() {
    use wineo_core::crossover::text;
    if handed_to_a_child("the_review_refuses_a_folder_crossover_cant_use") {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let refused = |dir: &std::path::Path| {
        let draft = Draft {
            prefix: dir.display().to_string(),
            ..crossover_draft(root.path())
        };
        prepare(&paths, &draft).err()
    };
    let new = root.path().join("new");
    assert_eq!(refused(&new), None);

    let empty = root.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert_eq!(
        refused(&empty),
        Some(Into::into(text::folder_exists(&empty)))
    );

    let bottle = root.path().join("bottle");
    fs::create_dir_all(bottle.join("drive_c")).unwrap();
    fs::write(bottle.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
    fs::write(bottle.join("cxbottle.conf"), "[Bottle]\n").unwrap();
    assert_eq!(
        refused(&bottle),
        Some(Into::into(text::use_import(&bottle)))
    );

    // One another environment already names, though it isn't there yet.
    fs::create_dir_all(paths.environments_dir()).unwrap();
    fs::write(
        paths.environment_config("other"),
        format!("prefix = {new:?}\nrunner = \"crossover\"\narch = \"win64\"\n"),
    )
    .unwrap();
    let taken = text::bottle_taken(&fs::canonicalize(root.path()).unwrap().join("new"), "other");
    assert_eq!(refused(&new), Some(Into::into(taken)));
}

#[test]
fn a_missing_runner_asks_for_a_provider_only_where_there_are_downloads() {
    let root = tempfile::tempdir().unwrap();
    let runner = Prerequisite::Runner("GE-Proton-Latest".into());
    let asks = tr!("new-runner-unavailable", runner = "GE-Proton-Latest");
    let says = tr!("new-runner-missing", runner = "GE-Proton-Latest");
    for (capabilities, shows, hides) in [
        (Capabilities::MACOS, &says, &asks),
        (Capabilities::LINUX, &asks, &says),
    ] {
        let page = Page::new_on(paths(root.path()), capabilities).0;
        let shown = element_texts(page.prerequisite_note(&runner, Palette::DARK));
        assert!(shown.contains(shows) && !shown.contains(hides), "{shown:?}");
    }
}

#[test]
fn the_details_drop_the_arch_override_and_an_empty_template_heading_on_macos() {
    let root = tempfile::tempdir().unwrap();
    let texts = |capabilities, template: Template| {
        let mut page = Page::new_on(paths(root.path()), capabilities).0;
        let _ = page.update(Event::Start(Kind::Windows, Source::Executable));
        let _ = page.update(Event::ToggleAdditionalWineOptions);
        page.template_preview = Some(template);
        element_texts(page.view_with_key_availability(Palette::DARK, false))
    };
    let linux_only = Template {
        arch: Some(Arch::Win32),
        gamemode: Some(true),
        ..Template::default()
    };
    let tagged = Template {
        tags: vec!["game".into()],
        ..linux_only.clone()
    };
    let heading = tr!("new-template-sets");
    let arch = tr!("new-arch-override");
    let mac = texts(Capabilities::MACOS, linux_only.clone());
    assert!(mac.contains(&tr!("new-runner-override")), "{mac:?}");
    assert!(!mac.contains(&heading) && !mac.contains(&arch), "{mac:?}");
    assert!(texts(Capabilities::MACOS, tagged).contains(&heading));
    let linux = texts(Capabilities::LINUX, linux_only);
    assert!(
        linux.contains(&heading) && linux.contains(&arch),
        "{linux:?}"
    );
    // One that sets nothing keeps its heading there.
    assert!(texts(Capabilities::LINUX, Template::default()).contains(&heading));
}
