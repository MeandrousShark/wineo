use std::fs;

use super::super::{Entry, inspect, load, put, repair};
use super::*;

const ADDED: &str = "2026-11-02T18:04:11Z";

fn setup() -> (tempfile::TempDir, Paths) {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
    let config = paths.environment_config("pubg");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, "").unwrap();
    (root, paths)
}

fn write(paths: &Paths, text: &str) {
    fs::write(paths.library_file(), text).unwrap();
}

fn read_file(paths: &Paths) -> String {
    fs::read_to_string(paths.library_file()).unwrap()
}

fn texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

fn accepted(paths: &Paths) -> Vec<String> {
    load(paths).environments["pubg"].anticheat_accepted.clone()
}

#[test]
fn it_is_set_beside_what_is_there_and_removed_again() {
    let (_root, paths) = setup();
    let text =
        format!("schema_version = 1\n\n[environments.pubg]\nadded = {ADDED} # made\nfuture = 1\n");
    write(&paths, &text);
    let added = Some(ADDED.parse().unwrap());
    let set =
        |from, to: &[&str]| set_anticheat_accepted_for(&paths, "pubg", added, from, &texts(to));
    assert_eq!(set(None, &["a", "b"]).unwrap(), Guarded::Set(true));
    assert_eq!(
        read_file(&paths),
        format!("{text}anticheat_accepted = [\"a\", \"b\"]\n")
    );
    assert_eq!(accepted(&paths), ["a", "b"]);
    assert_eq!(set(None, &["a", "b"]).unwrap(), Guarded::Set(false));
    // Somebody else chose since.
    let old = texts(&["a"]);
    assert_eq!(set(Some(&old), &[]).unwrap(), Guarded::Set(false));
    assert_eq!(accepted(&paths), ["a", "b"]);
    let now = texts(&["a", "b"]);
    assert_eq!(set(Some(&now), &[]).unwrap(), Guarded::Set(true));
    assert_eq!(read_file(&paths), text);
}

#[test]
fn nothing_is_saved_for_a_game_that_is_gone_or_another_or_in_a_damaged_file() {
    let (_root, paths) = setup();
    let text = format!("schema_version = 1\n[environments.pubg]\nadded = {ADDED}\n");
    write(&paths, &text);
    let set = |added| set_anticheat_accepted_for(&paths, "pubg", added, None, &texts(&["a"]));
    assert_eq!(set(None).unwrap(), Guarded::Gone);
    fs::remove_file(paths.environment_config("pubg")).unwrap();
    let added = Some(ADDED.parse().unwrap());
    assert_eq!(set(added).unwrap(), Guarded::Gone);
    assert_eq!(read_file(&paths), text);
    write(&paths, "[broken");
    assert!(set(added).is_err());
    assert_eq!(read_file(&paths), "[broken");
}

#[test]
fn a_damaged_value_is_none_and_validate_says_so() {
    let (_root, paths) = setup();
    for bad in ["\"a\"", "1", "[\"a\", 1]", "{ a = 1 }"] {
        let text = format!("schema_version = 1\n[environments.pubg]\nanticheat_accepted = {bad}\n");
        write(&paths, &text);
        assert!(accepted(&paths).is_empty(), "{bad}");
        let findings = inspect(&paths).findings;
        let [finding] = &findings[..] else {
            panic!("{bad} {findings:?}");
        };
        assert_eq!(
            finding.message.to_string(),
            format!(
                "library.toml: environments.pubg.anticheat_accepted: expected a list of text, found {bad}"
            )
        );
        // A whole-entry write replaces it, though it reads the same.
        assert!(put(&paths, "pubg", Some(&Entry::default())).unwrap());
        assert!(!read_file(&paths).contains("anticheat"), "{bad}");
        let read: Entry = toml::from_str(&format!("anticheat_accepted = {bad}\n")).unwrap();
        assert_eq!(read, Entry::default(), "{bad}");
    }
    write(
        &paths,
        "schema_version = 1\n[environments.pubg]\nanticheat_accepted = [\"a\"]\n",
    );
    assert_eq!(inspect(&paths).findings, []);
}

#[test]
fn an_entry_carries_it_whatever_is_in_it() {
    let (_root, paths) = setup();
    let entry = Entry {
        anticheat_accepted: texts(&["pubg", "新天上碑", "a\n\"b\" \\ ]"]),
        ..Entry::default()
    };
    assert!(put(&paths, "pubg", Some(&entry)).unwrap());
    assert_eq!(load(&paths).environments["pubg"], entry);
    assert!(!put(&paths, "pubg", Some(&entry)).unwrap());
    // Each value is on one line, which a repair of a damaged file needs.
    assert_eq!(read_file(&paths).lines().count(), 4);
    let text = toml::to_string(&entry).unwrap();
    assert_eq!(toml::from_str::<Entry>(&text).unwrap(), entry);
    let text = toml::to_string(&Entry::default()).unwrap();
    assert!(!text.contains("anticheat"), "{text}");
}

#[test]
fn a_repair_keeps_it_and_drops_a_damaged_one() {
    for (before, after) in [("this is broken\n", ""), ("", "this is broken\n")] {
        let (_root, paths) = setup();
        write(
            &paths,
            &format!(
                "{before}[environments.pubg]\nanticheat_accepted = [\"a\", \"b\"]\n[environments.other]\nanticheat_accepted = [1]\nfavorite = true\n{after}"
            ),
        );
        repair(&paths).unwrap().unwrap();
        assert_eq!(accepted(&paths), ["a", "b"]);
        let text = read_file(&paths);
        assert_eq!(text.matches("anticheat_accepted").count(), 1, "{text}");
        assert!(load(&paths).environments["other"].favorite);
    }
}
