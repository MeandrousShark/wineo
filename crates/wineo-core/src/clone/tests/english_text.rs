//! What a clone says of configs it can't read, and of a copy it left, pinned before plan 0084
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

/// A config that turns up while copying stops the clone after its prefix, and
/// its art, are in place.
#[test]
fn a_clone_that_cant_register_names_what_it_left() {
    let left = |art: bool| {
        let root = crate::test_script::tempdir();
        let (paths, _, _) = setup(root.path(), false);
        if art {
            fs::create_dir_all(paths.art_dir("source")).unwrap();
            fs::write(paths.art_dir("source").join("hero.png"), "art").unwrap();
        }
        let global = GlobalConfig::default();
        let destination = root.path().join("copy");
        let review = inspect(&paths, &global, "source", "copy", Some(&destination)).unwrap();
        let config = paths.environment_config("copy");
        let error = execute_reviewed(&paths, &global, &review, &Token::new(), |event| {
            if matches!(event, ImportProgress::Finished { .. }) {
                fs::write(&config, "occupied").unwrap();
            }
        })
        .unwrap_err();
        format!("{error:#}")
            .replace(config.to_str().unwrap(), "/CONFIG")
            .replace(paths.art_dir("copy").to_str().unwrap(), "/ART")
            .replace(root.path().to_str().unwrap(), "/ROOT")
    };
    assert_eq!(
        left(false),
        "copied prefix remains at /ROOT/copy; move it aside and retry clone, or register it manually; config /CONFIG appeared after publication"
    );
    assert_eq!(
        left(true),
        "copied prefix remains at /ROOT/copy and its art at /ART; move them aside and retry clone, or register it manually; config /CONFIG appeared after publication"
    );
}
