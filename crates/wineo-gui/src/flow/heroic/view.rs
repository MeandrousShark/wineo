//! The Heroic page's view and the widgets only it draws.

use crate::ui::{pick_list, text_input};
use iced::widget::{checkbox, column, row, text};
use iced::{Center, Element, Fill};
use wineo_core::gamescope::{Filter, GamescopeSetting, Scaler, Window};
use wineo_core::heroic::{
    HeroicGameKind, HeroicListing, HeroicOrigin, HeroicSharedPrefix, SettingsReview,
};
use wineo_core::heroic_import::{Entry, Game, Resolution, RunnerSuggestion, SkipReason};

use crate::chips::Chips;
use crate::flow::frame::{self, PAGE_MAX_WIDTH, page_frame, scroll_body};
use crate::flow::import_grid::{Tile, import_label};
use crate::language::{self, tr};
use crate::runner_label::{self, Choice};
use crate::theme::Palette;
use crate::ui::{
    ListRow, PickListStyle, accent_base, list_group, list_row, list_row_text, secondary_button,
};

use super::{
    BODY_ID, Draft, Event, Page, Review, SOURCE_LIST, ScopePick, Step, hook_paths, quote_args,
    review_warnings, scope_number_label, source_id,
};

impl Page {
    fn grid<'a>(
        &'a self,
        listing: &'a HeroicListing,
        palette: Palette,
        width: f32,
        header: Element<'a, Event>,
    ) -> Element<'a, Event> {
        let tiles = listing
            .candidates
            .iter()
            .enumerate()
            .map(|(index, candidate)| {
                (
                    Tile {
                        title: &candidate.title,
                        poster: self.poster(&candidate.id),
                        reason: self.ineligible(index),
                        note: None,
                        chosen: self.grid.chosen.contains(&candidate.id),
                        focus_ring: self.grid.focus_ring(index),
                        dimmed: false,
                    },
                    Event::Toggle(index),
                )
            });
        self.grid.view(header, tiles, width, palette)
    }

    pub(crate) fn view_with_key_availability(
        &self,
        palette: Palette,
        width: f32,
        key_available: bool,
    ) -> Element<'_, Event> {
        let mut body = column![].spacing(14).width(Fill);
        // Pinned under the scrolling body so it stays reachable in a short dialog.
        let mut actions: Option<Element<'_, Event>> = None;
        let title = match self.step {
            Step::Sources => tr!("flow-heroic-title-sources"),
            Step::Games => tr!("flow-heroic-title-games"),
            Step::Details if self.draft.batch => import_label(self.draft.games.len()),
            Step::Details => tr!("flow-heroic-title-details"),
            Step::Review => tr!("flow-heroic-title-review"),
            Step::Working => tr!("flow-heroic-title-working"),
            Step::Finished => tr!("flow-heroic-title-finished"),
        };
        body = body.push(text(title).size(26).color(palette.foreground));
        if self.waiting() && !self.status_by_action() {
            body = body.push(self.working(palette));
        } else if !self.status.is_empty() && !self.status_by_action() {
            body = body.push(text(&self.status).color(palette.muted));
        }
        for note in &self.notes {
            body = body.push(text(note).size(13).color(palette.muted));
        }
        if let Some(error) = &self.error {
            body = body.push(text(error).size(14).color(palette.danger));
        }
        match self.step {
            Step::Sources => {
                if self.sources.is_empty() {
                    body = body.push(text(tr!("flow-heroic-no-config")).color(palette.muted));
                }
                if !self.sources.is_empty() {
                    body = body.push(list_group(
                        SOURCE_LIST,
                        self.sources.iter().enumerate().map(|(index, source)| {
                            ListRow::new(
                                source_id(source),
                                list_row(
                                    list_row_text(tr!(
                                        "flow-heroic-source",
                                        origin = origin_label(source.origin()),
                                        path = source.config_dir().display().to_string()
                                    )),
                                    palette,
                                ),
                                Event::Source(index),
                            )
                        }),
                        palette,
                    ));
                }
                body = body.push(
                    secondary_button(tr!("flow-heroic-browse-config"), palette)
                        .on_press(Event::BrowseSource),
                );
                body = body.push(field(
                    tr!("flow-heroic-config-path"),
                    &self.source_path,
                    Event::SourcePath,
                ));
                body = body.push(
                    secondary_button(tr!("flow-heroic-open-folder"), palette)
                        .on_press(Event::OpenSourcePath),
                );
            }
            Step::Games => {
                if let Some(listing) = &self.listing {
                    for issue in &listing.issues {
                        body = body.push(
                            text(language::message(&issue.message).whole())
                                .size(12)
                                .color(palette.warning),
                        );
                    }
                    let count = self.grid.chosen.len();
                    let idle = !self.busy();
                    actions = Some(self.grid.footer(
                        idle.then_some(Event::SelectAll),
                        (idle && count > 0).then_some(Event::SelectNone),
                        self.status_by_action().then(|| self.working(palette)),
                        (!self.waiting() && count > 0).then_some(Event::ImportSelected),
                        palette,
                    ));
                }
            }
            Step::Details => {
                if self.offer_shown() {
                    body = body.push(runner_label::offer_card(
                        palette,
                        !self.answering,
                        Event::Offer,
                    ));
                }
                if self.draft.batch {
                    body =
                        body.push(text(tr!("flow-heroic-batch-runner-note")).color(palette.muted));
                    body = body.push(field(
                        tr!("flow-heroic-windows-runner"),
                        &self.draft.runner,
                        Event::Runner,
                    ));
                    if let Some(options) = &self.batch_options {
                        body = body.push(
                            pick_list(
                                options.runners.clone(),
                                Some(Choice::find(&options.runners, &self.draft.runner)),
                                |choice| Event::Runner(choice.name),
                            )
                            .wineo_style(palette),
                        );
                    }
                    if self.draft.runner.is_empty() {
                        body = body.push(
                            secondary_button(tr!("flows-download-ge-proton"), palette)
                                .on_press(Event::DownloadRunner),
                        );
                    }
                    body = body.push(
                        checkbox(self.draft.adopt)
                            .label(tr!("flow-heroic-adopt-batch"))
                            .on_toggle(Event::Adopt),
                    );
                    body = body.push(
                        checkbox(self.draft.desktop)
                            .label(tr!("flow-heroic-desktop-batch"))
                            .on_toggle(Event::Desktop),
                    );
                    if let Some(options) = &self.batch_options {
                        if options.art_fetch_enabled && key_available {
                            body = body.push(
                                checkbox(self.draft.fetch_batch_art)
                                    .label(tr!("flow-artwork-fetch-top-match"))
                                    .on_toggle(Event::FetchBatchArt),
                            );
                        } else if !options.art_fetch_enabled {
                            body = body
                                .push(text(tr!("flow-import-art-disabled")).color(palette.muted));
                        } else {
                            body = body.push(
                                text(tr!("flow-heroic-batch-needs-key")).color(palette.muted),
                            );
                        }
                    }
                } else {
                    body = body.push(field(
                        tr!("flows-environment-name"),
                        &self.draft.name,
                        Event::Name,
                    ));
                    if self.paths.environment_config(&self.draft.name).exists() {
                        body =
                            body.push(text(tr!("flow-heroic-name-exists")).color(palette.warning));
                        body = body.push(
                            secondary_button(tr!("flow-heroic-open-its-settings"), palette)
                                .on_press(Event::OpenExisting(self.draft.name.clone())),
                        );
                    }
                    body = body.push(field(
                        tr!("flow-heroic-executable"),
                        &self.draft.executable,
                        Event::Executable,
                    ));
                    body = body.push(
                        secondary_button(tr!("flow-heroic-browse-executable"), palette)
                            .on_press(Event::BrowseExecutable),
                    );
                    body = body.push(text(tr!("flow-heroic-arguments")).size(13));
                    if let Some(raw) = &self.draft.unparsed_arguments {
                        body = body.push(
                            text(tr!("flow-heroic-arguments-unparsed", raw = raw.as_str()))
                                .color(palette.warning),
                        );
                    }
                    body = body.push(
                        Chips {
                            id: "heroic-arguments".to_owned(),
                            items: &self.draft.arguments,
                            input: &self.draft.argument_input,
                            placeholder: tr!("flow-heroic-one-argument").into(),
                            error: None,
                            on_input: Box::new(Event::ArgumentInput),
                            on_add: Event::ArgumentAdd,
                            on_remove: Box::new(Event::ArgumentRemove),
                            keyed: |message, _| message,
                            enabled: true,
                        }
                        .view(palette),
                    );
                    body = body.push(
                        secondary_button(tr!("flow-heroic-no-arguments"), palette)
                            .on_press(Event::ArgumentsClear),
                    );
                    body = body.push(field(
                        tr!("flow-heroic-working-directory"),
                        &self.draft.working_directory,
                        Event::WorkingDirectory,
                    ));
                    body = body.push(
                        secondary_button(tr!("flow-heroic-browse-working-directory"), palette)
                            .on_press(Event::BrowseWorkingDirectory),
                    );
                    if let Some(prepared) = &self.prepared {
                        for (hook, path) in &prepared.hook_paths {
                            body = body.push(text(hook.line(path)));
                        }
                    }
                    let windows = self
                        .prepared
                        .as_ref()
                        .is_some_and(|prepared| prepared.candidate.kind == HeroicGameKind::Windows);
                    if windows {
                        body = body.push(field(
                            tr!("flow-heroic-runner"),
                            &self.draft.runner,
                            Event::Runner,
                        ));
                        if let Some(prepared) = &self.prepared {
                            body = body.push(
                                pick_list(
                                    prepared.runners.clone(),
                                    Some(Choice::find(&prepared.runners, &self.draft.runner)),
                                    |choice| Event::Runner(choice.name),
                                )
                                .wineo_style(palette),
                            );
                            if let Some(RunnerSuggestion::Copy(copy)) = &prepared.suggested {
                                body = body.push(
                                    text(tr!(
                                        "flows-heroic-has-runner",
                                        name = copy.name.as_str(),
                                        path = copy.source.display().to_string()
                                    ))
                                    .color(palette.muted),
                                );
                                body = body.push(
                                    secondary_button(tr!("flows-copy-heroic-runner"), palette)
                                        .on_press(Event::CopyRunner),
                                );
                            } else if let Some(RunnerSuggestion::Choose {
                                proton,
                                copy_blocked,
                            }) = &prepared.suggested
                            {
                                body = body.push(
                                    text(if *proton {
                                        tr!("flows-choose-proton")
                                    } else {
                                        tr!("flows-choose-wine")
                                    })
                                    .color(palette.muted),
                                );
                                if let Some(reason) = copy_blocked {
                                    body = body.push(
                                        text(tr!(
                                            "flows-heroic-copy-blocked",
                                            reason = language::message(reason).whole()
                                        ))
                                        .color(palette.warning),
                                    );
                                }
                            }
                        }
                        if self.draft.runner.is_empty() {
                            body = body.push(
                                secondary_button(tr!("flows-download-ge-proton"), palette)
                                    .on_press(Event::DownloadRunner),
                            );
                        }
                        body = body.push(
                            checkbox(self.draft.adopt)
                                .label(tr!("flow-heroic-adopt-single"))
                                .on_toggle(Event::Adopt),
                        );
                    }
                    body = body.push(
                        checkbox(self.draft.desktop)
                            .label(tr!("flows-create-desktop-entry"))
                            .on_toggle(Event::Desktop),
                    );
                    body = body.push(launch_settings(&self.draft, windows, palette));
                    let art_generation = self.art_generation;
                    body = body.push(
                        self.art
                            .view(palette, key_available)
                            .map(move |event| Event::Art(art_generation, event)),
                    );
                }
                let mut next = row![
                    accent_base(tr!("flow-heroic-next-review"), palette.primary)
                        .on_press_maybe((!self.waiting()).then_some(Event::Plan))
                ]
                .spacing(12)
                .align_y(Center);
                if self.status_by_action() {
                    next = next.push(self.working(palette));
                }
                actions = Some(next.wrap().vertical_spacing(8).into());
            }
            Step::Review => {
                if let Some(review) = &self.review {
                    match review {
                        Review::Single {
                            game,
                            missing_build,
                            runner_line,
                        } => {
                            body = body.push(text(format!("{} -> {}", game.title(), game.name())));
                            match game.as_ref() {
                                Game::Windows(plan) => {
                                    body = body.push(runner_line.as_deref().map(text));
                                    body = body.push(text(tr!(
                                        "flow-heroic-review-executable",
                                        path = plan.resolved().exe.display().to_string()
                                    )));
                                    body = body.push(text(tr!(
                                        "flow-heroic-review-arguments",
                                        arguments = plan.resolved().args.join(" ")
                                    )));
                                    if let Some(cwd) = &plan.resolved().cwd {
                                        body = body.push(text(tr!(
                                            "flow-heroic-review-cwd",
                                            path = cwd.display().to_string()
                                        )));
                                    }
                                    body = body.push(text(desktop_line(plan.desktop().enabled)));
                                    body = body.push(text(tr!(
                                        "flow-heroic-review-prefix",
                                        from = plan.inspection().source_root.display().to_string(),
                                        to = plan.destination().display().to_string()
                                    )));
                                    body = body.push(text(if plan.is_adopt() {
                                        tr!("flow-heroic-review-in-place")
                                    } else {
                                        tr!("flow-heroic-review-copy-prefix")
                                    }));
                                    // Only what stops the import; the rest reads like
                                    // debug output here.
                                    for finding in plan.findings().iter().filter(|finding| {
                                        matches!(
                                            finding.resolution,
                                            Resolution::Blocking | Resolution::NeedsInput(_)
                                        )
                                    }) {
                                        body = body.push(
                                            text(language::message(&finding.issue.message).whole())
                                                .size(13)
                                                .color(palette.warning),
                                        );
                                    }
                                    if let Some(note) =
                                        shared_prefix_note(plan.is_adopt(), plan.shared_prefix())
                                    {
                                        body =
                                            body.push(text(note).size(13).color(palette.warning));
                                    }
                                }
                                Game::Native(plan) => {
                                    body = body.push(text(tr!(
                                        "flow-heroic-review-native-executable",
                                        path = plan.resolved().exe.display().to_string()
                                    )));
                                    body = body.push(text(tr!(
                                        "flow-heroic-review-arguments",
                                        arguments = plan.resolved().args.join(" ")
                                    )));
                                    if let Some(cwd) = plan.working_directory() {
                                        body = body.push(text(tr!(
                                            "flow-heroic-review-cwd",
                                            path = cwd.display().to_string()
                                        )));
                                    }
                                    body = body.push(text(desktop_line(plan.desktop().enabled)));
                                }
                            }
                            let settings = match game.as_ref() {
                                Game::Windows(plan) => plan.settings(),
                                Game::Native(plan) => plan.settings(),
                            };
                            let hook_review = match game.as_ref() {
                                Game::Windows(plan) => &plan.heroic().settings_review,
                                Game::Native(plan) => &plan.heroic().settings_review,
                            };
                            for (hook, path) in hook_paths(hook_review) {
                                body = body.push(text(hook.line(&path)));
                            }
                            body = body.push(text(tr!(
                                "flow-heroic-review-toggles",
                                gamemode = toggle_label(settings.gamemode),
                                mangohud = toggle_label(settings.mangohud)
                            )));
                            if matches!(game.as_ref(), Game::Windows(_)) {
                                body = body.push(text(tr!(
                                    "flow-heroic-review-wayland",
                                    state = toggle_label(settings.wayland)
                                )));
                            }
                            body = body.push(text(tr!(
                                "flow-heroic-review-gamescope",
                                state = match &settings.gamescope {
                                    None => tr!("flow-heroic-global-default"),
                                    Some(GamescopeSetting::Off) => tr!("flow-heroic-off"),
                                    Some(GamescopeSetting::On(scope)) => tr!(
                                        "flow-heroic-gamescope-on",
                                        arguments = quote_args(&scope.args(false))
                                    ),
                                }
                            )));
                            for (key, value) in settings.env {
                                body = body.push(text(tr!(
                                    "flow-heroic-review-environment",
                                    entry = format!("{key}={value}")
                                )));
                            }
                            for warning in review_warnings(&game.warnings()) {
                                body = body.push(text(warning).size(13).color(palette.warning));
                            }
                            if let Some((component, version)) = missing_build {
                                body = body.push(
                                    secondary_button(
                                        tr!("flows-download-build", name = component.label()),
                                        palette,
                                    )
                                    .on_press(Event::DownloadBuild(*component, version.clone())),
                                );
                            }
                        }
                        Review::Batch(library) => {
                            body = body.push(text(tr!(
                                "flow-heroic-batch-summary",
                                ready = library.ready_count(),
                                already = library.already().len()
                            )));
                            for name in library.already() {
                                body = body.push(
                                    text(tr!("flow-heroic-batch-already", name = name.as_str()))
                                        .size(13)
                                        .color(palette.muted),
                                );
                            }
                            for entry in library.entries() {
                                let line = match entry {
                                    Entry::Ready(game) => tr!(
                                        "flow-heroic-batch-ready",
                                        title = game.title(),
                                        name = game.name(),
                                        how = if matches!(game, Game::Native(_)) {
                                            tr!("flow-heroic-how-native")
                                        } else if self.draft.adopt {
                                            tr!("flow-heroic-how-in-place")
                                        } else {
                                            tr!("flow-heroic-how-copy")
                                        }
                                    ),
                                    Entry::Pending(game) => language::message(game.reason())
                                        .within(|reason| {
                                            tr!(
                                                "flow-heroic-batch-waiting",
                                                title = game.plan().heroic().title.as_str(),
                                                reason = reason
                                            )
                                        }),
                                    Entry::Skipped(game) => tr!(
                                        "flow-heroic-batch-skipped",
                                        title = game.title.as_str(),
                                        reason = skip_reason(&game.reason)
                                    ),
                                };
                                body = body.push(text(line).size(13));
                                if let Entry::Ready(game) = entry {
                                    let hook_review = match game {
                                        Game::Windows(plan) => &plan.heroic().settings_review,
                                        Game::Native(plan) => &plan.heroic().settings_review,
                                    };
                                    if let Some(marker) = hook_marker(hook_review) {
                                        body = body.push(
                                            text(format!("  {marker}"))
                                                .size(12)
                                                .color(palette.muted),
                                        );
                                    }
                                    for warning in review_warnings(&game.warnings()) {
                                        body = body.push(
                                            text(format!("  {warning}"))
                                                .size(12)
                                                .color(palette.warning),
                                        );
                                    }
                                    if let Game::Windows(plan) = game
                                        && let Some(note) = shared_prefix_note(
                                            plan.is_adopt(),
                                            plan.shared_prefix(),
                                        )
                                    {
                                        body = body.push(
                                            text(format!("  {note}"))
                                                .size(12)
                                                .color(palette.warning),
                                        );
                                    }
                                }
                            }
                            for offer in library.pending_builds() {
                                let version =
                                    offer.versions.iter().find_map(|version| version.clone());
                                body = body.push(
                                    secondary_button(
                                        tr!(
                                            "flow-heroic-download-for-games",
                                            name = offer.component.label(),
                                            count = offer.games
                                        ),
                                        palette,
                                    )
                                    .on_press(Event::DownloadBuild(offer.component, version)),
                                );
                            }
                        }
                    }
                    let can_import = match review {
                        Review::Single { missing_build, .. } => missing_build.is_none(),
                        Review::Batch(library) => {
                            library.ready_count() > 0 || !library.backfills().is_empty()
                        }
                    };
                    let mut import = row![
                        accent_base(tr!("flow-heroic-import"), palette.primary).on_press_maybe(
                            (can_import && !self.waiting()).then_some(Event::Import)
                        )
                    ]
                    .spacing(12)
                    .align_y(Center);
                    if self.status_by_action() {
                        import = import.push(self.working(palette));
                    }
                    actions = Some(import.wrap().vertical_spacing(8).into());
                }
            }
            Step::Working => {
                for (name, result) in &self.results {
                    let line = match result {
                        Ok(notes) if notes.is_empty() => {
                            tr!("flow-heroic-imported", name = name.as_str())
                        }
                        Ok(_) => tr!("flow-heroic-imported-notes", name = name.as_str()),
                        Err(error) => error.within(|error| {
                            tr!("flow-import-failed", what = name.as_str(), reason = error)
                        }),
                    };
                    body = body.push(text(line).size(13));
                }
                if self.registered.is_some() && self.error.is_some() && self.token.is_none() {
                    actions = Some(
                        row![]
                            .push((!self.art_changed).then(|| {
                                secondary_button(tr!("flows-retry-artwork"), palette)
                                    .on_press(Event::RetryArt)
                            }))
                            .push(
                                secondary_button(tr!("flows-skip-artwork"), palette)
                                    .on_press(Event::SkipArt),
                            )
                            .spacing(12)
                            .wrap()
                            .vertical_spacing(8)
                            .into(),
                    );
                } else if let Some(token) = &self.token {
                    actions = Some(
                        frame::cancel_button(token, Event::Cancel, Event::Force, palette).into(),
                    );
                }
            }
            Step::Finished => {
                for (name, result) in &self.results {
                    body = body.push(
                        text(match result {
                            Ok(_) => tr!("flow-heroic-imported", name = name.as_str()),
                            Err(error) => error.within(|error| {
                                tr!("flow-import-failed", what = name.as_str(), reason = error)
                            }),
                        })
                        .size(13),
                    );
                    if let Ok(notes) = result {
                        for note in notes {
                            body = body.push(
                                text(format!("  {}", note.whole()))
                                    .size(12)
                                    .color(palette.warning),
                            );
                        }
                    }
                }
                let mut done = row![].spacing(12).align_y(Center);
                if self.registered.is_some() {
                    done = done.push(
                        secondary_button(tr!("flows-open-settings"), palette)
                            .on_press(Event::OpenSettings),
                    );
                }
                done = done.push(
                    secondary_button(tr!("flows-back-to-library"), palette)
                        .on_press(Event::BackToLibrary),
                );
                actions = Some(done.wrap().vertical_spacing(8).into());
            }
        }
        let back = secondary_button(tr!("flows-back"), palette)
            .on_press_maybe((!self.busy() && self.step != Step::Finished).then_some(Event::Back));
        let scrolling: Element<'_, Event> = match (&self.listing, self.step) {
            // The title and notes scroll with the grid, above fixed controls, so
            // a short dialog still shows games. Keyboard focus scrolls the
            // grid to a known row.
            (Some(listing), Step::Games) => self.grid(listing, palette, width, body.into()),
            _ => scroll_body(body, Some(BODY_ID), palette),
        };
        let content: Element<'_, Event> = match actions {
            Some(actions) => column![scrolling]
                .push(actions)
                .spacing(14)
                .height(Fill)
                .into(),
            None => scrolling,
        };
        // The prompt shares Back's slot ahead of the content, so showing it never
        // shifts the content's place in the widget tree (iced matches a column's
        // children by position) and its scroll offset and focus survive.
        let mut top = column![].spacing(12);
        if self.leave_prompt {
            top = top.push(
                column![
                    text(tr!("flow-heroic-discard-title")),
                    row![
                        secondary_button(tr!("flows-keep-editing"), palette)
                            .on_press(Event::KeepEditing),
                        secondary_button(tr!("flows-discard"), palette).on_press(Event::Discard)
                    ]
                    .spacing(12),
                ]
                .spacing(12),
            );
        }
        let page = column![top.push(row![back].align_y(Center)), content]
            .spacing(12)
            .max_width(PAGE_MAX_WIDTH)
            .height(Fill);
        page_frame(page)
    }
}

fn field<'a>(
    label: String,
    value: &'a str,
    on_input: impl Fn(String) -> Event + 'a,
) -> Element<'a, Event> {
    column![
        text(label.clone()).size(13),
        text_input(&label, value).on_input(on_input).padding(8)
    ]
    .spacing(4)
    .into()
}

fn launch_settings(draft: &Draft, windows: bool, palette: Palette) -> Element<'_, Event> {
    let mut body = column![text(tr!("flow-heroic-launch-settings")).size(19)].spacing(9);
    body = body.push(text(tr!("flow-heroic-environment-variables")).size(13));
    body = body.push(
        Chips {
            id: "heroic-environment".to_owned(),
            items: &draft.environment,
            input: &draft.environment_input,
            placeholder: "KEY=VALUE".into(),
            error: None,
            on_input: Box::new(Event::EnvironmentInput),
            on_add: Event::EnvironmentAdd,
            on_remove: Box::new(Event::EnvironmentRemove),
            keyed: |message, _| message,
            enabled: true,
        }
        .view(palette),
    );
    body = body.push(
        secondary_button(tr!("flow-heroic-clear-environment"), palette)
            .on_press(Event::EnvironmentClear),
    );
    body = body.push(
        checkbox(draft.gamemode)
            .label(tr!("flow-heroic-gamemode"))
            .on_toggle(Event::Gamemode),
    );
    body = body.push(
        checkbox(draft.mangohud)
            .label(tr!("flow-heroic-mangohud"))
            .on_toggle(Event::Mangohud),
    );
    if windows {
        body = body.push(
            checkbox(draft.wayland)
                .label(tr!("flow-heroic-wine-wayland"))
                .on_toggle(Event::Wayland),
        );
        body = body.push(
            checkbox(draft.hdr)
                .label(tr!("flow-heroic-hdr"))
                .on_toggle(Event::Hdr),
        );
    }
    let scope_on = matches!(draft.gamescope.setting, Some(GamescopeSetting::On(_)));
    body = body.push(
        checkbox(scope_on)
            .label(tr!("flow-heroic-gamescope"))
            .on_toggle(Event::GamescopeEnabled),
    );
    if scope_on {
        let scope = draft.gamescope.scope();
        for (index, number) in draft.gamescope.numbers.iter().enumerate() {
            body = body.push(field(scope_number_label(index), number, move |value| {
                Event::GamescopeNumber(index, value)
            }));
        }
        for (index, (label, selected, choices)) in [
            (
                tr!("flow-heroic-filter"),
                scope.filter.map(Filter::as_str),
                Filter::ALL
                    .iter()
                    .map(|value| value.as_str())
                    .collect::<Vec<_>>(),
            ),
            (
                tr!("flow-heroic-scaler"),
                scope.scaler.map(Scaler::as_str),
                Scaler::ALL
                    .iter()
                    .map(|value| value.as_str())
                    .collect::<Vec<_>>(),
            ),
            (
                tr!("flow-heroic-window"),
                scope.window.map(Window::as_str),
                Window::ALL
                    .iter()
                    .map(|value| value.as_str())
                    .collect::<Vec<_>>(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut options = vec![ScopePick::Default];
            options.extend(choices.into_iter().map(ScopePick::Token));
            body = body.push(text(label).size(13));
            body = body.push(
                pick_list(
                    options,
                    Some(selected.map_or(ScopePick::Default, ScopePick::Token)),
                    move |value| Event::GamescopeChoice(index, value),
                )
                .wineo_style(palette),
            );
        }
        body = body.push(
            checkbox(scope.grab_cursor)
                .label(tr!("flow-heroic-grab-cursor"))
                .on_toggle(Event::GamescopeGrab),
        );
        body = body.push(text(tr!("flow-heroic-extra-arguments")).size(13));
        body = body.push(
            Chips {
                id: "heroic-gamescope-args".to_owned(),
                items: &draft.gamescope.args,
                input: &draft.gamescope.args_input,
                placeholder: tr!("flow-heroic-one-argument").into(),
                error: None,
                on_input: Box::new(Event::GamescopeArgInput),
                on_add: Event::GamescopeArgAdd,
                on_remove: Box::new(Event::GamescopeArgRemove),
                keyed: |message, _| message,
                enabled: true,
            }
            .view(palette),
        );
    }
    body.into()
}

fn toggle_label(value: Option<bool>) -> String {
    match value {
        Some(true) => tr!("flow-heroic-on"),
        Some(false) => tr!("flow-heroic-off"),
        None => tr!("flow-heroic-global-default"),
    }
}

/// The review's desktop entry line, saying whether one will be made.
fn desktop_line(enabled: bool) -> String {
    if enabled {
        tr!("flow-heroic-review-desktop-yes")
    } else {
        tr!("flow-heroic-review-desktop-no")
    }
}

/// Why a batch left a game out, as the end of "Skipped Title: ...".
pub(super) fn skip_reason(reason: &SkipReason) -> String {
    match reason {
        SkipReason::LauncherArgs => tr!("flow-heroic-skip-arguments"),
        SkipReason::NeedsRunner { proton: true } => tr!("flow-heroic-skip-proton"),
        SkipReason::NeedsRunner { proton: false } => tr!("flow-heroic-skip-wine"),
        SkipReason::NameTaken(name) => tr!("flow-heroic-skip-taken", name = name.as_str()),
        SkipReason::Blocked(message)
        | SkipReason::Unreadable(message)
        | SkipReason::Unavailable(message) => language::message(message).whole(),
    }
}

/// Only matters when the prefix is used in place, since then the other games
/// keep changing it; a copy is wineo's own.
pub(super) fn shared_prefix_note(adopt: bool, shared: &[HeroicSharedPrefix]) -> Option<String> {
    if !adopt || shared.is_empty() {
        return None;
    }
    let titles: Vec<&str> = shared.iter().map(|game| game.title.as_str()).collect();
    Some(tr!(
        "flow-heroic-shares-prefix",
        titles = titles.join(&tr!("pages-separator"))
    ))
}

/// How a Heroic config was found, as the Sources page names it.
fn origin_label(origin: HeroicOrigin) -> String {
    match origin {
        HeroicOrigin::Native => tr!("flow-heroic-origin-native"),
        HeroicOrigin::Flatpak => tr!("flow-heroic-origin-flatpak"),
        HeroicOrigin::Explicit => tr!("flow-heroic-origin-folder"),
    }
}

pub(super) fn hook_marker(review: &SettingsReview) -> Option<String> {
    (!review.hooks().is_empty()).then(|| tr!("flow-heroic-runs-scripts"))
}
