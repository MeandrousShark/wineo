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
