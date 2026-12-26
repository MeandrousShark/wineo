//! Programs in a made-up `/proc`, and a few real ones.
#![cfg(target_os = "linux")]

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::super::running::{HIDDEN, check};
use super::*;
use crate::test_script::KillOnDrop;

struct Proc {
    f: Fixture,
    dir: PathBuf,
    old: PathBuf,
}

/// Who runs a made-up program.
#[derive(Clone, Copy)]
enum By {
    Me,
    Another,
}

impl Proc {
    fn new() -> Self {
        let f = Fixture::new();
        let dir = f.root.join("proc");
        fs::create_dir_all(dir.join(std::process::id().to_string())).unwrap();
        fs::write(dir.join("uptime"), "").unwrap();
        let old = f.prefix("old-game");
        Self { f, dir, old }
    }

    fn program(&self, by: By, name: &str, line: &[&str]) -> PathBuf {
        let dir = self.dir.join("77");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("fd")).unwrap();
        let me = rustix::process::getuid().as_raw();
        let user = match by {
            By::Me => me,
            By::Another => me + 1,
        };
        fs::write(
            dir.join("status"),
            format!("Name:\t{name}\nState:\tS (sleeping)\nUid:\t{user}\t0\t0\t0\n"),
        )
        .unwrap();
        fs::write(dir.join("cmdline"), line.join("\0")).unwrap();
        fs::write(dir.join("environ"), "LANG=C\0").unwrap();
        fs::write(dir.join("maps"), "00-01 r--p 00000000 00:00 0  [heap]\n").unwrap();
        symlink("/", dir.join("cwd")).unwrap();
        symlink("/usr/bin/true", dir.join("exe")).unwrap();
        dir
    }

    fn check(&self) -> Result<(), String> {
        check(&self.f.paths, &self.dir, &self.old).map_err(|error| error.to_string())
    }

    #[track_caller]
    fn uses(&self) {
        let said = self.check().unwrap_err();
        assert!(said.contains("(77) is using"), "{said}");
    }

    #[track_caller]
    fn could_use(&self) {
        let said = self.check().unwrap_err();
        assert!(said.contains("(77) looks like Wine"), "{said}");
    }

    #[track_caller]
    fn doesnt_use(&self) {
        assert_eq!(self.check(), Ok(()));
    }
}

fn relink(to: &Path, at: PathBuf) {
    fs::remove_file(&at).unwrap();
    symlink(to, at).unwrap();
}

#[test]
fn a_program_uses_a_prefix_by_its_variables() {
    let p = Proc::new();
    let old = p.old.display().to_string();
    let link = p.f.root.join("link");
    symlink(&p.old, &link).unwrap();
    for (text, uses) in [
        (format!("WINEPREFIX={old}"), true),
        (format!("STEAM_COMPAT_DATA_PATH={old}/"), true),
        (format!("PATH=/usr/bin:{old}/drive_c/bin"), true),
        (format!("GAME=Z:{}", old.replace('/', "\\")), true),
        (format!("WINEPREFIX={}", link.display()), true),
        (format!("WINEPREFIX={old}-2"), false),
        // Where a shell is counts by itself, and where it was doesn't.
        (format!("PWD={old}"), false),
        (format!("OLDPWD={old}"), false),
    ] {
        let dir = p.program(By::Me, "sh", &["sh"]);
        fs::write(dir.join("environ"), format!("A=b\0{text}\0C=d\0")).unwrap();
        assert_eq!(p.check().is_err(), uses, "{text}");
    }
}

#[test]
fn a_program_uses_a_prefix_by_where_it_is_and_what_it_has_open() {
    let p = Proc::new();
    let file = p.old.join("drive_c/save.dat");
    fs::write(&file, "").unwrap();
    p.program(By::Me, "sh", &["sh"]);
    p.doesnt_use();
    for link in ["cwd", "exe"] {
        let dir = p.program(By::Me, "sh", &["sh"]);
        relink(&p.old.join("drive_c"), dir.join(link));
        p.uses();
    }
    let dir = p.program(By::Me, "sh", &["sh"]);
    symlink("socket:[4]", dir.join("fd/3")).unwrap();
    p.doesnt_use();
    symlink(&file, dir.join("fd/4")).unwrap();
    p.uses();
    let dir = p.program(By::Me, "sh", &["sh"]);
    let deleted = format!("{} (deleted)", file.display());
    symlink(deleted, dir.join("fd/4")).unwrap();
    p.uses();
    let dir = p.program(By::Me, "sh", &["sh"]);
    let maps = format!("00-01 r-xp 00000000 08:01 123    {}\n", file.display());
    fs::write(dir.join("maps"), maps).unwrap();
    p.uses();
}

/// The server's folder is named after the prefix it serves, whatever it's
/// told that prefix is.
#[test]
fn a_wineserver_uses_the_prefix_its_folder_is_named_after() {
    let p = Proc::new();
    let proton = p.f.dir("proton");
    make_prefix(&proton.join("pfx"));
    for (path, inner) in [(&p.old, p.old.clone()), (&proton, proton.join("pfx"))] {
        let meta = fs::metadata(inner).unwrap();
        let dir = p.program(By::Me, "wineserver", &["wineserver"]);
        let server = format!("/tmp/.wine-1/server-{:x}-{:x}", meta.dev(), meta.ino());
        relink(Path::new(&server), dir.join("cwd"));
        assert!(check(&p.f.paths, &p.dir, path).is_err());
        let other = format!("/tmp/.wine-1/server-{:x}-{:x}", meta.dev(), meta.ino() + 1);
        relink(Path::new(&other), dir.join("cwd"));
        assert!(check(&p.f.paths, &p.dir, path).is_ok());
    }
}

/// A container can have the prefix under another path.
#[test]
fn a_program_is_followed_from_its_own_root() {
    let p = Proc::new();
    let dir = p.program(By::Me, "sh", &["sh"]);
    let root = p.f.root.join("container");
    fs::create_dir_all(root.join("mnt")).unwrap();
    symlink(&p.old, root.join("mnt/game")).unwrap();
    symlink(&root, dir.join("root")).unwrap();
    fs::write(dir.join("environ"), "WINEPREFIX=/mnt/game\0").unwrap();
    p.uses();
    fs::write(dir.join("environ"), "WINEPREFIX=/mnt/other\0").unwrap();
    p.doesnt_use();
}

#[test]
fn a_wine_program_that_cant_be_looked_into_could_use_it() {
    let p = Proc::new();
    for (name, line, wine) in [
        ("wine64-preloader", &["x"][..], true),
        ("wineserver", &["/usr/bin/wineserver"], true),
        ("explorer.exe", &["x"], true),
        (
            "SomeLongGameNam",
            &["C:\\Games\\SomeLongGameName.exe"],
            true,
        ),
        ("SomeLongGameNam", &["C:\\Games\\Some"], true),
        ("python3", &["python3", "/opt/GE/proton", "run"], true),
        ("python3", &["python3", "/usr/bin/umu-run", "x"], true),
        ("GAME.EXE", &["x"], true),
        ("browser", &["browser", "--sandbox"], false),
        ("wineo", &["wineo", "list"], false),
        // What a wrapper starts is a program of its own.
        (
            "gamescope",
            &["gamescope", "-f", "--", "wine", "a.exe"],
            false,
        ),
        ("mangohud", &["mangohud", "--", "/opt/proton", "run"], false),
        ("wine", &["wine", "--", "a"], true),
        ("x", &["C:\\a.exe", "--", "a"], true),
    ] {
        for by in [By::Me, By::Another] {
            for file in ["environ", "maps", "fd"] {
                let dir = p.program(by, name, line);
                p.doesnt_use();
                if !locked(&dir.join(file)) {
                    return;
                }
                if wine {
                    p.could_use();
                } else {
                    p.doesnt_use();
                }
                unlock(&dir.join(file));
            }
        }
    }
    let dir = p.program(By::Me, "wineserver", &["wineserver"]);
    fs::write(dir.join("environ"), "").unwrap();
    p.could_use();
}

/// Its working folder and its file say as much as its variables do.
#[test]
fn a_wine_program_with_a_hidden_folder_or_file_could_use_it() {
    let p = Proc::new();
    for link in ["cwd", "exe"] {
        for (name, wine) in [("wine", true), ("sh", false)] {
            p.program(By::Me, name, &[name]);
            HIDDEN.set(None);
            p.doesnt_use();
            HIDDEN.set(Some(link));
            if wine {
                p.could_use();
            } else {
                p.doesnt_use();
            }
        }
    }
}

#[test]
fn a_program_that_ends_while_its_looked_at_doesnt_count() {
    let p = Proc::new();
    let dir = p.program(By::Me, "wine", &["wine"]);
    fs::write(dir.join("environ"), "").unwrap();
    p.could_use();
    // Read once, and gone by the time it was.
    let status = dir.join("status");
    let text = fs::read(&status).unwrap();
    fs::remove_file(&status).unwrap();
    pipe(&status);
    let writer = std::thread::spawn(move || {
        let mut file = fs::OpenOptions::new().write(true).open(&status).unwrap();
        fs::remove_file(status).unwrap();
        file.write_all(&text).unwrap();
    });
    p.doesnt_use();
    writer.join().unwrap();
}

#[test]
fn a_programs_name_cant_move_a_terminals_cursor() {
    let p = Proc::new();
    p.program(By::Me, "wine\x1b[2J", &["x"]);
    let dir = p.dir.join("77");
    relink(&p.old, dir.join("cwd"));
    assert!(p.check().unwrap_err().starts_with("wine?[2J (77) is using"));
    let dir = p.program(By::Me, "wine\x1b[2J", &["x"]);
    fs::write(dir.join("environ"), "").unwrap();
    assert!(p.check().unwrap_err().starts_with("wine?[2J (77) looks"));
}

#[test]
fn another_users_program_counts_only_when_its_wine() {
    let p = Proc::new();
    let variable = format!("WINEPREFIX={}\0", p.old.display());
    let dir = p.program(By::Another, "sh", &["sh"]);
    fs::write(dir.join("environ"), &variable).unwrap();
    p.doesnt_use();
    let dir = p.program(By::Another, "wine", &["wine"]);
    fs::write(dir.join("environ"), &variable).unwrap();
    p.uses();
}

#[test]
fn a_program_that_ended_doesnt_count() {
    let p = Proc::new();
    let dir = p.program(By::Me, "wine", &["wine"]);
    fs::write(
        dir.join("environ"),
        format!("WINEPREFIX={}\0", p.old.display()),
    )
    .unwrap();
    p.uses();
    let status = fs::read_to_string(dir.join("status")).unwrap();
    fs::write(
        dir.join("status"),
        status.replace("S (sleeping)", "Z (zombie)"),
    )
    .unwrap();
    p.doesnt_use();
    // Gone between the listing and the look.
    fs::remove_file(dir.join("status")).unwrap();
    p.doesnt_use();
}

#[test]
fn not_seeing_whats_running_counts_as_using_it() {
    let p = Proc::new();
    fs::remove_dir(p.dir.join(std::process::id().to_string())).unwrap();
    assert!(
        p.check()
            .unwrap_err()
            .starts_with("can't see what programs")
    );
    fs::remove_dir_all(&p.dir).unwrap();
    assert!(
        p.check()
            .unwrap_err()
            .starts_with("can't see what programs")
    );
}

#[test]
fn a_real_program_is_found_while_it_runs() {
    let f = Fixture::new();
    let old = f.prefix("old-game");
    let real = Path::new("/proc");
    check(&f.paths, real, &old).unwrap();
    let script = f.root.join("game.sh");
    write_script(&script, "#!/bin/sh\necho up\nread line\n");
    let start = |command: &mut Command| {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut out = child.stdout.take().unwrap();
        let child = KillOnDrop::group(child);
        // Once it runs, its shell has replaced this program's copy.
        out.read_exact(&mut [0; 3]).unwrap();
        child
    };
    let by_variable = start(Command::new(&script).env("WINEPREFIX", &old));
    let said = check(&f.paths, real, &old).unwrap_err().to_string();
    assert!(said.contains(&format!("({})", by_variable.id())), "{said}");
    drop(by_variable);
    let by_folder = start(Command::new(&script).current_dir(&old));
    assert!(check(&f.paths, real, &old).is_err());
    drop(by_folder);
    check(&f.paths, real, &old).unwrap();
}
