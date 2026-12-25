use crate::ui::text_input;
use std::path::PathBuf;
use wineo_core::text::{Message as CoreMessage, Text as CoreText};

use iced::widget::{column, container, row, text};
use iced::{Element, Fill, Task, border};
use wineo_core::cancel::Token;
use wineo_core::clone::{self, CloneInspection, NativeCloneInspection};
use wineo_core::config::{GlobalConfig, Kind};
use wineo_core::environment::Environment;
use wineo_core::import::{self, ImportProgress};
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;

use super::frame;
use crate::chips::input_style;
use crate::language::{self, Saying, tr};
use crate::task;
use crate::theme::Palette;
use crate::ui::{accent_base, secondary_button};

#[derive(Debug, Clone)]
pub(crate) enum Event {
    SourceLoaded(Result<bool, Saying>),
    Name(String),
    Destination(String),
    PickDestination,
    DestinationPicked(u64, Result<Option<PathBuf>, Saying>),
    Review,
    ReviewLoaded(u64, Result<Box<Review>, Saying>),
    Progress(u64, Saying),
    Warning(u64, CoreMessage),
    Clone,
    CloneFinished(u64, Result<String, Saying>),
    Dependencies(bool),
    KeepEditing,
    Discard,
    Back,
    Library,
    Cancel,
    ForceStop,
}

#[derive(Debug, Clone)]
pub(crate) enum Review {
    Wine(Box<CloneInspection>),
    Native(Box<NativeCloneInspection>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Details,
    Review,
    Working,
    Finished,
}

pub(crate) struct Page {
    paths: Paths,
    source: String,
    name: String,
    destination: String,
    native: Option<bool>,
    review: Option<Review>,
    step: Step,
    error: Option<Saying>,
    warning: Option<Saying>,
    status: Saying,
    show_dependencies: bool,
    dirty: bool,
    discard_prompt: bool,
    generation: u64,
    token: Option<Token>,
    action: Option<super::Action>,
}

impl Page {
    pub(crate) fn new(paths: Paths, name: String) -> (Self, Task<Event>) {
        let page = Self {
            paths: paths.clone(),
            source: name.clone(),
            name: format!("{name}-copy"),
            destination: String::new(),
            native: None,
            review: None,
            step: Step::Details,
            error: None,
            warning: None,
            status: Saying::default(),
            show_dependencies: false,
            dirty: false,
            discard_prompt: false,
            generation: 0,
            token: None,
            action: None,
        };
        let load = Task::perform(
            async move {
                task::join(
                    move || {
                        let environment = Environment::load(&paths, &name)?;
                        match &environment.config.kind {
                            Kind::Wine(_) => Ok(false),
                            Kind::Native => Ok(true),
                            Kind::Proxied(_) => Err(environment.config.no_prefix(&name).into()),
                        }
                    },
                    anyhow::Error::from,
                )
                .await
                .map_err(|error| Saying::top_of(&error))
            },
            Event::SourceLoaded,
        );
        (page, load)
    }

    pub(crate) fn update(&mut self, event: Event) -> Task<Event> {
        match event {
            Event::SourceLoaded(Ok(native)) => {
                self.native = Some(native);
                Task::none()
            }
            Event::SourceLoaded(Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Event::Name(name) => {
                self.generation = self.generation.wrapping_add(1);
                self.name = name;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::Destination(destination) => {
                self.generation = self.generation.wrapping_add(1);
                self.destination = destination;
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::PickDestination => {
                let Some(turn) = crate::picker::turn() else {
                    return Task::none();
                };

                self.generation = self.generation.wrapping_add(1);
                let generation = self.generation;
                crate::picker::pick(turn, tr!("flow-clone-picker-title"), true)
                    .map(move |result| Event::DestinationPicked(generation, result))
            }
            Event::DestinationPicked(generation, _) if generation != self.generation => {
                Task::none()
            }
            Event::DestinationPicked(_, Ok(Some(path))) => {
                self.generation = self.generation.wrapping_add(1);
                self.destination = path.display().to_string();
                self.dirty = true;
                self.clear_review();
                Task::none()
            }
            Event::DestinationPicked(_, Ok(None)) => Task::none(),
            Event::DestinationPicked(_, Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Event::Review => self.begin_review(),
            Event::ReviewLoaded(generation, result) => {
                if generation != self.generation || self.step != Step::Working {
                    return Task::none();
                }
                self.token = None;
                match result {
                    Ok(review) => {
                        self.review = Some(*review);
                        self.step = Step::Review;
                        self.error = None;
                    }
                    Err(error) => {
                        self.step = Step::Details;
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            Event::Progress(generation, status) => {
                if generation == self.generation && self.step == Step::Working {
                    self.status = status;
                }
                Task::none()
            }
            Event::Warning(generation, warning) => {
                if generation == self.generation {
                    self.warning = Some(warning.into());
                }
                Task::none()
            }
            Event::Clone => self.begin_clone(),
            Event::CloneFinished(generation, result) => {
                if generation != self.generation || self.step != Step::Working {
                    return Task::none();
                }
                self.token = None;
                match result {
                    Ok(name) => {
                        self.name = name;
                        self.step = Step::Finished;
                        self.error = None;
                    }
                    Err(error) => {
                        self.step = Step::Review;
                        self.error = Some(error);
                    }
                }
                Task::none()
            }
            Event::Dependencies(show) => {
                self.show_dependencies = show;
                Task::none()
            }
            Event::KeepEditing => {
                self.discard_prompt = false;
                Task::none()
            }
            Event::Discard => {
                self.discard_prompt = false;
                self.action = Some(super::Action::Library {
                    name: None,
                    launch: false,
                });
                Task::none()
            }
            Event::Back => self.back(),
            Event::Library => {
                self.action = Some(super::Action::Library {
                    name: Some(self.name.clone()),
                    launch: false,
                });
                Task::none()
            }
            Event::Cancel => {
                self.cancel(false);
                Task::none()
            }
            Event::ForceStop => {
                self.cancel(true);
                Task::none()
            }
        }
    }

    pub(crate) fn view(&self, palette: Palette) -> Element<'_, Event> {
        let body = match self.step {
            Step::Details => self.details(palette),
            Step::Review => self.review_view(palette),
            Step::Working => column![
                text(&self.status).color(palette.muted),
                self.token.as_ref().map(|token| frame::cancel_button(
                    token,
                    Event::Cancel,
                    Event::ForceStop,
                    palette
                )),
            ]
            .spacing(14)
            .into(),
            Step::Finished => column![
                text(tr!(
                    "flow-clone-cloned",
                    source = self.source.as_str(),
                    name = self.name.as_str()
                ))
                .color(palette.success),
                secondary_button(tr!("flows-back-to-library"), palette).on_press(Event::Library),
            ]
            .spacing(12)
            .into(),
        };
        let mut content = column![
            text(tr!("flow-clone-title"))
                .size(22)
                .color(palette.foreground),
            body
        ]
        .spacing(18);
        if let Some(error) = &self.error {
            content = content.push(text(error.whole()).size(13).color(palette.danger));
        }
        if let Some(warning) = &self.warning {
            content = content.push(text(warning.whole()).size(13).color(palette.warning));
        }
        // Back goes with the forward action, so neither shows while a review is
        // still being prepared.
        let footer: Option<Element<'_, Event>> = match self.step {
            Step::Details => Some(
                accent_base(tr!("flow-clone-review"), palette.primary)
                    .on_press(Event::Review)
                    .into(),
            ),
            Step::Review if self.review.is_some() => Some(
                accent_base(tr!("flow-clone-clone"), palette.primary)
                    .on_press(Event::Clone)
                    .into(),
            ),
            _ => None,
        };
        let mut page = column![]
            .spacing(12)
            .max_width(frame::PAGE_MAX_WIDTH)
            .height(Fill);
        if footer.is_some() {
            page = page.push(row![
                secondary_button(tr!("flows-back"), palette).on_press(Event::Back)
            ]);
        }
        page = page.push(frame::scroll_body(content, None, palette));
        if let Some(footer) = footer {
            page = page.push(frame::pinned(footer, palette));
        }
        let base = frame::page_frame(page);
        if self.discard_prompt {
            iced::widget::stack![base, discard_prompt(palette)].into()
        } else {
            base
        }
    }

    pub(crate) fn busy(&self) -> bool {
        self.step == Step::Working
    }

    pub(crate) fn cancel(&mut self, force: bool) {
        if let Some(token) = &self.token {
            if force {
                token.force();
                self.status = Saying::said(|| tr!("status-force-stopping"));
            } else {
                token.cancel();
                self.status = Saying::said(|| tr!("status-canceling"));
            }
        }
    }

    pub(crate) fn take_action(&mut self) -> Option<super::Action> {
        self.action.take()
    }

    pub(crate) fn submit(&mut self) -> Task<Event> {
        if self.busy() {
            return Task::none();
        }
        match self.step {
            Step::Details => self.begin_review(),
            Step::Review => self.begin_clone(),
            Step::Finished => {
                self.action = Some(super::Action::Library {
                    name: Some(self.name.clone()),
                    launch: false,
                });
                Task::none()
            }
            Step::Working => Task::none(),
        }
    }

    pub(crate) fn back(&mut self) -> Task<Event> {
        // Esc answers the discard prompt like Keep editing instead of asking again.
        if self.discard_prompt {
            return self.update(Event::KeepEditing);
        }
        match self.step {
            Step::Details => {
                if self.dirty {
                    self.discard_prompt = true;
                } else {
                    self.action = Some(super::Action::Library {
                        name: None,
                        launch: false,
                    });
                }
                Task::none()
            }
            Step::Review => {
                self.step = Step::Details;
                self.error = None;
                Task::none()
            }
            Step::Finished => {
                self.action = Some(super::Action::Library {
                    name: Some(self.name.clone()),
                    launch: false,
                });
                Task::none()
            }
            Step::Working => Task::none(),
        }
    }

    fn details(&self, palette: Palette) -> Element<'_, Event> {
        let native = self.native.unwrap_or(false);
        let mut fields = column![
            text(tr!("flow-clone-source", source = self.source.as_str())).color(palette.muted),
            text(tr!("flow-clone-name-label")).color(palette.foreground),
            text_input(&tr!("flow-clone-name-placeholder"), &self.name)
                .on_input(Event::Name)
                .padding(8)
                .style(move |_, status| input_style(palette, status)),
        ]
        .spacing(8);
        if !native {
            fields = fields
                .push(text(tr!("flow-clone-destination-label")).color(palette.foreground))
                .push(
                    row![
                        text_input(&tr!("flows-destination-placeholder"), &self.destination)
                            .on_input(Event::Destination)
                            .width(Fill)
                            .padding(8)
                            .style(move |_, status| input_style(palette, status)),
                        secondary_button(tr!("flows-browse"), palette)
                            .on_press(Event::PickDestination),
                    ]
                    .spacing(8),
                );
        }
        fields.into()
    }

    fn review_view(&self, palette: Palette) -> Element<'_, Event> {
        let mut content = column![].spacing(10);
        match &self.review {
            Some(Review::Wine(review)) => {
                content = content
                    .push(
                        text(tr!(
                            "flow-clone-review-heading",
                            source = review.source_name.as_str(),
                            name = review.new_name.as_str()
                        ))
                        .size(18)
                        .color(palette.foreground),
                    )
                    .push(
                        text(tr!(
                            "flow-clone-prefix",
                            path = review.source_root.display().to_string()
                        ))
                        .color(palette.foreground),
                    )
                    .push(
                        text(tr!(
                            "flows-copy-to",
                            path = review.destination.display().to_string()
                        ))
                        .color(palette.foreground),
                    )
                    .push(
                        text(tr!(
                            "flow-clone-runner",
                            runner = review.runner.to_string(),
                            layout = crate::words::prefix_layout(review.layout)
                        ))
                        .color(palette.foreground),
                    )
                    .push(
                        text(tr!(
                            "flow-clone-targets",
                            targets = display_targets(&review.targets)
                        ))
                        .color(palette.foreground),
                    )
                    .push(text(tr!("flow-clone-external-files")).color(palette.warning));
                content = review_notes(
                    content,
                    &review.changed_settings,
                    &review.external_target_paths,
                    &review.literal_source_paths,
                    review.art,
                    palette,
                );
                content = dependencies(
                    content,
                    &review.external_dependencies,
                    self.show_dependencies,
                    palette,
                );
            }
            Some(Review::Native(review)) => {
                content = content
                    .push(
                        text(tr!(
                            "flow-clone-review-heading",
                            source = review.source_name.as_str(),
                            name = review.new_name.as_str()
                        ))
                        .size(18)
                        .color(palette.foreground),
                    )
                    .push(
                        text(tr!(
                            "flow-clone-targets",
                            targets = display_targets(&review.targets)
                        ))
                        .color(palette.foreground),
                    )
                    .push(text(tr!("flow-clone-native-files")).color(palette.warning));
                content = review_notes(
                    content,
                    &review.changed_settings,
                    &[],
                    &[],
                    review.art,
                    palette,
                );
            }
            None => return text(tr!("flows-preparing-review")).into(),
        }
        content.into()
    }

    fn begin_review(&mut self) -> Task<Event> {
        if self.busy() {
            return Task::none();
        }
        if self.name.trim().is_empty() {
            self.error = Some(Saying::said(|| tr!("flow-clone-name-needed")));
            return Task::none();
        }
        self.generation = self.generation.wrapping_add(1);
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flow-clone-waiting"));
        self.error = None;
        let generation = self.generation;
        let token = Token::new();
        self.token = Some(token.clone());
        let paths = self.paths.clone();
        let source = self.source.clone();
        let name = self.name.clone();
        let destination = self.destination.clone();
        Task::perform(
            async move {
                task::join(
                    move || inspect_clone(&paths, &source, &name, &destination, &token),
                    |error| Saying::top(&error),
                )
                .await
            },
            move |result| Event::ReviewLoaded(generation, result.map(Box::new)),
        )
    }

    fn begin_clone(&mut self) -> Task<Event> {
        if self.step != Step::Review || self.busy() {
            return Task::none();
        }
        let Some(review) = self.review.clone() else {
            return Task::none();
        };
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let paths = self.paths.clone();
        let token = Token::new();
        self.token = Some(token.clone());
        self.step = Step::Working;
        self.status = Saying::said(|| tr!("flow-clone-cloning"));
        self.error = None;
        self.warning = None;
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        let progress_generation = generation;
        let work = Task::perform(
            async move {
                task::join(
                    move || match review {
                        Review::Wine(review) => {
                            let name = review.new_name.clone();
                            clone::execute_reviewed(
                                &paths,
                                &GlobalConfig::load(&paths)?,
                                &review,
                                &token,
                                {
                                    let mut copied = 0_u64;
                                    move |progress| {
                                        if let ImportProgress::Warning(warning) = &progress {
                                            let _ = sender.unbounded_send(Event::Warning(
                                                progress_generation,
                                                warning.clone(),
                                            ));
                                        }
                                        if let ImportProgress::Copied { .. } = progress {
                                            copied += 1;
                                            if copied.is_multiple_of(250) {
                                                let _ = sender.unbounded_send(Event::Progress(
                                                    progress_generation,
                                                    Saying::said(move || {
                                                        tr!("flows-copied", count = copied)
                                                    }),
                                                ));
                                            }
                                        }
                                    }
                                },
                            )?;
                            Ok::<_, anyhow::Error>(name)
                        }
                        Review::Native(review) => {
                            let name = review.new_name.clone();
                            clone::execute_native(&paths, &review, |warning| {
                                let _ = sender
                                    .unbounded_send(Event::Warning(progress_generation, warning));
                            })?;
                            Ok(name)
                        }
                    },
                    anyhow::Error::from,
                )
                .await
                .map_err(|error| Saying::top_of(&error))
            },
            move |result| Event::CloneFinished(generation, result),
        );
        Task::batch([Task::run(receiver, |event| event), work])
    }

    fn clear_review(&mut self) {
        self.review = None;
        if self.step == Step::Review {
            self.step = Step::Details;
        }
        self.error = None;
    }
}

fn inspect_clone(
    paths: &Paths,
    source: &str,
    name: &str,
    destination: &str,
    token: &Token,
) -> Result<Review, Saying> {
    reviewed(inspect_clone_with_wait(
        paths,
        source,
        name,
        destination,
        token,
        |runner, prefix, token| runner.wait_idle_for_copy(prefix, token),
    ))
}

/// What the page shows of a review, or of one canceled before it began.
fn reviewed(result: anyhow::Result<Option<Review>>) -> Result<Review, Saying> {
    result
        .map_err(|error| Saying::top_of(&error))?
        .ok_or_else(|| Saying::said(|| tr!("flow-clone-canceled-waiting")))
}

/// None when it was canceled while waiting for the source to become idle.
fn inspect_clone_with_wait(
    paths: &Paths,
    source: &str,
    name: &str,
    destination: &str,
    token: &Token,
    wait: impl FnOnce(
        &wineo_core::runner::Runner,
        &std::path::Path,
        &Token,
    ) -> wineo_core::error::Result<()>,
) -> anyhow::Result<Option<Review>> {
    let environment = Environment::load(paths, source)?;
    let Some(wine) = environment.config.wine() else {
        let review = clone::inspect_native(paths, source, name)?;
        return Ok(Some(Review::Native(Box::new(review))));
    };
    let global = GlobalConfig::load(paths)?;
    let (runner, _build_guard) =
        Runners::new(paths, &global)?.resolve_locked(paths, &wine.runner)?;
    let prefix = environment.prefix(paths)?;
    wait(&runner, &prefix, token)?;
    if token.is_canceled() {
        return Ok(None);
    }
    let destination = if destination.trim().is_empty() {
        None
    } else {
        Some(paths.absolute(destination)?)
    };
    let review = clone::inspect(paths, &global, source, name, destination.as_deref())?;
    Ok(Some(Review::Wine(Box::new(review))))
}

fn display_targets(targets: &[String]) -> String {
    if targets.is_empty() {
        tr!("flow-clone-no-targets")
    } else {
        language::list(targets)
    }
}

fn review_notes<'a>(
    mut content: iced::widget::Column<'a, Event>,
    changes: &[CoreText],
    external_targets: &'a [String],
    literal_paths: &'a [String],
    art: bool,
    palette: Palette,
) -> iced::widget::Column<'a, Event> {
    content = content
        .push(
            text(if art {
                tr!("flow-clone-art-copied")
            } else {
                tr!("flow-clone-art-none")
            })
            .color(palette.muted),
        )
        .push(text(tr!("flow-clone-resets")).color(palette.warning));
    for change in changes {
        content = content.push(
            text(tr!("flow-clone-changed", change = language::text(change)))
                .size(13)
                .color(palette.muted),
        );
    }
    for target in external_targets {
        content = content.push(
            text(tr!("flow-clone-external-target", target = target.as_str()))
                .size(13)
                .color(palette.warning),
        );
    }
    for path in literal_paths {
        content = content.push(
            text(tr!("flow-clone-literal-path", path = path.as_str()))
                .size(13)
                .color(palette.warning),
        );
    }
    content
}

fn dependencies<'a>(
    mut content: iced::widget::Column<'a, Event>,
    dependencies: &'a [import::ExternalDependency],
    show: bool,
    palette: Palette,
) -> iced::widget::Column<'a, Event> {
    if dependencies.is_empty() {
        return content;
    }
    content = content.push(
        secondary_button(
            if show {
                tr!("flows-hide-dependencies", count = dependencies.len())
            } else {
                tr!("flows-show-dependencies", count = dependencies.len())
            },
            palette,
        )
        .on_press(Event::Dependencies(!show)),
    );
    if show {
        for dependency in dependencies {
            content = content.push(
                text(format!(
                    "{} -> {}",
                    dependency.source.display(),
                    dependency.target.display()
                ))
                .size(13)
                .color(palette.muted),
            );
        }
    }
    content
}

fn discard_prompt(palette: Palette) -> Element<'static, Event> {
    container(
        column![
            text(tr!("flow-clone-discard-title"))
                .size(18)
                .color(palette.foreground),
            text(tr!("flow-clone-discard-note")).color(palette.muted),
            row![
                secondary_button(tr!("flows-keep-editing"), palette).on_press(Event::KeepEditing),
                secondary_button(tr!("flows-discard"), palette).on_press(Event::Discard)
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .padding(24)
    .style(move |_| {
        container::Style::default()
            .background(palette.surface)
            .border(border::rounded(10).width(1).color(palette.border))
    })
    .center(Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use crate::test_script::write_script;
    use std::ffi::OsString;
    use std::fs;

    use std::path::Path;

    use super::*;

    fn paths(root: &Path) -> Paths {
        let home = root.to_owned();
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(home.as_os_str())))
            .unwrap()
    }

    fn fake_runner(paths: &Paths) {
        let root = paths.default_runner_root().join("fake-wine").join("bin");
        fs::create_dir_all(&root).unwrap();
        for program in ["wine", "wineserver"] {
            let path = root.join(program);
            write_script(&path, "#!/bin/sh\nexit 0\n");
        }
    }

    fn wine_source(paths: &Paths, root: &Path) -> PathBuf {
        let prefix = root.join("source-prefix");
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        fs::write(
            prefix.join("system.reg"),
            "WINE REGISTRY Version 2\n#arch=win64\n",
        )
        .unwrap();
        let config = paths.environment_config("origin");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(
            config,
            format!(
                "schema_version = 1\nprefix = {:?}\nrunner = \"fake-wine\"\narch = \"win64\"\n",
                prefix.display().to_string()
            ),
        )
        .unwrap();
        prefix
    }

    #[test]
    fn a_second_browse_leaves_the_first_one_open() {
        let root = tempfile::tempdir().unwrap();
        let (mut page, _) = Page::new(paths(root.path()), "origin".into());
        crate::picker::tests::browse_twice(
            &mut page,
            |page| page.update(Event::PickDestination),
            |page| page.generation,
        );
    }

    #[test]
    fn wine_review_holds_the_runner_guard_while_waiting() {
        use wineo_core::build_lock::{self, Kind};

        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        wine_source(&paths, root.path());
        inspect_clone_with_wait(
            &paths,
            "origin",
            "copy",
            "",
            &Token::new(),
            |runner, prefix, token| {
                assert!(build_lock::try_exclusive(&paths, Kind::Runner, "fake-wine")?.is_none());
                runner.wait_idle_for_copy(prefix, token)
            },
        )
        .unwrap();
        assert!(
            build_lock::try_exclusive(&paths, Kind::Runner, "fake-wine")
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn wine_review_waits_on_fake_runner_and_refuses_a_changed_source() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        let prefix = wine_source(&paths, root.path());
        let token = Token::new();
        let review = inspect_clone(&paths, "origin", "copy", "", &token).unwrap();
        let Review::Wine(review) = review else {
            panic!("expected Wine clone review");
        };
        assert_eq!(review.source_name, "origin");
        assert_eq!(review.new_name, "copy");
        assert!(!review.destination.exists());
        assert!(!paths.environment_config("copy").exists());

        fs::write(
            prefix.join("system.reg"),
            "WINE REGISTRY Version 2\n#arch=win64\nchanged\n",
        )
        .unwrap();
        let error = clone::execute_reviewed(
            &paths,
            &GlobalConfig::default(),
            &review,
            &Token::new(),
            |_| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("changed"));
        assert!(!review.destination.exists());
        assert!(!paths.environment_config("copy").exists());
    }

    #[test]
    fn canceled_wine_clone_keeps_reviewed_source_and_does_not_publish() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        wine_source(&paths, root.path());
        let review = inspect_clone(&paths, "origin", "copy", "", &Token::new()).unwrap();
        let Review::Wine(review) = review else {
            panic!("expected Wine clone review");
        };
        let token = Token::new();
        token.cancel();
        assert!(
            clone::execute_reviewed(&paths, &GlobalConfig::default(), &review, &token, |_| {},)
                .is_err()
        );
        assert!(!review.destination.exists());
        assert!(!paths.environment_config("copy").exists());
    }

    #[test]
    fn native_review_is_read_only_and_marks_shared_game_files() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let global = GlobalConfig::default();
        Environment::create_native(&paths, &global, "origin", None, false, |_| {}).unwrap();
        let review = inspect_clone(&paths, "origin", "copy", "", &Token::new()).unwrap();
        let Review::Native(review) = review else {
            panic!("expected native clone review");
        };
        assert_eq!(review.source_name, "origin");
        assert_eq!(review.new_name, "copy");
        assert!(!paths.environment_config("copy").exists());
    }

    #[test]
    fn submit_uses_the_visible_primary_action_and_ignores_busy_pages() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let global = GlobalConfig::default();
        Environment::create_native(&paths, &global, "origin", None, false, |_| {}).unwrap();
        let mut page = Page::new(paths, "origin".to_owned()).0;
        page.native = Some(true);
        page.name = "copy".to_owned();
        let _task = page.submit();
        assert_eq!(page.step, Step::Working);
        drop(_task);

        let review = clone::inspect_native(&page.paths, "origin", "copy").unwrap();
        page.step = Step::Review;
        page.review = Some(Review::Native(Box::new(review)));
        let _task = page.submit();
        assert_eq!(page.status, "Cloning environment...");
        drop(_task);

        page.action = None;
        let status = page.status.clone();
        let _task = page.submit();
        assert!(page.action.is_none());
        assert_eq!(page.status, status);

        page.step = Step::Finished;
        let _task = page.submit();
        assert!(matches!(
            page.take_action(),
            Some(super::super::Action::Library {
                name: Some(name),
                launch: false
            }) if name == "copy"
        ));
    }

    #[test]
    fn back_is_at_the_top_and_the_forward_action_is_pinned_at_the_bottom() {
        use crate::layout_probe::{assert_back_on_top_and_forward_pinned, click_at, probe};

        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        wine_source(&paths, root.path());
        let wine = inspect_clone(&paths, "origin", "copy", "", &Token::new()).unwrap();
        Environment::create_native(
            &paths,
            &GlobalConfig::default(),
            "native",
            None,
            false,
            |_| {},
        )
        .unwrap();
        let native = inspect_clone(&paths, "native", "copy", "", &Token::new()).unwrap();
        let mut page = Page::new(paths, "origin".to_owned()).0;
        page.name = "copy".to_owned();
        for (label, step, review) in [
            ("details", Step::Details, None),
            ("wine review", Step::Review, Some(wine)),
            ("native review", Step::Review, Some(native)),
        ] {
            page.step = step;
            page.review = review;
            for (width, height) in [(280.0, 240.0), (900.0, 240.0), (900.0, 720.0)] {
                let inset = iced::Rectangle::new(
                    iced::Point::new(24.0, 24.0),
                    iced::Size::new(width - 48.0, height - 48.0),
                );
                let mut view = page.view(Palette::DARK);
                let probe = probe(&mut view, iced::Size::new(width, height));
                let case = format!("{label} at {width}x{height}");
                assert_back_on_top_and_forward_pinned(&probe, inset, &case);
                let spilled = probe.outside(inset);
                assert!(spilled.is_empty(), "{case}: {spilled:?}");
            }
            let size = iced::Size::new(900.0, 720.0);
            let forward = if step == Step::Details {
                "Review"
            } else {
                "Clone"
            };
            assert_eq!(
                click_at(page.view(Palette::DARK), size, &[0, 0, 0]),
                ["Back"],
                "{label}"
            );
            assert_eq!(
                click_at(page.view(Palette::DARK), size, &[0, 2, 0]),
                [forward],
                "{label}"
            );
        }
    }

    #[test]
    fn a_second_back_dismisses_the_discard_prompt_and_keeps_the_draft() {
        let root = tempfile::tempdir().unwrap();
        let mut page = Page::new(paths(root.path()), "origin".to_owned()).0;
        let _ = page.update(Event::Name("draft".to_owned()));
        let _ = page.update(Event::Back);
        assert!(page.discard_prompt);
        // Esc sends Back again, which must answer the prompt like Keep editing.
        let _ = page.update(Event::Back);
        assert!(!page.discard_prompt);
        assert_eq!(page.name, "draft");
        assert!(page.dirty);
        assert_eq!(page.step, Step::Details);
        assert!(page.take_action().is_none());
    }

    #[test]
    fn a_review_canceled_while_waiting_is_worded_when_its_drawn() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        wine_source(&paths, root.path());
        let review = inspect_clone_with_wait(
            &paths,
            "origin",
            "copy",
            "",
            &Token::new(),
            |_, _, token| {
                token.cancel();
                Ok(())
            },
        );
        let error = reviewed(review).unwrap_err();
        assert_eq!(
            error,
            "clone canceled while waiting for the source to become idle"
        );
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(
                error,
                "clone belayed while waitin' fer the source to settle down"
            );
        });
    }

    #[test]
    fn the_targets_are_listed_as_the_language_lists_them() {
        let targets = ["a".to_owned(), "b".to_owned()];
        assert_eq!(display_targets(&targets), "a, b");
        const CATALOG: &str = "core-list-comma = { \" + \" }\ncore-list-items = { $items }";
        wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
            assert_eq!(display_targets(&targets), "a + b");
        });
    }

    #[test]
    fn a_reviews_changes_are_worded_when_theyre_drawn() {
        const CATALOG: &str = "core-clone-desktop-disabled = { $setting } IS OFF";
        let home = crate::english_text::Home::new();
        home.config(
            "origin",
            "kind = 'native'\n[targets.game]\nexe = '/bin/true'\ndesktop = true\n",
        );
        let review = inspect_clone(&home.paths, "origin", "copy", "", &Token::new()).unwrap();
        let mut page = Page::new(home.paths.clone(), "origin".to_owned()).0;
        page.step = Step::Review;
        page.review = Some(review);
        let shows = |line: &str| {
            let size = iced::Size::new(900.0, 1200.0);
            let shown = crate::layout_probe::texts(page.view(Palette::DARK), size);
            assert!(
                shown.iter().any(|text| text.contains(line)),
                "{line:?} in {shown:?}"
            );
        };
        shows("Changed: targets.game.desktop disabled");
        wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
            shows("targets.game.desktop IS OFF");
        });
    }

    #[test]
    fn the_clone_flow_reads_in_pirate_english_with_one_dependency_and_two() {
        use crate::layout_probe::texts;

        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        fake_runner(&paths);
        wine_source(&paths, root.path());
        let wine = inspect_clone(&paths, "origin", "copy", "", &Token::new()).unwrap();
        Environment::create_native(
            &paths,
            &GlobalConfig::default(),
            "native",
            None,
            false,
            |_| {},
        )
        .unwrap();
        let native = inspect_clone(&paths, "native", "copy", "", &Token::new()).unwrap();
        let mut page = Page::new(paths, "origin".to_owned()).0;
        page.name = "copy".to_owned();
        let size = iced::Size::new(900.0, 1200.0);
        let shown = |page: &Page| {
            wineo_l10n::with_language("en-x-pirate", || texts(page.view(Palette::DARK), size))
        };
        let has = |found: &[String], line: &str| {
            assert!(
                found.iter().any(|text| text == line),
                "{line:?} in {found:?}"
            );
        };

        has(&shown(&page), "Make a twin o' the environment");
        has(&shown(&page), "Name o' the new environment");
        page.step = Step::Review;
        page.review = Some(wine);
        has(&shown(&page), "Clonin' origin as copy");
        has(&shown(&page), "Clone it");
        has(&shown(&page), "Runner: fake-wine | layout: Wine");
        page.review = Some(native);
        has(
            &shown(&page),
            "Native clones copy the registration an' art, an' share the same game files.",
        );
        page.step = Step::Finished;
        has(&shown(&page), "Made a clone o' origin called copy.");
        has(&shown(&page), "Back to yer library");
        page.step = Step::Details;
        page.discard_prompt = true;
        has(&shown(&page), "Toss this clone?");
        page.discard_prompt = false;
        page.name.clear();
        let _ = page.submit();
        wineo_l10n::with_language("en-x-pirate", || {
            assert_eq!(page.error.as_deref(), Some("Pick a name fer the clone."));
        });

        let dependency = |name: &str| import::ExternalDependency {
            source: std::path::PathBuf::from(format!("/games/{name}")),
            target: std::path::PathBuf::from(format!("/prefix/{name}")),
        };
        let button = |count: usize, show: bool| {
            let found: Vec<_> = (0..count).map(|n| dependency(&n.to_string())).collect();
            wineo_l10n::with_language("en-x-pirate", || {
                texts(
                    dependencies(iced::widget::Column::new(), &found, show, Palette::DARK).into(),
                    size,
                )
            })
        };
        has(&button(1, false), "Show me 1 external dependency");
        has(&button(2, false), "Show me all 2 external dependencies");
        has(&button(1, true), "Stow below 1 external dependency");
        has(&button(2, true), "Stow below 2 external dependencies");
        has(&button(2, true), "/games/0 -> /prefix/0");
    }

    /// Under the pseudo-locale every step of Clone shows only catalog text,
    /// besides names, paths, and runners: Details with its prompt, both
    /// reviews, the work, a failure, and the end.
    #[test]
    fn every_step_of_clone_is_all_from_catalogs() {
        use crate::language::sweep::Sweep;
        wineo_l10n::with_language("en-x-pseudo", || {
            let root = tempfile::tempdir().unwrap();
            let paths = paths(root.path());
            fake_runner(&paths);
            wine_source(&paths, root.path());
            let wine = inspect_clone(&paths, "origin", "copy", "", &Token::new()).unwrap();
            Environment::create_native(
                &paths,
                &GlobalConfig::default(),
                "native",
                None,
                false,
                |_| {},
            )
            .unwrap();
            let native = inspect_clone(&paths, "native", "copy", "", &Token::new()).unwrap();
            let shown_root = root.path().display().to_string();
            let data = [
                shown_root.as_str(),
                "origin",
                "native",
                "copy",
                "fake-wine",
                "win64",
                // The layout, and the config key that changed.
                "Wine",
                "prefix",
                "the disk is full",
            ];
            let mut sweep = Sweep::default();
            let size = iced::Size::new(900.0, 2000.0);
            let mut page = Page::new(paths, "origin".to_owned()).0;
            sweep.look("loading the source", page.view(Palette::DARK), size, &data);
            page.name = "copy".to_owned();
            let _ = page.update(Event::SourceLoaded(Ok(false)));
            sweep.look("details", page.view(Palette::DARK), size, &data);
            page.discard_prompt = true;
            sweep.look("the discard prompt", page.view(Palette::DARK), size, &data);
            page.discard_prompt = false;
            for (label, review) in [("a Wine review", wine), ("a native review", native)] {
                page.step = Step::Review;
                page.review = Some(review);
                sweep.look(label, page.view(Palette::DARK), size, &data);
            }
            let _task = page.submit();
            assert_eq!(page.step, Step::Working);
            sweep.look("cloning", page.view(Palette::DARK), size, &data);
            let generation = page.generation;
            let _ = page.update(Event::CloneFinished(
                generation,
                Err("the disk is full".into()),
            ));
            sweep.look("a failed clone", page.view(Palette::DARK), size, &data);
            page.step = Step::Working;
            let _ = page.update(Event::CloneFinished(generation, Ok("copy".into())));
            page.step = Step::Finished;
            sweep.look("finished", page.view(Palette::DARK), size, &data);
            sweep.done();
        });
    }
}
