//! CrossOver bottles: telling one from a Wine or Proton prefix, what wineo
//! asks of one, and the restore step after wineo copies one.

use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::text;
use crate::error::{Error, IoContext, Result};
use crate::runner::Runner;
use crate::text::Text;

/// The file that makes a folder a bottle. The template writes it, with a
/// stub `system.reg`, at the start of creation, so it doesn't prove a
/// bottle finished.
pub const CONF: &str = "cxbottle.conf";

/// What `new` asks `cxbottle --create` for.
pub(crate) const TEMPLATE: &str = "win11_64";
pub(crate) const ARCH: &str = "arm64";

/// Whether `dir` is a bottle to wineo, the one answer for every check. Where
/// CrossOver's names are reserved, its `cxbottle.conf` alone says so. On
/// Linux, CrossOver's own bottles are prefixes Wine and Proton can use, so
/// only an arm64 one, which they can't run, counts, and any other, one whose
/// arch can't be read included, is the plain prefix it holds.
pub fn is_bottle(dir: &Path) -> bool {
    is_bottle_by(dir, super::reserved())
}

fn is_bottle_by(dir: &Path, reserved: bool) -> bool {
    let conf = dir.join(CONF);
    conf.is_file()
        && (reserved
            || fs::read(&conf).is_ok_and(|text| {
                setting(&String::from_utf8_lossy(&text), "WineArch").as_deref() == Some(ARCH)
            }))
}

/// Whether `dir` is a bottle, or holds one in `pfx/`, which must never pass
/// as Proton's compatdata. The one answer for every layout check.
pub fn marks(dir: &Path) -> bool {
    is_bottle(dir) || is_bottle(&dir.join("pfx"))
}

/// Whether an environment counts as CrossOver for the no-sharing rule
/// (Q15): its runner names CrossOver where the names are reserved, or its
/// folder is a bottle, so one is found before its bottle is made.
pub fn claims(runner: &str, prefix: &Path) -> bool {
    crate::crossover::names_crossover(runner) || marks(prefix)
}

/// `cxbottle` beside the wrapper.
pub(crate) fn cxbottle(app: &Path) -> PathBuf {
    app.join(super::BIN).join("cxbottle")
}

/// The description `new` gives a bottle, so it can be told apart in a list.
pub(crate) fn description(name: &str) -> String {
    format!("wineo: {name}")
}

/// A `[Bottle]` key's value from `cxbottle.conf`'s text, whose lines read
/// `"Key" = "Value"`.
fn setting(conf: &str, key: &str) -> Option<String> {
    let mut in_bottle = false;
    for line in conf.lines() {
        let line = line.trim();
        if let Some(section) = line.strip_prefix('[') {
            in_bottle = section.trim_end_matches(']').trim() == "Bottle";
            continue;
        }
        if !in_bottle {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if unquote(name) == key {
            return Some(unquote(value).to_owned());
        }
    }
    None
}

fn unquote(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(text)
}

fn read(dir: &Path) -> Result<String> {
    let path = dir.join(CONF);
    fs::read_to_string(&path).context(|| Text::plain(format!("failed to read {}", path.display())))
}

/// Refuses a bottle `runner` can't run: one that isn't arm64, which would
/// run under Rosetta, and one without `Preview = "1"` for CrossOver Preview,
/// whose wrapper exits without a word on it.
pub(crate) fn check_runs(runner: &str, dir: &Path) -> Result<()> {
    let conf = read(dir)?;
    let arch = setting(&conf, "WineArch");
    if arch.as_deref() != Some(ARCH) {
        return Err(Error::CrossOver(text::wrong_arch(dir, arch.as_deref())));
    }
    if runner == super::CROSSOVER_PREVIEW && setting(&conf, "Preview").as_deref() != Some("1") {
        return Err(Error::CrossOver(text::not_preview(dir)));
    }
    Ok(())
}

/// `check_runs` for a folder that may not be a bottle yet, which the next
/// start then makes in the kind `runner`, a CrossOver name, runs. A folder in
/// another layout is the layout checks' to refuse.
pub(crate) fn check_runs_if_made(runner: &str, dir: &Path) -> Result<()> {
    if is_bottle(dir) {
        check_runs(runner, dir)?;
    }
    Ok(())
}

/// Refuses a bottle that lets CrossOver add menus or file associations, as
/// wineo's own never do.
pub(crate) fn check_menus(dir: &Path) -> Result<()> {
    let conf = read(dir)?;
    let ignored = |key| setting(&conf, key).as_deref() == Some("ignore");
    if ignored("MenuMode") && ignored("AssocMode") {
        Ok(())
    } else {
        Err(Error::CrossOver(text::menus_not_ignored(dir)))
    }
}

/// `cxbottle` with the variables CrossOver's scripts read to pick a bottle,
/// an app, or a loader removed, as the wrapper's command has them, so an
/// exported one can't send it elsewhere.
fn cxbottle_command(app: &Path) -> Command {
    let mut command = Command::new(cxbottle(app));
    for key in super::MANAGED
        .iter()
        .chain(&["WINEDLLOVERRIDES", "WINEDEBUG"])
    {
        command.env_remove(key);
    }
    command
}

/// `cxbottle --create` for a new bottle at `dir`, which mustn't exist yet.
pub(crate) fn create_command(runner: &Runner, dir: &Path, name: &str) -> Result<Command> {
    let app = runner.app().expect("a CrossOver runner");
    let mut command = cxbottle_command(app);
    command
        .arg("--bottle")
        .arg(
            std::path::absolute(dir)
                .context(|| Text::plain(format!("failed to resolve {}", dir.display())))?,
        )
        .args(["--create", "--template", TEMPLATE, "--winearch", ARCH])
        .arg("--description")
        .arg(description(name));
    Ok(command)
}

/// What CrossOver's own `--copy` does to a copied bottle: a new `BottleID`,
/// stale desktop data and menus gone, special-folder links refreshed, and
/// menus and associations ignored, which this then checks. The caller holds
/// the bottle's prefix lock.
pub(crate) fn restore(runner: &Runner, dir: &Path) -> Result<()> {
    let Some(app) = runner.app() else {
        return Err(crate::prefix::layout_error(
            dir,
            runner,
            crate::prefix::Layout::Bottle,
            crate::prefix::Layout::of(runner.family()),
        ));
    };
    let output = cxbottle_command(app)
        .arg("--bottle")
        .arg(
            std::path::absolute(dir)
                .context(|| Text::plain(format!("failed to resolve {}", dir.display())))?,
        )
        .args(["--restored", "--new-uuid"])
        .stdin(Stdio::null())
        .process_group(0)
        .output()
        .context(|| Text::plain("failed to run cxbottle"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr.lines().rev().find(|line| !line.trim().is_empty());
        return Err(Error::CrossOver(text::restore_failed(dir, reason)));
    }
    check_menus(dir)
}

/// Whether a program runs in the bottle, by `wineserver -k0`, which exits 0
/// while a server runs for it and 1 when none does, and kills nothing.
pub(crate) fn in_use(runner: &Runner, dir: &Path) -> Result<bool> {
    let wineserver = runner.wineserver_path().expect("a CrossOver runner");
    let status = Command::new(wineserver)
        .arg("-k0")
        .env("WINEPREFIX", dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .status()
        .context(|| Text::plain("failed to run wineserver -k0"))?;
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(Error::CrossOver(text::busy_unknown(dir))),
    }
}

/// Whether a bottle may still run something wineo is about to end, for
/// saying what a cleanup did: a bottle `in_use` can't tell about counts as
/// running, since the cleanup kills it either way.
pub(crate) fn left_running(runner: &Runner, dir: &Path) -> bool {
    runner.is_crossover() && in_use(runner, dir).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every folder with a `cxbottle.conf` is a bottle where CrossOver runs,
    /// and only an arm64 one elsewhere.
    #[test]
    fn only_an_arm64_bottle_counts_where_the_names_arent_reserved() {
        let root = tempfile::tempdir().unwrap();
        for (conf, elsewhere) in [
            (&b"[Bottle]\n\"WineArch\" = \"arm64\"\n"[..], true),
            (
                b"[Bottle]\n\"Description\" = \"caf\xe9\"\n\"WineArch\" = \"arm64\"\n",
                true,
            ),
            (b"[Bottle]\n\"WineArch\" = \"win64\"\n", false),
            (b"[Bottle]\n\"WineArch\" = \"win32\"\n", false),
            (b"[Bottle]\n", false),
            (b"[EnvironmentVariables]\n\"WineArch\" = \"arm64\"\n", false),
            (b"", false),
        ] {
            fs::write(root.path().join(CONF), conf).unwrap();
            let shown = String::from_utf8_lossy(conf);
            assert!(is_bottle_by(root.path(), true), "{shown}");
            assert_eq!(is_bottle_by(root.path(), false), elsewhere, "{shown}");
        }
        fs::remove_file(root.path().join(CONF)).unwrap();
        assert!(!is_bottle_by(root.path(), true));
        assert!(!is_bottle_by(root.path(), false));
    }

    #[test]
    fn settings_come_from_the_bottle_section_only() {
        let conf = "[EnvironmentVariables]\n\"WineArch\" = \"win64\"\n\n[Bottle]\n\"BottleID\" = \"x\"\n\"WineArch\" = \"arm64\"\n  \"Preview\"=\"1\"\n";
        assert_eq!(setting(conf, "WineArch").as_deref(), Some("arm64"));
        assert_eq!(setting(conf, "Preview").as_deref(), Some("1"));
        assert_eq!(setting(conf, "MenuMode"), None);
    }
}
