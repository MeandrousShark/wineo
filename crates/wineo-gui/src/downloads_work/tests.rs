use super::*;

/// A translation can say two warnings alike, or in another order.
#[test]
fn warnings_are_sorted_and_told_apart_by_their_english() {
    let warned = |english: &str, words: &str| (english.to_owned(), Saying::from(words));
    let shown = said_once(vec![
        warned("b", "one"),
        warned("c", "same"),
        warned("a", "two"),
        warned("d", "same"),
        warned("b", "one"),
    ]);
    assert_eq!(shown, ["two", "one", "same", "same"]);
}

const PSEUDO: &str = "en-x-pseudo";

struct Offline;

impl Transport for Offline {
    fn get(&self, _url: &str) -> anyhow::Result<Box<dyn std::io::Read>> {
        Err(wineo_core::Error::ExeNotFound("answer".into()).into())
    }
}

/// Shown in the test's language, then again after a switch: core's half is
/// `NO answer` and none of `english` is left.
fn follows(saying: &Saying, english: &str) {
    const CATALOG: &str = "core-error-exe-not-found = NO { $path }";
    let shown = saying.whole();
    assert!(shown.contains(english), "{shown}");
    let shown = wineo_l10n::with_catalog(PSEUDO, CATALOG, || saying.whole());
    assert!(shown.contains("NO answer"), "{shown}");
    assert!(!shown.contains(english), "{shown}");
}

#[test]
fn a_failed_check_and_a_failed_download_follow_the_language() {
    let home = crate::english_text::Home::new();
    home.proton("GE-Proton9-1");
    let client = Client::with_transport(Offline);
    let checked = check_builds(&client, &home.paths, &Token::new());
    follows(&checked.errors[0], "Couldn't check GE-Proton");

    let (served, release) = crate::downloads_page::tests::install_fixture();
    drop(served);
    let offers = [Offer {
        installed: "dxvk-2.5".to_owned(),
        release,
    }];
    let applied = update_builds(&client, &home.paths, &offers, &Token::new(), |_, _| {});
    follows(&applied.errors[0], "Couldn't download dxvk-2.6");
}

#[test]
fn what_downloads_skipped_follows_the_language() {
    let home = crate::english_text::Home::new();
    home.runner("wine-1");
    home.config("game", "runner = [\n");
    let broken = home.paths.host_data().join("runners/broken");
    std::fs::create_dir_all(broken).unwrap();
    std::fs::create_dir_all(home.paths.default_dxvk_root().join("half")).unwrap();
    let snapshot = read(&home.paths).unwrap();
    assert_eq!(snapshot.skipped.len(), 2, "{:?}", snapshot.skipped);
    assert_eq!(snapshot.warnings.len(), 1, "{:?}", snapshot.warnings);
    const CATALOG: &str = "
core-runners-skip-no-wine = GONE
core-runners-skip-no-file = GONE
core-error-config-syntax = GONE
";
    wineo_l10n::with_catalog(PSEUDO, CATALOG, || {
        for (line, english) in [
            (&snapshot.warnings[0], "Skipped"),
            (&snapshot.skipped[0], "Runners /"),
            (&snapshot.skipped[1], "DXVK /"),
        ] {
            assert!(line.contains("GONE"), "{line}");
            assert!(!line.contains(english), "{line}");
        }
    });
}

#[test]
fn a_downloads_progress_and_its_end_follow_the_language() {
    let home = crate::english_text::Home::new();
    let (client, release) = crate::downloads_page::tests::install_fixture();
    let mut lines = Vec::new();
    let done = install(&client, &home.paths, &release, &Token::new(), |line| {
        lines.push(line)
    })
    .unwrap()
    .unwrap();
    let mut pages = Vec::new();
    std::fs::remove_dir_all(home.paths.default_dxvk_root()).unwrap();
    crate::download_progress::install(
        &client,
        &home.paths,
        &GlobalConfig::default(),
        &release,
        &Token::new(),
        Duration::ZERO,
        |line| pages.push(line),
    )
    .unwrap();
    assert!(lines.len() > 2 && pages.len() > 2);
    for line in lines.iter().chain(&pages).chain([&done]) {
        let english = line.whole();
        let shown = wineo_l10n::with_language(PSEUDO, || line.whole());
        assert_ne!(shown, english);
    }
}
