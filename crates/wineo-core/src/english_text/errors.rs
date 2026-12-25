//! `Error`'s own sentences, in each form.

use std::io;
use std::path::{Path, PathBuf};

use super::each;
use crate::config::{Arch, GlobalConfig, Launcher};
use crate::error::{
    ArtOutcome, Before, Error, NoPrefix, PrefixOwner, Subject, Work, chain, one_line,
};
use crate::external_runners::Source;
use crate::hooks::Phase;
use crate::operation::Operation;
use crate::text::Text;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn a_missing_runner_lists_what_is_installed() {
    let missing = |name: &str, installed: &[&str]| Error::UnknownRunner {
        name: name.into(),
        installed: strings(installed),
        root: "/data/runners".into(),
    };
    each([
        (
            missing("GE", &[]),
            "runner `GE` is not installed, and nothing is installed in /data/runners",
        ),
        (
            missing("GE", &["wine"]),
            "runner `GE` is not installed, installed runners are: wine",
        ),
        (
            missing("GE", &["wine", "a-9", "B-10"]),
            "runner `GE` is not installed, installed runners are: wine, a-9, B-10",
        ),
        (
            missing("crossover", &[]),
            "runner `crossover` is not installed, and nothing is installed in /data/runners. CrossOver runs on macOS only.",
        ),
        (
            missing("crossover-preview", &["wine", "a-9"]),
            "runner `crossover-preview` is not installed, installed runners are: wine, a-9. CrossOver runs on macOS only.",
        ),
    ]);
}

#[test]
fn a_missing_build_or_template_lists_what_is_installed() {
    let build = |installed: &[&str]| Error::UnknownBuild {
        component: "dxvk",
        name: "2.4".into(),
        installed: strings(installed),
        root: "/data/dxvk".into(),
    };
    each([
        (
            build(&[]),
            "dxvk build `2.4` is not installed, and nothing is installed in /data/dxvk\nGet one with: wineo dxvk download",
        ),
        (
            build(&["2.3"]),
            "dxvk build `2.4` is not installed, installed builds are: 2.3\nGet one with: wineo dxvk download",
        ),
        (
            build(&["2.3", "2.10"]),
            "dxvk build `2.4` is not installed, installed builds are: 2.3, 2.10\nGet one with: wineo dxvk download",
        ),
        (
            Error::NoBuilds {
                component: "vkd3d",
                root: "/data/vkd3d".into(),
            },
            "no vkd3d builds are installed, so `latest` has nothing to pick. Extract one into /data/vkd3d\nGet one with: wineo vkd3d download",
        ),
    ]);
    let template = |available: &[&str]| Error::UnknownTemplate {
        name: "work".into(),
        available: strings(available),
        dir: "/config/templates".into(),
    };
    each([
        (
            template(&[]),
            "there is no template `work`, and none are installed in /config/templates",
        ),
        (
            template(&["gaming"]),
            "there is no template `work`, the templates are: gaming",
        ),
        (
            template(&["gaming", "old"]),
            "there is no template `work`, the templates are: gaming, old",
        ),
    ]);
}

#[test]
fn a_busy_environment_says_what_is_being_done() {
    let busy = |subject: Subject, holder: Option<Operation>, holder_label: Text| Error::Busy {
        subject,
        holder,
        holder_label,
    };
    let held = |operation: Operation| {
        busy(
            Subject::Environment("game".into()),
            Some(operation),
            operation.describe(),
        )
    };
    each([
        (
            held(Operation::Create),
            "environment `game` is busy: it is being created",
        ),
        (
            held(Operation::Remove),
            "environment `game` is busy: it is being removed",
        ),
        (
            held(Operation::Winetricks),
            "environment `game` is busy: winetricks is running",
        ),
        (
            held(Operation::Configure),
            "environment `game` is busy: its prefix is being changed",
        ),
        (
            held(Operation::Launch),
            "environment `game` is busy: a program is running in it",
        ),
        (
            held(Operation::Install),
            "environment `game` is busy: an installer is running in it",
        ),
        (
            held(Operation::Cleanup),
            "environment `game` is busy: what an installer left running is being stopped",
        ),
        (
            held(Operation::Snapshot),
            "environment `game` is busy: a snapshot operation is running",
        ),
        (
            held(Operation::Copy),
            "environment `game` is busy: it is being copied to a portable folder",
        ),
        (
            held(Operation::Trash),
            "environment `game` is busy: its trash entry is being changed",
        ),
        (
            held(Operation::Migrate),
            "environment `game` is busy: a GOG game is being migrated to it",
        ),
        (
            held(Operation::Update),
            "environment `game` is busy: its GOG game is being updated",
        ),
        (
            held(Operation::Hook(Phase::Before)),
            "game is busy running its before hook",
        ),
        (
            held(Operation::Hook(Phase::After)),
            "game is busy running its after hook",
        ),
        (
            busy(
                Subject::Prefix("/p/game".into()),
                Some(Operation::Hook(Phase::Before)),
                Operation::Hook(Phase::Before).describe(),
            ),
            "prefix /p/game is busy running its before hook",
        ),
        (
            busy(
                Subject::Prefix("/p/game".into()),
                None,
                Text::plain("another command is using it"),
            ),
            "prefix /p/game is busy: another command is using it",
        ),
    ]);
}

#[test]
fn unreadable_configs_are_counted_and_listed_a_line_each() {
    let kept = |errors: &[&str]| Error::UnreadableConfigs {
        name: "GE-Proton9-20".into(),
        errors: errors
            .iter()
            .map(|error| Text::plain(*error).into())
            .collect(),
    };
    each([
        (
            kept(&[]),
            "GE-Proton9-20 is kept, since 0 configs can't be read",
        ),
        (
            kept(&["invalid config /c/a.toml: one\ntwo\n"]),
            "GE-Proton9-20 is kept, since a config can't be read\ninvalid config /c/a.toml: one\ntwo\n",
        ),
        (
            kept(&["first", "second"]),
            "GE-Proton9-20 is kept, since 2 configs can't be read\nfirst\nsecond",
        ),
    ]);
    let many = Error::UnreadableConfigs {
        name: "wine".into(),
        errors: (0..1000).map(|_| Text::plain("x").into()).collect(),
    };
    assert_eq!(
        many.to_string(),
        format!(
            "wine is kept, since 1000 configs can't be read{}",
            "\nx".repeat(1000)
        )
    );
}

#[test]
fn note_lengths_are_grouped_in_thousands() {
    let long = |length| Error::NotesTooLong { length };
    each([
        (
            long(0),
            "Notes can be at most 4,000 characters long, and these are 0.",
        ),
        (
            long(1),
            "Notes can be at most 4,000 characters long, and these are 1.",
        ),
        (
            long(2),
            "Notes can be at most 4,000 characters long, and these are 2.",
        ),
        (
            long(999),
            "Notes can be at most 4,000 characters long, and these are 999.",
        ),
        (
            long(1000),
            "Notes can be at most 4,000 characters long, and these are 1,000.",
        ),
        (
            long(1_234_567),
            "Notes can be at most 4,000 characters long, and these are 1,234,567.",
        ),
    ]);
}

#[test]
fn an_environment_without_a_prefix_says_who_has_it() {
    let no_prefix = |owner| {
        Error::NoPrefix(NoPrefix {
            name: "game".into(),
            owner,
        })
    };
    each([
        (
            no_prefix(PrefixOwner::None),
            "game is a native environment, so it has no prefix",
        ),
        (
            no_prefix(PrefixOwner::Launcher(Launcher::Steam)),
            "Steam manages game's prefix.",
        ),
    ]);
}

#[test]
fn a_failed_prefix_names_its_reason_when_wine_gave_one() {
    let failed = |reason: Option<&str>| Error::PrefixCreation {
        reason: reason.map(Into::into),
        log: "/state/create.log".into(),
    };
    each([
        (
            failed(None),
            "wine failed to create the prefix, full output in /state/create.log",
        ),
        (
            failed(Some("could not load kernel32.dll, status c0000135")),
            "wine failed to create the prefix: could not load kernel32.dll, status c0000135, full output in /state/create.log",
        ),
    ]);
}

#[test]
fn a_config_error_keeps_the_parsers_lines_and_wineos_hint() {
    let path = Path::new("/c/config.toml");
    let unknown = GlobalConfig::parse(path, "[epic]\nnope = 1\n").unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "invalid config /c/config.toml: TOML parse error at line 2, column 1\n  |\n2 | nope = 1\n  | ^^^^\nunknown field `nope`, expected `legendary`\nA newer version of wineo may have written it; update wineo or remove the key."
    );
    let syntax = GlobalConfig::parse(path, "stop_timeout = [\n").unwrap_err();
    assert_eq!(syntax.to_string(), "invalid config /c/config.toml");
    assert_eq!(
        chain(&syntax),
        "invalid config /c/config.toml: TOML parse error at line 1, column 17\n  |\n1 | stop_timeout = [\n  |                 ^\nunclosed array, expected `]`\n"
    );
    assert_eq!(
        one_line(chain(&syntax)),
        "invalid config /c/config.toml: TOML parse error at line 1, column 17 | 1 | stop_timeout = [ | ^ unclosed array, expected `]`"
    );
    let newer = GlobalConfig::parse(path, "schema_version = 99\n").unwrap_err();
    assert_eq!(
        newer.to_string(),
        "unsupported schema_version 99 in /c/config.toml\nA newer version of wineo wrote it; update wineo to use this file."
    );
    assert_eq!(
        one_line(&newer),
        "unsupported schema_version 99 in /c/config.toml A newer version of wineo wrote it; update wineo to use this file."
    );
}

/// Sentences with braces, backticks, or quotes a message format could
/// swallow.
#[test]
fn braces_and_backticks_in_a_value_stay_as_written() {
    each([
        (
            Error::InvalidName("{name} `x` {{0}}".into()),
            "invalid name `{name} `x` {{0}}`: use letters, digits, `-`, and `_`",
        ),
        (
            Error::ExeNotFound("/g/{ $exe }.exe".into()),
            "`/g/{ $exe }.exe` does not exist",
        ),
        (
            Error::Emulator(Text::plain("  { leading and trailing }  \n")),
            "  { leading and trailing }  \n",
        ),
        (
            Error::InvalidEnv(Text::plain("one\ntwo {three}\n\nfour")),
            "one\ntwo {three}\n\nfour",
        ),
    ]);
}

#[test]
fn the_plain_sentences() {
    let path = || PathBuf::from("/p/a");
    each([
        (Error::NoHome, "HOME is not set to an absolute path"),
        (Error::EmptyPortable, "the portable folder path is empty"),
        (
            Error::PrefixOutsidePortable(path()),
            "portable prefixes must be directly in /p/a",
        ),
        (
            Error::PortablePrefixRoot(path()),
            "a portable prefix_root must be /p/a",
        ),
        (
            Error::PortableDesktop,
            "desktop entries aren't supported for portable environments",
        ),
        (
            Error::DesktopEntryConflict(path()),
            "unrelated desktop shortcut at /p/a was not overwritten",
        ),
        (
            Error::NonUtf8Path(path()),
            "/p/a is not valid UTF-8, which config files require",
        ),
        (Error::ThemeNameTaken, "Name taken."),
        (
            Error::UnknownTheme("dusk".into()),
            "There is no custom theme `dusk`.",
        ),
        (
            Error::InvalidThemeId("../x".into()),
            "invalid theme id `../x`",
        ),
        (
            Error::PresetNameTaken("Co-op".into()),
            "The name Co-op is taken.",
        ),
        (
            Error::UnknownPreset("Co-op".into()),
            "There is no preset named Co-op.",
        ),
        (
            Error::ConfigInvalid {
                path: path(),
                message: Text::plain("Duplicate tag \"a\".").into(),
            },
            "invalid config /p/a: Duplicate tag \"a\".",
        ),
        (
            Error::UnreadableEnvironments(strings(&["b", "a"])),
            "could not inspect environments: b, a",
        ),
        (
            Error::NestedPrefix {
                inner: "a".into(),
                outer: "b".into(),
            },
            "a's prefix is inside b's prefix. Move one of them first.",
        ),
        (
            Error::PrefixTaken {
                path: path(),
                owner: "b".into(),
            },
            "/p/a is already b's prefix. Pick another directory.",
        ),
        (Error::Canceled(Work::Winetricks), "winetricks canceled"),
        (Error::AlreadyRunning("a".into()), "a is already running"),
        (
            Error::BeforeHookFailed(3),
            "Launch canceled: the before hook exited with code 3.",
        ),
        (
            Error::UnknownEnvironment("a".into()),
            "environment `a` does not exist",
        ),
        (
            Error::ArtEnvironmentChanged("a".into()),
            "environment `a` changed before artwork could be written",
        ),
        (
            Error::ArtLibraryUnreadable {
                env: "a".into(),
                outcome: ArtOutcome::Stored,
            },
            "library.toml can't be read. Artwork for `a` wasn't stored.",
        ),
        (
            Error::EnvironmentExists("a".into()),
            "environment `a` already exists",
        ),
        (
            Error::ProtonWin32("a".into()),
            "Proton prefixes are always win64, so --arch win32 can't be used with `a`",
        ),
        (
            Error::InvalidRunnerName("a b".into()),
            "invalid runner name `a b`: use letters, digits, `-`, `_`, and `.`",
        ),
        (
            Error::UnmanagedBuild("a".into()),
            "a is not a managed build and cannot be removed",
        ),
        (
            Error::ExternalBuild {
                name: "a".into(),
                launcher: Source::Lutris,
            },
            "a belongs to Lutris.",
        ),
        (Error::Unavailable, "Not available on macOS."),
        (
            Error::OnlyCrossOver,
            "Only CrossOver runs Windows programs on macOS.",
        ),
        (
            Error::RunnerAlias {
                name: "newest".into(),
                reason: Text::plain("nothing matches"),
                not_installed: false,
            },
            "cannot resolve runner alias `newest`: nothing matches",
        ),
        (
            Error::NotARunner {
                name: "a".into(),
                reason: Text::plain("no bin/wine"),
            },
            "`a` is not a wine build: no bin/wine",
        ),
        (
            Error::InvalidBuildName {
                component: "dxvk",
                name: "a b".into(),
            },
            "invalid dxvk name `a b`: use letters, digits, `-`, `_`, and `.`",
        ),
        (
            Error::NotABuild {
                component: "dxvk",
                name: "a".into(),
                reason: Text::plain("no x64/d3d11.dll"),
            },
            "`a` is not a dxvk build: no x64/d3d11.dll",
        ),
        (
            Error::ProgramNotFound("winetricks"),
            "`winetricks` was not found on PATH",
        ),
        (
            Error::GamemodeMissing("a".into()),
            "gamemode is on for `a`, but it was not found or is not installed.\nInstall gamemode, or turn it off with `wineo set a gamemode=false`",
        ),
        (
            Error::GamescopeMissing("a".into()),
            "gamescope is on for `a`, but it was not found or is not installed.\nInstall gamescope, or turn it off with `wineo set a gamescope=false`",
        ),
        (
            Error::MangohudMissing("a".into()),
            "mangohud is on for `a`, but it was not found or is not installed.\nInstall MangoHud, or turn it off with `wineo set a mangohud=false`",
        ),
        (
            Error::WaylandUnsupported {
                environment: "a".into(),
                runner: "wine".into(),
            },
            "wayland is on for a, but wine doesn't support it",
        ),
    ]);
}

#[test]
fn the_plain_sentences_about_art_targets_and_prefixes() {
    let path = || PathBuf::from("/p/a");
    each([
        (Error::ArtTooLarge(path()), "/p/a is larger than 32 MiB"),
        (
            Error::ArtFormat {
                path: path(),
                accepted: crate::text::any_of(&["PNG", "JPEG"]),
            },
            "/p/a is not a PNG or JPEG image",
        ),
        (
            Error::NoArt {
                spot: "a".into(),
                kind: crate::art::Kind::Grid,
            },
            "`a` has no grid art",
        ),
        (
            Error::NoSteamGridDbKey,
            "no SteamGridDB key, run `wineo art key` or set WINEO_STEAMGRIDDB_KEY",
        ),
        (
            Error::Keyring(Text::plain("locked")),
            "the keyring failed: locked",
        ),
        (
            Error::UnknownTarget {
                environment: "a".into(),
                target: "main".into(),
            },
            "environment `a` has no target `main`",
        ),
        (
            Error::NoTargets("a".into()),
            "environment `a` has no targets, add one with `wineo set a targets.<target>.exe=<path>`",
        ),
        (
            Error::AmbiguousTarget {
                environment: "a".into(),
                targets: strings(&["one", "two", "three"]),
            },
            "environment `a` has several targets and none is the default, pick one with --target: one, two, three",
        ),
        (
            Error::NativeWindowsTarget("a".into()),
            "a is native, so its target can't be a Windows program",
        ),
        (
            Error::NotExecutable("/g/a".into()),
            "/g/a is not executable. Run chmod +x on it.",
        ),
        (
            Error::RelativeExe("a.exe".into()),
            "invalid exe `a.exe`: use an absolute path or one starting with ~/",
        ),
        (Error::NotOnPath("a".into()), "`a` was not found on PATH"),
        (
            Error::CwdNotFound("/g".into()),
            "working directory `/g` does not exist",
        ),
        (
            Error::InvalidEnvAssignment("A".into()),
            "expected KEY=VALUE, got `A`",
        ),
        (
            Error::SteamAlreadyRunning("a".into()),
            "a is already running (started from Steam).",
        ),
        (
            Error::RelativePrefix("a".into()),
            "invalid prefix `a`: use an absolute path or one starting with ~/",
        ),
        (
            Error::NotAPrefix(path()),
            "/p/a is not empty and is not a wine prefix",
        ),
        (
            Error::MissingPrefix(path()),
            "prefix /p/a is missing or is not a wine prefix",
        ),
        (
            Error::AppBundle("/g/A.app".into()),
            "/g/A.app is a macOS app. Name the program inside it, in Contents/MacOS, instead.",
        ),
        (
            Error::PrefixLayout {
                path: path(),
                runner: "wine".into(),
                found: crate::prefix::Layout::Proton,
                needed: crate::prefix::Needed::Wine,
            },
            "/p/a holds a Proton prefix, but runner wine needs a Wine prefix",
        ),
        (
            Error::PrefixParentMissing {
                prefix: path(),
                parent: "/p".into(),
            },
            "prefix /p/a is missing, and so is /p",
        ),
        (Error::EmptyPrefix(path()), "prefix /p/a is empty"),
        (
            Error::EmptyPrefixParent {
                prefix: path(),
                parent: "/p".into(),
            },
            "prefix /p/a is missing, and /p is empty",
        ),
        (
            Error::ArchMismatch {
                path: path(),
                actual: Arch::Win32,
                requested: Arch::Win64,
            },
            "prefix /p/a is win32, not win64",
        ),
        (
            Error::Running {
                name: "a".into(),
                before: Before::Removing,
            },
            "a is running, stop it before removing it",
        ),
        (
            Error::DifferentTargetRunning {
                name: "a".into(),
                running: "one".into(),
                requested: "two".into(),
            },
            "a is already running target `one`, stop it before starting `two`",
        ),
        (
            Error::LostRun("a".into()),
            "a's last run was lost, so wine may still be running in its prefix. Clean it up with `wineo stop a` first",
        ),
        (
            Error::Unresolved("a".into()),
            "a's last installer did not finish cleanly, so wine may still be running in its prefix. Clean it up with `wineo stop a` first",
        ),
        (
            Error::Changed("a".into()),
            "a's prefix changed while this was being prepared, so nothing ran. Try again",
        ),
        (Error::StillRunning(1), "still running after 1 seconds"),
        (Error::StillRunning(10), "still running after 10 seconds"),
        (
            Error::MenuBuilderOverride {
                log: "/state/create.log".into(),
            },
            "wine failed to write the menu builder override, full output in /state/create.log",
        ),
        (
            Error::DllOverride("d3d11".into()),
            "wine failed to set the `d3d11` DLL override",
        ),
        (
            Error::ComponentOnProton {
                component: "dxvk",
                environment: "a".into(),
                runner: "GE".into(),
            },
            "`dxvk` only means something to wine, and `a` runs on GE, which bundles its own",
        ),
        (
            Error::Vkd3dNeedsDxvk("a".into()),
            "vkd3d-proton uses DXVK's DXGI rather than shipping its own, so `vkd3d` needs `dxvk` set as well. Set one with `wineo set a dxvk=latest`",
        ),
    ]);
}

#[test]
fn a_system_error_follows_wineos_context() {
    let error = Error::Io {
        context: Text::plain("failed to read /p/a"),
        source: io::Error::from_raw_os_error(2),
    };
    assert_eq!(error.to_string(), "failed to read /p/a");
    assert_eq!(
        chain(&error),
        "failed to read /p/a: No such file or directory (os error 2)"
    );
}

#[test]
fn a_refused_edit_says_why() {
    use crate::edit::EditError;
    each([
        (
            EditError::MissingEquals("a".into()),
            "expected KEY=VALUE, got `a`",
        ),
        (
            EditError::UnknownKey("a".into()),
            "`a` is not a known setting",
        ),
        (
            EditError::InvalidValue {
                key: "gamemode".into(),
                reason: Text::plain("expected true or false"),
            },
            "invalid value for `gamemode`: expected true or false",
        ),
        (
            EditError::ReadOnly {
                key: "kind".into(),
                reason: Text::plain("it is fixed"),
            },
            "`kind` can't be changed: it is fixed",
        ),
    ]);
    // `transparent`, so the edit's text is said once.
    let whole = Error::from(EditError::UnknownKey("a".into()));
    assert_eq!(chain(&whole), "`a` is not a known setting");
}
