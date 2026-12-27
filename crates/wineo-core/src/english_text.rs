//! Core's English, pinned as whole sentences before plan 0084 moves it into a
//! catalog. A changed space, comma, or line break fails here. The expected
//! text is never edited to make a test pass: if one fails, the wording did
//! change.

use std::ffi::OsString;
use std::path::Path;

use crate::paths::Paths;

mod errors;
mod fixes;
mod gog;
mod layers;
mod lists;
mod refusals;
mod stores;
mod warnings;

/// Checks each value's `Display` against the text beside it.
#[track_caller]
fn each<T: std::fmt::Display>(cases: impl IntoIterator<Item = (T, &'static str)>) {
    for (value, expected) in cases {
        assert_eq!(value.to_string(), expected);
    }
}

/// wineo's folders under `home`, for text that names them.
fn paths_at(home: &Path) -> Paths {
    let home = home.to_owned();
    Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
        .unwrap()
}
