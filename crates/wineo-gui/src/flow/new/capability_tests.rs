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
