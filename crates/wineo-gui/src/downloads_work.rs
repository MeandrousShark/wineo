use std::time::Duration;

use iced::Task;
use iced::futures::channel::mpsc::unbounded;
use wineo_core::build_lock::Kind;
use wineo_core::build_removal::{self, Removed, Unreadable};
use wineo_core::build_update::{self, Family, Outcome, Report, Status, Step};
use wineo_core::cancel::Token;
use wineo_core::components::{self, Builds, Component};
use wineo_core::config::GlobalConfig;
use wineo_core::download::{Client, Progress, Provider, Release, Transport};
use wineo_core::paths::Paths;
use wineo_core::runners::{self, Runners};

use crate::download_progress::{Throttle, download_line};
use crate::downloads_page::{Applied, Build, Checked, Event, Offer, ReleasePage, Snapshot};
use crate::language::{Saying, tr};
use crate::task;
use crate::{Message, runner_label};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// A warning's English, which sorts it and tells a repeat in any language,
/// and then its words.
type Warned = (String, Saying);

fn warnings(paths: &Paths, errors: &[Unreadable]) -> Vec<Warned> {
    errors
        .iter()
        .map(|error| {
            let path = error.config.path(paths).display().to_string();
            let error = error.error.clone().one_line();
            let english = format!("{path}: {error}");
            let warning = Saying::from(error).framed(move |message| {
                tr!(
                    "downloads-warning-skipped",
                    path = path.as_str(),
                    message = message
                )
            });
            (paths.contract_text(&english), warning.contracted(paths))
        })
        .collect()
}

/// Each build reads every config, so each warning comes once a build.
fn said_once(mut warnings: Vec<Warned>) -> Vec<Saying> {
    warnings.sort_by(|(one, _), (other, _)| one.cmp(other));
    warnings.dedup_by(|(one, _), (other, _)| one == other);
    warnings.into_iter().map(|(_, words)| words).collect()
}

pub(crate) fn read(paths: &Paths) -> Result<Snapshot, Saying> {
    let run = || -> anyhow::Result<Snapshot> {
        let global = GlobalConfig::load(paths)?;
        let runners = Runners::new(paths, &global)?;
        let mut snapshot = Snapshot::default();
        let _ = build_removal::sweep(paths, Kind::Runner, runners.root());
        let listing = runners.list()?;
        for runner in &listing.runners {
            let mut build = Build::new(Kind::Runner, runner.name());
            build.launcher = runner_label::launcher(paths, runner);
            build.different = listing.different_builds(runner.name());
            snapshot.builds.push(build);
        }
        for (name, reason) in listing.skipped {
            snapshot
                .skipped
                .push(Saying::from(reason.text()).framed(move |reason| {
                    tr!(
                        "downloads-skipped-runner",
                        name = name.as_str(),
                        reason = reason
                    )
                }));
        }
        for skipped in listing.external_skipped {
            let folder = skipped.directory.file_name().map_or_else(
                || skipped.directory.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            let source = skipped.source.to_string();
            snapshot
                .skipped
                .push(Saying::from(skipped.reason.text()).framed(move |reason| {
                    tr!(
                        "downloads-skipped-external",
                        source = source.as_str(),
                        folder = folder.as_str(),
                        reason = reason
                    )
                }));
        }
        for component in Component::ALL {
            let builds = Builds::new(paths, &global, component)?;
            let _ = build_removal::sweep(paths, component.into(), builds.root());
            let listing = builds.list()?;
            for build in listing.builds {
                snapshot
                    .builds
                    .push(Build::new(component.into(), build.name()));
            }
            for (name, reason) in listing.skipped {
                let reason = Saying::from(reason.describe(component));
                snapshot.skipped.push(reason.framed(move |reason| {
                    tr!(
                        "downloads-skipped-component",
                        component = crate::settings::component_label(component),
                        name = name.as_str(),
                        reason = reason
                    )
                }));
            }
        }
        let mut uses = build_removal::uses_all(paths);
        let mut warned = Vec::new();
        for build in &mut snapshot.builds {
            match &mut uses {
                Ok(uses) => {
                    let uses = uses
                        .remove(&(build.kind, build.name.clone()))
                        .unwrap_or_default();
                    build.users = uses.users.iter().map(|user| user.text().into()).collect();
                    warned.extend(warnings(paths, &uses.errors));
                }
                Err(error) => build.error = Some(Saying::top(&*error).contracted(paths)),
            }
        }
        snapshot.warnings = said_once(warned);
        Ok(snapshot)
    };
    run().map_err(|error| Saying::of(&error).contracted(paths))
}

pub(crate) fn load(generation: u64, paths: Paths) -> Task<Message> {
    work(
        move || read(&paths),
        move |result| Event::Loaded(generation, result),
    )
}

/// Core refuses these too, but a row that slipped through must not even
/// start measuring or moving another launcher's files.
fn refuse_external(build: &Build) -> Result<(), Saying> {
    match build.launcher {
        Some(launcher) => Err(Saying::top(&wineo_core::Error::ExternalBuild {
            name: build.name.clone(),
            launcher,
        })),
        None => Ok(()),
    }
}

pub(crate) fn size(paths: &Paths, build: &Build) -> Result<u64, Saying> {
    refuse_external(build)?;
    let result = match build.kind {
        Kind::Runner => runners::size(paths, &build.name),
        Kind::Dxvk => components::size(paths, Component::Dxvk, &build.name),
        Kind::Vkd3d => components::size(paths, Component::Vkd3d, &build.name),
    };
    result.map_err(|error| Saying::top(&error).contracted(paths))
}

pub(crate) fn measure(generation: u64, paths: Paths, build: Build) -> Task<Message> {
    work(
        move || size(&paths, &build),
        move |result| Event::Measured(generation, result),
    )
}

pub(crate) fn remove(paths: &Paths, build: &Build) -> Result<Removed, Saying> {
    refuse_external(build)?;
    let result = match build.kind {
        Kind::Runner => runners::remove(paths, &build.name),
        Kind::Dxvk => components::remove(paths, Component::Dxvk, &build.name),
        Kind::Vkd3d => components::remove(paths, Component::Vkd3d, &build.name),
    };
    result.map_err(|error| Saying::top(&error).contracted(paths))
}

pub(crate) fn delete(generation: u64, paths: Paths, build: Build) -> Task<Message> {
    work(
        move || remove(&paths, &build).map(|removed| removed.bytes),
        move |result| Event::Deleted(generation, result),
    )
}

pub(crate) fn list<T: Transport>(
    client: &Client<T>,
    provider: Provider,
    page: u32,
) -> Result<ReleasePage, Saying> {
    client
        .list(provider, page)
        .map(|catalog| ReleasePage {
            releases: catalog.releases,
            has_more: catalog.has_more,
        })
        .map_err(|error| Saying::of(&error))
}

pub(crate) fn releases(generation: u64, provider: Provider, page: u32) -> Task<Message> {
    work(
        move || {
            list(
                &Client::new().map_err(|error| Saying::of(&error))?,
                provider,
                page,
            )
        },
        move |result| Event::Listed(generation, page, result),
    )
}

pub(crate) fn install<T: Transport>(
    client: &Client<T>,
    paths: &Paths,
    release: &Release,
    token: &Token,
    mut progress: impl FnMut(Saying),
) -> Result<Option<Saying>, Saying> {
    let global = GlobalConfig::load(paths).map_err(|error| Saying::top(&error))?;
    let mut throttle = Throttle::new(PROGRESS_INTERVAL);
    let mut already = false;
    client
        .install(paths, &global, release, token, |step| {
            already |= matches!(step, Progress::AlreadyInstalled(_));
            if throttle.pass(&step) {
                progress(download_line(release.provider, step));
            }
        })
        .map(|path| {
            let path = path.display().to_string();
            let notice = Saying::said(move || {
                if already {
                    tr!("downloads-already-in", path = path.as_str())
                } else {
                    tr!("downloads-installed-in", path = path.as_str())
                }
            });
            Some(notice.contracted(paths))
        })
        .or_else(|error| {
            if canceled(&error) {
                Ok(None)
            } else {
                Err(Saying::of(&error).contracted(paths))
            }
        })
}

fn canceled(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<wineo_core::Error>(),
        Some(wineo_core::Error::Canceled(_))
    )
}

pub(crate) fn download(
    generation: u64,
    paths: Paths,
    release: Release,
    token: Token,
) -> Task<Message> {
    let (sender, receiver) = unbounded();
    let task = work(
        move || {
            install(
                &Client::new().map_err(|error| Saying::of(&error))?,
                &paths,
                &release,
                &token,
                |line| {
                    let _ = sender
                        .unbounded_send(Message::Downloads(Event::Progress(generation, line)));
                },
            )
        },
        move |result| Event::Downloaded(generation, result),
    );
    Task::batch([Task::run(receiver, |message| message), task])
}

/// Asks upstream about every installed family. A family the cancel skipped
/// isn't an error to show, since the page says the check was canceled.
pub(crate) fn check_builds<T: Transport>(
    client: &Client<T>,
    paths: &Paths,
    token: &Token,
) -> Checked {
    let global = match GlobalConfig::load(paths) {
        Ok(global) => global,
        Err(error) => return Checked::failed(Saying::top(&error).contracted(paths)),
    };
    let report = build_update::check(client, paths, &global, &[], token);
    let mut checked = Checked {
        families: report.families.len(),
        canceled: token.is_canceled(),
        ..Checked::default()
    };
    for family in report.families {
        match family.status {
            Status::UpToDate => {}
            Status::Available(release) => checked.offers.push(Offer {
                installed: family.installed.unwrap_or_default(),
                release,
            }),
            Status::Failed(error) if checked.canceled && canceled(&error) => {}
            Status::Failed(error) => checked.errors.push(
                Saying::of(&error)
                    .framed(move |error| {
                        tr!(
                            "downloads-check-failed",
                            provider = family.provider.label(),
                            error = error
                        )
                    })
                    .contracted(paths),
            ),
        }
    }
    checked
}

pub(crate) fn check(generation: u64, paths: Paths, token: Token) -> Task<Message> {
    task::blocking(
        move || {
            let client = Client::new().map_err(|error| Saying::of(&error))?;
            Ok(check_builds(&client, &paths, &token))
        },
        move |result| {
            Message::Downloads(Event::Checked(
                generation,
                result.unwrap_or_else(Checked::failed),
            ))
        },
    )
}

/// The status line for one step of the batch, led by which download of how
/// many it is.
pub(crate) fn step_line(step: Step<'_>) -> Saying {
    let line = match step.progress {
        Progress::Downloading { received, total } => Saying::said(move || {
            tr!(
                "downloads-step-downloaded",
                received = crate::size::format_bytes(received),
                total = crate::size::format_bytes(total)
            )
        }),
        progress => download_line(step.release.provider, progress),
    };
    let (index, count) = (step.index + 1, step.count);
    line.framed(move |line| tr!("downloads-step", index = index, count = count, line = line))
}

/// Downloads each offer in turn, going on past one that fails. `progress`
/// gets the build being downloaded and its status line.
pub(crate) fn update_builds<T: Transport>(
    client: &Client<T>,
    paths: &Paths,
    offers: &[Offer],
    token: &Token,
    mut progress: impl FnMut(String, Saying),
) -> Applied {
    let global = match GlobalConfig::load(paths) {
        Ok(global) => global,
        Err(error) => return Applied::failed(Saying::top(&error).contracted(paths)),
    };
    let report = Report {
        families: offers
            .iter()
            .map(|offer| Family {
                provider: offer.release.provider,
                installed: Some(offer.installed.clone()),
                status: Status::Available(offer.release.clone()),
            })
            .collect(),
    };
    let mut throttle = Throttle::new(PROGRESS_INTERVAL);
    let result = build_update::apply(client, paths, &global, &report, token, |step| {
        if throttle.pass(&step.progress) {
            let name = step.release.installed_name.clone();
            progress(name, step_line(step).contracted(paths));
        }
    });
    let mut applied = Applied {
        canceled: token.is_canceled(),
        ..Applied::default()
    };
    for (offer, (_, outcome)) in offers.iter().zip(result.families) {
        let name = offer.release.installed_name.clone();
        match outcome {
            Outcome::Installed(_) => applied.installed.push(name),
            Outcome::AlreadyThere(_) => applied.already.push(name),
            // A stopped batch says so once, not once per build it skipped.
            Outcome::Failed(error) if applied.canceled && canceled(&error) => {}
            Outcome::Failed(error) => applied.errors.push(
                Saying::of(&error)
                    .framed(move |error| {
                        tr!(
                            "downloads-download-failed",
                            name = name.as_str(),
                            error = error
                        )
                    })
                    .contracted(paths),
            ),
        }
    }
    applied
}

pub(crate) fn update(
    generation: u64,
    paths: Paths,
    offers: Vec<Offer>,
    token: Token,
) -> Task<Message> {
    let (sender, receiver) = unbounded();
    let task = task::blocking(
        move || {
            let client = Client::new().map_err(|error| Saying::of(&error))?;
            Ok(update_builds(
                &client,
                &paths,
                &offers,
                &token,
                |name, line| {
                    let _ = sender
                        .unbounded_send(Message::Downloads(Event::Stepped(generation, name, line)));
                },
            ))
        },
        move |result| {
            Message::Downloads(Event::Updated(
                generation,
                result.unwrap_or_else(Applied::failed),
            ))
        },
    );
    Task::batch([Task::run(receiver, |message| message), task])
}

fn work<T: Send + 'static>(
    run: impl FnOnce() -> Result<T, Saying> + Send + 'static,
    done: impl Fn(Result<T, Saying>) -> Event + Send + 'static,
) -> Task<Message> {
    task::blocking(run, move |result| Message::Downloads(done(result)))
}

#[cfg(test)]
mod english_text;
#[cfg(test)]
mod tests;
