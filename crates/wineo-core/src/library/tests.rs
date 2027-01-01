use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::{Arc, Barrier};
use std::thread;

use super::*;

struct Fixture {
    _root: tempfile::TempDir,
    paths: Paths,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let paths = Paths::from_lookup(move |key| {
            (key == "HOME").then(|| OsString::from(home.as_os_str()))
        })
        .unwrap();
        Self { _root: root, paths }
    }

    fn write(&self, text: &str) {
        fs::create_dir_all(self.paths.library_file().parent().unwrap()).unwrap();
        fs::write(self.paths.library_file(), text).unwrap();
    }

    fn read(&self) -> String {
        fs::read_to_string(self.paths.library_file()).unwrap()
    }
}

#[test]
fn loads_missing_library_as_empty_without_creating_it() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths), Library::default());
    assert!(!fixture.paths.library_file().exists());
}

#[test]
fn round_trips_known_fields_and_preserves_future_keys() {
    let fixture = Fixture::new();
    fixture.write(
        r#"schema_version = 1
future_top = "kept"

[view]
sort = "last-played"
descending = true
favorites_first = true
future_view = 7

[environments.hades]
favorite = true
hidden = true
added = 2026-10-17T19:20:05Z
future_entry = "kept"
"#,
    );

    let library = load(&fixture.paths);
    assert_eq!(library.view.sort, SortKey::LastPlayed);
    assert!(library.view.descending);
    assert!(library.view.favorites_first);
    assert_eq!(
        library.environments["hades"],
        Entry {
            favorite: true,
            hidden: true,
            added: Some("2026-10-17T19:20:05Z".parse().unwrap()),
            id: None,
            ..Entry::default()
        }
    );
    assert_eq!(library.problem, None);

    assert!(set_favorite(&fixture.paths, "hades", false).unwrap());
    let written = fixture.read();
    assert!(written.contains("future_top = \"kept\""));
    assert!(written.contains("future_view = 7"));
    assert!(written.contains("future_entry = \"kept\""));
    assert!(written.contains("sort = \"last-played\""));
    assert!(written.contains("favorite = false"));
    assert!(load(&fixture.paths).environments["hades"].hidden);
}

#[test]
fn a_first_write_has_no_empty_parent_header() {
    let fixture = Fixture::new();
    assert!(set_favorite(&fixture.paths, "hades", true).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[environments.hades]\nfavorite = true\n"
    );
}

#[test]
fn bad_fields_fall_back_independently_and_survive_unrelated_edits() {
    let fixture = Fixture::new();
    fixture.write(
        r#"schema_version = 1

[view]
sort = "future-sort" # keep sort comment
descending = true
favorites_first = "yes"
future_view = "kept"

[environments.hades]
favorite = "yes" # keep favorite comment
hidden = true
added = 2026-10-17T19:20:05Z
future_entry = "kept"
"#,
    );

    let library = load(&fixture.paths);
    assert_eq!(library.view.sort, SortKey::Name);
    assert!(library.view.descending);
    assert!(!library.view.favorites_first);
    assert!(!library.environments["hades"].favorite);
    assert!(library.environments["hades"].hidden);
    assert_eq!(
        library.environments["hades"].added,
        Some("2026-10-17T19:20:05Z".parse().unwrap())
    );

    assert!(set_favorites_first(&fixture.paths, true).unwrap());
    let after_unrelated_edit = fixture.read();
    assert!(after_unrelated_edit.contains("sort = \"future-sort\""));
    assert!(after_unrelated_edit.contains("favorites_first = true"));
    assert!(after_unrelated_edit.contains("favorite = \"yes\""));
    assert!(after_unrelated_edit.contains("added = 2026-10-17T19:20:05Z"));
    assert!(after_unrelated_edit.contains("future_entry = \"kept\""));

    assert!(set_favorite(&fixture.paths, "hades", false).unwrap());
    let after_bad_field_edit = fixture.read();
    assert!(after_bad_field_edit.contains("favorite = false"));
    assert!(after_bad_field_edit.contains("favorite = false # keep favorite comment"));
    assert!(after_bad_field_edit.contains("sort = \"future-sort\""));
    assert!(after_bad_field_edit.contains("hidden = true"));
    assert!(after_bad_field_edit.contains("future_entry = \"kept\""));

    assert!(set_sort(&fixture.paths, SortKey::Name).unwrap());
    assert!(
        fixture
            .read()
            .contains("sort = \"name\" # keep sort comment")
    );
}

#[test]
fn set_order_writes_the_key_and_direction_in_one_edit() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n\n[view]\nsort = \"name\" # keep\n");
    assert!(set_order(&fixture.paths, SortKey::Playtime, true).unwrap());
    let view = load(&fixture.paths).view;
    assert_eq!((view.sort, view.descending), (SortKey::Playtime, true));
    assert!(fixture.read().contains("sort = \"playtime\" # keep"));

    assert!(!set_order(&fixture.paths, SortKey::Playtime, true).unwrap());
    assert!(set_order(&fixture.paths, SortKey::Playtime, false).unwrap());
    assert!(set_order(&fixture.paths, SortKey::Name, false).unwrap());
    let view = load(&fixture.paths).view;
    assert_eq!((view.sort, view.descending), (SortKey::Name, false));
}

#[test]
fn source_and_tags_sorts_round_trip_and_keep_the_direction() {
    for (text, sort) in [("source", SortKey::Source), ("tags", SortKey::Tags)] {
        let fixture = Fixture::new();
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nsort = \"{text}\" # keep\ndescending = true\n"
        ));
        let before = fixture.read();
        let view = load(&fixture.paths).view;
        assert_eq!((view.sort, view.descending), (sort, true), "{text}");
        assert_eq!(fixture.read(), before, "reads don't rewrite");
        assert!(!set_sort(&fixture.paths, sort).unwrap(), "{text}");
        assert_eq!(fixture.read(), before, "a no-op edit doesn't rewrite");

        assert!(set_sort(&fixture.paths, SortKey::Name).unwrap());
        assert!(fixture.read().contains("sort = \"name\" # keep"));
        assert!(set_sort(&fixture.paths, sort).unwrap());
        assert!(
            fixture
                .read()
                .contains(&format!("sort = \"{text}\" # keep"))
        );
        assert_eq!(load(&fixture.paths).view.sort, sort);
    }
}

#[test]
fn set_order_saves_the_new_keys_ascending() {
    for sort in [SortKey::Source, SortKey::Tags] {
        let fixture = Fixture::new();
        assert!(set_order(&fixture.paths, sort, false).unwrap());
        let view = load(&fixture.paths).view;
        assert_eq!((view.sort, view.descending), (sort, false));
        assert!(!set_order(&fixture.paths, sort, false).unwrap());
    }
}

#[test]
fn no_op_edits_and_reads_do_not_replace_the_file() {
    let fixture = Fixture::new();
    fixture
        .write("# keep formatting\nschema_version = 1\n\n[environments.hades]\nhidden = false\n");
    let path = fixture.paths.library_file();
    let before = fs::metadata(&path).unwrap().ino();
    let bytes = fs::read(&path).unwrap();

    let _ = load(&fixture.paths);
    assert!(!set_favorite(&fixture.paths, "hades", false).unwrap());
    assert!(!set_hidden(&fixture.paths, "hades", false).unwrap());
    assert!(!set_sort(&fixture.paths, SortKey::Name).unwrap());
    assert!(!set_descending(&fixture.paths, false).unwrap());
    assert!(!set_favorites_first(&fixture.paths, false).unwrap());
    assert!(!remove(&fixture.paths, "missing").unwrap());

    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::metadata(path).unwrap().ino(), before);

    let missing = Fixture::new();
    assert!(!set_favorite(&missing.paths, "hades", false).unwrap());
    assert!(!missing.paths.library_file().exists());
}

#[test]
fn a_real_edit_creates_library_with_schema_version_one() {
    let fixture = Fixture::new();
    assert!(set_favorite(&fixture.paths, "hades", true).unwrap());
    let text = fixture.read();
    assert!(text.starts_with("schema_version = 1"));
    assert!(text.contains("favorite = true"));
}

#[test]
fn concurrent_writers_both_land() {
    let fixture = Fixture::new();
    let barrier = Arc::new(Barrier::new(3));
    let writers = ["hades", "celeste"].map(|name| {
        let paths = fixture.paths.clone();
        let barrier = barrier.clone();
        thread::spawn(move || {
            barrier.wait();
            set_favorite(&paths, name, true).unwrap()
        })
    });
    barrier.wait();
    assert!(writers.into_iter().all(|writer| writer.join().unwrap()));

    let library = load(&fixture.paths);
    assert!(library.environments["hades"].favorite);
    assert!(library.environments["celeste"].favorite);
}

#[test]
fn favorite_edit_uses_the_fresh_view_after_an_external_change() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n[view]\nsort = \"added\"\ndescending = true\n");

    // Simulate another process saving its own view before the favorite edit.
    fs::write(
        fixture.paths.library_file(),
        "schema_version = 1\n[view]\nsort = \"playtime\"\ndescending = false\nfavorites_first = true\n",
    )
    .unwrap();
    assert!(set_favorite(&fixture.paths, "hades", true).unwrap());

    let library = load(&fixture.paths);
    assert_eq!(library.view.sort, SortKey::Playtime);
    assert!(!library.view.descending);
    assert!(library.view.favorites_first);
    assert!(library.environments["hades"].favorite);
}

#[test]
fn syntax_errors_degrade_reads_and_refuse_writes_without_changing_bytes() {
    let fixture = Fixture::new();
    let original = "schema_version = 1\n[view]\nsort = \"name\"\nthis is broken\n";
    fixture.write(original);

    let library = load(&fixture.paths);
    assert_eq!(library.view, View::default());
    assert!(library.environments.is_empty());
    let problem = library.problem.unwrap();
    assert_eq!(problem.line, Some(4));
    assert!(!problem.newer_version);

    let error = set_favorite(&fixture.paths, "hades", true).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup."
    );
    assert!(crate::error::chain(&error).contains("TOML parse error at line 4"));
    assert_eq!(fixture.read(), original);
}

#[test]
fn unsupported_schema_versions_degrade_reads_and_refuse_writes() {
    // Only a higher version is a newer wineo's file; 0 or a value of the
    // wrong type is broken, and Checkup can repair it.
    for (original, newer, reason) in [
        (
            "schema_version = 0\n[environments.hades]\nfavorite = true\n",
            false,
            "unsupported schema_version 0",
        ),
        (
            "schema_version = 2\n[environments.hades]\nfavorite = true\n",
            true,
            "library.toml was written by a newer wineo; update wineo to use it.",
        ),
        (
            "schema_version = \"one\"\n[environments.hades]\nfavorite = true\n",
            false,
            "unsupported schema_version \"one\"",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write(original);

        let library = load(&fixture.paths);
        let said = library.problem.clone().unwrap().reason;
        assert_eq!(said.to_string(), reason);
        assert_eq!(
            library,
            Library {
                problem: Some(Problem {
                    reason: said,
                    line: None,
                    newer_version: newer,
                }),
                ..Library::default()
            }
        );
        let error = set_hidden(&fixture.paths, "hades", true).unwrap_err();
        assert!(matches!(
            error,
            crate::error::Error::LibraryUnreadable { newer_version, .. } if newer_version == newer
        ));
        assert_eq!(
            error.to_string(),
            if newer {
                "library.toml was written by a newer wineo; update wineo to use it."
            } else {
                "Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup."
            }
        );
        assert!(crate::error::chain(&error).contains("unsupported schema_version"));
        assert_eq!(fixture.read(), original);
    }
}

/// What `load` and `validate` each say about a file whose version is off.
fn load_and_validate(fixture: &Fixture, text: &str) -> (Problem, check::Unreadable) {
    fixture.write(text);
    let problem = load(&fixture.paths).problem.expect("load finds a problem");
    let unreadable = inspect(&fixture.paths)
        .unreadable
        .expect("validate finds a problem");
    (problem, unreadable)
}

#[test]
fn load_and_validate_classify_schema_versions_alike() {
    let fixture = Fixture::new();
    for (text, newer) in [
        ("schema_version = 0\n", false),
        ("schema_version = \"one\"\n", false),
        ("schema_version = 1.5\n", false),
        ("schema_version = 2\n", true),
        // Doesn't parse, but says a newer wineo wrote it.
        ("schema_version = 2\nthis is broken\n", true),
        // Doesn't parse and says nothing newer.
        ("schema_version = 1\nthis is broken\n", false),
        ("schema_version = 0\nthis is broken\n", false),
    ] {
        let (problem, unreadable) = load_and_validate(&fixture, text);
        assert_eq!(problem.newer_version, newer, "{text:?}");
        assert_eq!(unreadable.newer, newer, "{text:?}");
        assert_eq!(problem.message(), unreadable.message, "{text:?}");
        // A refused write agrees too.
        let error = set_favorite(&fixture.paths, "hades", true).unwrap_err();
        assert!(
            matches!(
                error,
                crate::error::Error::LibraryUnreadable { newer_version, .. } if newer_version == newer
            ),
            "{text:?}: {error}"
        );
    }
    let (problem, _) = load_and_validate(&fixture, "schema_version = 0\n");
    assert_eq!(
        problem.message().to_string(),
        "library.toml can't be read (unsupported schema_version 0)"
    );
}

#[test]
fn missing_schema_version_reads_as_one_and_is_added_on_a_real_edit() {
    let fixture = Fixture::new();
    fixture.write("[environments.hades]\nhidden = true\n");

    assert!(load(&fixture.paths).environments["hades"].hidden);
    assert!(set_favorite(&fixture.paths, "hades", true).unwrap());
    let text = fixture.read();
    assert!(text.starts_with("schema_version = 1"));
    assert!(text.contains("hidden = true"));
    assert!(text.contains("favorite = true"));
}

#[test]
fn lifecycle_helpers_replace_stamp_and_remove_entries() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n[environments.hades]\nfavorite = true\nhidden = true\n");
    let id = fresh(&fixture.paths, "hades").unwrap();
    let fresh_entry = &load(&fixture.paths).environments["hades"];
    assert!(!fresh_entry.favorite);
    assert!(!fresh_entry.hidden);
    assert!(fresh_entry.added.is_some());
    assert_eq!(fresh_entry.id, Some(id));

    let replacement = Entry {
        favorite: true,
        hidden: false,
        added: Some("2026-10-17T19:20:05Z".parse().unwrap()),
        id: None,
        ..Entry::default()
    };
    assert!(put(&fixture.paths, "hades", Some(&replacement)).unwrap());
    assert_eq!(load(&fixture.paths).environments["hades"], replacement);
    assert!(remove(&fixture.paths, "hades").unwrap());
    assert!(!load(&fixture.paths).environments.contains_key("hades"));
}

#[test]
fn library_file_is_loaded_from_the_selected_config_root() {
    let fixture = Fixture::new();
    assert_eq!(
        fixture
            .paths
            .library_file()
            .file_name()
            .and_then(|name| name.to_str()),
        Some("library.toml")
    );
    assert!(
        fixture
            .paths
            .library_file()
            .starts_with(fixture.paths.global_config().parent().unwrap())
    );
    assert!(Path::new(&fixture.paths.library_file()).is_absolute());
}

#[test]
fn a_problem_reads_like_its_validate_message() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n[view]\nsort = \"name\"\nthis is broken\n");
    let message = load(&fixture.paths).problem.unwrap().message();
    assert!(
        message
            .to_string()
            .starts_with("library.toml can't be read (line 4: "),
        "{message}"
    );
    assert_eq!(
        Some(message),
        inspect(&fixture.paths)
            .unreadable
            .map(|unreadable| unreadable.message)
    );

    fixture.write("schema_version = 2\n");
    assert_eq!(
        load(&fixture.paths).problem.unwrap().message().to_string(),
        "library.toml was written by a newer wineo; update wineo to use it."
    );
}

fn make_config(paths: &Paths, name: &str) {
    let path = paths.environment_config(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

#[test]
fn a_guarded_write_sets_the_field_for_the_same_environment() {
    let fixture = Fixture::new();
    let added: Timestamp = "2026-10-17T19:20:05Z".parse().unwrap();
    fixture.write("[environments.hades]\nadded = 2026-10-17T19:20:05Z\n");
    make_config(&fixture.paths, "hades");
    assert_eq!(
        set_favorite_for(&fixture.paths, "hades", Some(added), true).unwrap(),
        Guarded::Set(true)
    );
    assert_eq!(
        set_favorite_for(&fixture.paths, "hades", Some(added), true).unwrap(),
        Guarded::Set(false)
    );
    assert_eq!(
        set_hidden_for(&fixture.paths, "hades", Some(added), true).unwrap(),
        Guarded::Set(true)
    );
    let entry = &load(&fixture.paths).environments["hades"];
    assert!(entry.favorite && entry.hidden);

    // An environment from before `added` was recorded has none.
    make_config(&fixture.paths, "old");
    assert_eq!(
        set_hidden_for(&fixture.paths, "old", None, true).unwrap(),
        Guarded::Set(true)
    );
    assert!(load(&fixture.paths).environments["old"].hidden);
}

#[test]
fn a_guarded_write_for_a_removed_environment_writes_nothing() {
    let fixture = Fixture::new();
    // `rm` already cleaned up its entry, and its config is gone.
    fixture.write("schema_version = 1\n");
    let before = fixture.read();
    assert_eq!(
        set_favorite_for(&fixture.paths, "hades", None, true).unwrap(),
        Guarded::Gone
    );
    // Or the entry is still there, but the config isn't.
    fixture.write("[environments.hades]\nfavorite = true\n");
    let lingering = fixture.read();
    assert_eq!(
        set_hidden_for(&fixture.paths, "hades", None, true).unwrap(),
        Guarded::Gone
    );
    assert_eq!(fixture.read(), lingering);
    assert_ne!(before, lingering);
}

#[test]
fn a_guarded_write_for_a_recreated_environment_writes_nothing() {
    let fixture = Fixture::new();
    make_config(&fixture.paths, "hades");
    // A new hades was made after the old one's entry was read.
    let text = "[environments.hades]\nadded = 2026-10-18T09:00:00Z\n";
    fixture.write(text);
    let old: Timestamp = "2026-10-17T19:20:05Z".parse().unwrap();
    for added in [Some(old), None] {
        assert_eq!(
            set_favorite_for(&fixture.paths, "hades", added, true).unwrap(),
            Guarded::Gone
        );
    }
    assert_eq!(fixture.read(), text);
}

#[test]
fn a_guarded_write_to_a_broken_file_is_refused() {
    let fixture = Fixture::new();
    make_config(&fixture.paths, "hades");
    fixture.write("[environments.hades\n");
    let error = set_favorite_for(&fixture.paths, "hades", None, true).unwrap_err();
    assert!(matches!(error, Error::LibraryUnreadable { .. }), "{error}");
    assert_eq!(fixture.read(), "[environments.hades\n");
}

#[test]
fn a_comment_line_above_a_written_key_stays() {
    let fixture = Fixture::new();
    fixture.write(
        "schema_version = 1\n\n[view]\n# newest first\ndescending = true\n\n[environments.hades]\n# my favorite\nfavorite = false\n",
    );

    assert!(set_descending(&fixture.paths, false).unwrap());
    assert!(set_favorite(&fixture.paths, "hades", true).unwrap());
    let text = fixture.read();
    assert!(
        text.contains("# newest first\ndescending = false"),
        "{text}"
    );
    assert!(text.contains("# my favorite\nfavorite = true"), "{text}");
}

fn zoom_of(fixture: &Fixture, text: &str) -> u16 {
    fixture.write(&format!("schema_version = 1\n\n[view]\n{text}\n"));
    load(&fixture.paths).view.zoom
}

#[test]
fn zoom_and_poster_only_default_when_absent() {
    let fixture = Fixture::new();
    let view = load(&fixture.paths).view;
    assert_eq!((view.zoom, view.poster_only), (100, false));
    assert_eq!(view, View::default());
    assert_eq!(ZOOM_DEFAULT, 100);

    fixture.write("schema_version = 1\n\n[view]\nsort = \"name\"\n");
    let view = load(&fixture.paths).view;
    assert_eq!((view.zoom, view.poster_only), (100, false));
}

#[test]
fn any_whole_zoom_in_range_reads_back() {
    let fixture = Fixture::new();
    for zoom in [60, 61, 99, 100, 125, 133, 199, 200] {
        assert_eq!(zoom_of(&fixture, &format!("zoom = {zoom}")), zoom);
    }
    fixture.write("schema_version = 1\n\n[view]\nzoom = 75\nposter_only = true\n");
    let view = load(&fixture.paths).view;
    assert_eq!((view.zoom, view.poster_only), (75, true));
}

#[test]
fn a_bad_zoom_reads_as_the_default_and_touches_no_other_field() {
    let fixture = Fixture::new();
    for text in [
        "zoom = 59",
        "zoom = 201",
        "zoom = 0",
        "zoom = -100",
        "zoom = 70000",
        "zoom = 1.25",
        "zoom = 125.0",
        "zoom = \"125\"",
        "zoom = true",
        "zoom = [125]",
    ] {
        assert_eq!(zoom_of(&fixture, text), 100, "{text}");
    }

    fixture.write(
        "schema_version = 1\n\n[view]\nsort = \"playtime\"\nzoom = 500\ndescending = true\nposter_only = \"yes\"\nfavorites_first = true\n",
    );
    let library = load(&fixture.paths);
    assert_eq!(library.problem, None);
    assert_eq!(
        library.view,
        View {
            sort: SortKey::Playtime,
            descending: true,
            favorites_first: true,
            zoom: 100,
            poster_only: false,
            random: RandomPool::Launchable,
            layout: ViewLayout::Grid,
            group: GroupBy::None,
            coverflow_fullscreen: false,
            advanced_settings: false,
            list_columns: BTreeMap::new(),
        }
    );

    fixture.write("schema_version = 1\n\n[view]\nzoom = 150\nposter_only = 1\n");
    let view = load(&fixture.paths).view;
    assert_eq!((view.zoom, view.poster_only), (150, false));
}

#[test]
fn set_zoom_writes_replaces_and_clamps() {
    let fixture = Fixture::new();
    assert!(set_zoom(&fixture.paths, 125).unwrap());
    assert!(fixture.read().contains("zoom = 125"), "{}", fixture.read());
    assert_eq!(load(&fixture.paths).view.zoom, 125);

    assert!(set_zoom(&fixture.paths, 80).unwrap());
    assert_eq!(load(&fixture.paths).view.zoom, 80);

    assert!(set_zoom(&fixture.paths, 5000).unwrap());
    assert_eq!(load(&fixture.paths).view.zoom, 200);
    assert!(set_zoom(&fixture.paths, 0).unwrap());
    assert_eq!(load(&fixture.paths).view.zoom, 60);
    // Clamped to the value already saved is no change.
    assert!(!set_zoom(&fixture.paths, 10).unwrap());

    // A written default stays: only an absent key skips the write.
    assert!(set_zoom(&fixture.paths, 100).unwrap());
    assert!(fixture.read().contains("zoom = 100"), "{}", fixture.read());
    assert!(!set_zoom(&fixture.paths, 100).unwrap());
}

#[test]
fn set_zoom_replaces_a_bad_value_even_with_the_default() {
    let fixture = Fixture::new();
    for bad in ["59", "1.25", "\"125\"", "true", "-1"] {
        fixture.write(&format!("schema_version = 1\n\n[view]\nzoom = {bad}\n"));
        assert!(set_zoom(&fixture.paths, 100).unwrap(), "{bad}");
        assert_eq!(fixture.read(), "schema_version = 1\n\n[view]\nzoom = 100\n");
    }
    fixture.write("schema_version = 1\n\n[view]\nzoom = \"125\"\n");
    assert!(set_zoom(&fixture.paths, 125).unwrap());
    assert_eq!(load(&fixture.paths).view.zoom, 125);
}

#[test]
fn set_poster_only_writes_replaces_and_skips_no_ops() {
    let fixture = Fixture::new();
    assert!(!set_poster_only(&fixture.paths, false).unwrap());
    assert!(!fixture.paths.library_file().exists());

    assert!(set_poster_only(&fixture.paths, true).unwrap());
    assert!(load(&fixture.paths).view.poster_only);
    assert!(!set_poster_only(&fixture.paths, true).unwrap());

    // A written default stays.
    assert!(set_poster_only(&fixture.paths, false).unwrap());
    assert!(
        fixture.read().contains("poster_only = false"),
        "{}",
        fixture.read()
    );
    assert!(!set_poster_only(&fixture.paths, false).unwrap());

    fixture.write("schema_version = 1\n\n[view]\nposter_only = \"yes\"\n");
    assert!(set_poster_only(&fixture.paths, false).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[view]\nposter_only = false\n"
    );
}

#[test]
fn zoom_and_poster_only_no_ops_leave_the_file_alone() {
    let fixture = Fixture::new();
    fixture
        .write("# keep formatting\nschema_version = 1\n\n[view]\nzoom = 125\nposter_only = true\n");
    let path = fixture.paths.library_file();
    let before = fs::metadata(&path).unwrap().ino();
    let bytes = fs::read(&path).unwrap();

    assert!(!set_zoom(&fixture.paths, 125).unwrap());
    assert!(!set_poster_only(&fixture.paths, true).unwrap());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::metadata(&path).unwrap().ino(), before);

    let absent = Fixture::new();
    absent.write("# keep formatting\nschema_version = 1\n\n[view]\nsort = \"name\"\n");
    let bytes = fs::read(absent.paths.library_file()).unwrap();
    assert!(!set_zoom(&absent.paths, 100).unwrap());
    assert!(!set_poster_only(&absent.paths, false).unwrap());
    assert_eq!(fs::read(absent.paths.library_file()).unwrap(), bytes);

    let missing = Fixture::new();
    assert!(!set_zoom(&missing.paths, 100).unwrap());
    assert!(!missing.paths.library_file().exists());
}

#[test]
fn zoom_and_poster_only_edits_keep_comments_and_other_keys() {
    let fixture = Fixture::new();
    fixture.write(
        "# my library\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\nzoom = 90 # small\nfuture_view = \"kept\"\n\n[environments.hades]\n# my favorite\nfavorite = true\n",
    );

    assert!(set_zoom(&fixture.paths, 130).unwrap());
    assert!(set_poster_only(&fixture.paths, true).unwrap());
    let text = fixture.read();
    assert!(
        text.starts_with("# my library\nschema_version = 1\n"),
        "{text}"
    );
    assert!(text.contains("# newest first\ndescending = true"), "{text}");
    assert!(text.contains("zoom = 130 # small"), "{text}");
    assert!(text.contains("future_view = \"kept\""), "{text}");
    assert!(text.contains("poster_only = true"), "{text}");
    assert!(text.contains("# my favorite\nfavorite = true"), "{text}");
}

#[test]
fn random_defaults_to_launchable_and_reads_both_values() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).view.random, RandomPool::Launchable);
    // An older file has no key.
    fixture.write("schema_version = 1\n\n[view]\nsort = \"added\"\n");
    assert_eq!(load(&fixture.paths).view.random, RandomPool::Launchable);
    for (text, expected) in [
        ("launchable", RandomPool::Launchable),
        ("any", RandomPool::Any),
    ] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nrandom = \"{text}\"\n"
        ));
        assert_eq!(load(&fixture.paths).view.random, expected, "{text}");
        assert_eq!(expected.as_str(), text);
        assert_eq!(RandomPool::parse(text), Some(expected));
    }
}

#[test]
fn an_unknown_random_value_reads_as_the_default_and_touches_no_other_field() {
    let fixture = Fixture::new();
    for bad in ["\"favorites\"", "\"Any\"", "true", "1"] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nsort = \"playtime\"\nrandom = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert_eq!(library.view.random, RandomPool::Launchable, "{bad}");
        assert_eq!(library.view.sort, SortKey::Playtime, "{bad}");
    }
}

#[test]
fn set_random_round_trips_and_skips_no_ops() {
    let fixture = Fixture::new();
    // The default on a missing file writes nothing.
    assert!(!set_random(&fixture.paths, RandomPool::Launchable).unwrap());
    assert!(!fixture.paths.library_file().exists());

    assert!(set_random(&fixture.paths, RandomPool::Any).unwrap());
    assert_eq!(load(&fixture.paths).view.random, RandomPool::Any);
    assert!(fixture.read().contains("random = \"any\""));
    assert!(!set_random(&fixture.paths, RandomPool::Any).unwrap());

    assert!(set_random(&fixture.paths, RandomPool::Launchable).unwrap());
    assert_eq!(load(&fixture.paths).view.random, RandomPool::Launchable);
    assert!(!set_random(&fixture.paths, RandomPool::Launchable).unwrap());

    // A bad value is replaced by the default when that is what is saved.
    fixture.write("schema_version = 1\n\n[view]\nrandom = \"favorites\"\n");
    assert!(set_random(&fixture.paths, RandomPool::Launchable).unwrap());
    assert!(fixture.read().contains("random = \"launchable\""));
}

#[test]
fn a_random_write_changes_only_that_line() {
    let fixture = Fixture::new();
    let before = "# my library\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\nzoom = 90 # small\nfuture_view = \"kept\"\n\n[environments.hades]\n# my favorite\nfavorite = true\n";
    fixture.write(before);
    assert!(set_random(&fixture.paths, RandomPool::Any).unwrap());
    let after = fixture.read();
    let without: String = after
        .lines()
        .filter(|line| !line.starts_with("random ="))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(without, before, "{after}");
    assert!(after.contains("random = \"any\""), "{after}");

    // A no-op leaves the bytes alone.
    assert!(!set_random(&fixture.paths, RandomPool::Any).unwrap());
    assert_eq!(fixture.read(), after);
}

#[test]
fn a_random_write_is_refused_on_a_broken_file() {
    let fixture = Fixture::new();
    fixture.write("[view\nrandom = \"any\"\n");
    assert!(set_random(&fixture.paths, RandomPool::Launchable).is_err());
    assert!(set_random(&fixture.paths, RandomPool::Any).is_err());
    assert_eq!(fixture.read(), "[view\nrandom = \"any\"\n");
}

#[test]
fn layout_defaults_to_grid_and_reads_both_values() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).view.layout, ViewLayout::Grid);
    // An older file has no key.
    fixture.write("schema_version = 1\n\n[view]\nsort = \"added\"\n");
    assert_eq!(load(&fixture.paths).view.layout, ViewLayout::Grid);
    for (text, expected) in [("grid", ViewLayout::Grid), ("list", ViewLayout::List)] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nlayout = \"{text}\"\n"
        ));
        assert_eq!(load(&fixture.paths).view.layout, expected, "{text}");
        assert_eq!(expected.as_str(), text);
        assert_eq!(ViewLayout::parse(text), Some(expected));
    }
}

#[test]
fn an_unknown_layout_reads_as_grid_and_touches_no_other_field() {
    let fixture = Fixture::new();
    for bad in ["\"table\"", "\"List\"", "true", "1"] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nsort = \"playtime\"\nlayout = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert_eq!(library.view.layout, ViewLayout::Grid, "{bad}");
        assert_eq!(library.view.sort, SortKey::Playtime, "{bad}");
    }
}

#[test]
fn set_layout_round_trips_and_skips_no_ops() {
    let fixture = Fixture::new();
    // The default on a missing file writes nothing.
    assert!(!set_layout(&fixture.paths, ViewLayout::Grid).unwrap());
    assert!(!fixture.paths.library_file().exists());

    assert!(set_layout(&fixture.paths, ViewLayout::List).unwrap());
    assert_eq!(load(&fixture.paths).view.layout, ViewLayout::List);
    assert!(fixture.read().contains("layout = \"list\""));
    assert!(!set_layout(&fixture.paths, ViewLayout::List).unwrap());

    assert!(set_layout(&fixture.paths, ViewLayout::Grid).unwrap());
    assert_eq!(load(&fixture.paths).view.layout, ViewLayout::Grid);
    assert!(!set_layout(&fixture.paths, ViewLayout::Grid).unwrap());

    // A bad value is replaced by the default when that is what is saved.
    fixture.write("schema_version = 1\n\n[view]\nlayout = \"table\"\n");
    assert!(set_layout(&fixture.paths, ViewLayout::Grid).unwrap());
    assert!(fixture.read().contains("layout = \"grid\""));
}

#[test]
fn a_layout_write_changes_only_that_line() {
    let fixture = Fixture::new();
    let before = "# my library\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\nzoom = 90 # small\nfuture_view = \"kept\"\n\n[environments.hades]\n# my favorite\nfavorite = true\n";
    fixture.write(before);
    assert!(set_layout(&fixture.paths, ViewLayout::List).unwrap());
    let after = fixture.read();
    let without: String = after
        .lines()
        .filter(|line| !line.starts_with("layout ="))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(without, before, "{after}");
    assert!(after.contains("layout = \"list\""), "{after}");

    // A no-op leaves the bytes alone.
    assert!(!set_layout(&fixture.paths, ViewLayout::List).unwrap());
    assert_eq!(fixture.read(), after);
}

#[test]
fn a_layout_write_is_refused_on_a_broken_file() {
    let fixture = Fixture::new();
    fixture.write("[view\nlayout = \"list\"\n");
    assert!(set_layout(&fixture.paths, ViewLayout::Grid).is_err());
    assert!(set_layout(&fixture.paths, ViewLayout::List).is_err());
    assert_eq!(fixture.read(), "[view\nlayout = \"list\"\n");
}

#[test]
fn group_defaults_to_none_and_reads_every_value() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).view.group, GroupBy::None);
    // An older file has no key.
    fixture.write("schema_version = 1\n\n[view]\nlayout = \"list\"\n");
    assert_eq!(load(&fixture.paths).view.group, GroupBy::None);
    // The words the file holds, which a new grouping has to add to.
    assert_eq!(
        GroupBy::ALL.map(GroupBy::as_str),
        ["none", "recent", "tag", "source", "state", "progress"]
    );
    for expected in GroupBy::ALL {
        let text = expected.as_str();
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\ngroup = \"{text}\"\n"
        ));
        assert_eq!(load(&fixture.paths).view.group, expected, "{text}");
        assert_eq!(GroupBy::parse(text), Some(expected));
    }
}

#[test]
fn an_unknown_group_reads_as_none_and_touches_no_other_field() {
    let fixture = Fixture::new();
    // "hidden" is a pinned section, never a grouping (plan 0062, question
    // 21), and "all" is only a section under Recent.
    for bad in ["\"all\"", "\"hidden\"", "\"Tag\"", "true", "1"] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nsort = \"playtime\"\ngroup = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert_eq!(library.view.group, GroupBy::None, "{bad}");
        assert_eq!(library.view.sort, SortKey::Playtime, "{bad}");
    }
}

#[test]
fn set_group_round_trips_and_skips_no_ops() {
    let fixture = Fixture::new();
    // The default on a missing file writes nothing.
    assert!(!set_group(&fixture.paths, GroupBy::None).unwrap());
    assert!(!fixture.paths.library_file().exists());

    for group in GroupBy::ALL
        .into_iter()
        .filter(|group| *group != GroupBy::None)
    {
        assert!(set_group(&fixture.paths, group).unwrap());
        assert_eq!(load(&fixture.paths).view.group, group);
        assert!(
            fixture
                .read()
                .contains(&format!("group = \"{}\"", group.as_str()))
        );
        assert!(!set_group(&fixture.paths, group).unwrap());
    }

    assert!(set_group(&fixture.paths, GroupBy::None).unwrap());
    assert_eq!(load(&fixture.paths).view.group, GroupBy::None);
    assert!(!set_group(&fixture.paths, GroupBy::None).unwrap());

    // A bad value is replaced by the default when that is what is saved.
    fixture.write("schema_version = 1\n\n[view]\ngroup = \"genre\"\n");
    assert!(set_group(&fixture.paths, GroupBy::None).unwrap());
    assert!(fixture.read().contains("group = \"none\""));
}

#[test]
fn a_group_write_changes_only_that_line() {
    let fixture = Fixture::new();
    let before = "# my library\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\nlayout = \"list\" # rows\nfuture_view = \"kept\"\n\n[environments.hades]\n# my favorite\nfavorite = true\n";
    fixture.write(before);
    assert!(set_group(&fixture.paths, GroupBy::Tag).unwrap());
    let after = fixture.read();
    let without: String = after
        .lines()
        .filter(|line| !line.starts_with("group ="))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(without, before, "{after}");
    assert!(after.contains("group = \"tag\""), "{after}");

    // A no-op leaves the bytes alone.
    assert!(!set_group(&fixture.paths, GroupBy::Tag).unwrap());
    assert_eq!(fixture.read(), after);
}

#[test]
fn a_group_write_is_refused_on_a_broken_file() {
    let fixture = Fixture::new();
    fixture.write("[view\ngroup = \"tag\"\n");
    assert!(set_group(&fixture.paths, GroupBy::None).is_err());
    assert!(set_group(&fixture.paths, GroupBy::Tag).is_err());
    assert_eq!(fixture.read(), "[view\ngroup = \"tag\"\n");
}

#[test]
fn zoom_and_poster_only_edits_leave_the_other_view_keys_alone() {
    let fixture = Fixture::new();
    assert!(set_order(&fixture.paths, SortKey::Playtime, true).unwrap());
    assert!(set_favorites_first(&fixture.paths, true).unwrap());
    assert!(set_zoom(&fixture.paths, 70).unwrap());
    assert!(set_poster_only(&fixture.paths, true).unwrap());
    assert_eq!(
        load(&fixture.paths).view,
        View {
            sort: SortKey::Playtime,
            descending: true,
            favorites_first: true,
            zoom: 70,
            poster_only: true,
            random: RandomPool::Launchable,
            layout: ViewLayout::Grid,
            group: GroupBy::None,
            coverflow_fullscreen: false,
            advanced_settings: false,
            list_columns: BTreeMap::new(),
        }
    );
}

#[test]
fn zoom_and_poster_only_edits_are_refused_on_a_broken_file() {
    let fixture = Fixture::new();
    let original = "schema_version = 1\n[view]\nzoom = 120\nthis is broken\n";
    fixture.write(original);
    assert!(set_zoom(&fixture.paths, 130).is_err());
    assert!(set_poster_only(&fixture.paths, true).is_err());
    assert_eq!(fixture.read(), original);
}

fn custom_appearance() -> Appearance {
    Appearance {
        follow_system: false,
        dark: "dracula".to_owned(),
        light: "custom:mine".to_owned(),
        theme: "cellar".to_owned(),
        improve_readability: true,
        motion: Motion::Reduced,
        interface_size: 150,
        font: Some("Atkinson Hyperlegible".to_owned()),
        language: Some("en-x-pirate".to_owned()),
    }
}

#[test]
fn a_library_without_appearance_reads_as_the_defaults() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).appearance, Appearance::default());
    fixture.write("schema_version = 1\n[view]\nsort = \"added\"\n");
    assert_eq!(load(&fixture.paths).appearance, Appearance::default());
    assert_eq!(
        Appearance::default(),
        Appearance {
            follow_system: true,
            dark: "midnight".to_owned(),
            light: "daylight".to_owned(),
            theme: "midnight".to_owned(),
            improve_readability: false,
            motion: Motion::System,
            interface_size: 100,
            font: None,
            language: None,
        }
    );
}

#[test]
fn appearance_reads_every_field_and_tolerates_unknown_keys() {
    let fixture = Fixture::new();
    fixture.write(
        r#"schema_version = 1

[appearance]
follow_system = false
dark = "dracula"
light = "custom:mine"
theme = "cellar"
improve_readability = true
motion = "reduced"
interface_size = 150
font = "Atkinson Hyperlegible"
language = "en-x-pirate"
future_key = "ignored"
"#,
    );
    let library = load(&fixture.paths);
    assert_eq!(library.appearance, custom_appearance());
    assert_eq!(library.problem, None);
}

#[test]
fn bad_appearance_values_fall_back_per_field() {
    let fixture = Fixture::new();
    fixture.write(
        "schema_version = 1\n[appearance]\nfollow_system = \"yes\"\ndark = 3\nlight = \"cellar-light\"\ntheme = [\"x\"]\nimprove_readability = true\n",
    );
    assert_eq!(
        load(&fixture.paths).appearance,
        Appearance {
            light: "cellar-light".to_owned(),
            improve_readability: true,
            ..Appearance::default()
        }
    );

    // A table that isn't one reads as the defaults.
    fixture.write("schema_version = 1\nappearance = 4\n");
    assert_eq!(load(&fixture.paths).appearance, Appearance::default());
}

#[test]
fn set_appearance_round_trips_and_keeps_comments_and_other_keys() {
    let fixture = Fixture::new();
    fixture.write(
        "# mine\nschema_version = 1\nfuture_top = 1\n\n[view]\nzoom = 120\n\n[appearance]\n# which theme\ntheme = \"midnight\" # trailing\nfuture = \"kept\"\n",
    );

    assert!(set_appearance(&fixture.paths, &custom_appearance()).unwrap());
    assert_eq!(load(&fixture.paths).appearance, custom_appearance());
    let text = fixture.read();
    assert!(
        text.starts_with("# mine\nschema_version = 1\nfuture_top = 1\n"),
        "{text}"
    );
    assert!(text.contains("zoom = 120"), "{text}");
    assert!(
        text.contains("# which theme\ntheme = \"cellar\" # trailing"),
        "{text}"
    );
    assert!(text.contains("future = \"kept\""), "{text}");

    // Back to the defaults writes them over the saved values.
    assert!(set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert_eq!(load(&fixture.paths).appearance, Appearance::default());
}

#[test]
fn set_appearance_writes_only_the_fields_that_changed() {
    let fixture = Fixture::new();
    let appearance = Appearance {
        improve_readability: true,
        ..Appearance::default()
    };
    assert!(set_appearance(&fixture.paths, &appearance).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[appearance]\nimprove_readability = true\n"
    );
}

#[test]
fn a_no_op_set_appearance_does_not_rewrite_the_file() {
    let fixture = Fixture::new();
    fixture.write(
        "# keep\nschema_version = 1\n\n[appearance]\ntheme   =   \"cellar\"\nfollow_system = true\n",
    );
    let path = fixture.paths.library_file();
    let before = fs::metadata(&path).unwrap().ino();
    let bytes = fs::read(&path).unwrap();

    // Defaults for the fields the file leaves out count as already set.
    let same = Appearance {
        theme: "cellar".to_owned(),
        ..Appearance::default()
    };
    assert!(!set_appearance(&fixture.paths, &same).unwrap());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::metadata(&path).unwrap().ino(), before);

    let missing = Fixture::new();
    assert!(!set_appearance(&missing.paths, &Appearance::default()).unwrap());
    assert!(!missing.paths.library_file().exists());
}

#[test]
fn motion_reads_each_value_and_unknown_ones_as_system() {
    let fixture = Fixture::new();
    for motion in Motion::ALL {
        fixture.write(&format!(
            "schema_version = 1\n[appearance]\nmotion = \"{}\"\n",
            motion.as_str()
        ));
        assert_eq!(load(&fixture.paths).appearance.motion, motion);
    }
    for bad in ["\"slow\"", "\"Reduced\"", "true", "2"] {
        fixture.write(&format!(
            "schema_version = 1\n[appearance]\nmotion = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.appearance.motion, Motion::System, "{bad}");
        assert_eq!(library.problem, None);
    }
}

#[test]
fn set_appearance_writes_motion_only_when_it_changes() {
    let fixture = Fixture::new();
    let reduced = Appearance {
        motion: Motion::Reduced,
        ..Appearance::default()
    };
    assert!(set_appearance(&fixture.paths, &reduced).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[appearance]\nmotion = \"reduced\"\n"
    );
    assert!(!set_appearance(&fixture.paths, &reduced).unwrap());
    assert!(set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert!(fixture.read().contains("motion = \"system\""));
}

#[test]
fn an_unknown_motion_is_not_rewritten() {
    let fixture = Fixture::new();
    for bad in ["\"slow\"", "3"] {
        let text = format!("schema_version = 1\n\n[appearance]\nmotion = {bad}\n");
        fixture.write(&text);
        // It reads as system, so saving system leaves it be.
        assert!(!set_appearance(&fixture.paths, &Appearance::default()).unwrap());
        assert_eq!(fixture.read(), text);
        let full = Appearance {
            motion: Motion::Full,
            ..Appearance::default()
        };
        assert!(set_appearance(&fixture.paths, &full).unwrap());
        assert!(fixture.read().contains("motion = \"full\""));
    }
}

#[test]
fn interface_size_reads_whole_numbers_and_clamps_out_of_range() {
    let fixture = Fixture::new();
    for (value, read) in [
        ("100", 100),
        ("125", 125),
        // Not a dropdown step, but in range, so it's used as is.
        ("130", 130),
        ("200", 200),
        ("250", 200),
        ("50", 100),
        ("-3", 100),
        ("\"150\"", 100),
        ("1.5", 100),
        ("true", 100),
    ] {
        fixture.write(&format!(
            "schema_version = 1\n[appearance]\ninterface_size = {value}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.appearance.interface_size, read, "{value}");
        assert_eq!(library.problem, None);
    }
}

#[test]
fn set_appearance_writes_interface_size_only_when_it_changes() {
    let fixture = Fixture::new();
    let bigger = Appearance {
        interface_size: 125,
        ..Appearance::default()
    };
    assert!(set_appearance(&fixture.paths, &bigger).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[appearance]\ninterface_size = 125\n"
    );
    assert!(!set_appearance(&fixture.paths, &bigger).unwrap());
    assert!(set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert!(fixture.read().contains("interface_size = 100"));

    // A hand edit that reads as what's saved stays as typed.
    for text in [
        "schema_version = 1\n\n[appearance]\ninterface_size = 400\n",
        "schema_version = 1\n\n[appearance]\ninterface_size = \"big\"\n",
    ] {
        fixture.write(text);
        let read = load(&fixture.paths).appearance;
        assert!(!set_appearance(&fixture.paths, &read).unwrap());
        assert_eq!(fixture.read(), text);
    }
    // Out of range from a caller clamps, so the file never holds what the
    // reader would change.
    let huge = Appearance {
        interface_size: 900,
        ..Appearance::default()
    };
    assert!(set_appearance(&fixture.paths, &huge).unwrap());
    assert!(fixture.read().contains("interface_size = 200"));
}

#[test]
fn font_reads_a_family_name_and_anything_else_as_built_in() {
    let fixture = Fixture::new();
    for (value, read) in [
        ("\"Atkinson Hyperlegible\"", Some("Atkinson Hyperlegible")),
        ("\"Not Installed Anywhere\"", Some("Not Installed Anywhere")),
        ("\"\"", None),
        ("\"  \"", None),
        ("3", None),
        ("[\"Inter\"]", None),
    ] {
        fixture.write(&format!(
            "schema_version = 1\n[appearance]\nfont = {value}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.appearance.font.as_deref(), read, "{value}");
        assert_eq!(library.problem, None);
    }
}

#[test]
fn set_appearance_writes_a_font_and_removes_it_for_the_built_in_one() {
    let fixture = Fixture::new();
    let inter = Appearance {
        font: Some("Inter".to_owned()),
        ..Appearance::default()
    };
    assert!(set_appearance(&fixture.paths, &inter).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[appearance]\nfont = \"Inter\"\n"
    );
    assert!(!set_appearance(&fixture.paths, &inter).unwrap());
    assert!(set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert_eq!(fixture.read(), "schema_version = 1\n\n[appearance]\n");

    // A value that isn't a name reads as the built-in font, so saving that
    // leaves it be.
    let text = "schema_version = 1\n\n[appearance]\nfont = 3\n";
    fixture.write(text);
    assert!(!set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert_eq!(fixture.read(), text);
    assert!(set_appearance(&fixture.paths, &inter).unwrap());
    assert!(fixture.read().contains("font = \"Inter\""));
}

#[test]
fn language_reads_a_tag_as_written_and_anything_else_as_unset() {
    let fixture = Fixture::new();
    for (value, read) in [
        ("\"en-x-pirate\"", Some("en-x-pirate")),
        // Which tags mean something is each front end's business.
        ("\"de\"", Some("de")),
        ("\"not a tag\"", Some("not a tag")),
        ("\"\"", None),
        ("\"  \"", None),
        ("3", None),
        ("[\"en-US\"]", None),
    ] {
        fixture.write(&format!(
            "schema_version = 1\n[appearance]\nlanguage = {value}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.appearance.language.as_deref(), read, "{value}");
        assert_eq!(library.problem, None);
    }
}

#[test]
fn an_older_library_without_a_language_follows_the_system() {
    let fixture = Fixture::new();
    let text =
        "# from 1.12\nschema_version = 1\n\n[appearance]\ntheme = \"cellar\"\nfont = \"Inter\"\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    let library = load(&fixture.paths);
    assert_eq!(library.appearance.language, None);
    assert!(!set_language(&fixture.paths, None).unwrap());
    assert!(!set_appearance(&fixture.paths, &library.appearance).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
}

#[test]
fn set_language_writes_only_the_language_and_removes_it_to_follow_the_system() {
    let fixture = Fixture::new();
    let text = "# mine\nschema_version = 1\n\n[view]\nzoom = 120\n\n[appearance]\n# which theme\ntheme   =   \"cellar\" # trailing\nfont = \"Inter\"\nfuture = \"kept\"\n";
    fixture.write(text);
    assert!(set_language(&fixture.paths, Some("en-x-pirate")).unwrap());
    assert_eq!(
        fixture.read(),
        format!("{text}language = \"en-x-pirate\"\n")
    );
    assert_eq!(
        load(&fixture.paths).appearance.language.as_deref(),
        Some("en-x-pirate")
    );

    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    assert!(!set_language(&fixture.paths, Some("en-x-pirate")).unwrap());
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    assert!(set_language(&fixture.paths, None).unwrap());
    assert_eq!(fixture.read(), text);

    let missing = Fixture::new();
    assert!(!set_language(&missing.paths, None).unwrap());
    assert!(!missing.paths.library_file().exists());
    assert!(set_language(&missing.paths, Some("en-US")).unwrap());
    assert_eq!(
        missing.read(),
        "schema_version = 1\n\n[appearance]\nlanguage = \"en-US\"\n"
    );
}

#[test]
fn a_blank_language_removes_the_key_once() {
    let fixture = Fixture::new();
    let text = "schema_version = 1\n\n[appearance]\nfont = \"Inter\"\n";
    fixture.write(&format!("{text}language = \"en-x-pirate\"\n"));
    assert!(set_language(&fixture.paths, Some("  ")).unwrap());
    assert_eq!(fixture.read(), text);
    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    for blank in ["", " ", "\t"] {
        assert!(
            !set_language(&fixture.paths, Some(blank)).unwrap(),
            "{blank:?}"
        );
    }
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
}

#[test]
fn a_language_that_is_not_a_name_stays_until_one_is_picked() {
    let fixture = Fixture::new();
    let text = "schema_version = 1\n\n[appearance]\nlanguage = 3\n";
    fixture.write(text);
    assert!(!set_language(&fixture.paths, None).unwrap());
    assert!(!set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert_eq!(fixture.read(), text);
    assert!(set_language(&fixture.paths, Some("en-x-pirate")).unwrap());
    assert!(fixture.read().contains("language = \"en-x-pirate\""));
}

#[test]
fn set_appearance_saves_the_language_and_keeps_one_it_was_given() {
    let fixture = Fixture::new();
    let pirate = Appearance {
        language: Some("en-x-pirate".to_owned()),
        ..Appearance::default()
    };
    assert!(set_appearance(&fixture.paths, &pirate).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[appearance]\nlanguage = \"en-x-pirate\"\n"
    );

    // A save of other fields, from an appearance read with the language,
    // leaves it as it is.
    let mut saved = load(&fixture.paths).appearance;
    saved.font = Some("Inter".to_owned());
    assert!(set_appearance(&fixture.paths, &saved).unwrap());
    let text = fixture.read();
    assert!(text.contains("language = \"en-x-pirate\""), "{text}");

    assert!(set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    assert_eq!(fixture.read(), "schema_version = 1\n\n[appearance]\n");
}

#[test]
fn set_appearance_replaces_a_bad_value_even_with_the_default() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n[appearance]\nfollow_system = \"yes\"\ndark = 3\n");
    assert!(set_appearance(&fixture.paths, &Appearance::default()).unwrap());
    let text = fixture.read();
    assert!(text.contains("follow_system = true"), "{text}");
    assert!(text.contains("dark = \"midnight\""), "{text}");
}

#[test]
fn set_appearance_is_refused_on_a_broken_or_newer_file() {
    let fixture = Fixture::new();
    for original in [
        "schema_version = 1\n[appearance]\nthis is broken\n",
        "schema_version = 2\n[appearance]\ntheme = \"cellar\"\n",
    ] {
        fixture.write(original);
        assert!(set_appearance(&fixture.paths, &custom_appearance()).is_err());
        assert_eq!(fixture.read(), original);
    }
}

#[test]
fn edits_write_through_a_symlinked_library_file() {
    use crate::files::link_check::{Dangling, NewFile, Writer};
    let root = tempfile::tempdir().unwrap();
    let paths =
        Paths::from_lookup(|key| (key == "HOME").then(|| OsString::from(root.path()))).unwrap();
    let seed = "schema_version = 1\n";
    Writer {
        link: &paths.library_file(),
        seed,
        write: &mut || set_poster_only(&paths, true).map(|_| ()),
        no_op: Some((seed, &mut || {
            set_favorite(&paths, "hades", false).map(|_| ())
        })),
        dangling: Dangling::Refused,
        new_file: NewFile::Default,
    }
    .check();
}

#[test]
fn desktop_reads_its_defaults_without_a_table() {
    let fixture = Fixture::new();
    assert_eq!(
        load(&fixture.paths).desktop,
        Desktop {
            tray: true,
            close: CloseWindow::Quit,
            on_start: OnStart::Keep,
            on_stop: OnStop::Restore,
        }
    );
    fixture.write("schema_version = 1\n[desktop]\n");
    assert_eq!(load(&fixture.paths).desktop, Desktop::default());
}

#[test]
fn desktop_reads_each_value_and_bad_ones_as_the_default() {
    let fixture = Fixture::new();
    for close in CloseWindow::ALL {
        fixture.write(&format!(
            "schema_version = 1\n[desktop]\ntray = false\nclose = \"{}\"\n",
            close.as_str()
        ));
        let desktop = load(&fixture.paths).desktop;
        assert_eq!((desktop.tray, desktop.close), (false, close));
    }
    for (tray, close) in [("\"no\"", "\"hide\""), ("0", "\"Tray\""), ("[]", "true")] {
        fixture.write(&format!(
            "schema_version = 1\n[desktop]\ntray = {tray}\nclose = {close}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.desktop, Desktop::default(), "{tray} {close}");
        assert_eq!(library.problem, None);
    }
    fixture.write("schema_version = 1\ndesktop = 4\n");
    assert_eq!(load(&fixture.paths).desktop, Desktop::default());
}

#[test]
fn set_desktop_writes_only_the_fields_that_change() {
    let fixture = Fixture::new();
    // The defaults on a missing file are already what it reads as.
    assert!(!set_desktop(&fixture.paths, &Desktop::default()).unwrap());
    assert!(!fixture.paths.library_file().exists());

    let tray_off = Desktop {
        tray: false,
        ..Desktop::default()
    };
    assert!(set_desktop(&fixture.paths, &tray_off).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[desktop]\ntray = false\n"
    );
    assert!(!set_desktop(&fixture.paths, &tray_off).unwrap());

    let keep = Desktop {
        tray: true,
        close: CloseWindow::Tray,
        ..Desktop::default()
    };
    assert!(set_desktop(&fixture.paths, &keep).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[desktop]\ntray = true\nclose = \"tray\"\n"
    );
    assert_eq!(load(&fixture.paths).desktop, keep);
}

#[test]
fn a_no_op_desktop_edit_leaves_the_file_alone() {
    let fixture = Fixture::new();
    let text = "# mine\nschema_version = 1\n\n[desktop]\n# by hand\nclose   =   \"tray\"\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let before = fs::metadata(&path).unwrap().ino();
    let read = load(&fixture.paths).desktop;
    assert!(!set_desktop(&fixture.paths, &read).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), before);

    // A change keeps the comments and the other field as written.
    let quit = Desktop {
        close: CloseWindow::Quit,
        ..read
    };
    assert!(set_desktop(&fixture.paths, &quit).unwrap());
    assert_eq!(
        fixture.read(),
        "# mine\nschema_version = 1\n\n[desktop]\n# by hand\nclose   =   \"quit\"\n"
    );
}

#[test]
fn an_unknown_desktop_value_is_not_rewritten() {
    let fixture = Fixture::new();
    for text in [
        "schema_version = 1\n\n[desktop]\ntray = \"yes\"\nclose = \"minimize\"\n",
        "schema_version = 1\n\n[desktop]\nclose = 3\n",
    ] {
        fixture.write(text);
        // It reads as the default, so saving the default leaves it be.
        assert!(!set_desktop(&fixture.paths, &Desktop::default()).unwrap());
        assert_eq!(fixture.read(), text);
        let keep = Desktop {
            close: CloseWindow::Tray,
            ..Desktop::default()
        };
        assert!(set_desktop(&fixture.paths, &keep).unwrap());
        assert!(fixture.read().contains("close = \"tray\""));
    }
}

#[test]
fn on_start_reads_each_value_and_bad_ones_as_keep() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).desktop.on_start, OnStart::Keep);
    for on_start in OnStart::ALL {
        fixture.write(&format!(
            "schema_version = 1\n[desktop]\non_start = \"{}\"\n",
            on_start.as_str()
        ));
        assert_eq!(load(&fixture.paths).desktop.on_start, on_start);
    }
    for value in ["\"minimize\"", "\"Hide\"", "true", "1", "[]"] {
        fixture.write(&format!(
            "schema_version = 1\n[desktop]\non_start = {value}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.desktop.on_start, OnStart::Keep, "{value}");
        assert_eq!(library.problem, None);
    }
}

#[test]
fn set_desktop_writes_on_start_only_when_it_changes() {
    let fixture = Fixture::new();
    let hide = Desktop {
        on_start: OnStart::Hide,
        ..Desktop::default()
    };
    assert!(set_desktop(&fixture.paths, &hide).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[desktop]\non_start = \"hide\"\n"
    );
    assert!(!set_desktop(&fixture.paths, &hide).unwrap());
    assert_eq!(load(&fixture.paths).desktop, hide);
    assert!(set_desktop(&fixture.paths, &Desktop::default()).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[desktop]\non_start = \"keep\"\n"
    );
}

#[test]
fn an_unknown_on_start_is_not_rewritten_by_reads_or_no_op_edits() {
    let fixture = Fixture::new();
    let text = "# mine\nschema_version = 1\n\n[desktop]\n# by hand\non_start   =   \"minimize\"\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let before = fs::metadata(&path).unwrap().ino();
    let read = load(&fixture.paths).desktop;
    assert_eq!(read.on_start, OnStart::Keep);
    assert!(!set_desktop(&fixture.paths, &read).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), before);

    let hide = Desktop {
        on_start: OnStart::Hide,
        ..read
    };
    assert!(set_desktop(&fixture.paths, &hide).unwrap());
    assert_eq!(
        fixture.read(),
        "# mine\nschema_version = 1\n\n[desktop]\n# by hand\non_start   =   \"hide\"\n"
    );
}

#[test]
fn on_stop_reads_each_value_and_bad_ones_as_restore() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).desktop.on_stop, OnStop::Restore);
    for on_stop in OnStop::ALL {
        fixture.write(&format!(
            "schema_version = 1\n[desktop]\non_stop = \"{}\"\n",
            on_stop.as_str()
        ));
        assert_eq!(load(&fixture.paths).desktop.on_stop, on_stop);
    }
    for value in ["\"hide\"", "\"Show\"", "true", "1", "[]"] {
        fixture.write(&format!(
            "schema_version = 1\n[desktop]\non_stop = {value}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.desktop.on_stop, OnStop::Restore, "{value}");
        assert_eq!(library.problem, None);
    }
}

#[test]
fn set_desktop_writes_on_stop_only_when_it_changes() {
    let fixture = Fixture::new();
    let show = Desktop {
        on_stop: OnStop::Show,
        ..Desktop::default()
    };
    assert!(set_desktop(&fixture.paths, &show).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[desktop]\non_stop = \"show\"\n"
    );
    assert!(!set_desktop(&fixture.paths, &show).unwrap());
    assert_eq!(load(&fixture.paths).desktop, show);
    assert!(set_desktop(&fixture.paths, &Desktop::default()).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[desktop]\non_stop = \"restore\"\n"
    );
}

#[test]
fn an_unknown_on_stop_is_not_rewritten_by_reads_or_no_op_edits() {
    let fixture = Fixture::new();
    let text = "# mine\nschema_version = 1\n\n[desktop]\n# by hand\non_stop   =   \"hide\"\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let before = fs::metadata(&path).unwrap().ino();
    let read = load(&fixture.paths).desktop;
    assert_eq!(read.on_stop, OnStop::Restore);
    assert!(!set_desktop(&fixture.paths, &read).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), before);

    let show = Desktop {
        on_stop: OnStop::Show,
        ..read
    };
    assert!(set_desktop(&fixture.paths, &show).unwrap());
    assert_eq!(
        fixture.read(),
        "# mine\nschema_version = 1\n\n[desktop]\n# by hand\non_stop   =   \"show\"\n"
    );
}

#[test]
fn coverflow_layout_reads_writes_and_skips_no_ops() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n\n[view]\nlayout = \"coverflow\"\n");
    assert_eq!(load(&fixture.paths).view.layout, ViewLayout::Coverflow);
    assert_eq!(ViewLayout::Coverflow.as_str(), "coverflow");
    assert_eq!(ViewLayout::parse("coverflow"), Some(ViewLayout::Coverflow));
    assert!(!set_layout(&fixture.paths, ViewLayout::Coverflow).unwrap());

    let fresh = Fixture::new();
    assert!(set_layout(&fresh.paths, ViewLayout::Coverflow).unwrap());
    assert_eq!(
        fresh.read(),
        "schema_version = 1\n\n[view]\nlayout = \"coverflow\"\n"
    );
    assert_eq!(load(&fresh.paths).view.layout, ViewLayout::Coverflow);
    assert!(set_layout(&fresh.paths, ViewLayout::Grid).unwrap());
    assert_eq!(load(&fresh.paths).view.layout, ViewLayout::Grid);
}

#[test]
fn a_layout_this_wineo_doesnt_know_reads_as_grid_and_a_read_leaves_the_file_alone() {
    let fixture = Fixture::new();
    for newer in ["\"carousel\"", "\"Coverflow\"", "\"coverflow \""] {
        let text = format!("schema_version = 1\n\n[view]\nlayout = {newer}\n");
        fixture.write(&text);
        assert_eq!(
            load(&fixture.paths).view.layout,
            ViewLayout::Grid,
            "{newer}"
        );
        assert_eq!(fixture.read(), text);
        // Picking a layout replaces it, as for any bad value.
        assert!(set_layout(&fixture.paths, ViewLayout::Coverflow).unwrap());
        assert_eq!(load(&fixture.paths).view.layout, ViewLayout::Coverflow);
    }
}

#[test]
fn coverflow_fullscreen_defaults_off_and_bad_values_read_as_off() {
    let fixture = Fixture::new();
    assert!(!load(&fixture.paths).view.coverflow_fullscreen);
    fixture.write("schema_version = 1\n\n[view]\nsort = \"added\"\n");
    assert!(!load(&fixture.paths).view.coverflow_fullscreen);
    fixture.write("schema_version = 1\n\n[view]\ncoverflow_fullscreen = true\n");
    assert!(load(&fixture.paths).view.coverflow_fullscreen);
    for bad in ["\"yes\"", "1", "[]"] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\ncoverflow_fullscreen = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert!(!library.view.coverflow_fullscreen, "{bad}");
    }
}

#[test]
fn set_coverflow_fullscreen_writes_one_line_and_skips_no_ops() {
    let fixture = Fixture::new();
    assert!(!set_coverflow_fullscreen(&fixture.paths, false).unwrap());
    assert!(!fixture.paths.library_file().exists());

    let before = "# mine\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\n";
    fixture.write(before);
    assert!(set_coverflow_fullscreen(&fixture.paths, true).unwrap());
    let after = fixture.read();
    assert_eq!(after, format!("{before}coverflow_fullscreen = true\n"));
    assert!(load(&fixture.paths).view.coverflow_fullscreen);

    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    assert!(!set_coverflow_fullscreen(&fixture.paths, true).unwrap());
    assert_eq!(fixture.read(), after);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    assert!(set_coverflow_fullscreen(&fixture.paths, false).unwrap());
    assert!(!load(&fixture.paths).view.coverflow_fullscreen);
}

#[test]
fn details_are_unanswered_until_a_true_or_false() {
    let fixture = Fixture::new();
    assert_eq!(load(&fixture.paths).details, Details::default());
    assert_eq!(Details::default().lookup, None);
    for (text, lookup, strip_done) in [
        ("[details]\n", None, false),
        ("[details]\nlookup = true\n", Some(true), false),
        (
            "[details]\nlookup = false\nstrip_done = true\n",
            Some(false),
            true,
        ),
        // One damaged value costs only itself.
        (
            "[details]\nlookup = \"true\"\nstrip_done = true\n",
            None,
            true,
        ),
        (
            "[details]\nlookup = true\nstrip_done = 1\n",
            Some(true),
            false,
        ),
        ("[details]\nlookup = 1\n", None, false),
        ("details = true\n", None, false),
    ] {
        fixture.write(&format!("schema_version = 1\n{text}"));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{text}");
        assert_eq!(library.details, Details { lookup, strip_done }, "{text}");
    }
}

#[test]
fn a_yes_in_settings_counts_the_strip_as_done() {
    let fixture = Fixture::new();
    assert!(set_details_lookup_quietly(&fixture.paths, false).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[details]\nlookup = false\n"
    );
    assert!(!set_details_lookup_quietly(&fixture.paths, false).unwrap());
    assert!(set_details_lookup_quietly(&fixture.paths, true).unwrap());
    let on = "schema_version = 1\n\n[details]\nlookup = true\nstrip_done = true\n";
    assert_eq!(fixture.read(), on);
    assert!(!set_details_lookup_quietly(&fixture.paths, true).unwrap());
    // Off leaves the strip alone.
    assert!(set_details_lookup_quietly(&fixture.paths, false).unwrap());
    assert!(load(&fixture.paths).details.strip_done);
}

#[test]
fn set_details_writes_one_field_and_skips_no_ops() {
    let fixture = Fixture::new();
    assert!(!set_details_strip_done(&fixture.paths, false).unwrap());
    assert!(!fixture.paths.library_file().exists());
    // A no is an answer, so unlike an off switch it's written.
    assert!(set_details_lookup(&fixture.paths, false).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[details]\nlookup = false\n"
    );

    let before = "# mine\nschema_version = 1\n\n[details]\n# asked by hand\nlookup   =   \"maybe\" # hm\nnewer = 3\n";
    fixture.write(before);
    assert!(set_details_lookup(&fixture.paths, true).unwrap());
    let answered = before.replace("\"maybe\"", "true");
    assert_eq!(fixture.read(), answered);
    assert!(set_details_strip_done(&fixture.paths, true).unwrap());
    let after = format!("{answered}strip_done = true\n");
    assert_eq!(fixture.read(), after);
    assert_eq!(
        load(&fixture.paths).details,
        Details {
            lookup: Some(true),
            strip_done: true,
        }
    );

    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    assert!(!set_details_lookup(&fixture.paths, true).unwrap());
    assert!(!set_details_strip_done(&fixture.paths, true).unwrap());
    assert_eq!(fixture.read(), after);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
}

#[test]
fn advanced_settings_defaults_off_and_bad_values_read_as_off() {
    let fixture = Fixture::new();
    assert!(!load(&fixture.paths).view.advanced_settings);
    fixture.write("schema_version = 1\n\n[view]\nsort = \"added\"\n");
    assert!(!load(&fixture.paths).view.advanced_settings);
    fixture.write("schema_version = 1\n\n[view]\nadvanced_settings = true\n");
    assert!(load(&fixture.paths).view.advanced_settings);
    for bad in ["\"yes\"", "1", "[]"] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nadvanced_settings = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert!(!library.view.advanced_settings, "{bad}");
    }
}

#[test]
fn set_advanced_settings_writes_one_line_and_skips_no_ops() {
    let fixture = Fixture::new();
    assert!(!set_advanced_settings(&fixture.paths, false).unwrap());
    assert!(!fixture.paths.library_file().exists());

    let before = "# mine\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\n";
    fixture.write(before);
    assert!(set_advanced_settings(&fixture.paths, true).unwrap());
    let after = fixture.read();
    assert_eq!(after, format!("{before}advanced_settings = true\n"));
    assert!(load(&fixture.paths).view.advanced_settings);

    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    assert!(!set_advanced_settings(&fixture.paths, true).unwrap());
    assert_eq!(fixture.read(), after);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    assert!(set_advanced_settings(&fixture.paths, false).unwrap());
    assert!(!load(&fixture.paths).view.advanced_settings);
}

#[test]
fn set_advanced_settings_keeps_comments_when_it_flips_an_existing_key() {
    let fixture = Fixture::new();
    let before = "# top\nschema_version = 1\n\n[view]\n# shown in Settings\nadvanced_settings = false # was off\n\n# the rest\n[appearance]\ndark = \"cellar\"\n";
    fixture.write(before);
    assert!(set_advanced_settings(&fixture.paths, true).unwrap());
    assert_eq!(
        fixture.read(),
        before.replace("advanced_settings = false", "advanced_settings = true")
    );
}

#[test]
fn input_reads_its_defaults_without_a_table() {
    let fixture = Fixture::new();
    let input = load(&fixture.paths).input;
    assert_eq!(input, Input::default());
    assert!(input.controller);
    assert!(input.buttons.is_empty());
    fixture.write("schema_version = 1\n[input]\n");
    assert_eq!(load(&fixture.paths).input, Input::default());
    fixture.write("schema_version = 1\ninput = 4\n");
    assert_eq!(load(&fixture.paths).input, Input::default());
}

#[test]
fn the_default_buttons_are_the_documented_map() {
    let bindings = Input::default().bindings();
    let expected = [
        (PadAction::Confirm, PadButton::A),
        (PadAction::Back, PadButton::B),
        (PadAction::Favorite, PadButton::Y),
        (PadAction::Mark, PadButton::X),
        (PadAction::PageLeft, PadButton::Lb),
        (PadAction::PageRight, PadButton::Rb),
        (PadAction::First, PadButton::Lt),
        (PadAction::Last, PadButton::Rt),
        (PadAction::Layout, PadButton::View),
        (PadAction::Fullscreen, PadButton::Start),
        (PadAction::Random, PadButton::Ls),
        (PadAction::Panel, PadButton::Rs),
    ];
    assert_eq!(expected.len(), PadAction::ALL.len());
    for (action, button) in expected {
        assert_eq!(bindings.button(action), Some(button), "{action:?}");
        assert_eq!(bindings.action(button), Some(action), "{button:?}");
    }
    assert!(Input::default().conflicts().is_empty());
}

#[test]
fn the_stored_names_parse_back_to_what_they_name() {
    for action in PadAction::ALL {
        assert_eq!(PadAction::parse(action.as_str()), Some(action));
    }
    for button in PadButton::ALL {
        assert_eq!(PadButton::parse(button.as_str()), Some(button));
    }
    let actions: Vec<&str> = PadAction::ALL.map(PadAction::as_str).to_vec();
    assert_eq!(
        actions,
        [
            "confirm",
            "back",
            "favorite",
            "mark",
            "page_left",
            "page_right",
            "first",
            "last",
            "layout",
            "fullscreen",
            "random",
            "panel"
        ]
    );
    let buttons: Vec<&str> = PadButton::ALL.map(PadButton::as_str).to_vec();
    assert_eq!(
        buttons,
        [
            "a", "b", "x", "y", "lb", "rb", "lt", "rt", "view", "start", "ls", "rs"
        ]
    );
    assert_eq!(PadAction::parse("Confirm"), None);
    assert_eq!(PadButton::parse("A"), None);
}

#[test]
fn input_reads_the_switch_and_each_remap() {
    let fixture = Fixture::new();
    fixture.write(
        "schema_version = 1\n[input]\ncontroller = false\n[input.buttons]\nfavorite = \"rb\"\nmark = \"rs\"\n",
    );
    let input = load(&fixture.paths).input;
    assert!(!input.controller);
    assert_eq!(
        input.buttons,
        BTreeMap::from([
            (PadAction::Favorite, PadButton::Rb),
            (PadAction::Mark, PadButton::Rs),
        ])
    );
    let bindings = input.bindings();
    assert_eq!(bindings.button(PadAction::Favorite), Some(PadButton::Rb));
    assert_eq!(bindings.button(PadAction::Mark), Some(PadButton::Rs));
    // page_right wanted rb, which favorite took first.
    assert_eq!(bindings.button(PadAction::PageRight), None);
}

#[test]
fn a_bad_remap_costs_only_that_key() {
    let fixture = Fixture::new();
    // Each bad key sits beside a good one that must survive.
    for bad in [
        "mark = \"z\"",
        "mark = \"A\"",
        "mark = 3",
        "mark = [\"a\"]",
        "jump = \"a\"",
        "Mark = \"a\"",
    ] {
        fixture.write(&format!(
            "schema_version = 1\n[input]\ncontroller = false\n[input.buttons]\nfavorite = \"rs\"\n{bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert!(!library.input.controller, "{bad}");
        assert_eq!(
            library.input.buttons,
            BTreeMap::from([(PadAction::Favorite, PadButton::Rs)]),
            "{bad}"
        );
        assert_eq!(
            library.input.bindings().button(PadAction::Mark),
            Some(PadButton::X),
            "{bad}"
        );
    }
    // A bad switch leaves the remaps alone.
    fixture.write(
        "schema_version = 1\n[input]\ncontroller = \"off\"\n[input.buttons]\nfavorite = \"rs\"\n",
    );
    let input = load(&fixture.paths).input;
    assert!(input.controller);
    assert_eq!(input.buttons.len(), 1);
    // A buttons value that isn't a table reads as no remaps.
    fixture.write("schema_version = 1\n[input]\nbuttons = 3\n");
    assert_eq!(load(&fixture.paths).input, Input::default());
}

#[test]
fn a_remap_taken_by_an_earlier_action_falls_back_to_its_default() {
    // back asks for confirm's button: confirm comes first and keeps it, and
    // back's own default b is free.
    let input = Input {
        buttons: BTreeMap::from([(PadAction::Back, PadButton::A)]),
        ..Input::default()
    };
    let bindings = input.bindings();
    assert_eq!(bindings.button(PadAction::Confirm), Some(PadButton::A));
    assert_eq!(bindings.button(PadAction::Back), Some(PadButton::B));
    assert_eq!(
        input.conflicts(),
        [Conflict {
            action: PadAction::Back,
            wanted: PadButton::A,
            taken_by: PadAction::Confirm,
            button: Some(PadButton::B),
        }]
    );
}

#[test]
fn a_conflict_whose_default_is_taken_too_leaves_the_action_unbound() {
    // confirm moves onto favorite's default, so favorite, later in the
    // order, has neither its remap nor its default.
    let input = Input {
        buttons: BTreeMap::from([(PadAction::Confirm, PadButton::Y)]),
        ..Input::default()
    };
    let bindings = input.bindings();
    assert_eq!(bindings.button(PadAction::Confirm), Some(PadButton::Y));
    assert_eq!(bindings.button(PadAction::Favorite), None);
    assert_eq!(bindings.action(PadButton::Y), Some(PadAction::Confirm));
    // confirm's old button a is now free for nobody: no action defaults to it.
    assert_eq!(bindings.action(PadButton::A), None);
    assert_eq!(
        input.conflicts(),
        [Conflict {
            action: PadAction::Favorite,
            wanted: PadButton::Y,
            taken_by: PadAction::Confirm,
            button: None,
        }]
    );
}

#[test]
fn conflicts_resolve_in_the_listed_order_not_the_file_order() {
    // Both ask for rs; page_left is listed before random, so it wins however
    // the file orders them.
    for text in [
        "[input.buttons]\nrandom = \"rs\"\npage_left = \"rs\"\n",
        "[input.buttons]\npage_left = \"rs\"\nrandom = \"rs\"\n",
    ] {
        let fixture = Fixture::new();
        fixture.write(&format!("schema_version = 1\n{text}"));
        let bindings = load(&fixture.paths).input.bindings();
        assert_eq!(bindings.button(PadAction::PageLeft), Some(PadButton::Rs));
        // random falls back to its default ls, which is free.
        assert_eq!(bindings.button(PadAction::Random), Some(PadButton::Ls));
        // And lb, page_left's old button, is simply unused.
        assert_eq!(bindings.action(PadButton::Lb), None);
    }
}

#[test]
fn swapping_two_buttons_is_not_a_conflict() {
    let input = Input {
        buttons: BTreeMap::from([
            (PadAction::Confirm, PadButton::B),
            (PadAction::Back, PadButton::A),
        ]),
        ..Input::default()
    };
    assert!(input.conflicts().is_empty());
    let bindings = input.bindings();
    assert_eq!(bindings.button(PadAction::Confirm), Some(PadButton::B));
    assert_eq!(bindings.button(PadAction::Back), Some(PadButton::A));
}

#[test]
fn a_default_taken_by_a_remap_leaves_the_later_action_unbound() {
    // A newer wineo's action that defaults to a button the user moved
    // another action onto: nothing in the file names it.
    let input = Input {
        buttons: BTreeMap::from([(PadAction::Mark, PadButton::Start)]),
        ..Input::default()
    };
    let bindings = input.bindings();
    assert_eq!(bindings.button(PadAction::Mark), Some(PadButton::Start));
    assert_eq!(bindings.button(PadAction::Fullscreen), None);
    assert_eq!(input.conflicts().len(), 1);
    assert_eq!(input.conflicts()[0].action, PadAction::Fullscreen);
}

#[test]
fn an_older_remap_onto_rs_keeps_it_and_leaves_panel_unbound() {
    for action in PadAction::ALL {
        if action == PadAction::Panel {
            continue;
        }
        let fixture = Fixture::new();
        let text = format!(
            "schema_version = 1\n[input.buttons]\n{} = \"rs\"\n",
            action.as_str()
        );
        fixture.write(&text);
        let input = load(&fixture.paths).input;
        let bindings = input.bindings();
        for each in PadAction::ALL {
            let wanted = match each {
                PadAction::Panel => None,
                each if each == action => Some(PadButton::Rs),
                each => Some(each.default_button()),
            };
            assert_eq!(bindings.button(each), wanted, "{action:?}: {each:?}");
        }
        // Saving it again leaves the file as it was.
        assert!(!set_input(&fixture.paths, &input).unwrap());
        assert_eq!(
            std::fs::read_to_string(fixture.paths.library_file()).unwrap(),
            text
        );
    }
}

#[test]
fn set_input_writes_only_what_changes() {
    let fixture = Fixture::new();
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
    assert!(!fixture.paths.library_file().exists());

    let off = Input {
        controller: false,
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &off).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\ncontroller = false\n"
    );
    assert!(!set_input(&fixture.paths, &off).unwrap());

    let remapped = Input {
        controller: false,
        gamecube_adapter: false,
        hint_bar: true,
        buttons: BTreeMap::from([(PadAction::Favorite, PadButton::Rb)]),
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &remapped).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\ncontroller = false\n\n[input.buttons]\nfavorite = \"rb\"\n"
    );
    assert_eq!(load(&fixture.paths).input, remapped);

    // Back on: the switch is written, not removed, like the other bools.
    assert!(set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\ncontroller = true\n"
    );
    assert_eq!(load(&fixture.paths).input, Input::default());
}

#[test]
fn the_gamecube_adapter_defaults_to_off_and_an_absent_key_reads_as_off() {
    // controller defaults to on; this one must not follow it.
    assert!(!Input::default().gamecube_adapter);
    let fixture = Fixture::new();
    assert!(!load(&fixture.paths).input.gamecube_adapter);
    fixture.write("schema_version = 1\n");
    assert!(!load(&fixture.paths).input.gamecube_adapter);
    fixture.write("schema_version = 1\n[input]\ncontroller = false\n");
    let input = load(&fixture.paths).input;
    assert!(!input.gamecube_adapter);
    assert!(!input.controller);
    fixture.write("schema_version = 1\n[input]\ngamecube_adapter = true\n");
    let input = load(&fixture.paths).input;
    assert!(input.gamecube_adapter);
    assert!(input.controller);
}

#[test]
fn a_gamecube_adapter_value_of_the_wrong_type_reads_as_off() {
    let fixture = Fixture::new();
    // The string "true" is the case that catches a default of on: a stored
    // false and a bad value both read as off.
    for bad in ["\"true\"", "\"yes\"", "1", "[true]", "{ on = true }"] {
        fixture.write(&format!(
            "schema_version = 1\n[input]\ncontroller = false\ngamecube_adapter = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert!(!library.input.gamecube_adapter, "{bad}");
        assert!(!library.input.controller, "{bad}");
    }
    fixture.write("schema_version = 1\n[input]\ngamecube_adapter = true\n");
    assert!(load(&fixture.paths).input.gamecube_adapter);
}

#[test]
fn set_input_stores_the_gamecube_adapter_only_when_it_changes() {
    let fixture = Fixture::new();
    let on = Input {
        gamecube_adapter: true,
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &on).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\ngamecube_adapter = true\n"
    );
    assert_eq!(load(&fixture.paths).input, on);
    assert!(!set_input(&fixture.paths, &on).unwrap());

    // Off again is written as false, not removed, like controller.
    assert!(set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\ngamecube_adapter = false\n"
    );
    assert_eq!(load(&fixture.paths).input, Input::default());
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
}

#[test]
fn a_no_op_gamecube_adapter_edit_leaves_the_file_alone_and_a_change_keeps_comments() {
    let fixture = Fixture::new();
    let text = "# mine\nschema_version = 1\n\n[input]\ncontroller = false # no pads\n# adapter\ngamecube_adapter   =   true\nfuture = 1\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    let read = load(&fixture.paths).input;
    assert!(read.gamecube_adapter);
    assert!(!set_input(&fixture.paths, &read).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    let off = Input {
        gamecube_adapter: false,
        ..read
    };
    assert!(set_input(&fixture.paths, &off).unwrap());
    assert_eq!(
        fixture.read(),
        text.replace("true\nfuture", "false\nfuture")
    );

    // A bad value reads as off, so asking for off writes nothing.
    let bad = "schema_version = 1\n[input]\ngamecube_adapter = \"true\"\n";
    fixture.write(bad);
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(fixture.read(), bad);
}

#[test]
fn the_hint_bar_defaults_to_on_and_an_absent_key_reads_as_on() {
    assert!(Input::default().hint_bar);
    let fixture = Fixture::new();
    assert!(load(&fixture.paths).input.hint_bar);
    fixture.write("schema_version = 1\n");
    assert!(load(&fixture.paths).input.hint_bar);
    // Another key in the table must not drag it along.
    fixture.write("schema_version = 1\n[input]\ncontroller = false\n");
    let input = load(&fixture.paths).input;
    assert!(input.hint_bar);
    assert!(!input.controller);
    fixture.write("schema_version = 1\n[input]\nhint_bar = false\n");
    let input = load(&fixture.paths).input;
    assert!(!input.hint_bar);
    assert!(input.controller);
    fixture.write("schema_version = 1\n[input]\nhint_bar = true\n");
    assert!(load(&fixture.paths).input.hint_bar);
}

#[test]
fn a_hint_bar_value_of_the_wrong_type_reads_as_on() {
    let fixture = Fixture::new();
    // The string "false" is the case that catches a truthiness read: a
    // stored false is off, a bad value is the default.
    for bad in ["\"false\"", "\"no\"", "0", "[false]", "{ on = false }"] {
        fixture.write(&format!(
            "schema_version = 1\n[input]\ncontroller = false\nhint_bar = {bad}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None, "{bad}");
        assert!(library.input.hint_bar, "{bad}");
        assert!(!library.input.controller, "{bad}");
    }
}

#[test]
fn set_input_stores_the_hint_bar_only_when_it_changes() {
    let fixture = Fixture::new();
    let off = Input {
        hint_bar: false,
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &off).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\nhint_bar = false\n"
    );
    assert_eq!(load(&fixture.paths).input, off);
    assert!(!set_input(&fixture.paths, &off).unwrap());

    // On again is written as true, not removed, like the other bools.
    assert!(set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\nhint_bar = true\n"
    );
    assert_eq!(load(&fixture.paths).input, Input::default());
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
}

#[test]
fn the_default_hint_bar_writes_no_key_and_a_no_op_edit_leaves_the_file_alone() {
    let fixture = Fixture::new();
    // A file that never had the key stays as it is when something else
    // is saved.
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
    assert!(!fixture.paths.library_file().exists());
    let off = Input {
        controller: false,
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &off).unwrap());
    assert!(!fixture.read().contains("hint_bar"), "{}", fixture.read());

    let text = "# mine\nschema_version = 1\n\n[input]\ncontroller = false # no pads\n# hints\nhint_bar   =   false\nfuture = 1\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    let read = load(&fixture.paths).input;
    assert!(!read.hint_bar);
    assert!(!set_input(&fixture.paths, &read).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    let on = Input {
        hint_bar: true,
        ..read
    };
    assert!(set_input(&fixture.paths, &on).unwrap());
    assert_eq!(
        fixture.read(),
        text.replace("false\nfuture", "true\nfuture")
    );

    // A bad value reads as on, so asking for on writes nothing.
    let bad = "schema_version = 1\n[input]\nhint_bar = \"false\"\n";
    fixture.write(bad);
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(fixture.read(), bad);
}

#[test]
fn the_controller_type_and_swap_default_to_automatic_and_off() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n[input]\ncontroller = false\n");
    let input = load(&fixture.paths).input;
    assert_eq!(input.pad_type, None);
    assert!(!input.nintendo_swap_ab);
    for kind in PadType::ALL {
        fixture.write(&format!(
            "schema_version = 1\n[input]\ntype = \"{}\"\nnintendo_swap_ab = true\n",
            kind.as_str()
        ));
        let input = load(&fixture.paths).input;
        assert_eq!(input.pad_type, Some(kind));
        assert!(input.nintendo_swap_ab);
    }
    // An unknown type, or a value of the wrong type, costs only itself.
    for bad in ["\"steamdeck\"", "\"Xbox\"", "3"] {
        fixture.write(&format!(
            "schema_version = 1\n[input]\ncontroller = false\ntype = {bad}\nnintendo_swap_ab = \"true\"\n"
        ));
        let input = load(&fixture.paths).input;
        assert_eq!(input.pad_type, None, "{bad}");
        assert!(!input.nintendo_swap_ab, "{bad}");
        assert!(!input.controller, "{bad}");
    }
}

#[test]
fn set_input_stores_the_controller_type_and_swap_and_drops_automatic() {
    let fixture = Fixture::new();
    let chosen = Input {
        pad_type: Some(PadType::Nintendo),
        nintendo_swap_ab: true,
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &chosen).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\ntype = \"nintendo\"\nnintendo_swap_ab = true\n"
    );
    assert_eq!(load(&fixture.paths).input, chosen);
    assert!(!set_input(&fixture.paths, &chosen).unwrap());

    let other = Input {
        pad_type: Some(PadType::PlayStation),
        ..chosen.clone()
    };
    assert!(set_input(&fixture.paths, &other).unwrap());
    assert_eq!(load(&fixture.paths).input, other);

    // Automatic is no key at all.
    assert!(set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input]\nnintendo_swap_ab = false\n"
    );
    assert_eq!(load(&fixture.paths).input, Input::default());
}

#[test]
fn saving_something_else_keeps_an_unknown_controller_type() {
    let fixture = Fixture::new();
    let text = "schema_version = 1\n\n[input]\ntype = \"steamdeck\" # later\n";
    fixture.write(text);
    let mut input = load(&fixture.paths).input;
    assert!(!set_input(&fixture.paths, &input).unwrap());
    input.hint_bar = false;
    assert!(set_input(&fixture.paths, &input).unwrap());
    assert_eq!(fixture.read(), format!("{text}hint_bar = false\n"));
}

#[test]
fn a_remap_that_matches_the_default_is_not_written_and_a_reset_removes_the_table() {
    let fixture = Fixture::new();
    let same = Input {
        buttons: BTreeMap::from([(PadAction::Favorite, PadButton::Y)]),
        ..Input::default()
    };
    assert!(!set_input(&fixture.paths, &same).unwrap());
    assert!(!fixture.paths.library_file().exists());

    let two = Input {
        buttons: BTreeMap::from([
            (PadAction::Favorite, PadButton::Rb),
            (PadAction::Mark, PadButton::Rs),
        ]),
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &two).unwrap());
    // Putting one action back removes just its key.
    let one = Input {
        buttons: BTreeMap::from([(PadAction::Mark, PadButton::Rs)]),
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &one).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input.buttons]\nmark = \"rs\"\n"
    );
    // Reset: the table goes with its last key.
    assert!(set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(fixture.read(), "schema_version = 1\n");
    assert_eq!(load(&fixture.paths).input, Input::default());
}

#[test]
fn a_no_op_input_edit_leaves_the_file_alone() {
    let fixture = Fixture::new();
    // Hand-made: odd spacing, comments, a default-valued remap, and keys
    // this wineo reads as unset.
    let text = "# mine\nschema_version = 1\n\n[input]\n# off for now\ncontroller   =   false\nfuture = 1\n\n[input.buttons]\n# swapped\nfavorite = \"y\"   # same as default\nmark = \"z\"\njump = \"a\"\nback = \"rs\"\n";
    fixture.write(text);
    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();
    let read = load(&fixture.paths).input;
    assert!(!set_input(&fixture.paths, &read).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    // A change keeps the comments, the odd spacing, and what it can't read.
    let mut changed = read.clone();
    changed.buttons.insert(PadAction::Back, PadButton::Rb);
    assert!(set_input(&fixture.paths, &changed).unwrap());
    assert_eq!(
        fixture.read(),
        text.replace("back = \"rs\"", "back = \"rb\"")
    );
}

#[test]
fn a_bad_remap_value_stays_until_that_key_is_changed() {
    let fixture = Fixture::new();
    let text = "schema_version = 1\n\n[input.buttons]\nmark = \"z\"\n";
    fixture.write(text);
    // Reads as unset, so asking for no remap on mark is a no-op.
    assert!(!set_input(&fixture.paths, &Input::default()).unwrap());
    assert_eq!(fixture.read(), text);
    // Picking a real button replaces it.
    let picked = Input {
        buttons: BTreeMap::from([(PadAction::Mark, PadButton::Rs)]),
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &picked).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[input.buttons]\nmark = \"rs\"\n"
    );
}

#[test]
fn an_input_edit_is_refused_on_a_broken_file() {
    let fixture = Fixture::new();
    fixture.write("[input\ncontroller = false\n");
    assert!(set_input(&fixture.paths, &Input::default()).is_err());
    let off = Input {
        controller: false,
        ..Input::default()
    };
    assert!(set_input(&fixture.paths, &off).is_err());
    assert_eq!(fixture.read(), "[input\ncontroller = false\n");
}

fn widths_of(fixture: &Fixture, text: &str) -> BTreeMap<ListColumn, u16> {
    fixture.write(&format!("schema_version = 1\n\n[view]\n{text}\n"));
    load(&fixture.paths).view.list_columns
}

#[test]
fn list_columns_default_to_none_and_read_every_column() {
    let fixture = Fixture::new();
    assert!(load(&fixture.paths).view.list_columns.is_empty());
    fixture.write("schema_version = 1\n\n[view]\nzoom = 90\n");
    assert!(load(&fixture.paths).view.list_columns.is_empty());
    let widths = widths_of(
        &fixture,
        "[view.list_columns]\nstate = 96\nplaytime = 56\nlast_played = 480\nsource = 100\ntags = 104",
    );
    assert_eq!(
        widths,
        BTreeMap::from([
            (ListColumn::State, 96),
            (ListColumn::Playtime, 56),
            (ListColumn::LastPlayed, 480),
            (ListColumn::Source, 100),
            (ListColumn::Tags, 104),
        ])
    );
    // Dotted and inline forms read the same.
    for text in ["list_columns.tags = 104", "list_columns = { tags = 104 }"] {
        assert_eq!(
            widths_of(&fixture, text),
            BTreeMap::from([(ListColumn::Tags, 104)]),
            "{text}"
        );
    }
    assert_eq!(
        ListColumn::ALL.map(ListColumn::as_str),
        ["state", "playtime", "last_played", "source", "tags"]
    );
    assert_eq!(
        ListColumn::ALL.map(ListColumn::default_width),
        [128, 96, 112, 80, 176]
    );
}

#[test]
fn a_bad_list_column_width_counts_as_unset_for_that_column_only() {
    let fixture = Fixture::new();
    for bad in [
        "55",
        "481",
        "0",
        "-96",
        "70000",
        "96.5",
        "\"96\"",
        "true",
        "[96]",
        "{ a = 1 }",
    ] {
        let widths = widths_of(
            &fixture,
            &format!("[view.list_columns]\nstate = {bad}\ntags = 104"),
        );
        assert_eq!(widths, BTreeMap::from([(ListColumn::Tags, 104)]), "{bad}");
    }
    // The bounds themselves are good.
    assert_eq!(
        widths_of(&fixture, "[view.list_columns]\nstate = 56\ntags = 480"),
        BTreeMap::from([(ListColumn::State, 56), (ListColumn::Tags, 480)])
    );
}

#[test]
fn unknown_list_column_keys_are_ignored() {
    let fixture = Fixture::new();
    let widths = widths_of(
        &fixture,
        "[view.list_columns]\ntitle = 300\nSTATE = 90\nfuture = 100\ntags = 104",
    );
    assert_eq!(widths, BTreeMap::from([(ListColumn::Tags, 104)]));
    assert_eq!(load(&fixture.paths).problem, None);
}

#[test]
fn list_columns_that_is_not_a_table_reads_as_defaults() {
    let fixture = Fixture::new();
    for text in [
        "list_columns = 5",
        "list_columns = \"state\"",
        "list_columns = [96]",
        "list_columns = true",
    ] {
        fixture.write(&format!(
            "schema_version = 1\n\n[view]\nzoom = 90\n{text}\n"
        ));
        let view = load(&fixture.paths).view;
        assert!(view.list_columns.is_empty(), "{text}");
        // The rest of [view] is still read.
        assert_eq!(view.zoom, 90, "{text}");
    }
}

#[test]
fn set_list_column_writes_replaces_and_removes_one_key() {
    let fixture = Fixture::new();
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(104)).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[view.list_columns]\ntags = 104\n"
    );
    assert!(set_list_column(&fixture.paths, ListColumn::State, Some(96)).unwrap());
    assert_eq!(
        load(&fixture.paths).view.list_columns,
        BTreeMap::from([(ListColumn::State, 96), (ListColumn::Tags, 104)])
    );
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(300)).unwrap());
    assert_eq!(
        load(&fixture.paths).view.list_columns,
        BTreeMap::from([(ListColumn::State, 96), (ListColumn::Tags, 300)])
    );
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    let text = fixture.read();
    assert!(!text.contains("tags"), "{text}");
    assert!(text.contains("state = 96"), "{text}");
    assert_eq!(
        load(&fixture.paths).view.list_columns,
        BTreeMap::from([(ListColumn::State, 96)])
    );
}

#[test]
fn set_list_column_clamps_to_the_bounds() {
    let fixture = Fixture::new();
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(5000)).unwrap());
    assert_eq!(
        load(&fixture.paths).view.list_columns[&ListColumn::Tags],
        480
    );
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(0)).unwrap());
    assert_eq!(
        load(&fixture.paths).view.list_columns[&ListColumn::Tags],
        56
    );
    // Clamping lands on the value already there.
    assert!(!set_list_column(&fixture.paths, ListColumn::Tags, Some(10)).unwrap());
}

#[test]
fn saving_a_default_width_removes_the_key() {
    let fixture = Fixture::new();
    for column in ListColumn::ALL {
        assert!(set_list_column(&fixture.paths, column, Some(column.default_width() + 8)).unwrap());
    }
    assert_eq!(load(&fixture.paths).view.list_columns.len(), 5);
    for column in ListColumn::ALL {
        assert!(
            set_list_column(&fixture.paths, column, Some(column.default_width())).unwrap(),
            "{column:?}"
        );
        assert!(
            !fixture.read().contains(column.as_str()),
            "{column:?}: {}",
            fixture.read()
        );
    }
    assert!(load(&fixture.paths).view.list_columns.is_empty());
}

#[test]
fn removing_the_last_list_column_drops_the_tables_header() {
    let fixture = Fixture::new();
    assert!(set_list_column(&fixture.paths, ListColumn::State, Some(96)).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(104)).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::State, None).unwrap());
    assert!(
        fixture.read().contains("[view.list_columns]"),
        "{}",
        fixture.read()
    );
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    assert_eq!(fixture.read(), "schema_version = 1\n");

    // The rest of [view] stays, and an unknown key keeps the table.
    fixture.write("schema_version = 1\n\n[view]\nzoom = 90\n\n[view.list_columns]\ntags = 104\n");
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    assert_eq!(fixture.read(), "schema_version = 1\n\n[view]\nzoom = 90\n");
    fixture.write("schema_version = 1\n\n[view.list_columns]\ntags = 104\nfuture = 9\n");
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[view.list_columns]\nfuture = 9\n"
    );
}

#[test]
fn list_column_no_ops_leave_the_file_alone() {
    let text = "# keep formatting\nschema_version = 1\n\n[view]\nzoom = 125\n\n[view.list_columns]\nstate   =   96 # mine\nbad = 1\nplaytime = \"wide\"\nsource = 80 # stored default\n";
    let fixture = Fixture::new();
    fixture.write(text);
    let path = fixture.paths.library_file();
    let inode = fs::metadata(&path).unwrap().ino();

    // A stored default reads as an override of that width.
    assert_eq!(
        load(&fixture.paths).view.list_columns,
        BTreeMap::from([(ListColumn::State, 96), (ListColumn::Source, 80)])
    );

    // Same width, an absent column back to its default, a bad value back
    // to its default, and a stored default saved or reset over itself.
    assert!(!set_list_column(&fixture.paths, ListColumn::State, Some(96)).unwrap());
    assert!(!set_list_column(&fixture.paths, ListColumn::Source, Some(80)).unwrap());
    assert!(!set_list_column(&fixture.paths, ListColumn::Source, None).unwrap());
    assert!(!set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    assert!(!set_list_column(&fixture.paths, ListColumn::Tags, Some(176)).unwrap());
    assert!(!set_list_column(&fixture.paths, ListColumn::Playtime, None).unwrap());
    assert_eq!(fixture.read(), text);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);

    let bare = Fixture::new();
    bare.write("# keep formatting\nschema_version = 1\n\n[view]\nsort = \"name\"\n");
    let bytes = fs::read(bare.paths.library_file()).unwrap();
    assert!(!set_list_column(&bare.paths, ListColumn::Source, None).unwrap());
    assert!(!set_list_column(&bare.paths, ListColumn::Source, Some(80)).unwrap());
    assert_eq!(fs::read(bare.paths.library_file()).unwrap(), bytes);

    let missing = Fixture::new();
    assert!(!set_list_column(&missing.paths, ListColumn::Source, None).unwrap());
    assert!(!missing.paths.library_file().exists());
}

#[test]
fn list_column_edits_keep_comments_and_other_keys() {
    let fixture = Fixture::new();
    fixture.write(
        "# my library\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\nzoom = 90 # small\nfuture_view = \"kept\"\n\n[view.list_columns]\n# wide tags\ntags = 300 # was 176\nstate = 96\nfuture = 7\n\n[environments.hades]\n# my favorite\nfavorite = true\n",
    );
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(310)).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::Source, Some(120)).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::State, None).unwrap());
    assert_eq!(
        fixture.read(),
        "# my library\nschema_version = 1\n\n[view]\n# newest first\ndescending = true\nzoom = 90 # small\nfuture_view = \"kept\"\n\n[view.list_columns]\n# wide tags\ntags = 310 # was 176\nfuture = 7\nsource = 120\n\n[environments.hades]\n# my favorite\nfavorite = true\n"
    );
}

#[test]
fn a_list_column_edit_replaces_a_list_columns_that_is_not_a_table() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n\n[view]\nzoom = 90\nlist_columns = 5\n");
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(104)).unwrap());
    let view = load(&fixture.paths).view;
    assert_eq!(view.list_columns, BTreeMap::from([(ListColumn::Tags, 104)]));
    assert_eq!(view.zoom, 90);
}

#[test]
fn list_column_edits_leave_the_other_view_keys_alone() {
    let fixture = Fixture::new();
    assert!(set_order(&fixture.paths, SortKey::Playtime, true).unwrap());
    assert!(set_zoom(&fixture.paths, 70).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(104)).unwrap());
    assert!(set_zoom(&fixture.paths, 80).unwrap());
    assert_eq!(
        load(&fixture.paths).view,
        View {
            sort: SortKey::Playtime,
            descending: true,
            zoom: 80,
            list_columns: BTreeMap::from([(ListColumn::Tags, 104)]),
            ..View::default()
        }
    );
}

#[test]
fn files_from_older_releases_read_with_default_list_columns() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut checked = 0;
    for set in fs::read_dir(&fixtures).unwrap() {
        let set = set.unwrap().path();
        for file in [
            set.join("portable/config/library.toml"),
            set.join("xdg/.config/wineo/library.toml"),
        ] {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            // A later release's set may hold the table, which reads fine
            // and isn't what this checks.
            if text.contains("list_columns") {
                continue;
            }
            let fixture = Fixture::new();
            fixture.write(&text);
            let library = load(&fixture.paths);
            assert_eq!(library.problem, None, "{}", file.display());
            assert!(library.view.list_columns.is_empty(), "{}", file.display());
            checked += 1;
        }
    }
    assert!(checked >= 14, "only {checked} fixture library files found");
}

#[test]
fn list_column_edits_work_in_an_inline_view_table() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\nview = { zoom = 90 }\n");
    assert!(set_list_column(&fixture.paths, ListColumn::State, Some(96)).unwrap());
    let view = load(&fixture.paths).view;
    assert_eq!(view.list_columns, BTreeMap::from([(ListColumn::State, 96)]));
    assert_eq!(view.zoom, 90, "{}", fixture.read());
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, Some(104)).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::State, None).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    let view = load(&fixture.paths).view;
    assert!(view.list_columns.is_empty());
    assert_eq!(view.zoom, 90, "{}", fixture.read());
}

#[test]
fn list_column_edits_work_in_an_inline_list_columns_table() {
    let fixture = Fixture::new();
    fixture.write(
        "schema_version = 1\n\n[view]\nzoom = 90\nlist_columns = { state = 96, tags = 104 }\n",
    );
    assert!(set_list_column(&fixture.paths, ListColumn::State, Some(100)).unwrap());
    let view = load(&fixture.paths).view;
    assert_eq!(
        view.list_columns,
        BTreeMap::from([(ListColumn::State, 100), (ListColumn::Tags, 104)])
    );
    assert!(set_list_column(&fixture.paths, ListColumn::State, None).unwrap());
    assert!(set_list_column(&fixture.paths, ListColumn::Tags, None).unwrap());
    let view = load(&fixture.paths).view;
    assert!(view.list_columns.is_empty(), "{}", fixture.read());
    assert_eq!(view.zoom, 90);
    assert!(
        !fixture.read().contains("list_columns"),
        "{}",
        fixture.read()
    );
}

const ID: &str = "3f9c2a6d0b7e4c1895a2d4e6f8a1b3c5";

#[test]
fn an_id_reads_back_and_anything_malformed_reads_as_none() {
    let fixture = Fixture::new();
    fixture.write(&format!(
        "schema_version = 1\n[environments.good]\nid = \"{ID}\"\n[environments.short]\nid = \"3f9c\"\n[environments.upper]\nid = \"{}\"\n[environments.number]\nid = 5\n",
        ID.to_uppercase()
    ));
    let library = load(&fixture.paths);
    assert_eq!(library.environments["good"].id, Id::parse(ID));
    assert!(library.environments["good"].id.is_some());
    for name in ["short", "upper", "number"] {
        assert_eq!(library.environments[name].id, None, "{name}");
    }
}

#[test]
fn put_writes_an_id_only_when_there_is_one_and_replaces_a_malformed_one() {
    let fixture = Fixture::new();
    let plain = Entry {
        favorite: true,
        ..Entry::default()
    };
    let with_id = Entry {
        id: Id::parse(ID),
        ..plain.clone()
    };
    assert!(put(&fixture.paths, "game", Some(&plain)).unwrap());
    assert!(!fixture.read().contains("id ="), "{}", fixture.read());
    assert!(put(&fixture.paths, "game", Some(&with_id)).unwrap());
    assert!(fixture.read().contains(&format!("id = \"{ID}\"")));
    assert_eq!(load(&fixture.paths).environments["game"], with_id);
    assert!(!put(&fixture.paths, "game", Some(&with_id)).unwrap());

    // An entry without the id it should have, or with a stale one, is
    // replaced too.
    assert!(put(&fixture.paths, "game", Some(&plain)).unwrap());
    assert!(!fixture.read().contains("id ="), "{}", fixture.read());
    for bad in ["\"bad\"", "5", "\"00000000000000000000000000000001\""] {
        fixture.write(&format!(
            "schema_version = 1\n[environments.game]\nfavorite = true\nid = {bad}\n"
        ));
        assert!(
            put(&fixture.paths, "game", Some(&with_id)).unwrap(),
            "{bad}"
        );
        assert_eq!(load(&fixture.paths).environments["game"], with_id, "{bad}");
    }
}

#[test]
fn a_saved_entry_keeps_its_id_and_reads_a_malformed_one_as_none() {
    let with_id = Entry {
        hidden: true,
        id: Id::parse(ID),
        ..Entry::default()
    };
    let text = toml::to_string(&with_id).unwrap();
    assert!(text.contains(&format!("id = \"{ID}\"")), "{text}");
    assert_eq!(toml::from_str::<Entry>(&text).unwrap(), with_id);
    let without = Entry {
        hidden: true,
        ..Entry::default()
    };
    assert!(!toml::to_string(&without).unwrap().contains("id ="));
    for bad in ["\"bad\"", "5", "[1, 2]"] {
        let entry: Entry = toml::from_str(&format!("hidden = true\nid = {bad}\n"))
            .unwrap_or_else(|error| panic!("{bad}: {error}"));
        assert_eq!(entry, without, "{bad}");
    }
}

#[test]
fn list_defaults_are_set_read_and_removed() {
    let fixture = Fixture::new();
    let text = "schema_version = 1\n\n[view]\nsort = \"added\" # mine\n";
    fixture.write(text);
    assert_eq!(load(&fixture.paths).list, ListDefaults::default());
    // Nothing to remove, so nothing is written.
    assert!(!set_list_sort(&fixture.paths, None).unwrap());
    assert!(!set_list_favorites_first(&fixture.paths, None).unwrap());
    assert_eq!(fixture.read(), text);

    for key in SortKey::ALL {
        assert!(set_list_sort(&fixture.paths, Some(key)).unwrap(), "{key:?}");
        assert!(!set_list_sort(&fixture.paths, Some(key)).unwrap());
        assert_eq!(load(&fixture.paths).list.sort, key);
        assert_eq!(SortKey::parse(key.as_str()), Some(key));
    }
    for on in [false, true] {
        assert!(set_list_favorites_first(&fixture.paths, Some(on)).unwrap());
        assert!(!set_list_favorites_first(&fixture.paths, Some(on)).unwrap());
        assert_eq!(load(&fixture.paths).list.favorites_first, on);
    }
    assert_eq!(
        fixture.read(),
        format!("{text}\n[list]\nsort = \"tags\"\nfavorites_first = true\n")
    );
    // The desktop app's own order is another setting.
    assert_eq!(load(&fixture.paths).view.sort, SortKey::Added);

    assert!(set_list_sort(&fixture.paths, None).unwrap());
    assert!(set_list_favorites_first(&fixture.paths, None).unwrap());
    assert_eq!(load(&fixture.paths).list, ListDefaults::default());
}

#[test]
fn damaged_list_defaults_read_as_the_defaults_and_can_be_removed() {
    for (sort, favorites) in [("3", "\"yes\""), ("\"size\"", "1")] {
        let fixture = Fixture::new();
        fixture.write(&format!(
            "schema_version = 1\n[list]\nsort = {sort}\nfavorites_first = {favorites}\n"
        ));
        let library = load(&fixture.paths);
        assert_eq!(library.problem, None);
        assert_eq!(library.list, ListDefaults::default());
        assert!(set_list_sort(&fixture.paths, None).unwrap());
        assert!(!fixture.read().contains("sort"), "{}", fixture.read());
        assert!(set_list_favorites_first(&fixture.paths, None).unwrap());
        assert!(!fixture.read().contains("favorites"), "{}", fixture.read());
    }

    let fixture = Fixture::new();
    fixture.write("schema_version = 1\nlist = 3\n");
    assert_eq!(load(&fixture.paths).list, ListDefaults::default());
    assert!(set_list_sort(&fixture.paths, None).unwrap());
    assert_eq!(fixture.read(), "schema_version = 1\n");
    fixture.write("schema_version = 1\nlist = 3\n");
    assert!(set_list_sort(&fixture.paths, Some(SortKey::Added)).unwrap());
    assert_eq!(load(&fixture.paths).list.sort, SortKey::Added);
}

#[test]
fn validate_names_each_bad_list_default() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n[list]\nsort = \"size\"\nfavorites_first = 1\nnewer = 2\n");
    let found: Vec<String> = check::inspect(&fixture.paths)
        .findings
        .iter()
        .map(|finding| finding.message.to_string())
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    for (message, named) in found
        .iter()
        .zip(["list.sort", "list.favorites_first", "list.newer"])
    {
        assert!(message.contains(named), "{found:?}");
    }
    assert!(found[0].contains("last-played"), "{found:?}");

    fixture.write("schema_version = 1\n[list]\nsort = \"added\"\nfavorites_first = true\n");
    assert!(check::inspect(&fixture.paths).findings.is_empty());
    fixture.write("schema_version = 1\nlist = 3\n");
    assert_eq!(check::inspect(&fixture.paths).findings.len(), 1);
}
