use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use clap_complete::CompletionCandidate;

use crate::commands::import_roms;
use wineo_core::components::{Builds, Component};
use wineo_core::config::GlobalConfig;
use wineo_core::details::Genre;
use wineo_core::emulator::Emulator;
use wineo_core::environment::{self, Environment};
use wineo_core::leftover;
use wineo_core::library::{self, Progress, SortKey};
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;
use wineo_core::snapshot;
use wineo_core::source::Source;
use wineo_core::trash;

/// What every completer starts from: the word being completed, the words
/// before it, and the storage the command would use. None when any of them
/// can't be read, so nothing is offered.
struct Completing<'a> {
    prefix: &'a str,
    words: Vec<String>,
    paths: Paths,
}

impl<'a> Completing<'a> {
    fn new(current: &'a OsStr) -> Option<Self> {
        let prefix = current.to_str()?;
        let (portable, words) = split_portable(words_before_current());
        let paths = Paths::from_env(portable.as_deref()).ok()?;
        Some(Self {
            prefix,
            words,
            paths,
        })
    }
}

pub fn trash_ids(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing { prefix, paths, .. }) = Completing::new(current) else {
        return Vec::new();
    };
    trash::list(&paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry.id.starts_with(prefix))
        .map(|entry| CompletionCandidate::new(entry.id))
        .collect()
}

pub fn removable_build_names(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some((command, args)) = command_args(&words) else {
        return Vec::new();
    };
    if !args
        .iter()
        .any(|arg| matches!(arg.as_str(), "remove" | "rm"))
    {
        return Vec::new();
    }
    let names = match command {
        "runners" => {
            let Ok(global) = GlobalConfig::load(&paths) else {
                return Vec::new();
            };
            let Ok(runners) = Runners::new(&paths, &global) else {
                return Vec::new();
            };
            let Ok(listing) = runners.list() else {
                return Vec::new();
            };
            listing
                .runners
                .into_iter()
                .filter(|runner| {
                    fs::symlink_metadata(runners.root().join(runner.name()))
                        .is_ok_and(|metadata| metadata.file_type().is_dir())
                })
                .map(|runner| runner.name().to_owned())
                .collect::<Vec<_>>()
        }
        "dxvk" | "vkd3d" => {
            let component = if command == "dxvk" {
                Component::Dxvk
            } else {
                Component::Vkd3d
            };
            let Ok(global) = GlobalConfig::load(&paths) else {
                return Vec::new();
            };
            let Ok(builds) = Builds::new(&paths, &global, component) else {
                return Vec::new();
            };
            let Ok(listing) = builds.list() else {
                return Vec::new();
            };
            listing
                .builds
                .into_iter()
                .filter(|build| {
                    fs::symlink_metadata(builds.root().join(build.name()))
                        .is_ok_and(|metadata| metadata.file_type().is_dir())
                })
                .map(|build| build.name().to_owned())
                .collect::<Vec<_>>()
        }
        _ => return Vec::new(),
    };
    names
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

pub fn environments(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some((command, args)) = command_args(&words) else {
        return Vec::new();
    };
    if command == "set" && args.iter().any(|arg| arg == "--global") {
        return global_settings(prefix);
    }
    if command == "winetricks" && !first_winetricks_value(args) {
        return Vec::new();
    }
    if matches!(command, "rm" | "remove") && args.iter().any(|arg| arg == "--leftover") {
        return leftovers(&paths, prefix);
    }
    environment::names(&paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

/// The prefixes no environment uses, by folder name.
fn leftovers(paths: &Paths, prefix: &str) -> Vec<CompletionCandidate> {
    leftover::find(paths, None)
        .unwrap_or_default()
        .iter()
        .filter(|leftover| leftover.can_move() && leftover.name().starts_with(prefix))
        .map(|leftover| CompletionCandidate::new(leftover.name()))
        .collect()
}

/// Completes `set`'s settings: with `--global`, the shipped languages after
/// `language=` and the sort keys after `list.sort=`.
pub fn settings(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing { prefix, words, .. }) = Completing::new(current) else {
        return Vec::new();
    };
    match command_args(&words) {
        Some(("set", args)) if args.iter().any(|arg| arg == "--global") => global_settings(prefix),
        _ => Vec::new(),
    }
}

fn global_settings(prefix: &str) -> Vec<CompletionCandidate> {
    if prefix.starts_with("list.sort=") {
        return SortKey::ALL
            .map(|key| format!("list.sort={}", key.as_str()))
            .into_iter()
            .filter(|setting| setting.starts_with(prefix))
            .map(CompletionCandidate::new)
            .collect();
    }
    if !prefix.starts_with("language=") {
        return Vec::new();
    }
    wineo_l10n::listed()
        .map(|language| (format!("language={}", language.tag), language.name))
        .filter(|(candidate, _)| candidate.starts_with(prefix))
        .map(|(candidate, name)| CompletionCandidate::new(candidate).help(Some(name.into())))
        .collect()
}

/// Completes the environments that own a GOG or Epic game, which `update`
/// takes.
pub fn store_environments(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing { prefix, paths, .. }) = Completing::new(current) else {
        return Vec::new();
    };
    environment::names(&paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| {
            name.starts_with(prefix)
                && (wineo_core::gog::update::recorded_gog_id(&paths, name)
                    .is_ok_and(|id| id.is_some())
                    || (paths.portable_root().is_none()
                        && wineo_core::epic::game::epic_id_of(&paths, name).is_some()))
        })
        .map(CompletionCandidate::new)
        .collect()
}

pub fn tags(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing { prefix, paths, .. }) = Completing::new(current) else {
        return Vec::new();
    };
    environment::tags(&paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|tag| tag.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `wineo tag`'s names: for `remove` or `rm`, only those with the tag, and
/// for `add`, those without it. A config that can't be read is offered to
/// `add`, since it isn't known to have the tag.
pub fn tag_environments(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some(("tag", args)) = command_args(&words) else {
        return Vec::new();
    };
    let mut positional = positionals(args);
    let (Some(action), Some(tag)) = (positional.next(), positional.next()) else {
        return Vec::new();
    };
    let wanted = match action.as_str() {
        "add" => false,
        "remove" | "rm" => true,
        _ => return Vec::new(),
    };
    environment::names(&paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .filter(|name| {
            let has = Environment::load(&paths, name)
                .map(|environment| environment.config.tags.contains(tag))
                .ok();
            has.map_or(!wanted, |has| has == wanted)
        })
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `progress set`'s value with the six keys, in their order.
pub fn progress_values(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(prefix) = current.to_str() else {
        return Vec::new();
    };
    Progress::ALL
        .into_iter()
        .map(Progress::as_str)
        .filter(|key| key.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `list --progress`: the six keys, then `none`.
pub fn list_progress_values(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(prefix) = current.to_str() else {
        return Vec::new();
    };
    Progress::ALL
        .into_iter()
        .map(Progress::as_str)
        .chain(["none"])
        .filter(|key| key.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `list --source`: the stores, then what a game without one runs
/// on.
pub fn list_sources(current: &OsStr) -> Vec<CompletionCandidate> {
    starting_with(current, Source::ids())
}

/// Completes `list --sort`.
pub fn sort_keys(current: &OsStr) -> Vec<CompletionCandidate> {
    starting_with(current, SortKey::ALL.into_iter().map(SortKey::as_str))
}

fn starting_with(
    current: &OsStr,
    values: impl Iterator<Item = &'static str>,
) -> Vec<CompletionCandidate> {
    let Some(prefix) = current.to_str() else {
        return Vec::new();
    };
    values
        .filter(|value| value.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `list --genre`: every genre's key, then `none`.
pub fn list_genres(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(prefix) = current.to_str() else {
        return Vec::new();
    };
    Genre::ALL
        .into_iter()
        .map(|genre| {
            CompletionCandidate::new(genre.key()).help(Some(genre.name().to_string().into()))
        })
        .chain([CompletionCandidate::new("none")])
        .filter(|candidate| {
            candidate
                .get_value()
                .to_str()
                .is_some_and(|key| key.starts_with(prefix))
        })
        .collect()
}

/// Completes `wineo progress`'s names: for `clear`, only those with a
/// `progress` key.
pub fn progress_environments(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some(("progress", args)) = command_args(&words) else {
        return Vec::new();
    };
    let clearing = positionals(args)
        .next()
        .is_some_and(|action| action == "clear");
    // `clear` removes a value this wineo doesn't know too, so any key counts.
    let with_progress = clearing.then(|| library::names_with_progress(&paths));
    environment::names(&paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .filter(|name| {
            with_progress
                .as_ref()
                .is_none_or(|names| names.contains(name))
        })
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `wineo notes`'s names: for `clear`, only those with notes,
/// including a library entry whose environment is gone, which `clear` takes.
pub fn notes_environments(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some(("notes", args)) = command_args(&words) else {
        return Vec::new();
    };
    let names = if positionals(args)
        .next()
        .is_some_and(|action| action == "clear")
    {
        library::load(&paths)
            .environments
            .into_iter()
            .filter(|(name, entry)| entry.notes.is_some() && wineo_core::name::is_valid(name))
            .map(|(name, _)| name)
            .collect()
    } else {
        environment::names(&paths).unwrap_or_default()
    };
    names
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

pub fn targets(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some((command, args)) = command_args(&words) else {
        return Vec::new();
    };
    if !matches!(command, "start" | "run" | "restart") {
        return Vec::new();
    }
    let Some(name) = selected_environment(args) else {
        return Vec::new();
    };
    let Ok(environment) = Environment::load(&paths, name) else {
        return Vec::new();
    };
    environment
        .config
        .targets
        .keys()
        .filter(|target| target.starts_with(prefix))
        .cloned()
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `ENV`, and `ENV.TARGET` once a dot is typed.
pub fn spots(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing { prefix, paths, .. }) = Completing::new(current) else {
        return Vec::new();
    };
    let Some((name, target)) = prefix.split_once('.') else {
        return environment::names(&paths)
            .unwrap_or_default()
            .into_iter()
            .filter(|name| name.starts_with(prefix))
            .map(CompletionCandidate::new)
            .collect();
    };
    let Ok(environment) = Environment::load(&paths, name) else {
        return Vec::new();
    };
    environment
        .config
        .targets
        .keys()
        .filter(|candidate| candidate.starts_with(target))
        .map(|candidate| CompletionCandidate::new(format!("{name}.{candidate}")))
        .collect()
}

pub fn snapshots(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    let Some(("snapshot", args)) = command_args(&words) else {
        return Vec::new();
    };
    let mut positional = positionals(args);
    let (Some(action), Some(name)) = (positional.next(), positional.next()) else {
        return Vec::new();
    };
    if !matches!(action.as_str(), "restore" | "remove" | "rm" | "delete") {
        return Vec::new();
    }
    snapshot::list(&paths, name)
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item.label.starts_with(prefix))
        .map(|item| CompletionCandidate::new(item.label))
        .collect()
}

/// The value a flag of `import roms` was given, as `--flag VALUE` or
/// `--flag=VALUE`, or None when the words aren't `import roms`.
fn roms_flag<'a>(words: &'a [String], flag: &str) -> Option<Option<&'a str>> {
    let Some(("import", args)) = command_args(words) else {
        return None;
    };
    if args.first().map(String::as_str) != Some("roms") {
        return None;
    }
    let mut value = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        }
        if arg == flag {
            value = args.next().map(String::as_str);
        } else if let Some(rest) = arg
            .strip_prefix(flag)
            .and_then(|rest| rest.strip_prefix('='))
        {
            value = Some(rest);
        }
    }
    Some(value)
}

/// Completes `import roms --emulator` with the built-in emulators' ids.
pub fn emulators(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(prefix) = current.to_str() else {
        return Vec::new();
    };
    Emulator::BUILT_IN
        .into_iter()
        .filter(|emulator| emulator.id().starts_with(prefix))
        .map(|emulator| CompletionCandidate::new(emulator.id()).help(Some(emulator.name().into())))
        .collect()
}

/// Completes `import roms --system`: the systems the named emulator chooses
/// between, or every built-in system when none is named or it's custom.
pub fn systems(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing { prefix, words, .. }) = Completing::new(current) else {
        return Vec::new();
    };
    let Some(named) = roms_flag(&words, "--emulator") else {
        return Vec::new();
    };
    let mut systems: Vec<&str> = match named.and_then(|id| import_roms::emulator_by_id(id).ok()) {
        Some(emulator) => emulator.systems().to_vec(),
        None => Emulator::BUILT_IN
            .into_iter()
            .flat_map(|emulator| emulator.systems().iter().copied())
            .collect(),
    };
    systems.sort_unstable();
    systems.dedup();
    systems
        .into_iter()
        .filter(|system| system.starts_with(prefix))
        .map(CompletionCandidate::new)
        .collect()
}

/// Completes `import roms --core` with the cores of the RetroArch the
/// command would use: `--exe`'s, else the first one found.
pub fn cores(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(Completing {
        prefix,
        words,
        paths,
    }) = Completing::new(current)
    else {
        return Vec::new();
    };
    match roms_flag(&words, "--emulator") {
        Some(None | Some("retroarch")) => {}
        _ => return Vec::new(),
    }
    let Ok(global) = GlobalConfig::load(&paths) else {
        return Vec::new();
    };
    let host = import_roms::Host::new(&paths, &global);
    let install = match roms_flag(&words, "--exe").flatten() {
        Some(exe) => host.pick_file(&paths, Emulator::RetroArch, exe).ok(),
        None => host.installs(Emulator::RetroArch).into_iter().next(),
    };
    let Some(install) = install else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    // A distro core and a downloaded one can share an id; it's offered once.
    host.cores(&paths, &install)
        .iter()
        .filter(|core| core.id().starts_with(prefix) && seen.insert(core.id().to_owned()))
        .map(|core| CompletionCandidate::new(core.id()).help(Some(core.name().to_owned().into())))
        .collect()
}

fn words_before_current() -> Vec<String> {
    let args: Vec<OsString> = std::env::args_os().collect();
    let Some(separator) = args.iter().position(|arg| arg == "--") else {
        return Vec::new();
    };
    let words = &args[separator + 1..];
    let index = std::env::var("_CLAP_COMPLETE_INDEX")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or_else(|| words.len().saturating_sub(1));
    words
        .iter()
        .take(index)
        .map(|word| word.to_string_lossy().into_owned())
        .collect()
}

/// Takes the global `--portable DIR` out of the words, wherever it appears
/// before a `--`, so completion reads the same folder the command would.
/// `main` uses it too, to find the folder whose language `--help` speaks
/// before clap parses.
pub(crate) fn split_portable<W: AsRef<OsStr>>(words: Vec<W>) -> (Option<PathBuf>, Vec<W>) {
    let mut portable = None;
    let mut kept = Vec::with_capacity(words.len());
    let mut words = words.into_iter();
    let mut value_next = false;
    while let Some(word) = words.next() {
        if value_next {
            value_next = false;
            kept.push(word);
            continue;
        }
        let text = word.as_ref();
        if text == "--" {
            kept.push(word);
            kept.extend(words);
            break;
        }
        if text == "--portable" {
            if let Some(dir) = words.next() {
                portable = Some(PathBuf::from(dir.as_ref()));
            }
            continue;
        }
        if let Some(dir) = text.as_bytes().strip_prefix(b"--portable=") {
            portable = Some(PathBuf::from(OsStr::from_bytes(dir)));
            continue;
        }
        value_next = matches!(text.to_str(), Some("--env" | "-e" | "--target" | "-t"));
        kept.push(word);
    }
    (portable, kept)
}

fn command_args(words: &[String]) -> Option<(&str, &[String])> {
    let args = words.get(1..)?.iter().enumerate();
    for (index, word) in args {
        match word.as_str() {
            "-v" | "--verbose" | "--" => continue,
            command if !command.starts_with('-') => return Some((command, &words[index + 2..])),
            _ => return None,
        }
    }
    None
}

/// The positional words of a command whose only options are flags without
/// values, like `tag`'s `--json`. Tags and names may start with `-`, which
/// only `--` lets through, so every word after it is positional.
fn positionals(args: &[String]) -> impl Iterator<Item = &String> {
    let separator = args.iter().position(|arg| arg == "--");
    let (options, rest) = args.split_at(separator.unwrap_or(args.len()));
    options
        .iter()
        .filter(|arg| !arg.starts_with('-'))
        .chain(rest.iter().skip(1))
}

fn selected_environment(args: &[String]) -> Option<&str> {
    let mut awaiting_value = false;
    for arg in args {
        if awaiting_value {
            awaiting_value = false;
            continue;
        }
        match arg.as_str() {
            "--" => break,
            "--target" | "-t" | "--env" | "-e" => awaiting_value = true,
            "-v" | "--verbose" => {}
            value if value.starts_with("--target=") || value.starts_with("--env=") => {}
            value if value.starts_with("-t") || value.starts_with("-e") => {}
            value if value.starts_with('-') => return None,
            name => return Some(name),
        }
    }
    None
}

fn first_winetricks_value(args: &[String]) -> bool {
    let mut awaiting_env = false;
    let mut forwarded = false;
    for arg in args {
        if forwarded {
            return false;
        }
        if awaiting_env {
            awaiting_env = false;
            continue;
        }
        match arg.as_str() {
            "--" => forwarded = true,
            "--env" | "-e" => awaiting_env = true,
            "-v" | "--verbose" | "-h" | "--help" => {}
            value if value.starts_with("--env=") || value.starts_with("-e") => {}
            value if value.starts_with('-') => return false,
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{first_winetricks_value, positionals, selected_environment, split_portable};

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn selected_environment_skips_options_and_stops_at_passthrough() {
        for args in [
            vec!["hades", "--target"],
            vec!["--env", "KEY=VALUE", "hades", "--target"],
            vec!["-eKEY=VALUE", "--target=game", "hades", "-t"],
        ] {
            let args = strings(&args);
            assert_eq!(selected_environment(&args), Some("hades"));
        }
        for args in [
            vec!["--target"],
            vec!["--env", "KEY=VALUE", "--target"],
            vec!["--", "hades", "--target"],
            vec!["--unknown", "hades", "--target"],
        ] {
            let args = strings(&args);
            assert_eq!(selected_environment(&args), None);
        }
    }

    #[test]
    fn portable_is_taken_out_of_the_words() {
        let (portable, words) = split_portable(strings(&[
            "wineo",
            "--portable",
            "/mnt/a",
            "start",
            "--portable=/mnt/b",
            "hades",
        ]));
        assert_eq!(portable, Some(PathBuf::from("/mnt/b")));
        assert_eq!(words, strings(&["wineo", "start", "hades"]));

        let (portable, words) = split_portable(strings(&[
            "wineo",
            "run",
            "-e",
            "--portable",
            "hades",
            "--",
            "--portable",
            "x",
        ]));
        assert_eq!(portable, None);
        assert_eq!(
            words,
            strings(&[
                "wineo",
                "run",
                "-e",
                "--portable",
                "hades",
                "--",
                "--portable",
                "x"
            ])
        );
    }

    #[test]
    fn portable_keeps_a_folder_name_that_is_not_utf8() {
        use std::ffi::{OsStr, OsString};
        use std::os::unix::ffi::OsStrExt;

        let dir = OsStr::from_bytes(b"/mnt/\xff");
        let mut joined = OsString::from("--portable=");
        joined.push(dir);
        for words in [
            vec![OsString::from("--portable"), dir.to_owned()],
            vec![joined],
        ] {
            let (portable, words) = split_portable(words);
            assert_eq!(portable.as_deref(), Some(std::path::Path::new(dir)));
            assert!(words.is_empty());
        }
    }

    #[test]
    fn positionals_honor_the_separator() {
        let args = strings(&["remove", "--json", "-x", "co-op", "--", "-hades", "--json"]);
        let found: Vec<&String> = positionals(&args).collect();
        assert_eq!(found, ["remove", "co-op", "-hades", "--json"]);
        let args = strings(&["remove", "--"]);
        assert_eq!(positionals(&args).count(), 1);
    }

    #[test]
    fn winetricks_only_completes_its_first_forwarded_value() {
        assert!(first_winetricks_value(&strings(&["-e", "KEY=VALUE", "--"])));
        assert!(!first_winetricks_value(&strings(&["hades"])));
        assert!(!first_winetricks_value(&strings(&["--", "hades", "-q"])));
        assert!(!first_winetricks_value(&strings(&["--", "--env"])));
    }
}
