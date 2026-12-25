//! Notes from prefix creation and launch preparation.

use std::path::Path;

use wineo_core::launch::LaunchEvent;
use wineo_core::paths::Paths;
use wineo_core::runner::{Family, Runner};

use super::{components, desktop, winetricks};
use crate::language::{self, tr};

pub fn creating_note(paths: &Paths, name: &str, runner: &Runner, dir: &Path) -> String {
    let dir = paths
        .contract(dir)
        .unwrap_or_else(|_| dir.display().to_string());
    match runner.family() {
        Family::Proton => tr!("build-proton-prefix", name = name, dir = dir),
        Family::Wine => tr!("build-wine-prefix", name = name, dir = dir),
        Family::CrossOver => tr!("build-bottle", name = name, dir = dir),
    }
}

pub fn print_event(paths: &Paths, name: &str, event: LaunchEvent) {
    match event {
        LaunchEvent::BuildingPrefix { dir, runner } => {
            eprintln!("{}", creating_note(paths, name, &runner, &dir));
        }
        LaunchEvent::Components(changes) => {
            for change in &changes {
                eprintln!("{}", components::describe(change, name));
            }
        }
        LaunchEvent::Desktop(changes) => {
            for change in &changes {
                eprintln!("{}", desktop::describe(change, name));
            }
        }
        LaunchEvent::Winetricks(event) => winetricks::print_event(event),
        LaunchEvent::NoWaylandSession => {
            eprintln!("{}", tr!("run-no-wayland", name = name));
        }
        LaunchEvent::Warning(warning) => {
            eprintln!("{}", language::warning_line(&warning));
        }
        LaunchEvent::Notice(notice) => eprintln!("{}", language::message(&notice).whole()),
        LaunchEvent::AskingEpic
        | LaunchEvent::Starting
        | LaunchEvent::Started
        | LaunchEvent::AfterHook(_) => {}
    }
}
