use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use super::*;
use crate::download::{Asset, UpstreamRelease, select_asset};
use crate::error::{Error, Work};
use crate::test_script::write_script;

fn paths(root: &Path) -> Paths {
    let home = root.join("home");
    Paths::from_lookup(|key| (key == "HOME").then(|| OsString::from(&home))).unwrap()
}

/// A Wine runner named `fake`, made the default runner.
fn default_fake(paths: &Paths) {
    let bin = GlobalConfig::default()
        .runner_root(paths)
        .unwrap()
        .join("fake/bin");
    fs::create_dir_all(&bin).unwrap();
    for program in ["wine", "wineserver"] {
        write_script(bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    let config = paths.global_config();
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, "[defaults]\nrunner = \"fake\"\n").unwrap();
}

fn fake_proton(paths: &Paths, name: &str) {
    let dir = GlobalConfig::default()
        .runner_root(paths)
        .unwrap()
        .join(name);
    let bin = dir.join("files/bin");
    fs::create_dir_all(&bin).unwrap();
    write_script(dir.join("proton"), "#!/bin/sh\nexit 0\n");
    for program in ["wine", "wineserver"] {
        write_script(bin.join(program), "#!/bin/sh\nexit 0\n");
    }
}

fn request() -> CreateRequest {
    CreateRequest {
        name: "game".to_owned(),
        epic_id: Some("Fake".to_owned()),
        ..CreateRequest::default()
    }
}

fn release(provider: Provider, tag: &str, file: &str) -> Release {
    select_asset(
        provider,
        UpstreamRelease {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: file.into(),
                browser_download_url: format!("https://fixtures/{file}"),
                size: 1,
                digest: Some("sha256:00".into()),
            }],
        },
    )
    .unwrap()
    .unwrap()
}

#[test]
fn proton_is_picked_and_nothing_is_downloaded() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fake_proton(&paths, "GE-Proton11-16");
    let (plan, fitted) = plan_with(&paths, request(), true).unwrap();
    assert_eq!(plan.runner().name(), "GE-Proton11-16");
    assert!(plan.missing().is_empty());
    assert_eq!(fitted.template.tags, ["game"]);
    assert_eq!(fitted.template.gamemode, Some(true));
    assert!(!fitted.gamemode_off);
}

#[test]
fn without_proton_the_default_runner_downloads_what_is_missing() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    let (plan, mut fitted) = plan_with(&paths, request(), true).unwrap();
    assert_eq!(plan.runner().name(), "fake");
    assert_eq!(fitted.missing, [Component::Dxvk, Component::Vkd3d]);
    let asked = RefCell::new(Vec::new());
    select_with(&mut fitted, &Token::new(), |provider| {
        asked.borrow_mut().push(provider);
        Ok(match provider {
            Provider::Dxvk => release(provider, "v2.7.1", "dxvk-2.7.1.tar.gz"),
            _ => release(provider, "v2.14.1", "vkd3d-proton-2.14.1.tar.zst"),
        })
    })
    .unwrap();
    assert_eq!(*asked.borrow(), [Provider::Dxvk, Provider::Vkd3d]);
    assert_eq!(
        fitted.download_names(),
        ["dxvk-2.7.1", "vkd3d-proton-2.14.1"]
    );
}

#[test]
fn creating_without_the_download_still_refuses() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    let (plan, fitted) = plan_with(&paths, request(), true).unwrap();
    let request = fitted.request(CreateRequest {
        name: "game".to_owned(),
        resolved_runner: Some(plan.runner().clone()),
        ..CreateRequest::default()
    });
    let error = super::super::plan(&paths, request).unwrap_err();
    assert!(
        matches!(
            error.downcast_ref::<crate::error::Error>(),
            Some(crate::error::Error::NoBuilds { .. })
        ),
        "{error}"
    );
}

#[test]
fn an_installed_build_is_picked_and_nothing_is_looked_up() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    crate::components::install_fake_builds(&paths);
    let (plan, mut fitted) = plan_with(&paths, request(), true).unwrap();
    assert!(fitted.missing.is_empty());
    assert_eq!(plan.resolved_components().dxvk.as_deref(), Some("dxvk-2.7"));
    select(&mut fitted, &Token::new()).unwrap();
    assert!(fitted.downloads.is_empty());
}

#[test]
fn a_runner_asked_for_wins_over_the_template() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fake_proton(&paths, "GE-Proton11-16");
    crate::components::install_fake_builds(&paths);
    let mut asked = request();
    asked.runner = Some("fake".to_owned());
    let (plan, fitted) = plan_with(&paths, asked, true).unwrap();
    assert_eq!(plan.runner().name(), "fake");
    assert_eq!(fitted.template.tags, ["game"]);
    assert_eq!(plan.wanted().dxvk.as_deref(), Some("latest"));
}

#[test]
fn a_users_gaming_template_replaces_the_built_in() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fake_proton(&paths, "GE-Proton11-16");
    let dir = paths.templates_dir();
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("gaming.toml"),
        "schema_version = 1\ntags = [\"mine\"]\nrunner = \"fake\"\n",
    )
    .unwrap();
    let (plan, fitted) = plan_with(&paths, request(), false).unwrap();
    assert_eq!(plan.runner().name(), "fake");
    assert_eq!(fitted.template.tags, ["mine"]);
    assert!(fitted.missing.is_empty());
    assert!(!fitted.gamemode_off);
}

#[test]
fn gamemode_is_written_off_when_it_isnt_installed() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fake_proton(&paths, "GE-Proton11-16");
    let (_, fitted) = plan_with(&paths, request(), false).unwrap();
    assert!(fitted.gamemode_off);
    assert_eq!(fitted.template.gamemode, Some(false));
    assert_eq!(fitted.template.tags, ["game"]);
}

#[test]
fn the_gamemode_override_is_what_planning_sees() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fake_proton(&paths, "GE-Proton11-16");
    for installed in [false, true] {
        let _gamemode = override_gamemode(installed);
        let (_, fitted) = plan(&paths, request()).unwrap();
        assert_eq!(fitted.gamemode_off, !installed);
    }
}

#[test]
fn a_cancel_stops_the_lookup_between_requests() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    let (_, mut fitted) = plan_with(&paths, request(), true).unwrap();
    let token = Token::new();
    let asked = RefCell::new(Vec::new());
    let error = select_with(&mut fitted, &token, |provider| {
        asked.borrow_mut().push(provider);
        token.cancel();
        Ok(release(provider, "v2.7.1", "dxvk-2.7.1.tar.gz"))
    })
    .unwrap_err();
    assert!(
        matches!(error.downcast_ref(), Some(Error::Canceled(Work::Download))),
        "{error}"
    );
    assert_eq!(*asked.borrow(), [Provider::Dxvk]);
    assert!(fitted.downloads.is_empty());
}

// Downloads are refused off Linux x86_64 before a cancel could matter.
#[cfg(target_os = "linux")]
#[test]
fn a_cancel_before_a_download_says_nothing_about_it() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let fitted = Fitted {
        template: Template::default(),
        missing: vec![Component::Dxvk],
        downloads: vec![release(Provider::Dxvk, "v2.7.1", "dxvk-2.7.1.tar.gz")],
        gamemode_off: false,
    };
    let token = Token::new();
    token.cancel();
    let mut events = Vec::new();
    let error = fetch(&paths, &fitted, &token, |event| events.push(event)).unwrap_err();
    assert!(
        matches!(error.downcast_ref(), Some(Error::Canceled(Work::Download))),
        "{error}"
    );
    assert!(events.is_empty());
}

#[test]
fn under_proton_the_reviewed_template_has_no_components_to_leave_out() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fake_proton(&paths, "GE-Proton11-16");
    let (plan, fitted) = plan_with(&paths, request(), true).unwrap();
    assert_eq!(fitted.template.dxvk, None);
    assert_eq!(fitted.template.vkd3d, None);
    let request = fitted.request(CreateRequest {
        name: "game".to_owned(),
        resolved_runner: Some(plan.runner().clone()),
        ..CreateRequest::default()
    });
    assert!(
        !super::super::plan(&paths, request)
            .unwrap()
            .template_components_omitted()
    );
}

#[test]
fn a_pinned_build_that_isnt_installed_still_refuses() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    let dir = paths.templates_dir();
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("gaming.toml"),
        "schema_version = 1\ndxvk = \"dxvk-2.3\"\n",
    )
    .unwrap();
    let error = plan_with(&paths, request(), true).unwrap_err();
    assert!(
        matches!(error.downcast_ref(), Some(Error::UnknownBuild { .. })),
        "{error}"
    );
}

// External-runner discovery is Linux-only.
#[cfg(target_os = "linux")]
#[test]
fn a_steam_proton_is_picked_and_nothing_is_downloaded() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    default_fake(&paths);
    fs::write(
        paths.global_config(),
        "external_runners = true\n[defaults]\nrunner = \"fake\"\n",
    )
    .unwrap();
    let steam = root
        .path()
        .join("home/.local/share/Steam/compatibilitytools.d/GE-Proton11-20");
    let bin = steam.join("files/bin");
    fs::create_dir_all(&bin).unwrap();
    write_script(steam.join("proton"), "#!/bin/sh\nexit 0\n");
    for program in ["wine", "wineserver"] {
        write_script(bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    let (plan, fitted) = plan_with(&paths, request(), true).unwrap();
    assert_eq!(plan.runner().name(), "GE-Proton11-20");
    assert_eq!(
        plan.runner().source(),
        crate::external_runners::Source::Steam
    );
    assert!(fitted.missing.is_empty());
}

#[test]
fn dropping_the_gamemode_override_goes_back_to_path() {
    {
        let _gamemode = override_gamemode(false);
        assert_eq!(GAMEMODE.with(std::cell::Cell::get), Some(false));
    }
    assert_eq!(GAMEMODE.with(std::cell::Cell::get), None);
}
