//! What an import says of configs it can't read, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

#[test]
fn environments_that_cant_be_read_are_listed() {
    let root = crate::test_script::tempdir();
    let paths = paths(root.path());
    fs::create_dir_all(paths.environments_dir()).unwrap();
    let prefix = root.path().join("prefix");
    let refused = || {
        let error = shared_names(&paths, "game", [&prefix, &prefix]).unwrap_err();
        format!("{error:#}")
    };
    fs::write(paths.environment_config("zed"), "runner = [\n").unwrap();
    assert_eq!(refused(), "could not inspect existing environments: zed");
    fs::write(paths.environment_config("abe"), "runner = [\n").unwrap();
    assert_eq!(
        refused(),
        "could not inspect existing environments: abe, zed"
    );
}

/// What stops a copied prefix from being registered.
#[derive(Clone, Copy)]
enum Stopped {
    Locked,
    Appeared,
    Unavailable,
    Unwritable,
}

/// What an import says when `stopped` after its prefix was copied, tagged a
/// game or not, with the fixture's folder and config under fixed names.
fn unregistered(stopped: Stopped, game: bool) -> String {
    let root = crate::test_script::tempdir();
    let paths = paths(root.path());
    let runner_root = root.path().join("runners");
    let prefix_root = root.path().join("prefixes");
    let dxvk_root = root.path().join("dxvk");
    wine_runner(&runner_root, "wine-build");
    let source = root.path().join("source");
    prefix(&source, "win64");
    let mut global = base_global(&runner_root, &prefix_root);
    global.defaults.dxvk_root = Some(dxvk_root.to_string_lossy().into_owned());
    component_build(&dxvk_root, Component::Dxvk, "dxvk-2.7");
    let settings = ImportedSettings {
        dxvk: Some("dxvk-2.7".to_owned()),
        tags: if game {
            vec!["game".to_owned()]
        } else {
            Vec::new()
        },
        ..ImportedSettings::default()
    };
    let runners = Runners::new(&paths, &global).unwrap();
    let runner = runners.resolve("wine-build").unwrap();
    let reviewed = inspect(&source, Some(&runner), None).unwrap();
    let config = paths.environment_config("game");
    let mut held = None;
    if matches!(stopped, Stopped::Unwritable) {
        BEFORE_CONFIG_WRITE.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(|path| {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, "").unwrap();
            }));
        });
    }
    let result = execute_reviewed(
        &paths,
        &global,
        ImportRequest {
            source,
            name: "game".to_owned(),
            runner: "wine-build".to_owned(),
            destination: None,
            adopt: false,
            arch: None,
        },
        Some(&reviewed),
        Some(&settings),
        &Token::new(),
        |event| {
            if !matches!(event, ImportProgress::Finished { .. }) {
                return;
            }
            match stopped {
                Stopped::Locked => held = Some(Locks::new(&paths).config(&config).unwrap()),
                Stopped::Appeared => {
                    fs::create_dir_all(config.parent().unwrap()).unwrap();
                    fs::write(&config, "").unwrap();
                }
                Stopped::Unavailable => fs::remove_dir_all(dxvk_root.join("dxvk-2.7")).unwrap(),
                Stopped::Unwritable => {}
            }
        },
    );
    BEFORE_CONFIG_WRITE.with(|hook| hook.borrow_mut().take());
    format!("{:#}", result.unwrap_err())
        .replace(config.to_str().unwrap(), "/CONFIG")
        .replace(root.path().to_str().unwrap(), "/ROOT")
}

/// A game has to be called one again, or its tag would be lost.
#[test]
fn an_import_that_cant_register_says_how_to_retry() {
    assert_eq!(
        unregistered(Stopped::Appeared, false),
        "prefix /ROOT/prefixes/game is ready, but config /CONFIG appeared after publication; retry this import with --adopt"
    );
    assert_eq!(
        unregistered(Stopped::Appeared, true),
        "prefix /ROOT/prefixes/game is ready, but config /CONFIG appeared after publication; retry this import with --adopt --as game"
    );
    assert_eq!(
        unregistered(Stopped::Unavailable, false),
        "prefix /ROOT/prefixes/game is ready, but registration failed: dxvk build `dxvk-2.7` is not installed, and nothing is installed in /ROOT/dxvk\nGet one with: wineo dxvk download\nThen retry this import with --adopt."
    );
    assert_eq!(
        unregistered(Stopped::Unavailable, true),
        "prefix /ROOT/prefixes/game is ready, but registration failed: dxvk build `dxvk-2.7` is not installed, and nothing is installed in /ROOT/dxvk\nGet one with: wineo dxvk download\nThen retry this import with --adopt --as game."
    );
    assert_eq!(
        unregistered(Stopped::Unwritable, false),
        "prefix /ROOT/prefixes/game is ready but registration failed: config already exists: /CONFIG; retry this import with --adopt"
    );
    assert_eq!(
        unregistered(Stopped::Unwritable, true),
        "prefix /ROOT/prefixes/game is ready but registration failed: config already exists: /CONFIG; retry this import with --adopt --as game"
    );
}

/// Waiting for the lock takes seconds, so both wait at once.
#[test]
fn an_import_whose_config_stays_locked_says_how_to_retry() {
    let (tool, game) = std::thread::scope(|scope| {
        let tool = scope.spawn(|| unregistered(Stopped::Locked, false));
        let game = scope.spawn(|| unregistered(Stopped::Locked, true));
        (tool.join().unwrap(), game.join().unwrap())
    });
    assert_eq!(
        tool,
        "prefix /ROOT/prefixes/game is ready but registration could not lock /CONFIG: config /CONFIG is busy: another wineo command is changing it; retry this import with --adopt"
    );
    assert_eq!(
        game,
        "prefix /ROOT/prefixes/game is ready but registration could not lock /CONFIG: config /CONFIG is busy: another wineo command is changing it; retry this import with --adopt --as game"
    );
}
