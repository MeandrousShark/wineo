//! What the app's helpers show when wineo-core has something to say, word
//! for word and in full. Plan 0084 moves core's sentences into the catalogs,
//! and these must read the same after it. Each helper's own are beside it, in
//! its `english_text` module; this has what they share.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use wineo_core::paths::Paths;

/// A home of its own, removed with it.
pub(crate) struct Home {
    root: tempfile::TempDir,
    pub(crate) paths: Paths,
}

impl Home {
    pub(crate) fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().to_owned();
        let paths = Paths::from_lookup(move |key| {
            (key == "HOME").then(|| OsString::from(home.as_os_str()))
        })
        .unwrap();
        fs::create_dir_all(paths.environments_dir()).unwrap();
        fs::create_dir_all(paths.default_runner_root()).unwrap();
        Self { root, paths }
    }

    pub(crate) fn path(&self) -> &Path {
        self.root.path()
    }

    pub(crate) fn config(&self, name: &str, text: &str) {
        fs::write(self.paths.environment_config(name), text).unwrap();
    }

    /// An installed Wine build that does nothing.
    pub(crate) fn runner(&self, name: &str) {
        let bin = self.paths.default_runner_root().join(name).join("bin");
        fs::create_dir_all(&bin).unwrap();
        for program in ["wine", "wineserver"] {
            crate::test_script::write_script(bin.join(program), "#!/bin/sh\n");
        }
    }

    /// An installed Proton build that does nothing.
    pub(crate) fn proton(&self, name: &str) {
        let dir = self.paths.default_runner_root().join(name);
        fs::create_dir_all(dir.join("files/bin")).unwrap();
        for program in ["proton", "files/bin/wine", "files/bin/wineserver"] {
            crate::test_script::write_script(dir.join(program), "#!/bin/sh\n");
        }
    }

    /// `text` with this home's folders under fixed names: `~CONFIG` where
    /// the app wrote `~`, `/CONFIG` where it wrote the whole path, and
    /// `/HOME` for any path that only starts like the home.
    pub(crate) fn fixed(&self, text: impl std::fmt::Display) -> String {
        let config = self.paths.global_config().parent().unwrap().to_owned();
        let mut text = text.to_string();
        for (path, name) in [
            (config, "CONFIG"),
            (self.paths.default_runner_root(), "RUNNERS"),
            (self.paths.default_dxvk_root(), "DXVK"),
            (self.paths.trash_dir(), "TRASH"),
            (self.paths.prefix_locks_dir(), "LOCKS"),
        ] {
            let inside = path.strip_prefix(self.path()).unwrap();
            text = text
                .replace(path.to_str().unwrap(), &format!("/{name}"))
                .replace(&format!("~/{}", inside.display()), &format!("~{name}"));
        }
        text.replace(self.path().to_str().unwrap(), "/HOME")
    }
}
