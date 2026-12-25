//! The Heroic page's handling of prerequisites, imports, and artwork once
//! their work reports back.

use std::sync::Arc;

use iced::Task;
use wineo_core::cancel::Token;
use wineo_core::heroic_import::{Registered, RunnerSuggestion};

use crate::flow::Action;
use crate::language::{self, Saying, tr};
use crate::task;

use super::{Event, ImportFailure, Page, Review, Step, artwork, playtime_saying};

impl Page {
    pub(super) fn prerequisite_finished(&mut self, result: Result<String, Saying>) -> Task<Event> {
        self.token = None;
        self.step = Step::Details;
        match result {
            Ok(name) => {
                self.notes
                    .push(tr!("flows-prerequisite-installed", name = name.as_str()).into());
                if self.draft.runner.is_empty()
                    || self.prepared.as_ref().is_some_and(|prepared| {
                        matches!(prepared.suggested, Some(RunnerSuggestion::Copy(_)))
                    })
                {
                    self.draft.runner = name;
                    self.draft.runner_chosen = true;
                }
                self.plan()
            }
            Err(error) => {
                self.error = Some(error);
                Task::none()
            }
        }
    }

    pub(super) fn single_registered(
        &mut self,
        generation: u64,
        result: Result<Arc<Registered>, ImportFailure>,
    ) -> Task<Event> {
        match result {
            Ok(registered) => {
                self.notes
                    .extend(registered.warnings.iter().cloned().map(Into::into));
                if let Some(note) = playtime_saying(&registered.playtime) {
                    self.notes.push(note);
                }
                let title = match &self.review {
                    Some(Review::Single { game, .. }) => game.title(),
                    _ => &registered.environment.name,
                };
                self.status = tr!("flow-heroic-adding-art", title = title).into();
                let name = registered.environment.name.clone();
                self.art_identity = registered.identity;
                self.art_changed = false;
                self.registered = Some(registered);
                self.apply_art(name, generation)
            }
            Err(error) => {
                self.token = None;
                if error.source_changed {
                    self.notes
                        .push(tr!("flow-heroic-settings-changed-plan").into());
                    self.step = Step::Details;
                    self.plan()
                } else {
                    self.error = Some(error.message);
                    self.enter_review()
                }
            }
        }
    }

    pub(super) fn batch_finished(&mut self, result: Result<(bool, bool), Saying>) -> Task<Event> {
        self.token = None;
        let (changed, canceled) = match result {
            Ok(value) => value,
            Err(error) => {
                self.error = Some(error);
                return self.enter_review();
            }
        };
        if changed {
            self.notes
                .push(tr!("flow-heroic-settings-changed-games").into());
            self.step = Step::Details;
            self.plan()
        } else {
            self.step = Step::Finished;
            self.status = if canceled {
                tr!("flow-heroic-batch-canceled").into()
            } else {
                tr!("flow-heroic-batch-finished").into()
            };
            Task::none()
        }
    }

    /// Stores the draft's art with the flow's identity, off the UI thread.
    fn apply_art(&mut self, name: String, generation: u64) -> Task<Event> {
        let art = self.art.clone();
        let paths = self.paths.clone();
        let identity = self.art_identity;
        task::blocking_value(
            move || art.apply(&paths, &name, identity),
            move |result| {
                Event::ArtFinished(
                    generation,
                    result.unwrap_or_else(|error| artwork::Fetched {
                        art: Err(artwork::FetchError::Other(error)),
                        identity,
                        icon: false,
                    }),
                )
            },
        )
    }

    pub(super) fn art_finished(&mut self, fetched: artwork::Fetched) -> Task<Event> {
        // Only an import that handed over none takes the art step's.
        self.art_identity = self.art_identity.or(fetched.identity);
        match fetched.art {
            Ok(notes) => {
                self.notes.extend(notes.into_iter().map(Into::into));
                self.finish_art()
            }
            // The desktop entries now belong to whatever replaced the
            // import, so they aren't finished, and only Skip is offered.
            Err(error @ artwork::FetchError::Changed { .. }) => {
                self.art_changed = true;
                self.error = Some(error.saying());
                self.token = None;
                self.step = Step::Working;
                self.status = tr!("flow-heroic-art-issue").into();
                Task::none()
            }
            Err(artwork::FetchError::LibraryUnreadable(error)) => {
                // Other kinds' lines may follow the library's sentence.
                self.error = Some(
                    error
                        .worded()
                        .within(|error| {
                            tr!(
                                "flow-heroic-art-registered",
                                error = language::stopped(&error)
                            )
                        })
                        .into(),
                );
                self.finish_art()
            }
            Err(error) => {
                self.error = Some(
                    error
                        .saying()
                        .worded()
                        .within(|error| tr!("flow-heroic-art-failed", error = error))
                        .into(),
                );
                self.finish_art()
            }
        }
    }

    pub(super) fn retry_art(&mut self) -> Task<Event> {
        let Some(registered) = &self.registered else {
            return Task::none();
        };
        if self.art_changed {
            return Task::none();
        }
        let name = registered.environment.name.clone();
        let generation = self.generation;
        self.token = Some(Token::new());
        self.error = None;
        self.apply_art(name, generation)
    }

    pub(super) fn finished_registered(
        &mut self,
        result: Result<Vec<Saying>, Saying>,
    ) -> Task<Event> {
        self.token = None;
        match result {
            Ok(notes) => self.notes.extend(notes),
            Err(error) => self.notes.push(
                error
                    .within(|error| tr!("flows-desktop-entry-error", error = error))
                    .into(),
            ),
        }
        if self.error.is_some() {
            self.step = Step::Working;
            self.status = tr!("flow-heroic-art-issue").into();
        } else {
            self.step = Step::Finished;
            self.status = tr!("flow-heroic-finished").into();
        }
        Task::none()
    }

    pub(super) fn open_settings(&mut self) -> Task<Event> {
        if let Some(registered) = &self.registered {
            self.action = Some(Action::Settings {
                name: registered.environment.name.clone(),
                launch: false,
            });
        }
        Task::none()
    }

    pub(super) fn back_to_library(&mut self) -> Task<Event> {
        let name = self
            .registered
            .as_ref()
            .map(|registered| registered.environment.name.clone());
        self.action = Some(Action::Library {
            name,
            launch: false,
        });
        Task::none()
    }
}
