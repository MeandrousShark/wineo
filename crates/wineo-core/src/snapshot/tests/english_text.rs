//! What a snapshot says of other environments on its prefix, pinned before plan 0084
//! (see `crate::english_text`).

use super::*;

#[test]
fn a_shared_prefix_names_everyone_on_it() {
    let (_root, paths, prefix, _) = fixture(false);
    let config = format!(
        "prefix = '{}'\nrunner = 'wine'\narch = 'win64'\n",
        prefix.display()
    );
    fs::write(paths.environment_config("zed"), &config).unwrap();
    let refused = || {
        check_sharing(&paths, "game", &prefix)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(refused(), "prefix is shared with environment(s): zed");
    fs::write(paths.environment_config("abe"), &config).unwrap();
    assert_eq!(refused(), "prefix is shared with environment(s): abe, zed");
}

#[test]
fn a_recovery_names_every_config_it_cant_read() {
    let (root, paths, prefix, config) = fixture(false);
    interrupted_marker(&paths, &prefix, &config);
    let folder = paths.environments_dir();
    let refused = || {
        format!("{:#}", recover(&paths, "game").unwrap_err())
            .replace(folder.to_str().unwrap(), "/CONFIGS")
            .replace(root.path().to_str().unwrap(), "/ROOT")
    };
    fs::write(paths.environment_config("zed"), "runner = [\n").unwrap();
    assert_eq!(
        refused(),
        "/CONFIGS/zed.toml can't be read, so it's unknown whether its prefix is inside game's. Fix it and run `wineo snapshot recover game` again."
    );
    fs::write(paths.environment_config("abe"), "runner = [\n").unwrap();
    assert_eq!(
        refused(),
        "/CONFIGS/abe.toml, /CONFIGS/zed.toml can't be read, so it's unknown whether its prefix is inside game's. Fix it and run `wineo snapshot recover game` again."
    );
}
