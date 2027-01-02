//! `wineo import roms`: emulated games from a folder of ROMs, or one file,
//! each its own native environment.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap_complete::ArgValueCompleter;
use serde_json::{Value, json};
use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::emulator::{self, Core, Emulator, Install};
use wineo_core::launch;
use wineo_core::paths::Paths;
use wineo_core::rom_import::{
    self, Applying, Batch, BatchReport, Emulating, Entry, EntryState, EntrySystem, Listing, Plan,
    Scan,
};
use wineo_core::steamgriddb::Key;

use super::art::{Access, AutoFetch, KeyCheck, Pick};
use super::import::ReturnToSourceMenu;
use super::table::render_columns;
use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::picker;
use crate::prompt::{self, Canceled, Choice, NoInput, Prompt, Reply, Terminal, numbered};
use crate::style;
use crate::text;

/// Everything but `--json`, which `--emulators` takes alone.
const EMULATORS_CONFLICTS: [&str; 15] = [
    "path",
    "emulator",
    "exe",
    "custom",
    "args",
    "ext",
    "core",
    "system",
    "list",
    "game",
    "all",
    "yes",
    "no_fullscreen",
    "art",
    "dry_run",
];

#[derive(clap::Args, Default)]
#[command(group = clap::ArgGroup::new("json_mode").args(["list", "emulators"]).multiple(true))]
pub struct Args {
    /// A folder of games, or one game's file
    #[arg(value_name = "PATH", value_hint = clap::ValueHint::AnyPath)]
    pub path: Option<String>,
    /// The emulator, by id, like dolphin or retroarch
    #[arg(
        long,
        value_name = "ID",
        add = ArgValueCompleter::new(crate::completion::emulators)
    )]
    pub emulator: Option<String>,
    /// With --emulator, run it from this file, like an AppImage
    #[arg(
        long,
        value_name = "PATH",
        requires = "emulator",
        value_hint = clap::ValueHint::FilePath
    )]
    pub exe: Option<String>,
    /// A custom emulator's command, a path or a name on PATH
    #[arg(
        long,
        value_name = "EXE",
        conflicts_with_all = ["emulator", "core"],
        requires_all = ["args", "ext"],
        value_hint = clap::ValueHint::CommandName
    )]
    pub custom: Option<String>,
    /// With --custom, its arguments in one string, with {rom} for the game
    #[arg(
        long,
        value_name = "ARGS",
        requires = "custom",
        allow_hyphen_values = true
    )]
    pub args: Option<String>,
    /// With --custom, its games' file types, like nsp,xci
    #[arg(long, value_name = "EXT", requires = "custom", value_delimiter = ',')]
    pub ext: Vec<String>,
    /// RetroArch's core, by id, name, file name, or path
    #[arg(
        long,
        value_name = "CORE",
        add = ArgValueCompleter::new(crate::completion::cores)
    )]
    pub core: Option<String>,
    /// The system for games whose file type doesn't tell, or a custom emulator's
    #[arg(
        long,
        value_name = "SYSTEM",
        add = ArgValueCompleter::new(crate::completion::systems)
    )]
    pub system: Option<String>,
    /// List the games without importing
    #[arg(long, conflicts_with_all = ["game", "all", "yes", "art", "dry_run"])]
    pub list: bool,
    /// Import one game, by its title, file name, or path
    #[arg(long, value_name = "NAME")]
    pub game: Option<String>,
    /// Import every game not imported yet
    #[arg(long, conflicts_with = "game")]
    pub all: bool,
    /// Skip the confirmation
    #[arg(short, long)]
    pub yes: bool,
    /// Don't start the games in fullscreen
    #[arg(long)]
    pub no_fullscreen: bool,
    /// Fetch art from SteamGridDB, using the top match for each title
    #[arg(long)]
    pub art: bool,
    /// Review the import without changing anything
    #[arg(long)]
    pub dry_run: bool,
    /// List the emulators wineo found, and RetroArch's cores
    #[arg(long, conflicts_with_all = EMULATORS_CONFLICTS)]
    pub emulators: bool,
    /// With --list or --emulators, print JSON
    #[arg(long, requires = "json_mode")]
    pub json: bool,
}

pub fn run(paths: &Paths, args: Args, first_question: bool) -> anyhow::Result<ExitCode> {
    // Core refuses too; this says so before anything is read.
    anyhow::ensure!(paths.portable_root().is_none(), tr!("roms-not-portable"));
    let global = GlobalConfig::load(paths)?;
    let host = Host::new(paths, &global);
    let result = if args.emulators {
        emulators(paths, &host, args.json)
    } else {
        Flow {
            paths,
            global: &global,
            host: &host,
            args: &args,
            prompt: None,
            first_question,
        }
        .run()
    };
    match result {
        Err(error) if canceled(&error) => {
            eprintln!("{}", tr!("import-canceled-period"));
            Ok(cancel::exit_code())
        }
        other => other,
    }
}

fn canceled(error: &anyhow::Error) -> bool {
    cancel::prompted(error) || error.is::<wineo_core::import::Cancelled>() || cancel::core(error)
}

/// Where emulators and RetroArch's cores are looked for: the PATH a launch
/// would use, and the system folders.
pub(crate) struct Host {
    path_var: OsString,
    exports: Vec<PathBuf>,
    system_root: PathBuf,
}

impl Host {
    pub(crate) fn new(paths: &Paths, global: &GlobalConfig) -> Self {
        let system_root = test_system_root().unwrap_or_else(|| PathBuf::from("/"));
        Self {
            path_var: launch::native_path_var(&global.env),
            exports: emulator::flatpak_exports(paths, &system_root),
            system_root,
        }
    }

    pub(crate) fn installs(&self, emulator: Emulator) -> Vec<Install> {
        emulator::installs(emulator, &self.path_var, &self.exports)
    }

    pub(crate) fn pick_file(
        &self,
        paths: &Paths,
        emulator: Emulator,
        picked: &str,
    ) -> anyhow::Result<Install> {
        Ok(emulator::pick_file(paths, emulator, &self.exports, picked)?)
    }

    pub(crate) fn cores(&self, paths: &Paths, install: &Install) -> Vec<Core> {
        emulator::cores(&emulator::core_folders(paths, install, &self.system_root))
    }
}

/// Debug builds look for system folders under `WINEO_TEST_SYSTEM_ROOT`, so
/// CLI tests never read the host's emulators or cores. Release builds never
/// look at the variable.
fn test_system_root() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(root) = std::env::var_os("WINEO_TEST_SYSTEM_ROOT").filter(|root| !root.is_empty()) {
        return Some(PathBuf::from(root));
    }
    None
}

/// A built-in emulator by its id. Unlike `[emulation]`, an id this wineo
/// doesn't know is an error.
pub(crate) fn emulator_by_id(id: &str) -> anyhow::Result<Emulator> {
    Emulator::BUILT_IN
        .into_iter()
        .find(|emulator| emulator.id() == id)
        .ok_or_else(|| {
            let id = id.to_owned();
            language::told(move || {
                let known: Vec<&str> = Emulator::BUILT_IN.iter().map(|e| e.id()).collect();
                tr!(
                    "roms-unknown-emulator",
                    id = id.as_str(),
                    known = language::list(&known)
                )
            })
        })
}

/// Whether `query` names `core` by its id, display name, or file name,
/// without regard to case, or is the path to its file.
fn core_matches(paths: &Paths, core: &Core, query: &str) -> bool {
    let query = query.trim();
    let folded = wineo_core::name::fold_case(query);
    // Display names can hold a `/`, so only something else is a path.
    [core.id(), core.name(), core.file_name()]
        .iter()
        .any(|name| wineo_core::name::fold_case(name) == folded)
        || (query.contains('/') && same_path(&paths.expand(query), &core.path))
}

/// Whether two paths name the same file, also through links. A relative
/// path is read from the working directory.
fn same_path(a: &Path, b: &Path) -> bool {
    let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    absolute(a) == absolute(b)
        || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// The ids that more than one of `cores` has, like a distro snes9x and
/// one RetroArch downloaded.
fn shared_ids(cores: &[Core]) -> HashSet<&str> {
    let mut seen = HashSet::new();
    cores
        .iter()
        .map(Core::id)
        .filter(|id| !seen.insert(*id))
        .collect()
}

fn core_folder(core: &Core) -> String {
    core.path
        .parent()
        .map(|dir| dir.display().to_string())
        .unwrap_or_default()
}

/// How `--core` names each of `cores`: its id, or its path when another
/// has the same id.
fn core_flags(cores: &[Core]) -> Vec<String> {
    let shared = shared_ids(cores);
    cores
        .iter()
        .map(|core| {
            if shared.contains(core.id()) {
                core.path.display().to_string()
            } else {
                core.id().to_owned()
            }
        })
        .collect()
}

fn install_label(emulator: Emulator, install: &Install) -> String {
    match install {
        Install::Path { name, .. } => format!("{} ({name})", emulator.name()),
        Install::Flatpak { .. } => format!("{} (Flatpak)", emulator.name()),
        Install::File(path) => format!("{} ({})", emulator.name(), path.display()),
    }
}

fn install_path(install: &Install) -> &Path {
    match install {
        Install::Path { found, .. } => found,
        Install::Flatpak { script } => script,
        Install::File(path) => path,
    }
}

fn emulators(paths: &Paths, host: &Host, json: bool) -> anyhow::Result<ExitCode> {
    let found: Vec<(Emulator, Vec<Install>)> = Emulator::BUILT_IN
        .into_iter()
        .map(|emulator| (emulator, host.installs(emulator)))
        .filter(|(_, installs)| !installs.is_empty())
        .collect();
    let cores = |install: &Install| host.cores(paths, install);
    if json {
        let emulators: Vec<Value> = found
            .iter()
            .map(|(emulator, installs)| {
                let installs: Vec<Value> = installs
                    .iter()
                    .map(|install| {
                        let mut value = json!({
                            "kind": match install {
                                Install::Path { .. } => "path",
                                Install::Flatpak { .. } => "flatpak",
                                Install::File(_) => "file",
                            },
                            "exe": match install {
                                Install::Path { name, .. } => Some(*name),
                                _ => None,
                            },
                            "path": install_path(install).to_string_lossy(),
                            "app": match install {
                                Install::Flatpak { .. } => emulator.flatpak_id(),
                                _ => None,
                            },
                        });
                        if *emulator == Emulator::RetroArch {
                            value["cores"] = cores(install).iter().map(core_json).collect();
                        }
                        value
                    })
                    .collect();
                json!({
                    "id": emulator.id(),
                    "name": emulator.name(),
                    "installs": installs,
                })
            })
            .collect();
        super::json::print(&json!({ "emulators": emulators }))?;
        return Ok(ExitCode::SUCCESS);
    }
    if found.is_empty() {
        println!("{}", tr!("roms-no-emulators"));
        return Ok(ExitCode::SUCCESS);
    }
    let mut rows = vec![[
        tr!("gog-list-column-id"),
        tr!("update-column-name"),
        tr!("roms-column-found"),
    ]];
    for (emulator, installs) in &found {
        for install in installs {
            let place = match install {
                Install::Flatpak { .. } => {
                    format!("Flatpak {}", emulator.flatpak_id().unwrap_or_default())
                }
                other => install_path(other).display().to_string(),
            };
            rows.push([emulator.id().to_owned(), emulator.name().to_owned(), place]);
        }
    }
    for line in render_columns(&rows) {
        println!("{line}");
    }
    for (emulator, installs) in &found {
        if *emulator != Emulator::RetroArch {
            continue;
        }
        for install in installs {
            println!();
            println!(
                "{}",
                tr!(
                    "roms-cores-for",
                    emulator = install_label(*emulator, install)
                )
            );
            let cores = cores(install);
            if cores.is_empty() {
                println!("{}", tr!("roms-cores-none"));
                continue;
            }
            let row = |core: &Core| {
                [
                    core.id().to_owned(),
                    core.name().to_owned(),
                    core.system().unwrap_or("-").to_owned(),
                ]
            };
            // The folder tells apart cores with one id.
            let lines = if shared_ids(&cores).is_empty() {
                let mut rows = vec![[
                    tr!("roms-column-core"),
                    tr!("update-column-name"),
                    tr!("roms-column-system"),
                ]];
                rows.extend(cores.iter().map(row));
                render_columns(&rows)
            } else {
                let mut rows = vec![[
                    tr!("roms-column-core"),
                    tr!("update-column-name"),
                    tr!("roms-column-system"),
                    tr!("roms-column-folder"),
                ]];
                rows.extend(cores.iter().map(|core| {
                    let [id, name, system] = row(core);
                    [id, name, system, core_folder(core)]
                }));
                render_columns(&rows)
            };
            for line in lines {
                println!("  {line}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn core_json(core: &Core) -> Value {
    json!({
        "id": core.id(),
        "name": core.name(),
        "file": core.path.to_string_lossy(),
        "system": core.system(),
        "extensions": core.extensions(),
    })
}

/// What runs the games, before a RetroArch core is picked.
#[derive(Clone)]
enum Chosen {
    BuiltIn(Emulator, Install),
    Custom {
        exe: String,
        args: String,
        ext: Vec<String>,
    },
}

impl Chosen {
    fn retroarch(&self) -> Option<&Install> {
        match self {
            Self::BuiltIn(Emulator::RetroArch, install) => Some(install),
            _ => None,
        }
    }

    /// The systems a game whose file could be either is chosen from.
    fn systems(&self) -> &'static [&'static str] {
        match self {
            Self::BuiltIn(emulator, _) => emulator.systems(),
            Self::Custom { .. } => &[],
        }
    }
}

/// Which games were picked.
#[derive(Clone)]
enum Picked {
    One(Entry),
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Emulator,
    Folder,
    Core,
    System,
    Game,
    Confirm,
}

type Ask = Prompt<Terminal, crate::output::Stream<io::Stdout>>;

struct Flow<'a> {
    paths: &'a Paths,
    global: &'a GlobalConfig,
    host: &'a Host,
    args: &'a Args,
    prompt: Option<Ask>,
    first_question: bool,
}

impl Flow<'_> {
    fn interactive(&self) -> bool {
        !self.args.dry_run && !self.args.list && prompt::interactive()
    }

    /// The terminal, opened on the first question. `what` names the flags
    /// that answer it instead.
    fn ask(&mut self, what: &str) -> anyhow::Result<&mut Ask> {
        if !self.interactive() {
            // These never ask, so a terminal wouldn't help.
            if prompt::interactive() && (self.args.list || self.args.dry_run) {
                let flag = if self.args.list {
                    "--list"
                } else {
                    "--dry-run"
                };
                anyhow::bail!(tr!("roms-flag-needs", flag = flag, what = what));
            }
            anyhow::bail!(tr!("roms-needs-terminal", what = what));
        }
        if self.prompt.is_none() {
            self.prompt = Some(
                Prompt::new(Terminal::open()?, crate::output::stdout())
                    .with_first_question(self.first_question),
            );
        }
        Ok(self.prompt.as_mut().expect("opened above"))
    }

    fn run(mut self) -> anyhow::Result<ExitCode> {
        let args = self.args;
        let mut chosen = self.fixed_emulator()?;
        let emulator_fixed = chosen.is_some();
        let mut folder = args.path.clone();
        let mut core: Option<Core> = None;
        let mut system = args.system.clone();
        let mut picked: Option<Picked> = None;
        let mut listing = Listing::default();
        let mut single = false;
        // The questions asked so far, for going back.
        let mut asked: Vec<Step> = Vec::new();
        let mut step = Step::Emulator;
        loop {
            let first = asked.is_empty();
            if let Some(prompt) = self.prompt.as_mut() {
                prompt.set_first_question(first && self.first_question);
            }
            let reply: Reply<()> = match step {
                Step::Emulator => {
                    if emulator_fixed {
                        step = Step::Folder;
                        continue;
                    }
                    match self.ask_emulator()? {
                        Reply::Value(value) => {
                            chosen = Some(value);
                            core = None;
                            system = args.system.clone();
                            Reply::Value(())
                        }
                        Reply::Back => Reply::Back,
                    }
                }
                Step::Folder => {
                    if args.path.is_some() {
                        step = Step::Core;
                        continue;
                    }
                    match self.ask_folder(folder.as_deref())? {
                        Reply::Value(value) => {
                            folder = Some(value);
                            core = None;
                            system = args.system.clone();
                            Reply::Value(())
                        }
                        Reply::Back => Reply::Back,
                    }
                }
                Step::Core => {
                    let chosen = chosen.as_ref().expect("asked first");
                    let folder = folder.as_deref().expect("asked first");
                    let Some(install) = chosen.retroarch() else {
                        anyhow::ensure!(args.core.is_none(), tr!("roms-core-retroarch-only"));
                        listing = self.listing(chosen, None, folder)?;
                        single = is_single(self.paths, folder, &listing);
                        step = Step::System;
                        continue;
                    };
                    let cores = self.host.cores(self.paths, install);
                    let candidates = match &args.core {
                        Some(query) => {
                            let found = named_cores(self.paths, &cores, query)?;
                            if found.len() > 1 && !self.interactive() {
                                return Err(ambiguous_core(query, &found));
                            }
                            found
                        }
                        None => {
                            let matching =
                                rom_import::matching_cores(self.paths, &cores, Path::new(folder))?;
                            if matching.is_empty() {
                                if cores.is_empty() {
                                    anyhow::bail!(tr!("roms-no-cores"));
                                }
                                anyhow::bail!(tr!("roms-no-matching-core", folder = folder));
                            }
                            matching
                        }
                    };
                    let fixed = match candidates.as_slice() {
                        [one] => Some(one.clone()),
                        many => {
                            let what =
                                tr!("roms-what-core", cores = language::list(&core_flags(many)));
                            let shared = shared_ids(many);
                            let choices = numbered(many.iter().map(|core| {
                                (core_label(core, shared.contains(core.id())), core.clone())
                            }));
                            let prompt = self.ask(&what)?;
                            let (heading, label) = (tr!("roms-which-core"), tr!("roms-core-label"));
                            match prompt.choose(&heading, &label, &choices, None, true)? {
                                Reply::Value(value) => {
                                    core = Some(value);
                                    None
                                }
                                Reply::Back => {
                                    match asked.pop() {
                                        Some(previous) => step = previous,
                                        None => return Err(self.leave()),
                                    }
                                    continue;
                                }
                            }
                        }
                    };
                    let asked_core = fixed.is_none();
                    if let Some(fixed) = fixed {
                        core = Some(fixed);
                    }
                    listing = self.listing(chosen, core.as_ref(), folder)?;
                    single = is_single(self.paths, folder, &listing);
                    if asked_core {
                        Reply::Value(())
                    } else {
                        step = Step::System;
                        continue;
                    }
                }
                Step::System => {
                    let chosen = chosen.as_ref().expect("asked first");
                    let systems = chosen.systems();
                    let custom = matches!(chosen, Chosen::Custom { .. });
                    // Only the games that would be imported can need it.
                    let root = root(self.paths, folder.as_deref().expect("asked first"));
                    let relevant: Vec<&Entry> = match (&args.game, single) {
                        (Some(query), false) => listing
                            .entries
                            .iter()
                            .filter(|entry| game_matches(self.paths, &root, entry, query))
                            .collect(),
                        _ => listing.entries.iter().collect(),
                    };
                    let needed = !custom
                        && relevant.iter().any(|entry| {
                            entry.state == EntryState::New && entry.system == EntrySystem::Ambiguous
                        });
                    if !needed || args.system.is_some() || args.list {
                        step = Step::Game;
                        continue;
                    }
                    let what = tr!(
                        "roms-what-system",
                        systems = systems.join(&format!(" {} --system ", tr!("join-or")))
                    );
                    let heading = tr!(
                        "roms-which-system",
                        systems = systems.join(&format!(" {} ", tr!("join-or")))
                    );
                    let choices = numbered(
                        systems
                            .iter()
                            .map(|id| ((*id).to_owned(), (*id).to_owned())),
                    );
                    let default = system
                        .as_deref()
                        .and_then(|current| systems.iter().position(|id| *id == current))
                        .map(|index| (index + 1).to_string());
                    let prompt = self.ask(&what)?;
                    let label = tr!("roms-system-label");
                    match prompt.choose(&heading, &label, &choices, default.as_deref(), true)? {
                        Reply::Value(value) => {
                            system = Some(value);
                            Reply::Value(())
                        }
                        Reply::Back => Reply::Back,
                    }
                }
                Step::Game => {
                    let folder = folder.as_deref().expect("asked first");
                    if args.list {
                        return self.list(
                            chosen.as_ref(),
                            core.as_ref(),
                            &listing,
                            folder,
                            system.as_deref(),
                        );
                    }
                    let root = root(self.paths, folder);
                    let fixed = if single {
                        let entry = &listing.entries[0];
                        anyhow::ensure!(!args.all, tr!("roms-all-needs-folder"));
                        if let Some(query) = &args.game {
                            anyhow::ensure!(
                                game_matches(self.paths, &root, entry, query),
                                tr!(
                                    "roms-game-no-match",
                                    query = query.as_str(),
                                    folder = folder
                                )
                            );
                        }
                        Some(Picked::One(entry.clone()))
                    } else if args.all {
                        Some(Picked::All)
                    } else if let Some(query) = &args.game {
                        Some(Picked::One(find_game(
                            self.paths, &root, &listing, query, folder,
                        )?))
                    } else {
                        None
                    };
                    if let Some(fixed) = fixed {
                        picked = Some(fixed);
                        step = Step::Confirm;
                        continue;
                    }
                    match self.ask_game(&listing, folder)? {
                        Reply::Value(value) => {
                            picked = Some(value);
                            Reply::Value(())
                        }
                        Reply::Back => Reply::Back,
                    }
                }
                Step::Confirm => {
                    let chosen = chosen.as_ref().expect("asked first");
                    let picked = picked.clone().expect("asked first");
                    let guided = !asked.is_empty();
                    match self.confirm(
                        chosen,
                        core.as_ref(),
                        &listing,
                        picked,
                        system.as_deref(),
                        guided,
                    )? {
                        Some(code) => return Ok(code),
                        None => Reply::Back,
                    }
                }
            };
            match reply {
                Reply::Value(()) => {
                    asked.push(step);
                    step = next(step);
                }
                Reply::Back => match asked.pop() {
                    Some(previous) => step = previous,
                    None => return Err(self.leave()),
                },
            }
        }
    }

    /// Esc at the first question ends the import, or goes back to
    /// `import`'s menu when that asked first.
    fn leave(&self) -> anyhow::Error {
        if self.first_question {
            Canceled.into()
        } else {
            ReturnToSourceMenu.into()
        }
    }

    /// The emulator the flags name, if they name one.
    fn fixed_emulator(&self) -> anyhow::Result<Option<Chosen>> {
        let args = self.args;
        if let Some(exe) = &args.custom {
            return Ok(Some(Chosen::Custom {
                exe: exe.clone(),
                args: args.args.clone().unwrap_or_default(),
                ext: args.ext.clone(),
            }));
        }
        let Some(id) = &args.emulator else {
            return Ok(None);
        };
        let emulator = emulator_by_id(id)?;
        let install = match &args.exe {
            Some(exe) => self.host.pick_file(self.paths, emulator, exe)?,
            None => self
                .host
                .installs(emulator)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    anyhow::anyhow!(tr!("roms-emulator-not-found", emulator = emulator.name()))
                })?,
        };
        Ok(Some(Chosen::BuiltIn(emulator, install)))
    }

    fn ask_emulator(&mut self) -> anyhow::Result<Reply<Chosen>> {
        // --core only means something to RetroArch.
        let retroarch_only = self.args.core.is_some();
        let found: Vec<(String, Chosen)> = Emulator::BUILT_IN
            .into_iter()
            .filter(|emulator| !retroarch_only || *emulator == Emulator::RetroArch)
            .flat_map(|emulator| {
                self.host
                    .installs(emulator)
                    .into_iter()
                    .map(move |install| {
                        (
                            install_label(emulator, &install),
                            Chosen::BuiltIn(emulator, install),
                        )
                    })
            })
            .collect();
        if found.is_empty() && retroarch_only {
            anyhow::bail!(tr!("roms-core-no-retroarch"));
        }
        if found.is_empty() {
            anyhow::bail!(tr!("roms-no-emulators-pass"));
        }
        let choices = numbered(found);
        let prompt = self.ask(&tr!("roms-what-emulator"))?;
        let (heading, label) = (tr!("roms-which-emulator"), tr!("roms-emulator-label"));
        prompt.choose(&heading, &label, &choices, None, true)
    }

    fn ask_folder(&mut self, current: Option<&str>) -> anyhow::Result<Reply<String>> {
        let paths = self.paths;
        let prompt = self.ask(&tr!("roms-what-folder"))?;
        prompt.text(&tr!("roms-folder-label"), current, |text| {
            let path = paths
                .absolute(&picker::clean_path(text))
                .map_err(|error| language::top(&error).whole())?;
            if path.exists() {
                Ok(path.display().to_string())
            } else {
                Err(tr!(
                    "roms-folder-missing",
                    path = path.display().to_string()
                ))
            }
        })
    }

    fn listing(
        &self,
        chosen: &Chosen,
        core: Option<&Core>,
        folder: &str,
    ) -> anyhow::Result<Listing> {
        let scan = match (chosen, core) {
            (Chosen::BuiltIn(Emulator::RetroArch, _), Some(core)) => Scan::RetroArch(core.clone()),
            (Chosen::BuiltIn(emulator, _), _) => Scan::BuiltIn(*emulator),
            (Chosen::Custom { ext, .. }, _) => Scan::Custom {
                extensions: ext.clone(),
                system: self.args.system.clone(),
            },
        };
        rom_import::listing(self.paths, &scan, Path::new(folder))
    }

    /// The game to import. Like the other imports' pickers, having nothing
    /// to pick is an error.
    fn ask_game(&mut self, listing: &Listing, folder: &str) -> anyhow::Result<Reply<Picked>> {
        // --list can't be combined with --dry-run, so don't suggest it there.
        let what = if self.args.dry_run {
            tr!("roms-what-game-dry-run")
        } else {
            tr!("roms-what-game")
        };
        self.ask(&what)?;
        let new: Vec<&Entry> = listing
            .entries
            .iter()
            .filter(|entry| entry.state == EntryState::New)
            .collect();
        if new.is_empty() {
            print_skipped(listing);
            if listing.entries.is_empty() {
                anyhow::bail!(tr!("roms-no-games", folder = folder));
            }
            let imported = listing
                .entries
                .iter()
                .filter(|entry| matches!(entry.state, EntryState::AlreadyImported(_)))
                .count();
            let unusable = listing.entries.len() - imported;
            return Err(nothing_to_import(folder, imported, unusable));
        }
        let mut choices: Vec<Choice<Picked>> = numbered(
            new.iter()
                .map(|entry| (entry_label(entry), Picked::One((*entry).clone()))),
        );
        choices.push(Choice::letter(
            'a',
            tr!("roms-choice-all", count = new.len()),
            Picked::All,
        ));
        let prompt = self.ask(&what)?;
        let (heading, label) = (tr!("roms-which-game"), tr!("heroic-game-label"));
        prompt.choose(&heading, &label, &choices, None, true)
    }

    fn list(
        &self,
        chosen: Option<&Chosen>,
        core: Option<&Core>,
        listing: &Listing,
        folder: &str,
        system: Option<&str>,
    ) -> anyhow::Result<ExitCode> {
        let emulator = match chosen {
            Some(Chosen::BuiltIn(emulator, _)) => emulator.id(),
            _ => emulator::CUSTOM,
        };
        let systems = chosen.map(Chosen::systems).unwrap_or_default();
        // A custom emulator's system is its games' tag, not a choice.
        if let (Some(chosen @ Chosen::BuiltIn(..)), Some(system)) = (chosen, system) {
            rom_import::check_system(&self.emulating(chosen, core), system)?;
        }
        // --system answers the files that could be either, as the import would.
        let entry_system = |entry: &Entry| -> Option<String> {
            match &entry.system {
                EntrySystem::Known(system) => Some(system.clone()),
                EntrySystem::Ambiguous => system.map(str::to_owned),
                EntrySystem::Unknown => None,
            }
        };
        if self.args.json {
            let games: Vec<Value> = listing
                .entries
                .iter()
                .map(|entry| {
                    let (state, environment, reason) = match &entry.state {
                        EntryState::New => ("new", None, None),
                        EntryState::AlreadyImported(name) => ("imported", Some(name), None),
                        EntryState::Unusable(reason) => ("unusable", None, Some(reason)),
                    };
                    json!({
                        "title": entry.title,
                        "file": entry.file_name,
                        "rom": entry.rom.to_string_lossy(),
                        "system": entry_system(entry),
                        "ambiguous": entry.system == EntrySystem::Ambiguous,
                        "state": state,
                        "environment": environment,
                        "reason": reason,
                    })
                })
                .collect();
            super::json::print(&json!({
                "emulator": emulator,
                "core": core.map(Core::id),
                "games": games,
                "skipped": listing
                    .skipped
                    .iter()
                    .map(|dir| dir.to_string_lossy())
                    .collect::<Vec<_>>(),
            }))?;
            return Ok(ExitCode::SUCCESS);
        }
        if listing.entries.is_empty() {
            println!("{}", tr!("roms-no-games", folder = folder));
        } else {
            let mut rows = vec![[
                tr!("import-steam-column-title"),
                tr!("roms-column-system"),
                tr!("roms-column-file"),
                tr!("import-steam-column-imported"),
            ]];
            rows.extend(listing.entries.iter().map(|entry| {
                let system = entry_system(entry).unwrap_or_else(|| {
                    if entry.system == EntrySystem::Ambiguous {
                        systems.join(&format!(" {} ", tr!("join-or")))
                    } else {
                        "-".to_owned()
                    }
                });
                let imported = match &entry.state {
                    EntryState::New => String::new(),
                    EntryState::AlreadyImported(name) => name.clone(),
                    EntryState::Unusable(reason) => language::message(reason)
                        .within(|reason| tr!("roms-cant-import", reason = reason)),
                };
                [
                    entry.title.clone(),
                    system,
                    entry.file_name.clone(),
                    imported,
                ]
            }));
            for line in render_columns(&rows) {
                println!("{line}");
            }
        }
        print_skipped(listing);
        Ok(ExitCode::SUCCESS)
    }

    fn emulating(&self, chosen: &Chosen, core: Option<&Core>) -> Emulating {
        let fullscreen = !self.args.no_fullscreen;
        match (chosen, core) {
            (Chosen::BuiltIn(Emulator::RetroArch, install), Some(core)) => Emulating::RetroArch {
                install: install.clone(),
                core: core.clone(),
                fullscreen,
            },
            (Chosen::BuiltIn(emulator, install), _) => Emulating::BuiltIn {
                emulator: *emulator,
                install: install.clone(),
                fullscreen,
            },
            (Chosen::Custom { exe, args, .. }, _) => Emulating::Custom {
                exe: exe.clone(),
                args: args.clone(),
            },
        }
    }

    /// Plans, reviews, and imports the picked games. None goes back to the
    /// game question.
    fn confirm(
        &mut self,
        chosen: &Chosen,
        core: Option<&Core>,
        listing: &Listing,
        picked: Picked,
        system: Option<&str>,
        guided: bool,
    ) -> anyhow::Result<Option<ExitCode>> {
        let args = self.args;
        let all = matches!(picked, Picked::All);
        let entries: Vec<Entry> = match picked {
            Picked::One(entry) => vec![entry],
            Picked::All => listing.entries.clone(),
        };
        if all && !args.dry_run && !args.yes && !guided && !self.interactive() {
            anyhow::bail!(tr!("roms-bulk-needs-terminal"));
        }
        let custom = matches!(chosen, Chosen::Custom { .. });
        let emulating = self.emulating(chosen, core);
        let ambiguous = if custom { None } else { system };
        let batch =
            rom_import::plan_batch(self.paths, self.global, &emulating, entries, ambiguous)?;
        if !all && batch.ready.is_empty() {
            if let Some(already) = batch.already.first() {
                println!("{}", tr!("import-already", name = already.name.as_str()));
                if args.dry_run {
                    println!("{}", tr!("import-dry-run"));
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            if let Some(failure) = batch.failures.first() {
                let failure = failure.clone();
                return Err(language::told(move || {
                    language::message(&failure.reason).within(|reason| {
                        tr!(
                            "roms-cant-import-title",
                            title = failure.title.as_str(),
                            reason = reason
                        )
                    })
                }));
            }
        }
        print_skipped(listing);
        // Checked before the review, so it says what will happen.
        let key = if args.art {
            art_key(self.paths, self.global)
        } else {
            None
        };
        if all {
            review_batch(&batch, chosen, core, key.is_some());
        } else if let Some(plan) = batch.ready.first() {
            review(self.paths, plan, chosen, core, key.is_some());
        }
        if args.dry_run {
            for failure in &batch.failures {
                eprintln!(
                    "{}",
                    language::message(&failure.reason).within(|reason| tr!(
                        "import-failed",
                        name = failure.title.as_str(),
                        reason = reason
                    ))
                );
            }
            println!("{}", tr!("import-dry-run"));
            return Ok(Some(if batch.failures.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }));
        }
        let count = batch.ready.len();
        if count > 0 && !args.yes && (guided || all) {
            let label = if all {
                tr!("steam-bulk-import", count = count)
            } else {
                tr!("steam-import-it")
            };
            let prompt = self.ask(&tr!("roms-what-yes"))?;
            prompt.confirm_hint(guided)?;
            match prompt.confirm(&label, true)? {
                Reply::Value(true) => {}
                Reply::Value(false) => return Err(Canceled.into()),
                Reply::Back if guided => return Ok(None),
                Reply::Back => return Err(Canceled.into()),
            }
        }
        let report = apply(self.paths, self.global, batch, key.as_ref())?;
        Ok(Some(finish(&report, all)))
    }
}

fn next(step: Step) -> Step {
    match step {
        Step::Emulator => Step::Folder,
        Step::Folder => Step::Core,
        Step::Core => Step::System,
        Step::System => Step::Game,
        Step::Game | Step::Confirm => Step::Confirm,
    }
}

/// The folder or file the games were listed from, as `listing` reads it:
/// `~` expanded and absolute.
fn root(paths: &Paths, folder: &str) -> PathBuf {
    let expanded = paths.expand(folder);
    std::path::absolute(&expanded).unwrap_or(expanded)
}

/// Whether `folder` is one game: a file, or a folder game such as a Cemu
/// title folder.
fn is_single(paths: &Paths, folder: &str, listing: &Listing) -> bool {
    let [entry] = listing.entries.as_slice() else {
        return false;
    };
    let given = root(paths, folder);
    if std::fs::metadata(&given).is_ok_and(|metadata| metadata.is_file()) {
        return true;
    }
    same_path(&entry.rom, &given)
}

fn ambiguous_core(query: &str, found: &[Core]) -> anyhow::Error {
    let query = query.to_owned();
    let paths: Vec<String> = found
        .iter()
        .map(|core| core.path.display().to_string())
        .collect();
    language::told(move || {
        tr!(
            "roms-core-ambiguous",
            query = query.as_str(),
            cores = language::list(&paths)
        )
    })
}

/// For a folder with games, none of them left to import.
fn nothing_to_import(folder: &str, imported: usize, unusable: usize) -> anyhow::Error {
    let folder = folder.to_owned();
    language::told(move || {
        let mut parts = Vec::new();
        if imported > 0 {
            parts.push(tr!("roms-part-imported", count = imported));
        }
        if unusable > 0 {
            parts.push(tr!("roms-part-unusable", count = unusable));
        }
        tr!(
            "roms-nothing-to-import",
            folder = folder.as_str(),
            parts = language::list(&parts)
        )
    })
}

/// Every core `query` names. Several cores can share an id.
fn named_cores(paths: &Paths, cores: &[Core], query: &str) -> anyhow::Result<Vec<Core>> {
    if cores.is_empty() {
        anyhow::bail!(tr!("roms-no-cores"));
    }
    let found: Vec<Core> = cores
        .iter()
        .filter(|core| core_matches(paths, core, query))
        .cloned()
        .collect();
    if found.is_empty() {
        let (query, flags) = (query.to_owned(), core_flags(cores));
        return Err(language::told(move || {
            tr!(
                "roms-no-core-named",
                query = query.as_str(),
                installed = language::list(&flags)
            )
        }));
    }
    Ok(found)
}

/// A core as the "Which core?" menu shows it, with its folder when another
/// core has the same id.
fn core_label(core: &Core, shared: bool) -> String {
    let label = if core.name() == core.file_name() {
        core.name().to_owned()
    } else {
        format!("{} ({})", core.name(), core.id())
    };
    if shared {
        tr!("roms-core-in", core = label, folder = core_folder(core))
    } else {
        label
    }
}

fn entry_label(entry: &Entry) -> String {
    match &entry.note {
        Some(note) => format!("{} ({note})", entry.title),
        None => entry.title.clone(),
    }
}

/// A game's path under the folder it was listed from, which `--game` takes.
fn relative(root: &Path, entry: &Entry) -> String {
    let real = root.canonicalize().ok();
    entry
        .rom
        .strip_prefix(root)
        .ok()
        .or_else(|| {
            real.as_deref()
                .and_then(|real| entry.rom.strip_prefix(real).ok())
        })
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| entry.file_name.clone())
}

/// Whether `query` names the game: its title or file name, its path under
/// the folder, or its full path.
fn game_matches(paths: &Paths, root: &Path, entry: &Entry, query: &str) -> bool {
    entry.matches(query)
        || relative(root, entry) == query
        || (query.contains('/') && same_path(&paths.expand(query), &entry.rom))
}

fn find_game(
    paths: &Paths,
    root: &Path,
    listing: &Listing,
    query: &str,
    folder: &str,
) -> anyhow::Result<Entry> {
    let found: Vec<&Entry> = listing
        .entries
        .iter()
        .filter(|entry| game_matches(paths, root, entry, query))
        .collect();
    match found.as_slice() {
        [] => anyhow::bail!(tr!("roms-no-game-matches", folder = folder, query = query)),
        [one] => Ok((*one).clone()),
        many => {
            let files: Vec<String> = many.iter().map(|entry| relative(root, entry)).collect();
            let query = query.to_owned();
            Err(language::told(move || {
                tr!(
                    "roms-game-ambiguous",
                    query = query.as_str(),
                    files = language::list(&files)
                )
            }))
        }
    }
}

fn print_skipped(listing: &Listing) {
    for dir in &listing.skipped {
        eprintln!(
            "{}",
            style::warning_stderr(tr!(
                "warning-line",
                message = tr!("roms-unreadable-dir", path = dir.display().to_string())
            ))
        );
    }
}

fn emulator_label(chosen: &Chosen, core: Option<&Core>) -> String {
    match (chosen, core) {
        (Chosen::BuiltIn(emulator, install), Some(core)) => {
            tr!(
                "roms-emulator-core",
                emulator = install_label(*emulator, install),
                core = core.name()
            )
        }
        (Chosen::BuiltIn(emulator, install), None) => install_label(*emulator, install),
        (Chosen::Custom { .. }, _) => tr!("roms-custom"),
    }
}

fn review(paths: &Paths, plan: &Plan, chosen: &Chosen, core: Option<&Core>, art: bool) {
    let words: Vec<&str> = std::iter::once(plan.target.exe.as_str())
        .chain(plan.target.args.iter().map(String::as_str))
        .collect();
    // Quoted as a shell would need it, so a path with spaces reads as one.
    let command = shlex::try_join(words.iter().copied()).unwrap_or_else(|_| words.join(" "));
    println!("{}", tr!("roms-ready", name = plan.name.as_str()));
    let rows = vec![
        (tr!("roms-review-game"), plan.title.clone()),
        (tr!("roms-review-rom"), style::path(paths, &plan.rom)),
        (tr!("roms-review-emulator"), emulator_label(chosen, core)),
        (tr!("roms-review-command"), command),
        (
            tr!("roms-review-tags"),
            plan.system.clone().unwrap_or_else(|| tr!("heroic-none")),
        ),
        (tr!("roms-review-desktop"), tr!("heroic-off")),
        (
            tr!("roms-review-art"),
            if art {
                tr!("roms-art-top-match")
            } else {
                tr!("heroic-none")
            },
        ),
    ];
    let width = text::widest(rows.iter().map(|(label, _)| label.as_str())) + 2;
    for (label, value) in rows {
        println!("  {}{value}", text::pad(&label, width));
    }
}

fn review_batch(batch: &Batch, chosen: &Chosen, core: Option<&Core>, art: bool) {
    println!(
        "{}",
        tr!(
            "roms-batch-emulator",
            emulator = emulator_label(chosen, core)
        )
    );
    if art {
        println!("{}", tr!("roms-batch-art"));
    }
    if !batch.ready.is_empty() {
        let mut rows = vec![[
            tr!("update-column-name"),
            tr!("import-steam-column-title"),
            tr!("roms-column-system"),
            tr!("roms-column-file"),
        ]];
        rows.extend(batch.ready.iter().map(|plan| {
            [
                plan.name.clone(),
                plan.title.clone(),
                plan.system.clone().unwrap_or_else(|| "-".to_owned()),
                plan.rom
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ]
        }));
        for line in render_columns(&rows) {
            println!("{line}");
        }
    }
    if !batch.already.is_empty() {
        let names: Vec<&str> = batch
            .already
            .iter()
            .map(|game| game.name.as_str())
            .collect();
        println!(
            "{}",
            tr!(
                "import-already-summary",
                count = batch.already.len(),
                names = language::list(&names)
            )
        );
    }
    if batch.ready.is_empty() {
        println!("{}", tr!("roms-no-new-games"));
    }
}

fn art_key(paths: &Paths, global: &GlobalConfig) -> Option<Key> {
    if global.art.fetch.kinds().is_empty() {
        return None;
    }
    match super::art::check_key(paths) {
        KeyCheck::Found(key) => Some(key),
        check => {
            check.print_skip();
            None
        }
    }
}

fn apply(
    paths: &Paths,
    global: &GlobalConfig,
    batch: Batch,
    key: Option<&Key>,
) -> anyhow::Result<BatchReport> {
    if batch.ready.is_empty() {
        return Ok(BatchReport::from(batch));
    }
    let cancellation = Cancellation::new()?;
    let cancel: &Token = &cancellation.token;
    let access = Access::steamgriddb(paths);
    let report = rom_import::apply_batch(paths, batch, cancel, |applying| {
        match applying {
            Applying::Starting(_) => {}
            Applying::Imported(plan, applied) => {
                // Its warnings are in the report, printed at the end.
                println!(
                    "{}",
                    tr!("import-imported", name = applied.environment.name.as_str())
                );
                if let Some(key) = key {
                    let (mut out, mut err) = (Vec::new(), Vec::new());
                    let request = AutoFetch {
                        env: &applied.environment.name,
                        term: &plan.title,
                        kinds: global.art.fetch,
                    };
                    // A top match can't be canceled.
                    let _ = access.fetch(
                        paths,
                        key,
                        &request,
                        applied.identity,
                        Pick::<NoInput, Vec<u8>>::Top(&mut out),
                        &mut err,
                    );
                    crate::output::stdout().write_all(&out)?;
                    crate::output::stderr().write_all(&err)?;
                }
            }
            Applying::AlreadyImported(_, name) => {
                println!("{}", tr!("import-already", name = name.to_string()))
            }
        }
        Ok(())
    });
    let report = cancellation.result(report)?;
    if report.canceled {
        return Err(Canceled.into());
    }
    Ok(report)
}

fn finish(report: &BatchReport, all: bool) -> ExitCode {
    for warning in &report.warnings {
        eprintln!("{}", style::warning_stderr(language::warning_line(warning)));
    }
    for failure in &report.failures {
        eprintln!(
            "{}",
            language::message(&failure.reason).within(|reason| tr!(
                "import-failed",
                name = failure.title.as_str(),
                reason = reason
            ))
        );
    }
    if all && (report.total > 0 || !report.failures.is_empty()) {
        println!(
            "{}",
            tr!(
                "import-imported-summary",
                done = report.done.len(),
                total = report.total
            )
        );
        if !report.already.is_empty() {
            println!(
                "{}",
                tr!(
                    "import-already-summary",
                    count = report.already.len(),
                    names = language::list(&report.already)
                )
            );
        }
        if !report.failures.is_empty() {
            let names: Vec<&str> = report
                .failures
                .iter()
                .map(|failure| failure.name.as_deref().unwrap_or(&failure.title))
                .collect();
            println!(
                "{}",
                tr!(
                    "import-failed-summary",
                    count = report.failures.len(),
                    names = language::list(&names)
                )
            );
        }
    }
    if report.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error_message;
    use crate::language::testing_tests::assert_all_english;
    use wineo_core::rom_import::EntrySystem;

    /// Each of these names several things, and how a list of them is joined
    /// is core's, which the test language has no words for.
    #[test]
    fn a_refusal_that_lists_things_is_worded_in_one_language() {
        let paths = Paths::from_lookup(|key| (key == "HOME").then(|| "/home/me".into())).unwrap();
        let cores = ["/one/snes9x_libretro.so", "/two/snes9x_libretro.so"].map(|path| Core {
            path: path.into(),
            info: None,
        });
        let game = |rom: &str| Entry {
            rom: rom.into(),
            file_name: "game.sfc".to_owned(),
            title: "Game".to_owned(),
            note: None,
            system: EntrySystem::Unknown,
            state: EntryState::New,
        };
        let listing = Listing {
            entries: vec![game("/roms/a/game.sfc"), game("/roms/b/game.sfc")],
            skipped: Vec::new(),
        };
        let root = Path::new("/roms");
        assert_all_english(|| error_message(&emulator_by_id("zsnes").unwrap_err()));
        assert_all_english(|| error_message(&named_cores(&paths, &cores, "bsnes").unwrap_err()));
        assert_all_english(|| error_message(&ambiguous_core("snes9x", &cores)));
        assert_all_english(|| {
            let found = find_game(&paths, root, &listing, "Game", "/roms");
            error_message(&found.map(|_| ()).unwrap_err())
        });
        assert_all_english(|| error_message(&nothing_to_import("/roms", 2, 1)));
    }
}
