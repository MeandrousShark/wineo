//! What this platform can do, as one value: the CLI's refusals, `validate`,
//! and the app all read it, so they can't disagree. macOS builds start from
//! the macOS list and Linux builds from the Linux one, and tests can pick
//! either on any OS, so the Linux suite covers the macOS refusals too.

use std::ffi::OsStr;

use crate::config::{EnvironmentConfig, Kind, Target};
use crate::error::{Error, Result};
use crate::text::{Text, text};

/// The one message every macOS refusal gives.
pub fn not_on_macos() -> Text {
    text!("core-error-not-on-macos")
}

/// What a Windows program with a Wine or Proton runner gets on macOS.
pub fn only_crossover() -> Text {
    text!("core-error-only-crossover")
}

/// Picks the macOS list on any OS when set to `macos`, and the Linux list
/// when set to `linux`. Unpromised, like every `WINEO_TEST_*` variable.
pub const TEST_SWITCH: &str = "WINEO_TEST_PLATFORM";

/// A feature some platforms don't have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Feature {
    /// Wine, Proton, and umu runners running Windows programs.
    LinuxRunners,
    /// Downloading runners, Proton, and umu.
    RunnerDownloads,
    /// DXVK and vkd3d-proton, set on an environment or downloaded.
    Components,
    Winetricks,
    Gamemode,
    Gamescope,
    Mangohud,
    Wayland,
    DesktopEntries,
    /// Finding Proton and Wine builds in Steam, Heroic, and Lutris.
    ExternalRunners,
    Snapshots,
    Steam,
    Gog,
    Epic,
    HeroicImport,
    Emulators,
}

impl Feature {
    pub const ALL: [Feature; 16] = [
        Feature::LinuxRunners,
        Feature::RunnerDownloads,
        Feature::Components,
        Feature::Winetricks,
        Feature::Gamemode,
        Feature::Gamescope,
        Feature::Mangohud,
        Feature::Wayland,
        Feature::DesktopEntries,
        Feature::ExternalRunners,
        Feature::Snapshots,
        Feature::Steam,
        Feature::Gog,
        Feature::Epic,
        Feature::HeroicImport,
        Feature::Emulators,
    ];

    /// How a message names it.
    pub fn label(self) -> &'static str {
        match self {
            Feature::LinuxRunners => "Wine and Proton runners",
            Feature::RunnerDownloads => "runner downloads",
            Feature::Components => "DXVK and vkd3d-proton",
            Feature::Winetricks => "winetricks",
            Feature::Gamemode => "gamemode",
            Feature::Gamescope => "gamescope",
            Feature::Mangohud => "mangohud",
            Feature::Wayland => "wayland",
            Feature::DesktopEntries => "desktop entries",
            Feature::ExternalRunners => "external_runners",
            Feature::Snapshots => "snapshots",
            Feature::Steam => "Steam",
            Feature::Gog => "GOG",
            Feature::Epic => "Epic",
            Feature::HeroicImport => "Heroic import",
            Feature::Emulators => "emulators",
        }
    }
}

/// Which list a value was built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    MacOs,
}

/// The test switch, read only in debug builds like the other test
/// overrides, so a release binary follows its host whatever is set.
fn test_switch() -> Option<std::ffi::OsString> {
    #[cfg(debug_assertions)]
    return std::env::var_os(TEST_SWITCH);
    #[cfg(not(debug_assertions))]
    None
}

/// What this platform can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    platform: Platform,
}

impl Capabilities {
    pub const LINUX: Capabilities = Capabilities {
        platform: Platform::Linux,
    };
    pub const MACOS: Capabilities = Capabilities {
        platform: Platform::MacOs,
    };

    /// This build's list: the test switch's when set, else the Linux list on
    /// macOS while `WINEO_TEST_LINUX_RUNNERS=1` lets the fake Wine and umu
    /// suite run there, else the OS's own.
    pub fn current() -> Self {
        Self::pick(
            test_switch().as_deref(),
            crate::runner::linux_runners_allowed(),
        )
    }

    fn pick(switch: Option<&OsStr>, linux_runners: bool) -> Self {
        match switch.and_then(OsStr::to_str) {
            Some("macos") => Self::MACOS,
            Some("linux") => Self::LINUX,
            _ if cfg!(target_os = "macos") && !linux_runners => Self::MACOS,
            _ => Self::LINUX,
        }
    }

    pub fn platform(self) -> Platform {
        self.platform
    }

    pub fn is_macos(self) -> bool {
        self.platform == Platform::MacOs
    }

    pub fn has(self, feature: Feature) -> bool {
        match self.platform {
            Platform::Linux => true,
            // Every feature on the list is Linux-only for now.
            Platform::MacOs => match feature {
                Feature::LinuxRunners
                | Feature::RunnerDownloads
                | Feature::Components
                | Feature::Winetricks
                | Feature::Gamemode
                | Feature::Gamescope
                | Feature::Mangohud
                | Feature::Wayland
                | Feature::DesktopEntries
                | Feature::ExternalRunners
                | Feature::Snapshots
                | Feature::Steam
                | Feature::Gog
                | Feature::Epic
                | Feature::HeroicImport
                | Feature::Emulators => false,
            },
        }
    }

    /// Refuses `feature` with the platform's one message when it's missing.
    pub fn check(self, feature: Feature) -> Result<()> {
        if self.has(feature) {
            Ok(())
        } else if feature == Feature::LinuxRunners {
            Err(Error::OnlyCrossOver)
        } else {
            Err(Error::Unavailable)
        }
    }

    /// Everything this platform can't do, in `Feature::ALL` order.
    pub fn missing(self) -> impl Iterator<Item = Feature> {
        Feature::ALL
            .into_iter()
            .filter(move |feature| !self.has(*feature))
    }
}

/// The features an environment's own config asks for, in `Feature::ALL`
/// order. With a target, its gamemode, MangoHud, Wayland, and gamescope
/// settings win over the environment's, as a launch of it decides them;
/// without one, only the environment's own count. Global defaults never do,
/// since a platform without a feature ignores those. Desktop entries aren't
/// listed: a launch never needs one, and their reconcile skips them where
/// they can't be written.
pub fn wanted(config: &EnvironmentConfig, target: Option<&Target>) -> Vec<Feature> {
    let own = |pick: fn(&Target) -> Option<bool>, environment: Option<bool>| {
        target.and_then(pick).or(environment).unwrap_or(false)
    };
    let gamescope = target
        .and_then(|target| target.gamescope.as_ref())
        .or(config.gamescope.as_ref())
        .is_some_and(|setting| setting.on().is_some());
    let mut wanted = Vec::new();
    match &config.kind {
        Kind::Wine(wine) => {
            if !crate::crossover::names_crossover(&wine.runner) {
                wanted.push(Feature::LinuxRunners);
            }
            if wine.dxvk.is_some() || wine.vkd3d.is_some() {
                wanted.push(Feature::Components);
            }
        }
        Kind::Native => {}
        Kind::Proxied(_) => wanted.push(Feature::Steam),
    }
    for (feature, on) in [
        (Feature::Winetricks, !config.winetricks.is_empty()),
        (
            Feature::Gamemode,
            own(|target| target.gamemode, config.gamemode),
        ),
        (Feature::Gamescope, gamescope),
        (
            Feature::Mangohud,
            own(|target| target.mangohud, config.mangohud),
        ),
        (
            Feature::Wayland,
            own(|target| target.wayland, config.wayland),
        ),
        (Feature::Gog, config.gog_id.is_some()),
        (Feature::Epic, config.epic_id.is_some()),
        (Feature::Emulators, config.emulation.is_some()),
    ] {
        if on {
            wanted.push(feature);
        }
    }
    wanted.sort();
    wanted
}

/// What CrossOver itself can't do, whatever the platform: it picks its own
/// graphics backend, has no Wayland driver, and runs no wrappers or
/// winetricks.
pub fn crossover_lacks(feature: Feature) -> bool {
    matches!(
        feature,
        Feature::Winetricks
            | Feature::Components
            | Feature::Gamemode
            | Feature::Gamescope
            | Feature::Mangohud
            | Feature::Wayland
    )
}

/// The first feature in `wanted` that `capabilities`, or CrossOver when the
/// environment runs on it, can't do. Kinds of environment come before
/// settings, so a Steam or GOG game says it isn't available before anything
/// about its runner.
pub fn first_refused(
    capabilities: Capabilities,
    config: &EnvironmentConfig,
    target: Option<&Target>,
) -> Option<Feature> {
    let crossover = config
        .wine()
        .is_some_and(|wine| crate::crossover::names_crossover(&wine.runner));
    let mut wanted = wanted(config, target);
    wanted.sort_by_key(|feature| !is_kind(*feature));
    wanted
        .into_iter()
        .find(|feature| !capabilities.has(*feature) || (crossover && crossover_lacks(*feature)))
}

/// Refuses what `first_refused` finds.
pub fn check_environment(
    capabilities: Capabilities,
    config: &EnvironmentConfig,
    target: Option<&Target>,
) -> Result<()> {
    match first_refused(capabilities, config, target) {
        Some(Feature::LinuxRunners) => Err(Error::OnlyCrossOver),
        Some(_) => Err(Error::Unavailable),
        None => Ok(()),
    }
}

/// Refuses an environment whose kind (Steam, GOG, Epic, emulated) this
/// platform lacks, leaving its runner and settings to whoever checks them,
/// so running anything in it says what it is first.
pub fn check_kind(capabilities: Capabilities, config: &EnvironmentConfig) -> Result<()> {
    if wanted(config, None)
        .into_iter()
        .any(|feature| is_kind(feature) && !capabilities.has(feature))
    {
        return Err(Error::Unavailable);
    }
    Ok(())
}

/// Whether `feature` is what an environment is, rather than a setting it has.
fn is_kind(feature: Feature) -> bool {
    matches!(
        feature,
        Feature::Steam | Feature::Gog | Feature::Epic | Feature::Emulators
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOT_ON_MACOS: &str = "Not available on macOS.";
    const ONLY_CROSSOVER: &str = "Only CrossOver runs Windows programs on macOS.";

    #[test]
    fn the_switch_picks_either_list_on_any_os() {
        assert_eq!(
            Capabilities::pick(Some(OsStr::new("macos")), true),
            Capabilities::MACOS
        );
        assert_eq!(
            Capabilities::pick(Some(OsStr::new("linux")), false),
            Capabilities::LINUX
        );
    }

    /// Run in an optimized build with both switches set, as in
    /// `WINEO_TEST_PLATFORM=macos WINEO_TEST_LINUX_RUNNERS=1 cargo test
    /// -p wineo-core --profile release-fast --lib release_builds`.
    #[cfg(not(debug_assertions))]
    #[test]
    fn release_builds_ignore_the_test_switches() {
        assert_eq!(test_switch(), None);
        assert_eq!(
            crate::runner::linux_runners_allowed(),
            cfg!(target_os = "linux")
        );
    }

    #[test]
    fn without_the_switch_each_os_gets_its_own_list() {
        let native = if cfg!(target_os = "macos") {
            Capabilities::MACOS
        } else {
            Capabilities::LINUX
        };
        assert_eq!(Capabilities::pick(None, false), native);
        assert_eq!(Capabilities::pick(Some(OsStr::new("")), false), native);
        // The Linux runner switch brings the whole Linux list along.
        assert_eq!(Capabilities::pick(None, true), Capabilities::LINUX);
    }

    #[test]
    fn linux_has_everything_and_macos_none_of_the_list() {
        assert_eq!(Capabilities::LINUX.missing().count(), 0);
        assert_eq!(
            Capabilities::MACOS.missing().collect::<Vec<_>>(),
            Feature::ALL
        );
        assert_eq!(
            Capabilities::MACOS
                .check(Feature::Steam)
                .unwrap_err()
                .to_string(),
            NOT_ON_MACOS
        );
        assert_eq!(
            Capabilities::MACOS
                .check(Feature::LinuxRunners)
                .unwrap_err()
                .to_string(),
            ONLY_CROSSOVER
        );
        for feature in Feature::ALL {
            assert!(Capabilities::LINUX.check(feature).is_ok());
        }
    }

    fn config(text: &str) -> EnvironmentConfig {
        EnvironmentConfig::parse(std::path::Path::new("/game.toml"), text).unwrap()
    }

    #[test]
    fn an_environment_wants_what_its_own_config_turns_on() {
        let wine = config(
            "prefix = \"/p\"\nrunner = \"wine\"\narch = \"win64\"\ndxvk = \"latest\"\n\
             winetricks = [\"corefonts\"]\ngamemode = true\nmangohud = false\n\
             [gamescope]\nwidth = 1280\n\
             [targets.quiet]\nexe = \"C:\\\\a.exe\"\ngamemode = false\ngamescope = false\n",
        );
        assert_eq!(
            wanted(&wine, None),
            [
                Feature::LinuxRunners,
                Feature::Components,
                Feature::Winetricks,
                Feature::Gamemode,
                Feature::Gamescope,
            ]
        );
        // A target's own settings win over the environment's.
        let quiet = wine.targets.get("quiet").unwrap();
        assert_eq!(
            wanted(&wine, Some(quiet)),
            [
                Feature::LinuxRunners,
                Feature::Components,
                Feature::Winetricks
            ]
        );
        let steam = config("kind = \"proxied\"\nlauncher = \"steam\"\napp_id = \"1\"\n");
        assert_eq!(wanted(&steam, None), [Feature::Steam]);
        let rom =
            config("kind = \"native\"\n[emulation]\nemulator = \"custom\"\nrom = \"/r.sfc\"\n");
        assert_eq!(wanted(&rom, None), [Feature::Emulators]);
    }

    #[test]
    fn a_kind_is_refused_before_a_runner_and_linux_refuses_nothing() {
        let gog =
            config("prefix = \"/p\"\nrunner = \"GE-Proton\"\narch = \"win64\"\ngog_id = \"1\"\n");
        assert_eq!(
            first_refused(Capabilities::MACOS, &gog, None),
            Some(Feature::Gog)
        );
        assert_eq!(first_refused(Capabilities::LINUX, &gog, None), None);
        assert_eq!(
            check_environment(Capabilities::MACOS, &gog, None)
                .unwrap_err()
                .to_string(),
            NOT_ON_MACOS
        );
        let wine = config("prefix = \"/p\"\nrunner = \"wine\"\narch = \"win64\"\n");
        assert_eq!(
            check_environment(Capabilities::MACOS, &wine, None)
                .unwrap_err()
                .to_string(),
            ONLY_CROSSOVER
        );
        let native = config("kind = \"native\"\n");
        assert!(check_environment(Capabilities::MACOS, &native, None).is_ok());
    }
}
