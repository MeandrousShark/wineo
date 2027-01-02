use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use tempfile::TempDir;

use super::super::{Entry, inspect, load, put, repair};
use super::*;

const WINE: &str = "runner = \"system\"\narch = \"win64\"\nprefix = \"~/p\"\n";
const STEAM: &str = "kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"7\"\n";
const NATIVE: &str = "kind = \"native\"\n";
const EMULATED: &str =
    "kind = \"native\"\n[emulation]\nemulator = \"dolphin\"\nrom = \"/rom.iso\"\n";
const ADDED: &str = "2026-11-02T18:04:11Z";

struct Fixture {
    _root: TempDir,
    paths: Paths,
}

impl Fixture {
    /// One environment called `game`, with this config.
    fn new(config: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| root.path().into())).unwrap();
        let file = paths.environment_config("game");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("schema_version = 1\n{config}")).unwrap();
        let f = Self { _root: root, paths };
        f.write(&format!("[environments.game]\nadded = {ADDED}\n"));
        f
    }

    fn write(&self, text: &str) {
        let text = format!("schema_version = 1\n{text}");
        fs::write(self.paths.library_file(), text).unwrap();
    }

    fn read(&self) -> String {
        fs::read_to_string(self.paths.library_file()).unwrap()
    }

    fn set(&self, number: Option<&str>) -> Result<Guarded> {
        let app_id = number.map(|number| AppId::parse(number).unwrap());
        set_app_id_for(&self.paths, "game", added(), app_id)
    }

    fn app_id(&self) -> Option<u32> {
        load(&self.paths).environments["game"]
            .app_id
            .map(AppId::get)
    }

    fn findings(&self) -> Vec<String> {
        let findings = inspect(&self.paths).findings.into_iter();
        findings
            .map(|finding| finding.message.to_string())
            .collect()
    }
}

fn added() -> Option<Timestamp> {
    Some(ADDED.parse().unwrap())
}

#[test]
fn a_number_is_digits_that_do_not_start_with_zero() {
    for (text, number) in [("1", 1), ("1145360", 1_145_360), ("4294967295", u32::MAX)] {
        assert_eq!(AppId::parse(text).map(AppId::get), Some(number));
        assert_eq!(AppId::parse(text).unwrap().to_string(), text);
    }
    for bad in [
        "",
        "0",
        "0007",
        "00",
        "+7",
        "-7",
        " 7",
        "7 ",
        "7.0",
        "0x7",
        "4294967296",
        "\u{0667}",
        "auto",
    ] {
        assert_eq!(AppId::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn a_number_is_saved_as_text_changed_and_cleared_in_place() {
    let f = Fixture::new(WINE);
    f.write(&format!(
        "# mine\n[environments.game]\nadded = {ADDED} # made\nfuture = 1\n"
    ));
    let before = f.read();
    assert_eq!(f.set(None).unwrap(), Guarded::Set(false));
    assert_eq!(f.read(), before);
    assert_eq!(f.set(Some("1145360")).unwrap(), Guarded::Set(true));
    assert_eq!(f.read(), format!("{before}app_id = \"1145360\"\n"));
    assert_eq!(f.app_id(), Some(1_145_360));
    assert_eq!(f.set(Some("1145360")).unwrap(), Guarded::Set(false));
    assert_eq!(f.set(Some("7")).unwrap(), Guarded::Set(true));
    assert_eq!(f.read(), format!("{before}app_id = \"7\"\n"));
    assert_eq!(f.set(None).unwrap(), Guarded::Set(true));
    assert_eq!(f.read(), before);
    assert_eq!(f.app_id(), None);
}

#[test]
fn steam_native_and_emulated_games_refuse_one_and_can_lose_it() {
    for (config, why, said) in [
        (
            STEAM,
            NoAppId::Steam,
            "A Steam game has its own Steam number, so it can't be given one.",
        ),
        (
            NATIVE,
            NoAppId::Native,
            "A native game can't be given a Steam number. Only Windows games can.",
        ),
        (
            EMULATED,
            NoAppId::Emulated,
            "An emulated game can't be given a Steam number. Only Windows games can.",
        ),
    ] {
        let f = Fixture::new(config);
        let before = f.read();
        let error = f.set(Some("8")).unwrap_err();
        assert!(matches!(error, Error::AppIdRefused(it) if it == why));
        assert_eq!(error.to_string(), said);
        assert_eq!(why.message().to_string(), said);
        assert_eq!(f.read(), before);
        // One written by hand, or from when it was another kind of game.
        f.write(&format!(
            "[environments.game]\nadded = {ADDED}\napp_id = \"8\"\n"
        ));
        assert_eq!(f.set(None).unwrap(), Guarded::Set(true));
        assert_eq!(f.read(), before);
    }
}

#[test]
fn windows_games_from_any_store_take_one() {
    for more in ["", "gog_id = \"1\"\n", "epic_id = \"Min\"\n"] {
        let f = Fixture::new(&format!("{WINE}{more}"));
        assert_eq!(f.set(Some("8")).unwrap(), Guarded::Set(true), "{more}");
    }
    let proton = Fixture::new("runner = \"proton-ge\"\narch = \"win64\"\nprefix = \"~/p\"\n");
    assert_eq!(proton.set(Some("8")).unwrap(), Guarded::Set(true));
}

#[test]
fn a_save_that_fails_says_so_and_changes_nothing() {
    let f = Fixture::new(WINE);
    f.set(Some("7")).unwrap();
    let good = f.read();
    for number in [Some("8"), None] {
        let broken = format!("{good}[broken\n");
        fs::write(f.paths.library_file(), &broken).unwrap();
        let error = f.set(number).unwrap_err();
        assert!(matches!(error, Error::LibraryUnreadable { .. }), "{error}");
        assert_eq!(f.read(), broken);

        fs::write(f.paths.library_file(), &good).unwrap();
        let folder = f.paths.library_file().parent().unwrap().to_owned();
        let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        mode(0o500);
        // Root can write all the same.
        let can_write = fs::write(folder.join("probe"), "").is_ok();
        let result = f.set(number);
        mode(0o700);
        if !can_write {
            result.unwrap_err();
            assert_eq!(f.read(), good);
            assert_eq!(f.app_id(), Some(7));
        }
    }
}

#[test]
fn a_game_that_is_gone_or_was_made_again_gets_no_number() {
    let f = Fixture::new(WINE);
    let before = f.read();
    let app_id = AppId::parse("7");
    let other = Some("2020-01-01T00:00:00Z".parse().unwrap());
    let set = |added| set_app_id_for(&f.paths, "game", added, app_id).unwrap();
    assert_eq!(set(other), Guarded::Gone);
    fs::remove_file(f.paths.environment_config("game")).unwrap();
    assert_eq!(set(added()), Guarded::Gone);
    assert_eq!(f.read(), before);
}

const DAMAGED: [&str; 7] = [
    "\"0007\"",
    "\"0\"",
    "\"4294967296\"",
    "\"hades\"",
    "1145360",
    "[\"7\"]",
    "{ a = 1 }",
];

#[test]
fn a_damaged_number_is_ignored_reported_and_replaced() {
    for damaged in DAMAGED {
        let f = Fixture::new(WINE);
        let text = format!("[environments.game]\nadded = {ADDED}\napp_id = {damaged}\n");
        f.write(&text);
        assert_eq!(f.app_id(), None, "{damaged}");
        assert_eq!(
            f.findings(),
            [format!(
                "library.toml: environments.game.app_id: expected a Steam number in quotes, with no 0 in front, found {damaged}"
            )]
        );
        // The game itself has nothing to do with it.
        Environment::load(&f.paths, "game").unwrap();
        assert_eq!(f.set(None).unwrap(), Guarded::Set(true), "{damaged}");
        assert!(!f.read().contains("app_id"));
        f.write(&text);
        assert_eq!(f.set(Some("7")).unwrap(), Guarded::Set(true), "{damaged}");
        assert_eq!(f.app_id(), Some(7));
        assert_eq!(f.findings(), [""; 0]);

        f.write(&text);
        let entry = load(&f.paths).environments["game"].clone();
        assert!(put(&f.paths, "game", Some(&entry)).unwrap(), "{damaged}");
        assert!(!f.read().contains("app_id"));
    }
}

#[test]
fn a_number_on_a_game_that_cannot_have_one_is_reported() {
    for (config, reason) in [
        (STEAM, NoAppId::Steam),
        (NATIVE, NoAppId::Native),
        (EMULATED, NoAppId::Emulated),
    ] {
        let f = Fixture::new(config);
        f.write("[environments.game]\napp_id = \"8\"\n[environments.gone]\napp_id = \"8\"\n");
        assert_eq!(
            f.findings(),
            [format!(
                "library.toml: environments.game.app_id: ignored. {}",
                reason.message()
            )]
        );
        f.write("[environments.game]\napp_id = \"08\"\n");
        let findings = f.findings();
        assert_eq!(findings.len(), 1, "said once: {findings:?}");
    }
}

#[test]
fn an_entry_carries_its_number_as_text() {
    let f = Fixture::new(WINE);
    let entry = Entry {
        app_id: AppId::parse("1145360"),
        ..Entry::default()
    };
    assert!(put(&f.paths, "game", Some(&entry)).unwrap());
    assert!(!put(&f.paths, "game", Some(&entry)).unwrap());
    assert!(f.read().contains("app_id = \"1145360\""));
    assert_eq!(load(&f.paths).environments["game"], entry);
    let other = Entry {
        app_id: AppId::parse("7"),
        ..Entry::default()
    };
    assert!(put(&f.paths, "game", Some(&other)).unwrap());
    assert!(put(&f.paths, "game", Some(&Entry::default())).unwrap());
    assert_eq!(f.app_id(), None);

    // As in a trash manifest.
    let text = toml::to_string(&entry).unwrap();
    assert!(text.contains("app_id = \"1145360\""), "{text}");
    assert_eq!(toml::from_str::<Entry>(&text).unwrap(), entry);
    for damaged in DAMAGED {
        let read: Entry = toml::from_str(&format!("hidden = true\napp_id = {damaged}\n")).unwrap();
        assert_eq!((read.hidden, read.app_id), (true, None), "{damaged}");
    }
}

/// As for a progress value: any text is kept, since a newer wineo may know
/// it, and `validate` is where it's reported.
#[test]
fn repair_keeps_any_text_and_drops_the_rest() {
    let entries = "[environments.a]\napp_id = \"7\"\n[environments.b]\napp_id = \"0007\"\n[environments.c]\napp_id = 7\nfavorite = true\n";
    for text in [
        format!("{entries}this is broken\n"),
        format!("this is broken\n{entries}"),
    ] {
        let f = Fixture::new(WINE);
        f.write(&text);
        repair(&f.paths).unwrap().unwrap();
        let text = f.read();
        assert!(text.contains("app_id = \"0007\""), "{text}");
        assert!(!text.contains("app_id = 7"), "{text}");
        let entries = load(&f.paths).environments;
        assert_eq!(entries["a"].app_id, AppId::parse("7"));
        assert_eq!(entries["b"].app_id, None);
        assert!(entries["c"].favorite);
    }
}
