//! Whether a running program uses a prefix.
//!
//! A prefix without an environment has no runner to ask, so this looks through
//! the running programs: your own, and anyone's that are Wine's. One that has
//! the prefix in its variables, its working folder, or its open files uses it.
//! So does a Wine or Proton program that can't be looked into, since it could.
//! Any other that can't be read doesn't, or most systems would always have one.
//!
//! What isn't seen: a program that isn't Wine's and can't be read, one of
//! another user's that isn't Wine's, and one on another machine.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::files::is_nowhere;
use crate::paths::Paths;
use crate::text::{Say, fail, text};
use crate::winpath;

use super::{Place, pieces, shown, whole_path};

/// Fails when a program in `proc`, which is `/proc`, uses the prefix at `path`
/// or could.
pub(super) fn check(paths: &Paths, proc: &Path, path: &Path) -> Result<()> {
    let prefix = Prefix::of(path);
    let me = std::process::id().to_string();
    let mut seen_me = false;
    let entries = fs::read_dir(proc).say(|| text!("core-leftover-programs-unknown"))?;
    for entry in entries {
        let entry = entry.say(|| text!("core-leftover-programs-unknown"))?;
        let Ok(pid) = entry.file_name().into_string() else {
            continue;
        };
        if !pid.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        if pid == me {
            seen_me = true;
            continue;
        }
        let Some(program) = Program::at(entry.path()) else {
            continue;
        };
        match program.uses(paths, &prefix) {
            Uses::No => {}
            Uses::Yes => {
                let (program, path) = (shown(program.name), shown(path));
                fail!("core-leftover-in-use", program, pid, path)
            }
            Uses::Unknown => {
                let (program, path) = (shown(program.name), shown(path));
                fail!("core-leftover-maybe-in-use", program, pid, path)
            }
        }
    }
    // A list without this very program isn't the list of what's running.
    if !seen_me {
        fail!("core-leftover-programs-unknown");
    }
    Ok(())
}

struct Prefix {
    place: Place,
    /// What `wineserver` calls its folder for this prefix.
    servers: Vec<String>,
    /// Paths already followed, since most programs have the same files open.
    followed: RefCell<HashMap<PathBuf, bool>>,
}

impl Prefix {
    fn of(path: &Path) -> Self {
        let servers = [path.to_owned(), path.join("pfx")]
            .iter()
            .filter_map(|dir| fs::metadata(dir).ok())
            .map(|meta| format!("server-{:x}-{:x}", meta.dev(), meta.ino()))
            .collect();
        Self {
            place: Place::of(path),
            servers,
            followed: RefCell::default(),
        }
    }

    fn has(&self, path: &Path) -> bool {
        if let Some(inside) = self.followed.borrow().get(path) {
            return *inside;
        }
        let inside = Place::of(path).is_in(&self.place);
        self.followed.borrow_mut().insert(path.to_owned(), inside);
        inside
    }
}

enum Uses {
    No,
    Yes,
    Unknown,
}

struct Program {
    /// Its folder in `/proc`.
    dir: PathBuf,
    name: String,
    wine: bool,
    /// Its paths lead where this program's own do.
    shares_mounts: bool,
}

/// What a look into a program gave, unless it ended meanwhile.
enum Look<T> {
    Seen(T),
    Hidden,
}

impl<T> Look<T> {
    fn at(read: io::Result<T>) -> Option<Self> {
        match read {
            Ok(value) => Some(Self::Seen(value)),
            // Gone, or a thread of the kernel's, which has none.
            Err(err) if is_nowhere(&err) || is_ended(&err) => None,
            Err(_) => Some(Self::Hidden),
        }
    }
}

fn is_ended(err: &io::Error) -> bool {
    err.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error())
}

impl Program {
    /// The program in `dir`, when it's one that counts.
    fn at(dir: PathBuf) -> Option<Self> {
        let status = match Look::at(fs::read(dir.join("status")))? {
            Look::Seen(status) => String::from_utf8_lossy(&status).into_owned(),
            Look::Hidden => String::new(),
        };
        let field = |key: &str| {
            let line = status.lines().find_map(|line| line.strip_prefix(key));
            line.map(str::trim).unwrap_or_default()
        };
        // It ended, and only its parent hasn't asked how.
        if field("State:").starts_with(['Z', 'X']) {
            return None;
        }
        let words = match Look::at(fs::read(dir.join("cmdline"))) {
            Some(Look::Seen(line)) => split(&line),
            _ => Vec::new(),
        };
        let name = field("Name:").to_owned();
        // What a wrapper starts comes after a `--`, and is a program of its own.
        let mut own = words.iter().take_while(|word| *word != "--");
        let wine = is_wine(&name) || own.any(|word| is_wine(word));
        let user = field("Uid:").split_whitespace().next();
        let mine = user == Some(&rustix::process::getuid().as_raw().to_string());
        if !mine && !wine {
            return None;
        }
        let shares_mounts = shares_mounts(&dir);
        Some(Self {
            dir,
            name,
            wine,
            shares_mounts,
        })
    }

    fn link(&self, name: &str) -> io::Result<PathBuf> {
        #[cfg(test)]
        if HIDDEN.get() == Some(name) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fs::read_link(self.dir.join(name))
    }

    fn uses(&self, paths: &Paths, prefix: &Prefix) -> Uses {
        let mut hidden = false;
        match Look::at(fs::read(self.dir.join("environ"))) {
            Some(Look::Seen(variables)) => {
                let variables = split(&variables);
                // Wine never runs without any, so it only looks that way.
                hidden |= variables.is_empty();
                if variables.iter().any(|text| self.names(paths, prefix, text)) {
                    return Uses::Yes;
                }
            }
            Some(Look::Hidden) => hidden = true,
            None => {}
        }
        for link in ["cwd", "exe"] {
            match Look::at(self.link(link)) {
                Some(Look::Seen(path)) if self.is_inside(&path, prefix) => return Uses::Yes,
                Some(Look::Hidden) => hidden = true,
                _ => {}
            }
        }
        let mut open: Vec<PathBuf> = Vec::new();
        match Look::at(fs::read_dir(self.dir.join("fd"))) {
            Some(Look::Seen(files)) => {
                for file in files.flatten() {
                    match Look::at(fs::read_link(file.path())) {
                        Some(Look::Seen(path)) => open.push(path),
                        Some(Look::Hidden) => hidden = true,
                        None => {}
                    }
                }
            }
            Some(Look::Hidden) => hidden = true,
            None => {}
        }
        match Look::at(fs::read(self.dir.join("maps"))) {
            Some(Look::Seen(maps)) => open.extend(mapped(&maps)),
            Some(Look::Hidden) => hidden = true,
            None => {}
        }
        open.sort();
        open.dedup();
        if open.iter().any(|path| self.is_inside(path, prefix)) {
            return Uses::Yes;
        }
        // It may have ended since, which hides everything too.
        if hidden && self.wine && self.dir.join("status").exists() {
            Uses::Unknown
        } else {
            Uses::No
        }
    }

    /// Whether the variable `text` has a path that leads into the prefix.
    fn names(&self, paths: &Paths, prefix: &Prefix, text: &str) -> bool {
        // Where a shell is or was. The first is its working folder, which is
        // looked at by itself, and the second is no use.
        if text.starts_with("PWD=") || text.starts_with("OLDPWD=") {
            return false;
        }
        pieces(text)
            .iter()
            .filter_map(|piece| whole_path(paths, "", piece, None))
            .any(|path| self.is_inside(&path, prefix))
    }

    /// Whether `path`, as this program has it, is the prefix or in it.
    fn is_inside(&self, path: &Path, prefix: &Prefix) -> bool {
        if !path.is_absolute() {
            return false;
        }
        let names_server = |part: &std::ffi::OsStr| {
            let mut servers = prefix.servers.iter();
            servers.any(|server| part == server.as_str())
        };
        if path.iter().any(names_server) || prefix.has(path) {
            return true;
        }
        if self.shares_mounts {
            return false;
        }
        // A container can have it under another path, which leads there only
        // from the program's own root. That link can't be resolved, only
        // passed through.
        let Some(id) = prefix.place.ids.first() else {
            return false;
        };
        let root = self.dir.join("root");
        path.ancestors().any(|path| {
            let path = root.join(path.strip_prefix("/").unwrap_or(path));
            fs::metadata(path).is_ok_and(|meta| (meta.dev(), meta.ino()) == *id)
        })
    }
}

fn shares_mounts(dir: &Path) -> bool {
    let id = |path: &Path| {
        let meta = fs::metadata(path).ok()?;
        Some((meta.dev(), meta.ino()))
    };
    let same = |link: &str, own: &str| {
        let theirs = id(&dir.join(link));
        theirs.is_some() && theirs == id(Path::new(own))
    };
    same("ns/mnt", "/proc/self/ns/mnt") && same("root", "/")
}

/// The texts between the zeros in `bytes`.
fn split(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|text| !text.is_empty())
        .map(|text| String::from_utf8_lossy(text).into_owned())
        .collect()
}

/// The files in `/proc/PID/maps`, where each is the rest of its line after
/// five fields.
fn mapped(maps: &[u8]) -> Vec<PathBuf> {
    maps.split(|byte| *byte == b'\n')
        .filter_map(|line| {
            let at = line.iter().position(|byte| *byte == b'/')?;
            Some(PathBuf::from(std::ffi::OsString::from_vec(
                line[at..].to_vec(),
            )))
        })
        .collect()
}

/// Whether `text`, a program's name or a word it was started with, says it's
/// Wine, Proton, or something run by them.
fn is_wine(text: &str) -> bool {
    let name = Path::new(text).file_name().unwrap_or_default();
    let name = String::from_utf8_lossy(name.as_bytes()).to_lowercase();
    winpath::is_windows_path(text)
        || name.ends_with(".exe")
        || name.starts_with("wine") && !name.starts_with("wineo")
        || matches!(name.as_str(), "proton" | "umu-run")
}

// Which of every program's links can't be read. Only the kernel can hide just
// one of a program's.
#[cfg(test)]
thread_local! {
    pub(super) static HIDDEN: std::cell::Cell<Option<&'static str>> =
        const { std::cell::Cell::new(None) };
}
