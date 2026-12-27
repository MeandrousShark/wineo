//! `progress` and `notes` in library entries.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;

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

    fn config(&self, name: &str) {
        let path = self.paths.environment_config(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    fn entry(&self, name: &str) -> Entry {
        load(&self.paths).environments[name].clone()
    }
}

const ADDED: &str = "2026-11-02T18:04:11Z";

fn added() -> Option<Timestamp> {
    Some(ADDED.parse().unwrap())
}

/// A file with comments and keys this wineo doesn't know around hades.
fn commented(fixture: &Fixture) -> String {
    let text = format!(
        "schema_version = 1\n# top comment\nfuture_top = 1\n\n[environments.hades]\n# when it was made\nadded = {ADDED}\nfuture_entry = \"kept\" # trailing\n"
    );
    fixture.write(&text);
    fixture.config("hades");
    text
}

#[test]
fn reads_and_no_op_writes_leave_hand_written_progress_and_notes_alone() {
    let fixture = Fixture::new();
    fixture.config("hades");
    // Hand-written forms wineo never writes: a multi-line literal string
    // with CR LF, comments, and an inline entry.
    let text = format!(
        "schema_version = 1\n\n[environments]\ncabin = {{ progress = \"beaten\", notes = \"short\" }}\n\n# mine\n[environments.hades]\nadded = {ADDED} # made\nprogress = 'on-hold'\nnotes = '''\nline one\r\nline two'''   # a comment\n"
    );
    fixture.write(&text);
    let path = fixture.paths.library_file();
    let old = filetime::FileTime::from_unix_time(1_000_000_000, 0);
    filetime::set_file_mtime(&path, old).unwrap();
    let inode = fs::metadata(&path).unwrap().ino();

    let entry = fixture.entry("hades");
    assert_eq!(entry.progress, Some(Progress::OnHold));
    assert_eq!(entry.notes.as_deref(), Some("line one\nline two"));
    assert_eq!(fixture.entry("cabin").notes.as_deref(), Some("short"));
    inspect(&fixture.paths);
    Cache::default().read(&fixture.paths);
    assert!(!put(&fixture.paths, "hades", Some(&entry)).unwrap());
    let cabin = fixture.entry("cabin");
    assert!(!put(&fixture.paths, "cabin", Some(&cabin)).unwrap());
    assert_eq!(
        set_progress_for(&fixture.paths, "hades", added(), Some(Progress::OnHold)).unwrap(),
        Guarded::Set(false)
    );
    assert_eq!(
        set_notes_for(
            &fixture.paths,
            "hades",
            added(),
            entry.notes.as_deref(),
            "\nline one\r\nline two\n"
        )
        .unwrap(),
        NotesSaved::Set(false)
    );
    assert_eq!(
        set_favorite_for(&fixture.paths, "hades", added(), false).unwrap(),
        Guarded::Set(false)
    );

    let metadata = fs::metadata(&path).unwrap();
    assert_eq!(fixture.read(), text);
    assert_eq!(metadata.ino(), inode, "the file was replaced");
    assert_eq!(
        filetime::FileTime::from_last_modification_time(&metadata),
        old
    );
}

#[test]
fn a_hand_written_multi_line_string_reads_like_a_one_line_one() {
    let fixture = Fixture::new();
    fixture.write("[environments.hades]\nnotes = \"\"\"\nfirst\nsecond\"\"\"\n");
    assert_eq!(
        fixture.entry("hades").notes.as_deref(),
        Some("first\nsecond")
    );
}

#[test]
fn unknown_progress_and_notes_that_arent_text_read_as_none() {
    let fixture = Fixture::new();
    for (progress, notes) in [
        ("\"finished\"", "3"),
        ("\"Playing\"", "[\"a\"]"),
        ("1", "\"  \\n\\t \""),
        ("{ a = 1 }", "\"\\u001b\\r\\n\""),
    ] {
        let text = format!("[environments.hades]\nprogress = {progress}\nnotes = {notes}\n");
        fixture.write(&text);
        let entry = fixture.entry("hades");
        assert_eq!((entry.progress, entry.notes), (None, None), "{text}");
        assert_eq!(fixture.read(), text);
    }
}

#[test]
fn notes_with_cr_lf_and_control_characters_read_cleaned() {
    let fixture = Fixture::new();
    fixture.write("[environments.hades]\nnotes = \"a\\r\\nb\\rc\\u001b[2Jd\\te\\u0085\"\n");
    assert_eq!(
        fixture.entry("hades").notes.as_deref(),
        Some("a\nb\nc[2Jd\te")
    );
}

#[test]
fn notes_are_written_as_one_line_byte_for_byte() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n");
    fixture.config("hades");
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", None, None, "a\nb").unwrap(),
        NotesSaved::Set(true)
    );
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[environments.hades]\nnotes = \"a\\nb\"\n"
    );
}

#[test]
fn awkward_notes_survive_a_round_trip_and_a_salvage() {
    let notes = "\"\"\" not a close\nback\\slash # not a comment\n[environments.fake]\n'''\tend";
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n");
    fixture.config("hades");
    fixture.config("celeste");
    set_notes_for(&fixture.paths, "hades", None, None, notes).unwrap();
    set_progress_for(&fixture.paths, "celeste", None, Some(Progress::Beaten)).unwrap();
    assert_eq!(fixture.entry("hades").notes.as_deref(), Some(notes));
    let written = fixture.read();
    assert_eq!(
        written
            .lines()
            .filter(|line| line.starts_with("notes"))
            .count(),
        1
    );
    assert!(!written.contains("[environments.fake]\n"), "{written}");

    // A broken line after the notes, so the whole file is salvaged.
    fixture.write(&format!("{written}this is broken\n"));
    let report = repair(&fixture.paths).unwrap().unwrap();
    assert_eq!(report.entries, 2, "{report:?}");
    let library = load(&fixture.paths);
    assert_eq!(library.problem, None);
    assert_eq!(library.environments["hades"].notes.as_deref(), Some(notes));
    assert_eq!(
        library.environments["celeste"].progress,
        Some(Progress::Beaten)
    );
    assert!(!library.environments.contains_key("fake"));
}

#[test]
fn awkward_notes_survive_a_salvage_that_reads_them_from_the_broken_tail() {
    let notes = "\"\"\" not a close\nback\\slash # not a comment\n[environments.fake]\n'''\tend";
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n");
    fixture.config("hades");
    fixture.config("celeste");
    set_notes_for(&fixture.paths, "hades", None, None, notes).unwrap();
    set_progress_for(&fixture.paths, "celeste", None, Some(Progress::Beaten)).unwrap();
    let written = fixture.read();

    // Broken before any entry, so the parser gives up first and every entry
    // comes back through the line scanner.
    let broken = written.replacen(
        "schema_version = 1\n",
        "schema_version = 1\nthis is broken\n",
        1,
    );
    assert_ne!(broken, written);
    fixture.write(&broken);
    let report = repair(&fixture.paths).unwrap().unwrap();
    assert_eq!((report.entries, report.full), (2, 2), "{report:?}");
    let library = load(&fixture.paths);
    assert_eq!(library.problem, None);
    assert_eq!(library.environments["hades"].notes.as_deref(), Some(notes));
    assert_eq!(
        library.environments["celeste"].progress,
        Some(Progress::Beaten)
    );
    assert!(!library.environments.contains_key("fake"));
}

#[test]
fn a_cut_off_notes_line_costs_only_its_own_value() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 1\n");
    fixture.config("hades");
    fixture.config("celeste");
    set_favorite_for(&fixture.paths, "hades", None, true).unwrap();
    set_notes_for(
        &fixture.paths,
        "hades",
        None,
        None,
        "first\nsecond \"quoted\"",
    )
    .unwrap();
    set_progress_for(&fixture.paths, "celeste", None, Some(Progress::Beaten)).unwrap();
    set_notes_for(&fixture.paths, "celeste", None, None, "kept\nwhole").unwrap();
    let written = fixture.read();
    // As a crash mid-write might leave it: the notes lose their end.
    let line = written
        .lines()
        .find(|line| line.starts_with("notes") && line.contains("first"))
        .unwrap();
    let cut = &line[..line.len() - 3];
    fixture.write(&written.replacen(line, cut, 1));
    assert!(load(&fixture.paths).problem.is_some());

    repair(&fixture.paths).unwrap().unwrap();
    let library = load(&fixture.paths);
    assert_eq!(library.problem, None);
    let hades = &library.environments["hades"];
    assert!(hades.favorite);
    assert_eq!(hades.notes, None);
    let celeste = &library.environments["celeste"];
    assert_eq!(celeste.progress, Some(Progress::Beaten));
    assert_eq!(celeste.notes.as_deref(), Some("kept\nwhole"));
}

#[test]
fn salvage_from_the_broken_tail_keeps_any_progress_text_and_drops_wrong_types() {
    let fixture = Fixture::new();
    fixture.write(
        "this is broken\n[environments.hades]\nprogress = \"replaying\"\nnotes = \"kept\"\n[environments.celeste]\nprogress = 3\nnotes = true\nfavorite = true\n",
    );
    repair(&fixture.paths).unwrap().unwrap();
    let text = fixture.read();
    assert!(text.contains("progress = \"replaying\""), "{text}");
    assert!(text.contains("notes = \"kept\""), "{text}");
    assert!(!text.contains("progress = 3"), "{text}");
    assert!(!text.contains("notes = true"), "{text}");
    assert!(fixture.entry("celeste").favorite);
}

#[test]
fn salvage_keeps_any_progress_text_and_drops_values_of_the_wrong_type() {
    let fixture = Fixture::new();
    fixture.write(
        "[environments.hades]\nprogress = \"replaying\"\nnotes = \"kept\"\n[environments.celeste]\nprogress = 3\nnotes = true\nfavorite = true\nthis is broken\n",
    );
    repair(&fixture.paths).unwrap().unwrap();
    let text = fixture.read();
    assert!(text.contains("progress = \"replaying\""), "{text}");
    assert!(text.contains("notes = \"kept\""), "{text}");
    assert!(!text.contains("progress = 3"), "{text}");
    assert!(!text.contains("notes = true"), "{text}");
    assert!(fixture.entry("celeste").favorite);
}

#[test]
fn setters_keep_comments_and_unknown_keys() {
    let fixture = Fixture::new();
    let text = commented(&fixture);
    set_progress_for(&fixture.paths, "hades", added(), Some(Progress::Playing)).unwrap();
    set_notes_for(&fixture.paths, "hades", added(), None, "hi").unwrap();
    assert_eq!(
        fixture.read(),
        format!("{text}progress = \"playing\"\nnotes = \"hi\"\n")
    );
    set_progress_for(&fixture.paths, "hades", added(), None).unwrap();
    set_notes_for(&fixture.paths, "hades", added(), Some("hi"), "").unwrap();
    assert_eq!(fixture.read(), text);
}

#[test]
fn a_change_to_another_key_keeps_the_notes_bytes() {
    let fixture = Fixture::new();
    fixture.config("hades");
    let text = "[environments.hades]\nnotes = '''\nraw\r\nlines'''\nprogress = \"beaten\"\n";
    fixture.write(text);
    set_favorite_for(&fixture.paths, "hades", None, true).unwrap();
    assert_eq!(
        fixture.read(),
        format!("schema_version = 1\n{text}favorite = true\n")
    );
}

#[test]
fn set_progress_for_sets_replaces_and_skips_no_ops() {
    let fixture = Fixture::new();
    commented(&fixture);
    for progress in Progress::ALL {
        assert_eq!(
            set_progress_for(&fixture.paths, "hades", added(), Some(progress)).unwrap(),
            Guarded::Set(true)
        );
        let before = fixture.read();
        assert_eq!(
            set_progress_for(&fixture.paths, "hades", added(), Some(progress)).unwrap(),
            Guarded::Set(false)
        );
        assert_eq!(fixture.read(), before);
        assert_eq!(fixture.entry("hades").progress, Some(progress));
    }
    // An unknown value reads as none, but clearing still removes it.
    fixture.write(&format!(
        "[environments.hades]\nadded = {ADDED}\nprogress = \"later\"\n"
    ));
    assert_eq!(
        set_progress_for(&fixture.paths, "hades", added(), None).unwrap(),
        Guarded::Set(true)
    );
    assert!(!fixture.read().contains("progress"));
}

#[test]
fn guarded_setters_write_nothing_for_a_gone_or_recreated_environment() {
    let fixture = Fixture::new();
    let text = format!("[environments.hades]\nadded = {ADDED}\n");
    fixture.write(&text);
    // No config.
    assert_eq!(
        set_progress_for(&fixture.paths, "hades", added(), Some(Progress::Playing)).unwrap(),
        Guarded::Gone
    );
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", added(), None, "x").unwrap(),
        NotesSaved::Gone
    );
    // Made again since its entry was read.
    fixture.config("hades");
    let other = Some("2026-01-01T00:00:00Z".parse().unwrap());
    assert_eq!(
        set_progress_for(&fixture.paths, "hades", other, Some(Progress::Playing)).unwrap(),
        Guarded::Gone
    );
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", other, None, "x").unwrap(),
        NotesSaved::Gone
    );
    assert_eq!(fixture.read(), text);
}

#[test]
fn set_notes_for_refuses_notes_changed_meanwhile() {
    let fixture = Fixture::new();
    commented(&fixture);
    set_notes_for(&fixture.paths, "hades", added(), None, "mine").unwrap();
    let before = fixture.read();
    for from in [None, Some("older")] {
        assert_eq!(
            set_notes_for(&fixture.paths, "hades", added(), from, "theirs").unwrap(),
            NotesSaved::Changed(Some(Arc::from("mine")))
        );
        assert_eq!(fixture.read(), before);
    }
    // Cleared elsewhere.
    set_notes_for(&fixture.paths, "hades", added(), Some("mine"), "").unwrap();
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", added(), Some("mine"), "theirs").unwrap(),
        NotesSaved::Changed(None)
    );
}

#[test]
fn stored_cr_lf_notes_do_not_read_as_changed() {
    let fixture = Fixture::new();
    fixture.config("hades");
    let text = "[environments.hades]\nnotes = \"one\\r\\ntwo\\u0007\"\n";
    fixture.write(text);
    let read = fixture.entry("hades");
    assert_eq!(read.notes.as_deref(), Some("one\ntwo"));
    // A whole-entry write of what was read is a no-op.
    assert!(!put(&fixture.paths, "hades", Some(&read)).unwrap());
    // Saving the same notes, started from what was read, is too.
    assert_eq!(
        set_notes_for(
            &fixture.paths,
            "hades",
            None,
            read.notes.as_deref(),
            "one\ntwo"
        )
        .unwrap(),
        NotesSaved::Set(false)
    );
    assert_eq!(fixture.read(), text);
    // And a real change goes through.
    assert_eq!(
        set_notes_for(
            &fixture.paths,
            "hades",
            None,
            read.notes.as_deref(),
            "three"
        )
        .unwrap(),
        NotesSaved::Set(true)
    );
    assert_eq!(fixture.entry("hades").notes.as_deref(), Some("three"));
}

#[test]
fn saved_notes_are_cleaned_and_empty_ones_remove_the_key() {
    let fixture = Fixture::new();
    fixture.config("hades");
    set_notes_for(
        &fixture.paths,
        "hades",
        None,
        None,
        "\r\n  \n  first\r\n\u{1b}[31msecond\u{7}\tend\r\r\n \n",
    )
    .unwrap();
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[environments.hades]\nnotes = \"  first\\n[31msecond\\tend\"\n"
    );
    let notes = fixture.entry("hades").notes;
    assert_eq!(
        set_notes_for(
            &fixture.paths,
            "hades",
            None,
            notes.as_deref(),
            " \n\u{1b}\n"
        )
        .unwrap(),
        NotesSaved::Set(true)
    );
    assert!(!fixture.read().contains("notes"));
    assert_eq!(fixture.entry("hades").notes, None);
}

#[test]
fn notes_over_the_limit_are_refused_and_never_cut() {
    let fixture = Fixture::new();
    fixture.config("hades");
    fixture.write("schema_version = 1\n");
    let at_limit = "é".repeat(NOTES_MAX_CHARS);
    // Blank lines at the ends don't count, since they're trimmed.
    let padded = format!("\n\n{at_limit}\n\n");
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", None, None, &padded).unwrap(),
        NotesSaved::Set(true)
    );
    assert_eq!(
        fixture.entry("hades").notes.as_deref(),
        Some(at_limit.as_str())
    );
    let before = fixture.read();
    let over = format!("{at_limit}x");
    let error = set_notes_for(&fixture.paths, "hades", None, Some(&at_limit), &over).unwrap_err();
    assert!(
        matches!(error, Error::NotesTooLong { length } if length == NOTES_MAX_CHARS + 1),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        "Notes can be at most 4,000 characters long, and these are 4,001."
    );
    assert_eq!(fixture.read(), before);
    // The count keeps its separator at every size, and has none below 1,000.
    for (length, shown) in [(999, "999"), (12_345, "12,345"), (1_234_567, "1,234,567")] {
        let text = Error::NotesTooLong { length }.to_string();
        assert!(text.ends_with(&format!("these are {shown}.")), "{text}");
    }
}

#[test]
fn put_carries_progress_and_notes_and_replaces_bad_values() {
    let fixture = Fixture::new();
    let entry = Entry {
        favorite: true,
        added: added(),
        progress: Some(Progress::PlanToPlay),
        notes: Some(Arc::from("line one\nline \"two\"")),
        ..Entry::default()
    };
    assert!(put(&fixture.paths, "hades", Some(&entry)).unwrap());
    assert_eq!(
        fixture.read(),
        format!(
            "schema_version = 1\n\n[environments.hades]\nfavorite = true\nadded = {ADDED}\nprogress = \"plan-to-play\"\nnotes = \"line one\\nline \\\"two\\\"\"\n"
        )
    );
    assert_eq!(fixture.entry("hades"), entry);
    assert!(!put(&fixture.paths, "hades", Some(&entry)).unwrap());

    // An unknown progress or notes that aren't text never match, so a put
    // replaces them even when they read the same as the entry.
    for bad in ["progress = \"later\"", "notes = 5"] {
        let plain = Entry {
            added: added(),
            ..Entry::default()
        };
        fixture.write(&format!("[environments.hades]\nadded = {ADDED}\n{bad}\n"));
        assert_eq!(fixture.entry("hades"), plain);
        assert!(put(&fixture.paths, "hades", Some(&plain)).unwrap(), "{bad}");
        assert!(!fixture.read().contains(bad), "{bad}");
    }
}

#[test]
fn a_notes_only_put_writes_just_the_notes() {
    let fixture = Fixture::new();
    let entry = Entry {
        notes: Some(Arc::from("only this")),
        ..Entry::default()
    };
    assert!(put(&fixture.paths, "hades", Some(&entry)).unwrap());
    assert_eq!(
        fixture.read(),
        "schema_version = 1\n\n[environments.hades]\nnotes = \"only this\"\n"
    );
    assert_eq!(fixture.entry("hades"), entry);
    assert!(!put(&fixture.paths, "hades", Some(&entry)).unwrap());
}

#[test]
fn an_entry_round_trips_through_toml_serde_and_reads_bad_values_as_none() {
    let entry = Entry {
        hidden: true,
        progress: Some(Progress::Abandoned),
        notes: Some(Arc::from("a\nb")),
        ..Entry::default()
    };
    let text = toml::to_string(&entry).unwrap();
    assert!(text.contains("progress = \"abandoned\""), "{text}");
    assert_eq!(toml::from_str::<Entry>(&text).unwrap(), entry);
    // None is left out entirely, as an older wineo wrote it.
    assert_eq!(
        toml::to_string(&Entry::default()).unwrap(),
        "favorite = false\nhidden = false\n"
    );
    for bad in [
        "progress = \"later\"\nnotes = 1",
        "progress = 1\nnotes = [\"a\"]",
        "progress = {}\nnotes = \" \\r\\n\"",
    ] {
        let read: Entry = toml::from_str(&format!("hidden = true\n{bad}\n")).unwrap();
        assert_eq!((read.progress, read.notes, read.hidden), (None, None, true));
    }
    let read: Entry = toml::from_str("notes = \"x\\r\\ny\\u001b\"\n").unwrap();
    assert_eq!(read.notes.as_deref(), Some("x\ny"));
}

#[test]
fn replace_notes_for_writes_over_whatever_is_stored() {
    let fixture = Fixture::new();
    commented(&fixture);
    set_notes_for(&fixture.paths, "hades", added(), None, "theirs").unwrap();
    assert_eq!(
        replace_notes_for(&fixture.paths, "hades", added(), "\nmine\n\n").unwrap(),
        Guarded::Set(true)
    );
    assert_eq!(fixture.entry("hades").notes.as_deref(), Some("mine"));
    assert_eq!(
        replace_notes_for(&fixture.paths, "hades", added(), "mine").unwrap(),
        Guarded::Set(false)
    );
    assert!(matches!(
        replace_notes_for(&fixture.paths, "hades", added(), &"x".repeat(NOTES_MAX_CHARS + 1)),
        Err(Error::NotesTooLong { length }) if length == NOTES_MAX_CHARS + 1
    ));
    let before = fixture.read();
    let other = Some("2020-01-01T00:00:00Z".parse().unwrap());
    assert_eq!(
        replace_notes_for(&fixture.paths, "hades", other, "x").unwrap(),
        Guarded::Gone
    );
    fs::remove_file(fixture.paths.environment_config("hades")).unwrap();
    assert_eq!(
        replace_notes_for(&fixture.paths, "hades", added(), "x").unwrap(),
        Guarded::Gone
    );
    assert_eq!(fixture.read(), before);
    assert_eq!(
        replace_notes_for(&fixture.paths, "hades", added(), "").unwrap(),
        Guarded::Gone
    );
}

#[test]
fn clear_stray_notes_needs_the_entry_and_not_the_config() {
    let fixture = Fixture::new();
    let text = format!(
        "schema_version = 1\n[environments.gone]\nadded = {ADDED} # made\nnotes = \"x\"\nfuture = 1\n"
    );
    fixture.write(&text);
    let other = Some("2020-01-01T00:00:00Z".parse().unwrap());
    assert_eq!(
        clear_stray_notes(&fixture.paths, "gone", other).unwrap(),
        Guarded::Gone
    );
    assert_eq!(
        clear_stray_notes(&fixture.paths, "never", None).unwrap(),
        Guarded::Gone
    );
    assert_eq!(fixture.read(), text);
    assert_eq!(
        clear_stray_notes(&fixture.paths, "gone", added()).unwrap(),
        Guarded::Set(true)
    );
    assert_eq!(
        fixture.read(),
        format!("schema_version = 1\n[environments.gone]\nadded = {ADDED} # made\nfuture = 1\n")
    );
    assert_eq!(
        clear_stray_notes(&fixture.paths, "gone", added()).unwrap(),
        Guarded::Set(false)
    );
}

#[test]
fn a_save_started_from_the_stored_form_is_not_a_conflict() {
    let fixture = Fixture::new();
    fixture.config("hades");
    let typed = "\n  first\n\nlast\n\n\n";
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", None, None, typed).unwrap(),
        NotesSaved::Set(true)
    );
    let stored = clean_notes(typed);
    assert_eq!(stored.as_deref(), Some("  first\n\nlast"));
    assert_eq!(fixture.entry("hades").notes.as_deref(), stored.as_deref());
    assert_eq!(
        set_notes_for(&fixture.paths, "hades", None, stored.as_deref(), "next").unwrap(),
        NotesSaved::Set(true)
    );
}

#[test]
fn the_edit_file_is_new_private_and_named_after_the_environment() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let first = write_notes_edit_file(&fixture.paths, "hades", Some("a\nb")).unwrap();
    let second = write_notes_edit_file(&fixture.paths, "hades", None).unwrap();
    assert_ne!(first, second);
    assert_eq!(first.parent().unwrap(), fixture.paths.notes_edit_dir());
    assert_eq!(fs::read_to_string(&first).unwrap(), "a\nb\n");
    assert_eq!(fs::read_to_string(&second).unwrap(), "");
    assert_eq!(mode(&first), 0o600);
    assert_eq!(mode(&fixture.paths.notes_edit_dir()), 0o700);
    let name = first.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("hades-") && name.ends_with(".txt"),
        "{name}"
    );
    assert_eq!(name.len(), "hades-".len() + 8 + ".txt".len());

    let long = "n".repeat(250);
    let path = write_notes_edit_file(&fixture.paths, &long, Some("x")).unwrap();
    let name = path.file_name().unwrap().to_str().unwrap();
    assert_eq!(name.len(), 255);
    assert!(name.starts_with(&"n".repeat(242)), "{name}");
}

#[test]
fn clear_stray_notes_never_clears_a_real_environment() {
    let fixture = Fixture::new();
    let text =
        format!("schema_version = 1\n[environments.hades]\nadded = {ADDED}\nnotes = \"mine\"\n");
    fixture.write(&text);
    fixture.config("hades");
    assert_eq!(
        clear_stray_notes(&fixture.paths, "hades", added()).unwrap(),
        Guarded::Gone
    );
    assert_eq!(fixture.read(), text);
    fs::remove_file(fixture.paths.environment_config("hades")).unwrap();
    assert_eq!(
        clear_stray_notes(&fixture.paths, "hades", added()).unwrap(),
        Guarded::Set(true)
    );
    assert_eq!(fixture.entry("hades").notes, None);
}

/// A library entry for `hades` whose config is gone, with everything set.
fn stray_with(fixture: &Fixture, notes: &str) -> Entry {
    let entry = Entry {
        favorite: true,
        added: added(),
        progress: Some(Progress::Playing),
        notes: Some(Arc::from(notes)),
        ..Entry::default()
    };
    put(&fixture.paths, "hades", Some(&entry)).unwrap();
    entry
}

/// The files in the restore-notes folder, with their text.
fn saved_notes(fixture: &Fixture) -> Vec<(std::path::PathBuf, String)> {
    match fs::read_dir(fixture.paths.restore_notes_dir()) {
        Ok(entries) => entries
            .map(|entry| {
                let path = entry.unwrap().path();
                let text = fs::read_to_string(&path).unwrap();
                (path, text)
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

#[test]
fn a_new_entry_over_a_stray_with_notes_saves_them_and_names_the_file() {
    let fixture = Fixture::new();
    let notes = "line one\n\"two\" \\ three\ttab";
    stray_with(&fixture, notes);

    let (id, warning) = fresh_noting(&fixture.paths, "hades").unwrap();
    let files = saved_notes(&fixture);
    assert_eq!(files.len(), 1, "{files:?}");
    let (path, text) = &files[0];
    assert_eq!(text, &format!("{notes}\n"));
    assert_eq!(fs::metadata(path).unwrap().mode() & 0o777, 0o600);
    let file_name = path.file_name().unwrap().to_str().unwrap();
    assert!(
        file_name.starts_with("hades-") && file_name.ends_with(".txt"),
        "{file_name}"
    );
    assert_eq!(
        warning.map(|warning| warning.to_string()).as_deref(),
        Some(
            format!(
                "The name hades had notes from an environment that's gone. They're saved in {}.",
                path.display()
            )
            .as_str()
        )
    );
    // The new environment starts with neither, and nothing else carries over.
    let entry = fixture.entry("hades");
    assert_eq!(entry.id, Some(id));
    assert_eq!(entry.progress, None);
    assert_eq!(entry.notes, None);
    assert!(!entry.favorite);
    assert!(!fixture.read().contains("notes"));
}

#[test]
fn a_new_entry_over_a_stray_without_notes_warns_of_nothing_and_saves_no_file() {
    let fixture = Fixture::new();
    let entry = Entry {
        favorite: true,
        progress: Some(Progress::Beaten),
        ..Entry::default()
    };
    put(&fixture.paths, "hades", Some(&entry)).unwrap();
    let (_, warning) = fresh_noting(&fixture.paths, "hades").unwrap();
    assert_eq!(warning, None);
    assert!(!fixture.paths.restore_notes_dir().exists());
    assert_eq!(fixture.entry("hades").progress, None);

    // Notes that read as none (blank) aren't notes to save either.
    fixture.write("schema_version = 1\n[environments.hades]\nnotes = \"  \\n \"\n");
    let (_, warning) = fresh_noting(&fixture.paths, "hades").unwrap();
    assert_eq!(warning, None);
    assert!(!fixture.paths.restore_notes_dir().exists());
}

#[test]
fn a_new_entry_with_no_old_one_saves_nothing() {
    let fixture = Fixture::new();
    let (_, warning) = fresh_noting(&fixture.paths, "hades").unwrap();
    assert_eq!(warning, None);
    assert!(!fixture.paths.restore_notes_dir().exists());
}

#[test]
fn an_unwritable_notes_file_puts_the_notes_in_the_warning_and_still_replaces_the_entry() {
    for (notes, shown) in [
        (
            "short\nnotes".to_owned(),
            " Here they are:\nshort\nnotes".to_owned(),
        ),
        (
            "x".repeat(600),
            format!(" They begin, cut to 500 characters:\n{}", "x".repeat(500)),
        ),
        // Two bytes a character, so a cut by bytes would land mid-character.
        (
            "\u{e9}".repeat(501),
            format!(
                " They begin, cut to 500 characters:\n{}",
                "\u{e9}".repeat(500)
            ),
        ),
    ] {
        let fixture = Fixture::new();
        // A file where the folder would go, so it can't be made.
        let dir = fixture.paths.restore_notes_dir();
        fs::create_dir_all(dir.parent().unwrap()).unwrap();
        fs::write(&dir, "").unwrap();
        stray_with(&fixture, &notes);

        let (id, warning) = fresh_noting(&fixture.paths, "hades").unwrap();
        let warning = warning.unwrap().to_string();
        assert!(
            warning.starts_with(
                "The name hades had notes from an environment that's gone. They couldn't be saved to a file: failed to create "
            ),
            "{warning}"
        );
        assert!(warning.ends_with(&shown), "{warning}");
        let entry = fixture.entry("hades");
        assert_eq!(entry.id, Some(id));
        assert_eq!(entry.notes, None);
        assert_eq!(entry.progress, None);
    }
}

#[test]
fn a_failed_swap_takes_the_notes_file_back_and_keeps_the_old_entry() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    stray_with(&fixture, "mine");
    let before = fixture.read();
    let dir = fixture.paths.library_file().parent().unwrap().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    let result = fresh_noting(&fixture.paths, "hades");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    if result.is_ok() {
        // Permissions don't bind this user (root), so the swap can't fail.
        return;
    }
    assert_eq!(fixture.read(), before);
    assert_eq!(saved_notes(&fixture), Vec::new());
}

#[test]
fn copying_an_entry_replaces_a_strays_notes_only_when_they_differ() {
    let fixture = Fixture::new();
    let copied = Entry {
        notes: Some(Arc::from("same")),
        progress: Some(Progress::Completed),
        ..Entry::default()
    };
    stray_with(&fixture, "same");
    let (_, warning) = put_saving_notes(&fixture.paths, "hades", Some(&copied)).unwrap();
    assert_eq!(warning, None);
    assert_eq!(saved_notes(&fixture), Vec::new());
    assert_eq!(fixture.entry("hades"), copied);

    // Different notes are saved, and the copy's own replace them.
    let other = Entry {
        notes: Some(Arc::from("other")),
        ..Entry::default()
    };
    let (changed, warning) = put_saving_notes(&fixture.paths, "hades", Some(&other)).unwrap();
    assert!(changed);
    assert!(warning.unwrap().to_string().contains("They're saved in "));
    let files = saved_notes(&fixture);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].1, "same\n");
    assert_eq!(fixture.entry("hades"), other);

    // A copy that has no entry at all clears the stray's, saving them too.
    let (changed, warning) = put_saving_notes(&fixture.paths, "hades", None).unwrap();
    assert!(changed);
    assert!(warning.unwrap().to_string().contains("They're saved in "));
    let mut texts: Vec<String> = saved_notes(&fixture)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    texts.sort();
    assert_eq!(texts, ["other\n", "same\n"]);
    assert!(!load(&fixture.paths).environments.contains_key("hades"));
}

#[test]
fn a_long_name_is_cut_so_the_replaced_notes_file_still_fits() {
    let fixture = Fixture::new();
    // The longest name a config file allows; with the stamp it's past 255.
    let name = "n".repeat(250);
    let entry = Entry {
        notes: Some(Arc::from("mine")),
        ..Entry::default()
    };
    put(&fixture.paths, &name, Some(&entry)).unwrap();
    let (_, warning) = fresh_noting(&fixture.paths, &name).unwrap();
    assert!(warning.unwrap().to_string().contains("They're saved in "));
    let files = saved_notes(&fixture);
    assert_eq!(files.len(), 1);
    let file_name = files[0].0.file_name().unwrap().to_str().unwrap();
    assert_eq!(file_name.len(), 255);
    assert_eq!(files[0].1, "mine\n");
}
