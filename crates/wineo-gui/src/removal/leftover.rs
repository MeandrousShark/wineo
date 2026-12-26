//! The question before Checkup moves a prefix no environment uses to the
//! trash. It's the Remove dialog with what core's review found, and core does
//! the looking and the moving.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::futures::channel::mpsc::unbounded;
use iced::widget::text::Wrapping;
use iced::widget::{Column, Space, column, container, row, text};
use iced::{Center, Element, Fill, Task};
use wineo_core::cancel::Token;
use wineo_core::environment::Environment;
use wineo_core::error::Error;
use wineo_core::leftover::{self, Review};
use wineo_core::paths::{self, Paths};
use wineo_core::text::Message as CoreMessage;
use wineo_core::trash::{self, Entry, RemoveEvent};
use wineo_core::validate::Unowned;

use super::{CANCEL_ID, Change, Dialog, REMOVE_ID, Toast};
use crate::language::tr;
use crate::remove_work::RemoveError;
use crate::theme::Palette;
use crate::ui::{accent_base, secondary_button};
use crate::{App, Message, focus_button, spinner, task};

/// How many things in a prefix are listed. Each is a text to lay out, and a
/// prefix can have any number of files at its top.
const MOST: usize = 200;

/// What the dialog shows for a leftover instead of an environment's prefix.
pub(crate) struct Question {
    path: PathBuf,
    /// None until it's measured.
    pub(crate) review: Option<Arc<Review>>,
}

fn review(generation: u64, paths: Paths, folder: String, token: Token) -> Task<Message> {
    task::blocking_or(
        move || look(&paths, &folder, &token),
        |error| RemoveError::Failed(task::unfinished(error)),
        move |result| Message::LeftoverReviewed(generation, result),
    )
}

pub(crate) fn look(paths: &Paths, folder: &str, token: &Token) -> Result<Arc<Review>, RemoveError> {
    leftover::review(paths, folder, token)
        .map(Arc::new)
        .map_err(|error| failed(paths, &error))
}

fn start_move(generation: u64, paths: Paths, review: Arc<Review>, token: Token) -> Task<Message> {
    let (sender, receiver) = unbounded();
    let work = task::blocking_or(
        move || {
            move_it(&paths, &review, &token, |event| {
                let _ = sender.unbounded_send(event);
            })
        },
        |error| RemoveError::Failed(task::unfinished(error)),
        move |result| Message::RemoveFinished(generation, result),
    );
    Task::batch([
        Task::run(receiver, move |event| {
            Message::RemoveProgress(generation, event)
        }),
        work,
    ])
}

pub(crate) fn move_it(
    paths: &Paths,
    review: &Review,
    token: &Token,
    events: impl FnMut(RemoveEvent),
) -> Result<Entry, RemoveError> {
    let name = review.name();
    leftover::move_to_trash(paths, review, token, events).map_err(|error| {
        match failed(paths, &error) {
            RemoveError::Failed(error)
                if trash::pending_entries(paths)
                    .is_ok_and(|entries| entries.iter().any(|entry| entry.name == name)) =>
            {
                RemoveError::Unfinished(error)
            }
            RemoveError::Failed(error) if has_environment(paths, review) => {
                RemoveError::Registered(error)
            }
            error => error,
        }
    })
}

/// Whether the move got as far as making the prefix an environment's.
fn has_environment(paths: &Paths, review: &Review) -> bool {
    Environment::load(paths, review.name())
        .and_then(|environment| environment.prefix(paths))
        .is_ok_and(|prefix| paths::resolve(&prefix) == paths::resolve(&review.path))
}

/// All of what core says, since the outermost part only says what's left.
fn failed(paths: &Paths, error: &anyhow::Error) -> RemoveError {
    // One canceled later has more to say: there's an environment now.
    if error.chain().count() == 1
        && matches!(error.downcast_ref::<Error>(), Some(Error::Canceled(_)))
    {
        return RemoveError::Canceled;
    }
    RemoveError::Failed(CoreMessage::of(error).contracted(paths))
}

/// `path` for the page and the question. A folder can have any name, and a
/// line break in one would look like more of the app's own text.
pub(crate) fn shown_path(paths: &Paths, path: &Path) -> String {
    leftover::shown(
        paths
            .contract(path)
            .unwrap_or_else(|_| path.display().to_string()),
    )
}

impl App {
    /// Why a leftover's buttons are off, as Remove's would be. No environment
    /// has the prefix, so only work on everything counts.
    pub(crate) fn leftover_reason(&self) -> Option<String> {
        if self.filesystem_busy() {
            return Some(tr!("reason-changing-files"));
        }
        self.change.as_ref().map(Change::reason)
    }

    pub(crate) fn leftover_ready(&self) -> bool {
        !self.management_busy() && self.leftover_reason().is_none()
    }

    pub(crate) fn open_leftover(&mut self, leftover: &Unowned) -> Task<Message> {
        if self.removal_blocked() || !leftover.can_move || !self.leftover_ready() {
            return Task::none();
        }
        self.action_menu = None;
        self.remove_generation = self.remove_generation.wrapping_add(1);
        let measure = Token::new();
        let task = review(
            self.remove_generation,
            self.paths.clone(),
            leftover.name.clone(),
            measure.clone(),
        );
        self.removal = Some(Dialog {
            name: leftover.name.clone(),
            prefix: None,
            include_prefix: false,
            size: None,
            measure,
            error: None,
            leftover: Some(Question {
                path: leftover.path.clone(),
                review: None,
            }),
        });
        Task::batch([
            task,
            iced::widget::operation::focus(iced::widget::Id::new(CANCEL_ID)),
        ])
    }

    pub(super) fn leftover_reviewed(
        &mut self,
        generation: u64,
        result: Result<Arc<Review>, RemoveError>,
    ) {
        if generation != self.remove_generation {
            return;
        }
        let Some(dialog) = &mut self.removal else {
            return;
        };
        if let Some(question) = &mut dialog.leftover {
            match result {
                Ok(review) => question.review = Some(review),
                Err(error) => dialog.error = Some(error),
            }
        }
    }

    /// What the question showed, once it can be confirmed. After an error it
    /// has to be asked again, since what it showed may not be so any more.
    fn leftover_to_move(&self) -> Option<&Arc<Review>> {
        let dialog = self.removal.as_ref()?;
        let review = dialog.leftover.as_ref()?.review.as_ref()?;
        (dialog.error.is_none() && self.leftover_ready()).then_some(review)
    }

    pub(super) fn confirm_leftover(&mut self) -> Task<Message> {
        let Some(review) = self.leftover_to_move().cloned() else {
            return Task::none();
        };
        let token = Token::new();
        self.change_generation = self.change_generation.wrapping_add(1);
        self.change = Some(Change::Remove {
            name: review.name().to_owned(),
            token: token.clone(),
            phase: None,
        });
        start_move(self.change_generation, self.paths.clone(), review, token)
    }

    pub(super) fn leftover_controls(&self) -> Vec<&'static str> {
        let cancel = (!self.removal_moving()).then_some(CANCEL_ID);
        let confirm = self.leftover_to_move().map(|_| REMOVE_ID);
        cancel.into_iter().chain(confirm).collect()
    }

    pub(super) fn leftover_view<'a>(
        &'a self,
        dialog: &'a Dialog,
        question: &'a Question,
    ) -> Element<'a, Message> {
        let palette = self.palette;
        let running = self.change.is_some();
        let measuring = question.review.is_none() && dialog.error.is_none();
        let line = |line: String| text(line).wrapping(Wrapping::WordOrGlyph);
        let mut body = column![
            text(tr!(
                "leftover-title",
                name = leftover::shown(dialog.name.as_str())
            ))
            .size(22)
            .wrapping(Wrapping::WordOrGlyph),
            line(shown_path(&self.paths, &question.path))
                .size(13)
                .color(palette.muted),
        ]
        .spacing(12);
        if let Some(error) = &dialog.error {
            body =
                body.push(line(error.shown(&leftover::shown(&dialog.name))).color(palette.danger));
        } else {
            if let Some(review) = &question.review {
                body = body.push(self.leftover_facts(review, palette));
            }
            body = body.push(line(tr!("leftover-unchecked")).color(palette.warning));
        }
        if !running && let Some(reason) = self.leftover_reason() {
            body = body.push(line(reason).size(13).color(palette.muted));
        }
        // Beside the buttons, so scrolling the rest never hides it.
        let status = (running || measuring).then(|| {
            let status = match &self.change {
                Some(Change::Remove {
                    phase: Some(RemoveEvent::Moving),
                    ..
                }) => tr!("leftover-moving"),
                Some(Change::Remove {
                    phase: Some(RemoveEvent::Waiting),
                    ..
                }) => tr!("remove-waiting-for-wine"),
                Some(Change::Remove {
                    phase: Some(RemoveEvent::Reading),
                    ..
                }) => tr!("leftover-reading"),
                Some(_) => tr!("leftover-checking"),
                None => tr!("leftover-measuring"),
            };
            row![
                spinner::spinner(palette, 16.0),
                text(status).size(13).width(Fill)
            ]
            .spacing(8)
            .align_y(Center)
            .width(Fill)
        });
        let status: Element<'_, Message> = match status {
            Some(status) => status.into(),
            None => Space::new().width(Fill).into(),
        };
        let moving = self.removal_moving();
        let ready = self.leftover_to_move().is_some();
        let mut controls = row![
            status,
            focus_button::control(
                secondary_button(tr!("flows-cancel"), palette)
                    .on_press_maybe((!moving).then_some(Message::CancelRemove))
                    .into(),
                !moving,
                CANCEL_ID,
                Message::CancelRemove,
            )
        ]
        .spacing(12)
        .align_y(Center);
        if !running {
            controls = controls.push(focus_button::control(
                accent_base(tr!("leftover-move"), palette.danger)
                    .on_press_maybe(ready.then_some(Message::ConfirmRemove))
                    .into(),
                ready,
                REMOVE_ID,
                Message::ConfirmRemove,
            ));
        }
        // As for Remove, with room for a status of two lines.
        self.dialog_frame(body, controls, 144.0)
    }

    fn leftover_facts<'a>(&'a self, review: &'a Review, palette: Palette) -> Column<'a, Message> {
        let line = |line: String| text(line).wrapping(Wrapping::WordOrGlyph);
        let size = crate::size::format_bytes;
        let mut facts = column![line(tr!("leftover-size", size = size(review.size)))].spacing(6);
        if let Some(changed) = review.changed {
            let when = wineo_l10n::shared::relative(jiff::Timestamp::now(), changed);
            facts = facts.push(line(tr!("leftover-changed", when = when)));
        }
        facts = facts.push(line(if review.items.is_empty() {
            tr!("leftover-items-none")
        } else {
            tr!("leftover-items")
        }));
        for item in review.items.iter().take(MOST) {
            facts = facts.push(
                container(
                    line(format!("{}  {}", item.path, size(item.size)))
                        .size(13)
                        .color(palette.muted),
                )
                .padding(iced::Padding::ZERO.left(16)),
            );
        }
        if let Some(more) = review
            .items
            .len()
            .checked_sub(MOST)
            .filter(|&more| more > 0)
        {
            facts = facts.push(line(tr!("leftover-items-more", count = more)));
        }
        facts = facts.push(line(tr!("leftover-name", name = review.name())));
        if let Some(snapshots) = review.snapshots() {
            facts = facts.push(line(tr!(
                "leftover-snapshots",
                labels = leftover::shown(review.snapshot_labels().join(", ")),
                path = shown_path(&self.paths, snapshots)
            )));
        }
        for path in review.snapshots_staying() {
            facts = facts.push(line(tr!(
                "leftover-snapshots-stay",
                path = shown_path(&self.paths, path)
            )));
        }
        facts
    }
}

impl Toast {
    /// Says that the leftover in `folder` moved, and as what when its entry
    /// has another name.
    pub(super) fn leftover(entry: Entry, folder: &str) -> Self {
        let folder = leftover::shown(folder);
        let name = entry.name.clone();
        Self::starting(entry, move || {
            if name == folder {
                tr!("toast-leftover-moved", folder = folder.as_str())
            } else {
                tr!(
                    "toast-leftover-moved-as",
                    folder = folder.as_str(),
                    name = name.as_str()
                )
            }
        })
    }
}

#[cfg(test)]
pub(crate) mod tests;
