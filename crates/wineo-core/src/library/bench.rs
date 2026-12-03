//! Timings for reading `library.toml` and for one change in place, the two
//! things notes make heavier: the file is parsed on every load and rewritten
//! on every star.
//! Ignored by default: they need a generated library and an optimized build.
//!
//! Generate a library and its notes (see `scripts/generate-bench-library.sh`),
//! then:
//!
//!   scripts/generate-bench-library.sh --notes ROOT GAMES CHARS
//!   WINEO_BENCH_ROOT=ROOT \
//!   cargo test -p wineo-core --release --lib library::bench \
//!     -- --ignored --nocapture --test-threads=1
//!
//! `WINEO_BENCH_ITERS` sets the iterations per measurement (default 100).
//! These refuse to run in a build with debug assertions, and read only
//! `WINEO_BENCH_ROOT`, never the real HOME. The write flips one star back
//! and forth, which can leave a `favorite = false` line, so the bench puts
//! the file's original bytes back when it's done.

use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::*;

fn iterations() -> usize {
    std::env::var("WINEO_BENCH_ITERS")
        .ok()
        .and_then(|text| text.parse().ok())
        .filter(|&count| count > 0)
        .unwrap_or(100)
}

fn paths() -> Paths {
    if cfg!(debug_assertions) {
        panic!("build with --release, a debug build's timings mean nothing");
    }
    let root = PathBuf::from(
        std::env::var_os("WINEO_BENCH_ROOT").expect("set WINEO_BENCH_ROOT to a generated root"),
    );
    let root = fs::canonicalize(root).expect("WINEO_BENCH_ROOT exists");
    assert!(
        root.join(".bench-library").is_file(),
        "{} was not made by generate-bench-library.sh",
        root.display()
    );
    Paths::from_lookup(|key| (key == "HOME").then(|| root.clone().into_os_string())).unwrap()
}

fn report(label: &str, mut times: Vec<Duration>) {
    times.sort();
    let total: Duration = times.iter().sum();
    let mean = total / times.len() as u32;
    let median = times[times.len() / 2];
    let worst = times[times.len() - 1];
    println!("{label}: mean {mean:?}, median {median:?}, worst {worst:?}");
}

#[test]
#[ignore = "needs a generated library and --release"]
fn load_and_write_in_place() {
    let paths = paths();
    let original = fs::read(paths.library_file()).unwrap();
    let size = original.len();
    // On drop, so a failed assertion doesn't leave the root changed for
    // the next run.
    let _restore = Restore(paths.library_file(), original);
    let library = load(&paths);
    assert_eq!(library.problem, None);
    let with_notes: Vec<usize> = library
        .environments
        .values()
        .filter_map(|entry| entry.notes.as_deref())
        .map(|notes| notes.chars().count())
        .collect();
    println!(
        "library.toml: {size} bytes, {} entries, {} with notes, {} characters of notes",
        library.environments.len(),
        with_notes.len(),
        with_notes.iter().sum::<usize>()
    );

    let iterations = iterations();
    let loads = (0..iterations)
        .map(|_| {
            let start = Instant::now();
            black_box(load(&paths));
            start.elapsed()
        })
        .collect();
    report("load", loads);

    // The last entry, so the edit has the whole file before it to keep.
    let (name, entry) = library.environments.last_key_value().unwrap();
    let mut favorite = entry.favorite;
    let writes = (0..iterations * 2)
        .map(|_| {
            favorite = !favorite;
            let start = Instant::now();
            let set = set_favorite_for(&paths, name, entry.added, favorite).unwrap();
            let elapsed = start.elapsed();
            assert_eq!(set, Guarded::Set(true));
            elapsed
        })
        .collect();
    report("star in place (lock, read, parse, write)", writes);
    assert_eq!(load(&paths).environments[name], *entry);
}

struct Restore(std::path::PathBuf, Vec<u8>);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::write(&self.0, &self.1);
    }
}
