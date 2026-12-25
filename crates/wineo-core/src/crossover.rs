//! CrossOver, the runner wineo uses on macOS: the two runner names, where
//! their apps are, which one a new environment gets, and the parts of its
//! command line that differ from Wine's.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Error, Result};
use crate::runner::Runner;
use crate::runners::Skipped;

pub mod bottle;

/// `CrossOver.app`.
pub const CROSSOVER: &str = "crossover";
/// `CrossOver Preview.app`, a separate app that can sit beside the other.
pub const CROSSOVER_PREVIEW: &str = "crossover-preview";
/// Both names, in the order a new environment prefers them.
pub const NAMES: [&str; 2] = [CROSSOVER, CROSSOVER_PREVIEW];

/// Points both names at one app folder, on any OS, so tests run against a
/// fake and never the real app. Any value replaces the search of the
/// Applications folders, even one naming nothing. Unpromised, like every
/// `WINEO_TEST_*` variable.
pub const TEST_SWITCH: &str = "WINEO_TEST_CROSSOVER";

/// Where an app keeps its command-line tools.
const BIN: &str = "Contents/SharedSupport/CrossOver/bin";
/// The arm64 loader. Without it an app can only run Rosetta bottles, which
/// wineo doesn't support.
pub const LOADER: &str =
    "Contents/SharedSupport/CrossOver/lib/wine/aarch64-unix/wine.app/Contents/MacOS/wine";

/// Variables CrossOver's wrapper owns or overwrites, so an environment's
/// `env` table can't send a launch to another bottle or loader. Inherited
/// values are removed from the child too.
pub(crate) const MANAGED: [&str; 9] = [
    "CX_BOTTLE",
    "CX_BOTTLE_PATH",
    "CX_ROOT",
    "CX_ENV",
    "CX_DEBUGMSG",
    "WINEPREFIX",
    "WINELOADER",
    "WINESERVER",
    "WINEDLLPATH",
];

/// Everything CrossOver adds to what a person reads, in one place.
pub mod text {
    use crate::text::Text;

    /// Why an app without the arm64 loader isn't used.
    pub fn no_loader() -> Text {
        Text::plain(
            "no arm64 loader (lib/wine/aarch64-unix/wine.app), so it can't run arm64 bottles",
        )
    }

    /// Why a folder in the runners root with one of the names isn't used.
    pub fn reserved() -> Text {
        Text::plain("this name is reserved for CrossOver")
    }

    pub fn not_installed(name: &str, app: &str) -> Text {
        Text::plain(format!(
            "runner `{name}` needs {app}, which isn't in /Applications or ~/Applications"
        ))
    }

    /// Why an environment's app can't be used, for `use_other`.
    pub enum Unusable {
        Missing,
        NoLoader,
        /// Any other skip reason, as `runners` words it.
        Other(Text),
    }

    /// An environment names an app that isn't usable while the other one is.
    pub fn use_other(name: &str, app: &str, why: Unusable, other: &str, other_app: &str) -> Text {
        let switch = format!(
            "but `{other}` ({other_app}) is. Move environments to it with `wineo runners switch {name} {other}`."
        );
        match why {
            Unusable::Missing => {
                Text::plain(format!("runner `{name}`: {app} isn't installed, {switch}"))
            }
            Unusable::NoLoader => Text::plain(format!(
                "runner `{name}`: {app} isn't installed with its arm64 loader, {switch}"
            )),
            Unusable::Other(reason) => {
                Text::plain(format!("{app} can't be used ({reason}), {switch}"))
            }
        }
    }

    fn shown(path: &std::path::Path) -> std::path::Display<'_> {
        path.display()
    }

    pub fn bottle_failed(reason: Option<&str>, log: &std::path::Path) -> Text {
        Text::plain(format!(
            "cxbottle failed to create the bottle{}, full output in {}",
            reason
                .map(|reason| format!(": {reason}"))
                .unwrap_or_default(),
            shown(log)
        ))
    }

    pub fn restore_failed(dir: &std::path::Path, reason: Option<&str>) -> Text {
        Text::plain(format!(
            "cxbottle failed to prepare the copied bottle {}{}",
            shown(dir),
            reason
                .map(|reason| format!(": {reason}"))
                .unwrap_or_default()
        ))
    }

    pub fn wrong_arch(dir: &std::path::Path, arch: Option<&str>) -> Text {
        Text::plain(format!(
            "{} is {} bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.",
            shown(dir),
            match arch {
                Some(arch) => format!("a {arch}"),
                None => "an unknown kind of".to_owned(),
            }
        ))
    }

    pub fn not_preview(dir: &std::path::Path) -> Text {
        Text::plain(format!(
            "{} isn't a CrossOver Preview bottle, so `crossover-preview` can't run it. Convert it in CrossOver Preview first.",
            shown(dir)
        ))
    }

    pub fn menus_not_ignored(dir: &std::path::Path) -> Text {
        Text::plain(format!(
            "{} lets CrossOver add menus or file associations: MenuMode and AssocMode aren't `ignore`.",
            shown(dir)
        ))
    }

    pub fn folder_exists(dir: &std::path::Path) -> Text {
        Text::plain(format!(
            "{} already exists, and CrossOver makes each bottle in a new folder. Pick one that isn't there yet.",
            shown(dir)
        ))
    }

    pub fn use_import(dir: &std::path::Path) -> Text {
        Text::plain(format!(
            "{} is already a CrossOver bottle. Bring it in with `wineo import` instead.",
            shown(dir)
        ))
    }

    pub fn adopt_outside_root() -> Text {
        Text::plain("Bottles are imported as a copy; drop --adopt.")
    }

    pub fn busy(dir: &std::path::Path) -> Text {
        Text::plain(format!(
            "{} is in use. Quit its programs and try again.",
            shown(dir)
        ))
    }

    pub fn busy_unknown(dir: &std::path::Path) -> Text {
        Text::plain(format!("Couldn't tell whether {} is in use.", shown(dir)))
    }

    /// Refusing a second environment on a bottle (Q15).
    pub fn bottle_taken(dir: &std::path::Path, owner: &str) -> Text {
        Text::plain(format!(
            "{} is already {owner}'s bottle, and bottles can't be shared.",
            shown(dir)
        ))
    }

    /// `validate`'s report of two environments on one bottle.
    pub fn bottle_shared(dir: &std::path::Path, other: &str) -> Text {
        Text::plain(format!(
            "{} is also {other}'s bottle, and bottles can't be shared.",
            shown(dir)
        ))
    }

    /// An `exec` canceled while `name` runs in the same bottle, so only
    /// CrossOver's wrapper was stopped. `program` is shown by its file name,
    /// whether a Unix or a Windows path.
    pub fn exec_left_open(program: &str, name: &str) -> Text {
        let program = program.rsplit(['/', '\\']).next().unwrap_or(program);
        Text::plain(format!(
            "{program} may still be open, since {name} is running in the same bottle."
        ))
    }

    /// `exec_left_open` when what else is in the bottle isn't a run of the
    /// environment, such as another `exec`.
    pub fn exec_left_open_shared(program: &str) -> Text {
        let program = program.rsplit(['/', '\\']).next().unwrap_or(program);
        Text::plain(format!(
            "{program} may still be open, since something else is using the same bottle."
        ))
    }

    /// An `exec` canceled on CrossOver whose bottle couldn't be confirmed
    /// empty after `wineserver -k`.
    pub fn exec_stop_failed() -> Text {
        Text::plain("CrossOver's wrapper could not be confirmed stopped")
    }

    pub fn win32(name: &str) -> Text {
        Text::plain(format!(
            "CrossOver has no 32-bit bottles, so --arch win32 can't be used with `{name}`"
        ))
    }
}

/// Whether `name` is one of the CrossOver runner names.
pub fn is_name(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Whether an environment's runner name means CrossOver here, without
/// resolving it, for checks that must work when it doesn't resolve.
pub fn names_crossover(name: &str) -> bool {
    is_name(name) && reserved()
}

/// The app folder's name for a runner name.
pub fn app_name(name: &str) -> Option<&'static str> {
    match name {
        CROSSOVER => Some("CrossOver.app"),
        CROSSOVER_PREVIEW => Some("CrossOver Preview.app"),
        _ => None,
    }
}

/// Whether the names mean CrossOver here: on macOS, on the macOS capability
/// list, and on any OS while the test switch is set. Elsewhere each is just a
/// folder in the runners root.
pub fn reserved() -> bool {
    reserved_by(std::env::var_os(TEST_SWITCH).is_some())
        || crate::capabilities::Capabilities::current().is_macos()
}

fn reserved_by(switch: bool) -> bool {
    cfg!(target_os = "macos") || switch
}

/// What one of the names finds.
#[derive(Debug)]
pub enum Found {
    Usable(Runner),
    /// The app is there but can't be used, and why.
    Skipped(PathBuf, Skipped),
    Missing,
}

/// What `name` finds, in the test switch's folder or the Applications folders.
pub fn find(name: &str) -> Found {
    let Some(app) = app_name(name) else {
        return Found::Missing;
    };
    let switch = std::env::var_os(TEST_SWITCH).map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match locate(app, switch, &search_roots(home.as_deref())) {
        Some(path) => match check_app(name, &path) {
            Ok(runner) => Found::Usable(runner),
            Err(reason) => Found::Skipped(path, reason),
        },
        None => Found::Missing,
    }
}

/// `/Applications`, then `~/Applications`. Tests search nothing, so they
/// can't find a real app on the machine running them: core's unit tests by
/// `cfg(test)`, and every test target, in-process or a `wineo` it runs, by
/// `test-support`, which only dev-dependencies turn on.
pub(crate) fn search_roots(home: Option<&Path>) -> Vec<PathBuf> {
    if cfg!(any(test, feature = "test-support")) {
        return Vec::new();
    }
    std::iter::once(PathBuf::from("/Applications"))
        .chain(home.map(|home| home.join("Applications")))
        .collect()
}

/// The app's folder: the test switch's when set, whatever it names, else the
/// first root that has it.
fn locate(app: &str, switch: Option<PathBuf>, roots: &[PathBuf]) -> Option<PathBuf> {
    if let Some(switch) = switch {
        return switch.is_dir().then_some(switch);
    }
    roots
        .iter()
        .map(|root| root.join(app))
        .find(|path| path.is_dir())
}

/// Whether an app folder is usable as `name`: it has the arm64 loader, the
/// wrapper, and the arm64 wineserver.
pub(crate) fn check_app(name: &str, app: &Path) -> std::result::Result<Runner, Skipped> {
    if !app.join(LOADER).is_file() {
        return Err(Skipped::NoArm64Loader);
    }
    let bin = app.join(BIN);
    let (wine, wineserver) = (bin.join("wine"), bin.join("wineserver-arm64"));
    if !wine.exists() {
        return Err(Skipped::NoWine);
    }
    if !wineserver.exists() {
        return Err(Skipped::NoWineserver);
    }
    if !crate::runner::is_executable(&wine) || !crate::runner::is_executable(&wineserver) {
        return Err(Skipped::NotExecutable);
    }
    let app = std::fs::canonicalize(app).map_err(|_| Skipped::NotExecutable)?;
    Ok(Runner::crossover(name.to_owned(), app))
}

/// The runner `name` names, where the names are reserved.
pub(crate) fn resolve(name: &str) -> Result<Runner> {
    resolve_by(name, find)
}

fn resolve_by(name: &str, find: impl Fn(&str) -> Found) -> Result<Runner> {
    let app = app_name(name).expect("a CrossOver name");
    let reason = match find(name) {
        Found::Usable(runner) => return Ok(runner),
        Found::Skipped(_, reason) => Some(reason),
        Found::Missing => None,
    };
    let other = NAMES
        .into_iter()
        .find(|other| *other != name)
        .expect("two names");
    if let Found::Usable(_) = find(other) {
        return Err(Error::OtherCrossOver(text::use_other(
            name,
            app,
            match reason {
                None => text::Unusable::Missing,
                Some(Skipped::NoArm64Loader) => text::Unusable::NoLoader,
                Some(reason) => text::Unusable::Other(reason.text()),
            },
            other,
            app_name(other).expect("a CrossOver name"),
        )));
    }
    Err(match reason {
        Some(reason) => Error::NotARunner {
            name: name.to_owned(),
            reason: reason.text(),
        },
        None => Error::CrossOver(text::not_installed(name, app)),
    })
}

/// The runner a new environment gets on macOS when nothing names one.
pub fn default_name() -> Option<&'static str> {
    pick_default(|name| matches!(find(name), Found::Usable(_)))
}

/// `crossover` when it qualifies, then `crossover-preview`.
fn pick_default(qualifies: impl Fn(&str) -> bool) -> Option<&'static str> {
    NAMES.into_iter().find(|name| qualifies(name))
}

/// The app's version, from `CFBundleVersion` in its `Info.plist`. The Preview
/// puts a build date in `CFBundleShortVersionString`, so that one isn't used.
pub fn version(app: &Path) -> Option<String> {
    let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).ok()?;
    plist_string(&plist, "CFBundleVersion")
}

/// The string value after `<key>KEY</key>` in an XML property list.
fn plist_string(plist: &str, key: &str) -> Option<String> {
    let after = &plist[plist.find(&format!("<key>{key}</key>"))?..];
    let start = after.find("<string>")? + "<string>".len();
    // The value has to be the key's own, not a later key's.
    if after[..start].matches("<key>").count() != 1 {
        return None;
    }
    let end = after[start..].find("</string>")?;
    let value = after[start..start + end].trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// A program as CrossOver's wrapper takes it with `--no-convert`: an
/// absolute Unix path becomes a path on Wine's `Z:` drive, which maps `/`.
/// Anything else, like a built-in name or a Windows path, passes as written.
pub fn windows_path(program: &str) -> String {
    if program.starts_with('/') {
        format!("Z:{}", program.replace('/', "\\"))
    } else {
        program.to_owned()
    }
}

/// CrossOver's wrapper bound to `bottle`, up to and including the `--` that
/// ends its own options. The caller appends the program, as `windows_path`
/// gives it, and then its arguments.
pub(crate) fn command(
    wine: &Path,
    bottle: &Path,
    dll: &str,
    debugmsg: Option<&str>,
    workdir: Option<&Path>,
) -> Command {
    let mut command = Command::new(wine);
    command
        .arg("--bottle")
        .arg(std::path::absolute(bottle).unwrap_or_else(|_| bottle.to_owned()))
        .args(["--no-gui", "--no-convert", "--dll", dll]);
    if let Some(debugmsg) = debugmsg {
        command.args(["--debugmsg", debugmsg]);
    }
    if let Some(workdir) = workdir {
        command.arg("--workdir").arg(workdir);
    }
    command.arg("--");
    // The wrapper sets these from its flags, or drops them.
    for key in MANAGED.iter().chain(&["WINEDLLOVERRIDES", "WINEDEBUG"]) {
        command.env_remove(key);
    }
    command
}

#[cfg(test)]
mod tests;
