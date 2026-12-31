//! The prefixes no environment uses, each with its own buttons. Core's
//! message has commands for a terminal in it, so this says it without them.

use std::path::Path;

use iced::Task;
use iced::widget::text::Wrapping;
use iced::widget::{Column, column, row, text};
use wineo_core::leftover;
use wineo_core::validate::{Problem, Unowned};

use super::{Event, Scope, control};
use crate::language::{self, tr};
use crate::removal::leftover::shown_path;
use crate::{App, Message, flow};

fn again_id(scope: &Scope, row: usize, index: usize) -> String {
    scope.id(&format!("again-{row}-{index}"))
}

fn move_id(scope: &Scope, row: usize, index: usize) -> String {
    scope.id(&format!("move-{row}-{index}"))
}

impl App {
    /// The one at `path`, if the page shows it.
    pub(super) fn page_leftover(&self, path: &Path) -> Option<&Unowned> {
        let results = self.checkups.get(&Scope::Global)?;
        let report = results.report.as_ref().filter(|_| !results.checking)?;
        report
            .problems
            .iter()
            .flat_map(|problem| &problem.unowned)
            .find(|leftover| leftover.path == path)
    }

    /// Add also waits for a game that's starting or stopping.
    fn again_ready(&self) -> bool {
        self.leftover_ready() && self.operation.is_none()
    }

    pub(super) fn use_leftover_again(&mut self, path: &Path) -> Task<Message> {
        if self.removal_blocked() || !self.again_ready() {
            return Task::none();
        }
        let Some(leftover) = self
            .page_leftover(path)
            .filter(|leftover| leftover.unusable.is_none())
        else {
            return Task::none();
        };
        let name = if leftover.name_free {
            leftover.name.as_str()
        } else {
            ""
        };
        let (page, task) =
            flow::Page::use_prefix(self.paths.clone(), self.capabilities, &leftover.path, name);
        self.close_log();
        self.action_menu = None;
        self.flow_generation = self.flow_generation.wrapping_add(1);
        let generation = self.flow_generation;
        self.flow = Some(page);
        Task::batch([
            task.map(move |event| Message::Flow(generation, event)),
            super::unfocus(),
        ])
    }

    /// The buttons that work, in the order they're shown.
    pub(super) fn leftover_controls_of(
        &self,
        scope: &Scope,
        problem_index: usize,
        problem: &Problem,
    ) -> Vec<String> {
        let mut ids = Vec::new();
        for (index, leftover) in problem.unowned.iter().enumerate() {
            if leftover.unusable.is_none() && self.again_ready() {
                ids.push(again_id(scope, problem_index, index));
            }
            if leftover.can_move && self.leftover_ready() {
                ids.push(move_id(scope, problem_index, index));
            }
        }
        ids
    }

    pub(super) fn leftovers_view<'a>(
        &'a self,
        scope: &Scope,
        problem_index: usize,
        problem: &'a Problem,
    ) -> Column<'a, Message> {
        let palette = self.palette;
        let line = |line: String| text(line).wrapping(Wrapping::WordOrGlyph);
        let mut rows = column![
            row![
                text("!").color(palette.warning),
                line(tr!("checkup-unowned", count = problem.unowned.len())).width(iced::Fill)
            ]
            .spacing(8)
        ]
        .spacing(16);
        for (index, leftover) in problem.unowned.iter().enumerate() {
            let mut one = column![line(shown_path(&self.paths, &leftover.path))].spacing(8);
            if leftover.config_missing {
                one = one.push(line(tr!("checkup-unowned-lost")).color(palette.muted));
            }
            if let Some(why) = &leftover.unusable {
                one = one.push(
                    // It has the path in it, which can have any character.
                    line(leftover::shown(language::message(why).within(|error| {
                        tr!("checkup-unowned-unusable", error = error)
                    })))
                    .color(palette.muted),
                );
            }
            let again = leftover.unusable.is_none().then(|| {
                control(
                    tr!("checkup-use-again"),
                    again_id(scope, problem_index, index),
                    self.again_ready(),
                    Event::UseAgain(leftover.path.clone()),
                    palette,
                )
            });
            let trash = leftover.can_move.then(|| {
                control(
                    tr!("leftover-move"),
                    move_id(scope, problem_index, index),
                    self.leftover_ready(),
                    Event::MoveLeftover(leftover.path.clone()),
                    palette,
                )
            });
            if again.is_some() || trash.is_some() {
                one = one.push(
                    row![]
                        .push(again)
                        .push(trash)
                        .spacing(8)
                        .wrap()
                        .vertical_spacing(8),
                );
            }
            rows = rows.push(one);
        }
        // The page says what else runs under its own buttons.
        if self.change.is_none()
            && let Some(reason) = self.leftover_reason()
        {
            rows = rows.push(text(reason).size(12).color(palette.muted));
        }
        rows
    }
}

#[cfg(test)]
mod tests;
