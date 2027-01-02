use crate::ui::text_input;
use iced::widget::{
    Column, Space, button, column, container, opaque, row, scrollable, stack, text,
};
use iced::{Center, Color, Element, Fill, Length, border};

use wineo_core::art::Kind;
use wineo_core::capabilities::{Capabilities, Feature};
use wineo_core::components::Component;
use wineo_core::config::{self, Arch};
use wineo_core::key_store::KeySource;
use wineo_core::library::{CloseWindow, Desktop, OnStart, OnStop, PadAction, PadType};

use super::choice::{Menu, choice};
use super::form::{
    self, Build, Choice, Field, GamescopeFields, Hook, HookText, List, Source, Switch,
};
use super::global;
use super::key_settings::KeyStatus;
use super::load::Scan;
use super::press::{self, Press};
use super::switch::switch;
use super::{Editor, Event, Page, TargetEdit, View, tabs};
use crate::chips::{Chips, input_style};
use crate::fold_row::fold_row;
use crate::language::{self, Saying, tr};
use crate::panel::error_box;
use crate::theme::Palette;
use crate::ui::{
    ScrollStyle, secondary_button, section as grouped_section, section_heading, tab_field,
};
use crate::{Message, WHEEL_STEP_SCALE, wheel};
use wineo_core::paths::Paths;

const LABEL_WIDTH: f32 = 180.0;
const SWITCH_WIDTH: f32 = 64.0;
const SOURCE_WIDTH: f32 = 80.0;
/// A text field's padding, above and below, then left and right.
const FIELD_PADDING: [u16; 2] = [6, 10];
pub(super) const CONTROL_WIDTH: f32 = 260.0;
const PAGE_WIDTH: f32 = 760.0;
pub(super) const SCROLL_ID: &str = "settings-scroll";
pub(super) const BACK_ID: &str = "settings-back";
pub(super) const REVERT_ID: &str = "settings-revert";
pub(super) const SAVE_ID: &str = "settings-save";
pub(super) const RELOAD_ID: &str = "settings-reload";
const NEW_ENV_ID: &str = "settings-env-new-name";
const ADD_TARGET_ID: &str = "settings-add-target";
const ADD_NAME_ID: &str = "settings-add-name";
const STEAM_KEY_ID: &str = "settings-steam-key";
const STEAMGRIDDB_KEY_ID: &str = "settings-steamgriddb-key";
pub(super) const CHECKUP_ID: &str = "settings-open-checkup";
const ADVANCED_CHECKUP_ID: &str = "settings-advanced-checkup";
pub(super) const SHOW_ADVANCED_ID: &str = "settings-show-advanced";
pub(super) const ADVANCED_SWITCH_ID: &str = "settings-advanced-settings";
pub(super) const PREFIX_ID: &str = "settings-prefix";
const GAME_ID_ID: &str = "settings-game-id";
const STORE_ID: &str = "settings-store";
pub(super) const RUNNER_ID: &str = "settings-runner";
pub(super) const LOOKUP_SWITCH_ID: &str = "settings-lookup";
const DEFAULT_RUNNER_ID: &str = "settings-default-runner";
pub(super) const DEFAULT_ARCH_ID: &str = "settings-default-arch";
const CLOSE_ID: &str = "settings-closing-window";
const ON_START_ID: &str = "settings-when-starts";
const ON_STOP_ID: &str = "settings-when-stops";
pub(super) const PAD_TYPE_ID: &str = "settings-pad-type";
pub(super) fn advanced_switch_label() -> String {
    tr!("settings-advanced-switch")
}
pub(super) fn advanced_note() -> String {
    tr!("settings-advanced-note")
}

fn send(event: Event) -> Message {
    Message::Settings(event)
}

// Shown in the config's own `~/...` form, which is also what the field accepts.
fn root_placeholder(field: global::Field, paths: &Paths) -> String {
    let root = field.default_root(paths);
    paths
        .contract(&root)
        .unwrap_or_else(|_| root.display().to_string())
}

impl Page {
    pub(crate) fn view(&self, paths: &Paths, palette: Palette) -> Element<'_, Message> {
        // Global settings is a sidebar section, so the sidebar is its way out.
        let back = (!self.is_global()).then(|| {
            press::secondary(
                BACK_ID,
                tr!("pages-back"),
                !self.saving,
                Press::then(send(Event::Back), None),
                palette,
            )
        });
        let title = if self.is_global() {
            tr!("settings-global-title")
        } else {
            tr!("settings-environment-title", name = self.name.as_str())
        };
        let title = row![
            back,
            text(title)
                .size(22)
                .font(crate::fonts::semibold())
                .color(palette.foreground),
        ]
        .spacing(16)
        .align_y(Center);
        // The tabs sit on the divider below, so the header leaves no room
        // under them.
        let header = if self.global && matches!(self.view, View::Global(_)) {
            container(
                column![
                    title,
                    tabs::bar_of(&self.shown_tabs(), self.tab, !self.leave_prompt, palette)
                ]
                .spacing(4),
            )
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 0.0,
                left: 16.0,
            })
        } else {
            container(title).padding([8, 16])
        }
        .width(Fill);
        let body: Element<'_, Message> = match &self.view {
            View::Loading => text(tr!("pages-loading")).color(palette.muted).into(),
            View::Error(error) => {
                let mut content = column![error_box(error, palette)].spacing(12);
                if self.has_file() {
                    content = content.push(press::secondary(
                        "settings-open-config",
                        tr!("settings-open-config"),
                        true,
                        send(Event::OpenConfig),
                        palette,
                    ));
                }
                if let Some(error) = &self.error {
                    content = content.push(text(error).size(13).color(palette.danger));
                }
                content.into()
            }
            View::Form(editor) => editor_view(&self.name, editor, self, palette),
            View::Global(editor) => {
                global_view(self.tab, editor, self, paths, self.locked(), palette)
            }
        };
        let scroll = scrollable(
            container(container(body).max_width(PAGE_WIDTH).width(Fill))
                .padding(24)
                .center_x(Fill),
        )
        .wineo_style(palette)
        .id(iced::widget::Id::new(SCROLL_ID))
        .on_scroll({
            let tab = self.tab;
            move |viewport| send(Event::Scrolled(tab, viewport.absolute_offset().y))
        })
        .width(Fill)
        .height(Fill);
        let mut page = column![
            header,
            divider(palette),
            wheel::scale(scroll, WHEEL_STEP_SCALE)
        ];
        if matches!(self.view, View::Form(_) | View::Global(_)) {
            page = page.push(divider(palette)).push(self.save_bar(palette));
        }
        let tabs = if matches!(self.view, View::Global(_)) && !self.leave_prompt {
            self.shown_tabs()
        } else {
            Vec::new()
        };
        let base = container(tabs::with_page(page.into(), &tabs, self.tab))
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style::default().background(palette.background));
        // Always a stack, so the prompt coming or going keeps the page's
        // widget state, like its scroll offset.
        let prompt: Element<'_, Message> = if self.leave_prompt {
            leave_prompt(palette)
        } else {
            Space::new().into()
        };
        stack![base, prompt].into()
    }
    fn save_bar(&self, palette: Palette) -> Element<'_, Message> {
        let mut bar: Vec<Element<'_, Message>> = Vec::new();
        if let Some(warning) = self.global_warning() {
            bar.push(text(warning).size(13).color(palette.warning).into());
        }
        for note in &self.notes {
            bar.push(text(note).size(13).color(palette.muted).into());
        }
        if let Some(error) = &self.error {
            bar.push(refusal(error, self.error_checkup, CHECKUP_ID, palette));
        }
        if let Some(problem) = self.problem().filter(|_| self.is_dirty()) {
            bar.push(text(problem).size(13).color(palette.danger).into());
        }
        let changes = self.changes();
        let status = if self.changed_on_disk {
            changed_status(self.changed_file)
        } else {
            tr!("settings-changes", count = changes)
        };
        let mut actions = row![text(status).size(14).color(if self.changed_on_disk {
            palette.warning
        } else {
            palette.muted
        })]
        .spacing(8)
        .align_y(Center);
        actions = actions.push(Space::new().width(Fill));
        if self.saving {
            actions = actions.push(crate::spinner::spinner(palette, 16.0));
            actions = actions.push(text(tr!("pages-saving")).size(14).color(palette.muted));
        }
        let revert_enabled = !self.locked() && (self.is_dirty() || self.changed_on_disk);
        actions = actions.push(press::secondary(
            REVERT_ID,
            tr!("pages-revert"),
            revert_enabled,
            Press::then(send(Event::Revert), None),
            palette,
        ));
        actions = actions.push(if self.changed_on_disk {
            press::accent(
                RELOAD_ID,
                tr!("pages-reload"),
                palette.primary,
                self.can_reload(),
                send(Event::Reload),
            )
        } else {
            press::accent(
                SAVE_ID,
                tr!("pages-save"),
                palette.primary,
                self.can_save(),
                Press::then(send(Event::Save), None),
            )
        });
        let gap = if bar.is_empty() { 0.0 } else { 6.0 };
        // One child however many lines there are, so the buttons keep their
        // focus as they come and go.
        let lines = container(stacked(bar, 6.0)).padding(iced::Padding::ZERO.bottom(gap));
        container(column![lines, actions])
            .padding([12, 16])
            .width(Fill)
            .style(move |_| {
                container::Style::default()
                    .background(palette.surface)
                    .border(border::rounded(0).width(1).color(palette.border))
            })
            .into()
    }
}

/// An error, with Open Checkup beside it when Checkup can repair what
/// caused it.
fn refusal<'a>(
    error: &'a Saying,
    checkup: bool,
    id: &'static str,
    palette: Palette,
) -> Element<'a, Message> {
    let error = text(error).size(13).color(palette.danger);
    if !checkup {
        return error.into();
    }
    let checkup = crate::sidebar::Section::Checkup;
    let open = Message::Section(checkup);
    crate::ends::ends(
        error.width(Fill),
        crate::focus_button::control(
            secondary_button(tr!("pages-open-checkup"), palette)
                .on_press(Message::SectionClicked(checkup))
                .into(),
            true,
            id,
            open,
        ),
        12.0,
        crate::ends::MIN_LEFT,
    )
}

/// Why Show advanced settings won't be remembered, under the switch or the
/// environment page's Advanced heading.
fn advanced_refusal<'a>(page: &'a Page, palette: Palette) -> Option<Element<'a, Message>> {
    page.advanced_error
        .as_ref()
        .map(|error| refusal(&error.text, error.checkup, ADVANCED_CHECKUP_ID, palette))
}

/// Pending with the maintainer: the status names `library.toml` or a theme
/// file when one of those changed under the Appearance tab's edits.
fn changed_status(file: super::ChangedFile) -> String {
    match file {
        super::ChangedFile::Config => tr!("settings-changed-config"),
        super::ChangedFile::Library => tr!("settings-changed-library"),
        super::ChangedFile::Theme => tr!("settings-changed-theme"),
    }
}

fn editor_view<'a>(
    name: &'a str,
    editor: &'a Editor,
    page: &'a Page,
    palette: Palette,
) -> Element<'a, Message> {
    let (locked, resolving) = (page.locked(), page.resolving());
    let info = &editor.info;
    let draft = &editor.form.draft;
    if let Some(proxied) = &draft.proxied {
        return proxied_editor_view(editor, proxied, page.capabilities, locked, palette);
    }
    let mut sections = column![].spacing(24).width(Fill);
    sections = sections.push(section(
        tr!("settings-section-card"),
        setting_row(
            tr!("settings-title"),
            text_field(
                &shown_title(name, draft),
                draft.title.as_deref().unwrap_or_default(),
                locked,
                |title| send(Event::Title(title)),
                palette,
            ),
            None,
            palette,
        ),
        palette,
    ));
    if let Some(number) = page.number.view(locked || page.leave_prompt, palette) {
        sections = sections.push(number);
    }
    if !info.native {
        let runner = super::runner_picker::picker(
            RUNNER_ID,
            page.menu.as_ref(),
            &info.runners,
            draft.runner.as_deref().unwrap_or_default(),
            page.capabilities,
            locked,
            palette,
            Event::RunnerPicked,
        );
        let proton = info.current.as_ref().is_some_and(|current| current.proton);
        let arch = if proton { "win64" } else { info.arch.as_str() };
        let mut rows = column![
            setting_row(tr!("settings-runner"), runner, None, palette),
            setting_row(
                tr!("settings-arch"),
                text(arch).color(palette.foreground).into(),
                Some(
                    text(tr!("settings-arch-note"))
                        .size(13)
                        .color(palette.muted)
                        .into()
                ),
                palette,
            ),
        ]
        .spacing(12);
        if let Some(refusal) = &editor.refusal {
            rows = rows.push(text(refusal).size(13).color(palette.danger));
        }
        sections = sections.push(section(tr!("settings-runner"), rows.into(), palette));
    }
    let mut launch = column![].spacing(12);
    let switches: &[Switch] = if info.native {
        &[Switch::Gamemode, Switch::Mangohud]
    } else {
        &[Switch::Gamemode, Switch::Mangohud, Switch::Wayland]
    };
    let caps = page.capabilities;
    for switch in switches.iter().filter(|switch| caps.has(switch.feature())) {
        let (on, source) = form::switch_state(draft.switch(*switch), info.inherited.get(*switch));
        launch = launch.push(switch_row(
            format!("settings-{}", switch.key()),
            switch.label(),
            on,
            Some(source),
            move |on| send(Event::Switch(*switch, on)),
            (source == Source::Here).then(|| send(Event::Reset(*switch))),
            locked,
            palette,
        ));
    }
    // There's no global gamescope to fall back to, so this is a plain switch.
    let gamescope = caps.has(Feature::Gamescope);
    if gamescope {
        launch = launch.push(switch_row(
            "settings-gamescope",
            tr!("settings-gamescope"),
            draft.gamescope,
            None,
            |on| send(Event::Gamescope(on)),
            None,
            locked,
            palette,
        ));
    }
    if gamescope && draft.gamescope {
        let fields = gamescope_fields(
            "settings",
            page.menu.as_ref(),
            &draft.fields,
            &editor.args_input,
            locked,
            palette,
            |edit| match edit {
                FieldEdit::Text(field, value) => Event::FieldText(field, value),
                FieldEdit::Choice(field, choice) => Event::FieldChoice(field, choice),
                FieldEdit::GrabCursor(on) => Event::GrabCursor(on),
                FieldEdit::ArgsInput(value) => Event::ArgsInput(value),
                FieldEdit::ArgsAdd => Event::ArgsAdd,
                FieldEdit::ArgsRemove(index) => Event::ArgsRemove(index),
            },
        );
        launch = launch.push(indented(fields));
    }
    if gamescope || switches.iter().any(|switch| caps.has(switch.feature())) {
        sections = sections.push(section(
            tr!("settings-section-launch"),
            launch.into(),
            palette,
        ));
    }
    if let Some(values) = editor.emulator_section() {
        sections = sections.push(section(
            super::emulator::title(values),
            super::emulator::view(editor, values, page.menu.as_ref(), locked, palette),
            palette,
        ));
    }
    if !info.native && caps.has(Feature::Components) {
        sections = sections.push(section(
            tr!("settings-section-components"),
            components(name, editor, page.menu.as_ref(), locked, palette),
            palette,
        ));
    }
    if !info.native && caps.has(Feature::Winetricks) {
        sections = sections.push(section(
            tr!("settings-section-winetricks"),
            list_chips(editor, List::Winetricks, locked, palette),
            palette,
        ));
    }
    sections = sections.push(section(
        tr!("settings-section-tags"),
        list_chips(editor, List::Tags, locked, palette),
        palette,
    ));
    sections = sections.push(section(
        tr!("settings-section-env"),
        env_rows(
            &draft.env,
            &editor.new_env,
            draft.env_problems(),
            draft.new_env_problem(&editor.new_env.key, &editor.new_env.value),
            locked,
            palette,
        ),
        palette,
    ));
    sections = sections.push(section(
        tr!("settings-section-hooks"),
        hooks(editor, locked, palette),
        palette,
    ));
    sections = sections.push(section(
        tr!("settings-section-targets"),
        targets(name, editor, page, locked, resolving, palette),
        palette,
    ));
    if page.advanced_settings {
        let mut advanced_rows = column![].spacing(12);
        if let Some(error) = advanced_refusal(page, palette) {
            advanced_rows = advanced_rows.push(error);
        }
        advanced_rows = advanced_rows.push(advanced(editor, locked, palette));
        sections = sections.push(section(
            tr!("settings-section-advanced"),
            advanced_rows.into(),
            palette,
        ));
    } else if !info.native {
        // A native section has nothing to edit, so it only hides.
        let show = send(Event::ShowAdvanced);
        // Like the global switch, it waits while the leave prompt covers
        // the page.
        let enabled = !page.leave_prompt;
        sections = sections.push(crate::focus_button::control(
            secondary_button(advanced_switch_label(), palette)
                .on_press_maybe(enabled.then(|| show.clone()))
                .into(),
            enabled,
            SHOW_ADVANCED_ID,
            show,
        ));
    }
    sections.into()
}

/// What the card shows without a title of its own: the default target's
/// desktop-entry name, or the environment name.
fn shown_title(name: &str, draft: &form::Values) -> String {
    draft
        .default_target
        .as_ref()
        .and_then(|target| draft.targets.get(target))
        .filter(|target| target.desktop && !target.name.is_empty())
        .map_or(name, |target| target.name.as_str())
        .to_owned()
}

fn proxied_editor_view<'a>(
    editor: &'a Editor,
    proxied: &'a form::ProxiedValues,
    caps: Capabilities,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    // The card shows Steam's own name, so the key is only the import's
    // fallback and isn't edited here.
    let not_set = tr!("settings-not-set");
    let title = editor.form.draft.title.as_deref().unwrap_or(&not_set);
    let game = column![
        setting_row(
            tr!("settings-title"),
            locked_choice(title, palette),
            Some(
                text(tr!("settings-title-note"))
                    .size(13)
                    .color(palette.muted)
                    .into()
            ),
            palette,
        ),
        caps.has(Feature::DesktopEntries).then(|| switch_row(
            "settings-desktop",
            tr!("settings-desktop-entry"),
            proxied.desktop,
            None,
            |on| send(Event::ProxiedDesktop(on)),
            None,
            locked,
            palette,
        )),
    ]
    .spacing(12);
    column![
        section(tr!("settings-section-game"), game.into(), palette),
        section(
            tr!("settings-section-tags"),
            list_chips(editor, List::Tags, locked, palette),
            palette
        ),
        section(
            tr!("settings-section-hooks"),
            hooks(editor, locked, palette),
            palette
        ),
    ]
    .spacing(24)
    .width(Fill)
    .into()
}

pub(super) fn auto_import_note() -> String {
    tr!("settings-auto-import-note")
}

/// One tab of the global page, ending with the version.
pub(super) fn global_view<'a>(
    tab: tabs::Tab,
    editor: &'a global::Editor,
    page: &'a Page,
    paths: &Paths,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let content = match tab {
        tabs::Tab::General => general_tab(editor, page, paths, locked, palette),
        tabs::Tab::Appearance => super::appearance::tab(
            &editor.appearance,
            page.menu.as_ref(),
            locked,
            palette,
            page.system_mode,
        ),
        // The tab names it, so the rows' surface starts the tab without a
        // heading, as Appearance's first row does.
        tabs::Tab::Controller => grouped_section(
            controller_rows(&editor.form.draft.input, page, locked, palette),
            palette,
        )
        .into(),
        tabs::Tab::Stores => stores_tab(editor, page, paths, locked, palette),
        tabs::Tab::Advanced => advanced_tab(editor, page, paths, locked, palette),
    };
    column![
        content,
        // The same string as `wineo --version`, so a problem report can name
        // the exact build.
        text(version_line()).size(12).color(palette.muted),
    ]
    .spacing(24)
    .width(Fill)
    .into()
}

fn general_tab<'a>(
    editor: &'a global::Editor,
    page: &'a Page,
    paths: &Paths,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let draft = &editor.form.draft;
    let caps = page.capabilities;
    let mut launch = column![].spacing(12);
    let switches: Vec<Switch> = Switch::ALL
        .into_iter()
        .filter(|key| caps.has(key.feature()))
        .collect();
    let has_launch = !switches.is_empty();
    for key in switches {
        launch = launch.push(switch_row(
            format!("settings-{}", key.key()),
            key.label(),
            draft.switch(key).unwrap_or(false),
            None,
            move |on| send(Event::GlobalSwitch(key, on)),
            None,
            locked,
            palette,
        ));
    }
    let mut art = column![].spacing(12);
    for kind in Kind::ALL {
        let label = match kind {
            Kind::Icon => tr!("art-kind-icon"),
            Kind::Grid => tr!("art-kind-grid"),
            Kind::Hero => tr!("art-kind-hero"),
            Kind::Logo => tr!("art-kind-logo"),
        };
        art = art.push(switch_row(
            format!("settings-art-{}", kind.as_str()),
            label,
            draft.art_fetch.kinds().contains(&kind),
            None,
            move |on| send(Event::GlobalArtKind(kind, on)),
            None,
            locked,
            palette,
        ));
    }
    // Only the key row, so a reveal puts the key at the top.
    art = art.push(
        container(key_row(steamgriddb_row(&page.steamgriddb, paths), palette))
            .id(iced::widget::Id::new(STEAMGRIDDB_KEY_ID)),
    );
    // macOS has no tray: the Dock keeps a hidden window instead.
    let desktop = section(
        tr!("settings-section-desktop"),
        if caps.is_macos() {
            dock_rows(draft.desktop, page.menu.as_ref(), locked, palette)
        } else {
            desktop_rows(draft.desktop, page.menu.as_ref(), locked, palette)
        },
        palette,
    );
    let launch = has_launch.then(|| {
        section(
            tr!("settings-section-launch-defaults"),
            launch.into(),
            palette,
        )
    });
    let retroarch = caps.has(Feature::Emulators).then(|| {
        section(
            tr!("settings-section-retroarch"),
            retroarch_rows(draft.retroarch_quit.unwrap_or(true), locked, palette),
            palette,
        )
    });
    column![
        desktop,
        section(
            tr!("settings-section-coverflow"),
            coverflow_rows(draft.coverflow_fullscreen, locked, palette),
            palette
        ),
        launch,
        section(tr!("settings-section-art"), art.into(), palette),
        section(
            tr!("settings-section-details"),
            lookup_rows(
                draft.details_lookup.unwrap_or_default(),
                &page.lookup,
                paths.portable_root().is_some(),
                locked,
                palette,
            ),
            palette
        ),
        retroarch,
    ]
    .spacing(24)
    .width(Fill)
    .into()
}

fn stores_tab<'a>(
    editor: &'a global::Editor,
    page: &'a Page,
    paths: &Paths,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let (steam_key, gog, epic) = (&page.steam_key, &page.gog, &page.epic);
    let portable = paths.portable_root().is_some();
    let steam = column![
        auto_import_rows(
            editor.form.draft.auto_import,
            editor.steam_found,
            portable,
            locked,
            palette,
        ),
        // Only the key row, so a reveal puts the key at the top.
        container(key_row(steam_key_row(steam_key, paths), palette))
            .id(iced::widget::Id::new(STEAM_KEY_ID)),
    ]
    .spacing(12);
    let caps = page.capabilities;
    column![
        caps.has(Feature::Steam).then(|| section(
            tr!("settings-section-steam"),
            steam.into(),
            palette
        )),
        caps.has(Feature::Gog).then(|| section(
            tr!("settings-section-gog"),
            column![
                gog_install_rows(editor, paths, locked, palette),
                gog_row(gog, locked, palette)
            ]
            .spacing(12)
            .into(),
            palette
        )),
        caps.has(Feature::Epic).then(|| section(
            tr!("settings-section-epic"),
            epic_row(epic, locked, palette),
            palette
        )),
    ]
    .spacing(24)
    .width(Fill)
    .into()
}

/// The switch first, then, with it on, the sections it shows. The switch
/// keeps its place either way, so flipping it keeps its focus.
fn advanced_tab<'a>(
    editor: &'a global::Editor,
    page: &'a Page,
    paths: &Paths,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let tab = column![grouped_section(advanced_switch(page, palette), palette)]
        .spacing(24)
        .width(Fill);
    if !page.advanced_settings {
        return tab.into();
    }
    tab.push(advanced_sections(editor, page, paths, locked, palette))
        .into()
}

/// Show advanced settings, with its note, why it can't be turned off now,
/// or why it won't be remembered.
fn advanced_switch<'a>(page: &'a Page, palette: Palette) -> Element<'a, Message> {
    let on = page.advanced_settings;
    let enabled = page.advanced_switch_enabled();
    let mut rows = column![switch_row(
        ADVANCED_SWITCH_ID,
        advanced_switch_label(),
        on,
        None,
        |on| send(Event::AdvancedSettings(on)),
        None,
        !enabled,
        palette,
    )]
    .spacing(12);
    if !on {
        rows = rows.push(text(advanced_note()).size(13).color(palette.muted));
    } else if let Some(hold) = page.advanced_hold() {
        rows = rows.push(text(hold).size(13).color(palette.muted));
    }
    if let Some(error) = advanced_refusal(page, palette) {
        rows = rows.push(error);
    }
    rows.into()
}

fn advanced_sections<'a>(
    editor: &'a global::Editor,
    page: &'a Page,
    paths: &Paths,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let caps = page.capabilities;
    let draft = &editor.form.draft;
    let runner = super::runner_picker::picker(
        DEFAULT_RUNNER_ID,
        page.menu.as_ref(),
        &editor.runners,
        &draft.runner,
        caps,
        locked,
        palette,
        Event::GlobalRunner,
    );
    let arch: Element<'a, Message> = if locked {
        locked_choice(draft.arch.as_str(), palette)
    } else {
        choice(
            page.menu.as_ref(),
            DEFAULT_ARCH_ID,
            global_arches(caps),
            Some(&draft.arch),
            Event::GlobalArch,
            palette,
        )
    };
    let mut new_env = column![
        setting_row(tr!("settings-runner"), runner, None, palette),
        setting_row(tr!("settings-arch"), arch, None, palette),
    ]
    .spacing(12);
    for field in global::Field::ROOTS
        .into_iter()
        .filter(|field| field.feature().is_none_or(|feature| caps.has(feature)))
    {
        let placeholder = root_placeholder(field, paths);
        let row = setting_row(
            field.label(),
            text_field(
                &placeholder,
                draft.field(field),
                locked,
                move |value| send(Event::GlobalField(field, value)),
                palette,
            ),
            None,
            palette,
        );
        let value = draft.field(field);
        let relative = value != editor.form.loaded.field(field)
            && !value.is_empty()
            && !std::path::Path::new(value).is_absolute()
            && !value.starts_with("~/");
        let problem = relative.then(|| {
            text(tr!("settings-path-relative"))
                .size(12)
                .color(palette.danger)
                .into()
        });
        new_env = new_env.push(with_slot(row, problem, 12.0));
    }
    let portable = paths.portable_root().is_some();
    let external = caps.has(Feature::ExternalRunners);
    if external {
        new_env = new_env.push(switch_row(
            "settings-external-runners",
            tr!("settings-external-runners"),
            draft.external_runners == Some(true),
            None,
            |on| send(Event::GlobalExternalRunners(on)),
            None,
            locked || portable,
            palette,
        ));
    }
    if portable && external {
        new_env = new_env.push(
            text(tr!("settings-portable-unused"))
                .size(13)
                .color(palette.muted),
        );
    }
    let mut runs = column![].spacing(12);
    for field in global::Field::NUMBERS {
        let placeholder = match field {
            global::Field::StopTimeout => config::DEFAULT_STOP_TIMEOUT.to_string(),
            global::Field::LogLimitMb => config::DEFAULT_LOG_LIMIT_MB.to_string(),
            _ => unreachable!("number fields"),
        };
        runs = runs.push(setting_row(
            field.label(),
            text_field(
                &placeholder,
                draft.field(field),
                locked,
                move |value| send(Event::GlobalField(field, value)),
                palette,
            ),
            None,
            palette,
        ));
    }
    column![
        section(
            tr!("settings-section-new-environments"),
            new_env.into(),
            palette
        ),
        section(tr!("settings-section-runs"), runs.into(), palette),
        section(
            tr!("settings-section-env"),
            env_rows(
                &draft.env,
                &editor.new_env,
                draft.env_problems(),
                draft.new_env_problem(&editor.new_env.key, &editor.new_env.value),
                locked,
                palette
            ),
            palette
        ),
    ]
    .spacing(24)
    .width(Fill)
    .into()
}

/// The note under the Desktop choices while the tray icon is off.
/// The architectures a new environment can default to.
pub(super) fn global_arches(caps: Capabilities) -> Vec<Arch> {
    // CrossOver has no 32-bit bottles.
    if caps.has(Feature::LinuxRunners) {
        vec![Arch::Win64, Arch::Win32]
    } else {
        vec![Arch::Win64]
    }
}

pub(super) fn needs_tray_note() -> String {
    tr!("settings-needs-tray")
}

/// Closing the window's dropdown label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CloseChoice(pub(super) CloseWindow);

impl CloseChoice {
    pub(super) const ALL: [Self; 2] = [Self(CloseWindow::Quit), Self(CloseWindow::Tray)];
}

impl std::fmt::Display for CloseChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self.0 {
            CloseWindow::Quit => tr!("settings-close-quit"),
            CloseWindow::Tray => tr!("settings-close-tray"),
        })
    }
}

/// When something starts' dropdown label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OnStartChoice(pub(super) OnStart);

impl OnStartChoice {
    pub(super) const ALL: [Self; 2] = [Self(OnStart::Keep), Self(OnStart::Hide)];
}

impl std::fmt::Display for OnStartChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self.0 {
            OnStart::Keep => tr!("settings-on-start-keep"),
            OnStart::Hide => tr!("settings-on-start-hide"),
        })
    }
}

/// When something starts' dropdown label where the Dock, not a tray, keeps
/// a hidden window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DockStartChoice(pub(super) OnStart);

impl DockStartChoice {
    pub(super) const ALL: [Self; 2] = [Self(OnStart::Keep), Self(OnStart::Hide)];
}

impl std::fmt::Display for DockStartChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self.0 {
            OnStart::Keep => tr!("settings-on-start-keep"),
            OnStart::Hide => tr!("settings-on-start-hide-dock"),
        })
    }
}

/// When everything stops' dropdown label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OnStopChoice(pub(super) OnStop);

impl OnStopChoice {
    pub(super) const ALL: [Self; 2] = [Self(OnStop::Restore), Self(OnStop::Show)];
}

impl std::fmt::Display for OnStopChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self.0 {
            OnStop::Restore => tr!("settings-on-stop-restore"),
            OnStop::Show => tr!("settings-on-stop-show"),
        })
    }
}

/// What a start does to the window and what the last stop does, where the
/// Dock keeps a hidden window, so nothing waits on a tray.
fn dock_rows<'a>(
    desktop: Desktop,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let on_start: Element<'a, Message> = if locked {
        locked_choice(&DockStartChoice(desktop.on_start).to_string(), palette)
    } else {
        choice(
            menu,
            ON_START_ID,
            DockStartChoice::ALL,
            Some(&DockStartChoice(desktop.on_start)),
            |choice| Event::GlobalOnStart(choice.0),
            palette,
        )
    };
    let on_stop: Element<'a, Message> = if locked {
        locked_choice(&OnStopChoice(desktop.on_stop).to_string(), palette)
    } else {
        choice(
            menu,
            ON_STOP_ID,
            OnStopChoice::ALL,
            Some(&OnStopChoice(desktop.on_stop)),
            |choice| Event::GlobalOnStop(choice.0),
            palette,
        )
    };
    column![
        setting_row(tr!("settings-when-starts"), on_start, None, palette),
        setting_row(tr!("settings-when-stops"), on_stop, None, palette),
    ]
    .spacing(12)
    .into()
}

/// The tray switch, what closing the window does, what a start does to it,
/// and what the last stop does. The choices need the tray, so without it
/// they stay in place, locked, with why.
fn desktop_rows<'a>(
    desktop: Desktop,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let needs_tray = locked || !desktop.tray;
    let close: Element<'a, Message> = if needs_tray {
        locked_choice(&CloseChoice(desktop.close).to_string(), palette)
    } else {
        choice(
            menu,
            CLOSE_ID,
            CloseChoice::ALL,
            Some(&CloseChoice(desktop.close)),
            |choice| Event::GlobalClose(choice.0),
            palette,
        )
    };
    let on_start: Element<'a, Message> = if needs_tray {
        locked_choice(&OnStartChoice(desktop.on_start).to_string(), palette)
    } else {
        choice(
            menu,
            ON_START_ID,
            OnStartChoice::ALL,
            Some(&OnStartChoice(desktop.on_start)),
            |choice| Event::GlobalOnStart(choice.0),
            palette,
        )
    };
    let on_stop: Element<'a, Message> = if needs_tray {
        locked_choice(&OnStopChoice(desktop.on_stop).to_string(), palette)
    } else {
        choice(
            menu,
            ON_STOP_ID,
            OnStopChoice::ALL,
            Some(&OnStopChoice(desktop.on_stop)),
            |choice| Event::GlobalOnStop(choice.0),
            palette,
        )
    };
    let mut rows = column![
        switch_row(
            "settings-tray",
            tr!("settings-tray-icon"),
            desktop.tray,
            None,
            |on| send(Event::GlobalTray(on)),
            None,
            locked,
            palette,
        ),
        setting_row(tr!("settings-closing-window"), close, None, palette),
        setting_row(tr!("settings-when-starts"), on_start, None, palette),
        setting_row(tr!("settings-when-stops"), on_stop, None, palette),
    ]
    .spacing(12);
    if !desktop.tray {
        rows = rows.push(text(needs_tray_note()).size(13).color(palette.muted));
    }
    rows.into()
}

/// The controller type dropdown's label. The brands are names, so they're
/// the same in every language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PadTypeChoice(pub(super) Option<PadType>);

impl PadTypeChoice {
    pub(super) fn all() -> impl Iterator<Item = Self> {
        std::iter::once(None)
            .chain(PadType::ALL.map(Some))
            .map(Self)
    }
}

impl std::fmt::Display for PadTypeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str(&tr!("settings-pad-type-automatic")),
            Some(PadType::Xbox) => f.write_str("Xbox"),
            Some(PadType::PlayStation) => f.write_str("PlayStation"),
            Some(PadType::Nintendo) => f.write_str("Nintendo"),
        }
    }
}

/// The controller switches, the pads connected now, what kind they are, and a
/// row per action with its button. No pad is no problem, so it reads as a
/// plain note.
fn controller_rows<'a>(
    input: &wineo_core::library::Input,
    page: &'a Page,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let mut rows = column![switch_row(
        "settings-controller",
        controller_switch(),
        input.controller,
        None,
        |on| send(Event::GlobalController(on)),
        None,
        locked,
        palette,
    )]
    .spacing(12);
    // Both wait for the Controller switch like the remap rows below.
    rows = rows.push(switch_row(
        "settings-hint-bar",
        hint_bar_switch(),
        input.hint_bar,
        None,
        |on| send(Event::GlobalHintBar(on)),
        None,
        locked || !input.controller,
        palette,
    ));
    // Hidden on macOS until someone tests the adapter there.
    if !page.capabilities.is_macos() {
        rows = rows.push(switch_row(
            "settings-gamecube-adapter",
            gamecube_adapter_switch(),
            input.gamecube_adapter,
            None,
            |on| send(Event::GlobalGamecubeAdapter(on)),
            None,
            locked || !input.controller,
            palette,
        ));
    }
    let adapter = adapter_line(page.adapter, page.pads.is_empty());
    // One child however many pads there are, so a remap button below keeps
    // its place, and its focus, as they come and go.
    let mut pads = column![].spacing(12);
    if page.pads.is_empty() && adapter.is_none() {
        pads = pads.push(text(no_controller()).size(13).color(palette.muted));
    }
    for name in &page.pads {
        pads = pads.push(text(name).size(14).color(palette.foreground));
    }
    if let Some(line) = adapter {
        pads = pads.push(text(line).size(13).color(palette.muted));
    }
    rows = rows.push(pads);
    let bindings = input.bindings();
    // The rows wait for a pad, so they need the switch on.
    let rows_locked = locked || !input.controller;
    // Dimmed while locked, so a full-color button doesn't look live.
    let glyph = move |style, button| {
        let opacity = if rows_locked {
            crate::panel::DIMMED_OPACITY
        } else {
            1.0
        };
        crate::pad::glyph::glyph_view(style, button, palette, opacity)
    };
    let kind = PadTypeChoice(input.pad_type);
    let kinds: Element<'a, Message> = if rows_locked {
        locked_choice(&kind.to_string(), palette)
    } else {
        choice(
            page.menu.as_ref(),
            PAD_TYPE_ID,
            PadTypeChoice::all(),
            Some(&kind),
            |choice| Event::GlobalPadType(choice.0),
            palette,
        )
    };
    rows = rows.push(
        column![
            setting_row(pad_type_label(), kinds, None, palette),
            text(pad_type_note()).size(13).color(palette.muted),
        ]
        .spacing(12),
    );
    let last: Element<'a, Message> = match page.last_press {
        Some((_, button, detected)) => glyph(
            crate::pad::kind(input, detected),
            crate::pad::printed(input, button, detected),
        ),
        None => text(last_button_none())
            .size(13)
            .color(palette.muted)
            .into(),
    };
    rows = rows.push(setting_row(last_button_label(), last, None, palette));
    rows = rows.push(switch_row(
        "settings-nintendo-swap",
        nintendo_swap_switch(),
        input.nintendo_swap_ab,
        None,
        |on| send(Event::GlobalNintendoSwap(on)),
        None,
        rows_locked,
        palette,
    ));
    for action in PadAction::ALL {
        let content: Element<'a, Message> = if page.capturing() == Some(action) {
            text(capture_prompt()).size(13).color(palette.muted).into()
        } else {
            match bindings.button(action) {
                Some(button) => {
                    let (style, button) = crate::pad::drawn(input, button, page.pad_style);
                    glyph(style, button)
                }
                None => text(unbound()).size(13).color(palette.warning).into(),
            }
        };
        let message = send(Event::CaptureButton(action));
        let control = crate::focus_button::control(
            button(container(content).center_y(Fill))
                .width(CONTROL_WIDTH)
                .height(crate::ui::BUTTON_HEIGHT)
                .padding([0, 10])
                .on_press_maybe((!rows_locked).then(|| message.clone()))
                .style(move |_, status| crate::ui::secondary_style(palette, status))
                .into(),
            !rows_locked,
            remap_id(action),
            message,
        );
        rows = rows.push(setting_row(action_label(action), control, None, palette));
    }
    rows = rows.push(press::secondary(
        "settings-reset-buttons",
        reset_buttons(),
        !rows_locked && !input.buttons.is_empty(),
        send(Event::ResetButtons),
        palette,
    ));
    rows.into()
}

/// The adapter's line in the pad list while wineo isn't holding it, so the
/// list doesn't fall back to "No controller found." when the window loses
/// focus. Held, its pads show instead; held with every port empty there are
/// none to show, and the plain line keeps the list from flipping with focus.
/// Used by the kernel, gilrs lists them.
pub(super) fn adapter_line(state: crate::pad::adapter::State, no_pads: bool) -> Option<String> {
    use crate::pad::adapter::State;
    match state {
        State::Free => Some(adapter_free()),
        State::Held if no_pads => Some(adapter_free()),
        State::Busy => Some(adapter_busy()),
        State::NoAccess => Some(adapter_no_access()),
        State::Absent | State::Held | State::Kernel => None,
    }
}

/// The focus id of `action`'s remap row.
pub(super) fn remap_id(action: PadAction) -> String {
    format!("settings-remap-{}", action.as_str())
}

/// What a remap row is called.
pub(super) fn action_label(action: PadAction) -> String {
    match action {
        PadAction::Confirm => tr!("settings-action-confirm"),
        PadAction::Back => tr!("settings-action-back"),
        PadAction::Favorite => tr!("settings-action-favorite"),
        PadAction::Mark => tr!("settings-action-mark"),
        PadAction::PageLeft => tr!("settings-action-page-left"),
        PadAction::PageRight => tr!("settings-action-page-right"),
        PadAction::First => tr!("settings-action-first"),
        PadAction::Last => tr!("settings-action-last"),
        PadAction::Layout => tr!("settings-action-layout"),
        PadAction::Fullscreen => tr!("settings-action-fullscreen"),
        PadAction::Random => tr!("settings-action-random"),
        PadAction::Panel => tr!("settings-action-panel"),
    }
}

pub(super) fn capture_prompt() -> String {
    tr!("settings-capture-prompt")
}
pub(super) fn unbound() -> String {
    tr!("settings-unbound")
}
pub(super) fn reset_buttons() -> String {
    tr!("settings-reset-buttons")
}
pub(super) fn controller_switch() -> String {
    tr!("settings-controller-switch")
}
pub(super) fn hint_bar_switch() -> String {
    tr!("settings-hint-bar-switch")
}
pub(super) fn gamecube_adapter_switch() -> String {
    tr!("settings-gamecube-adapter-switch")
}
pub(super) fn pad_type_label() -> String {
    tr!("settings-pad-type")
}
pub(super) fn pad_type_note() -> String {
    tr!("settings-pad-type-note")
}
pub(super) fn last_button_label() -> String {
    tr!("settings-last-button")
}
pub(super) fn last_button_none() -> String {
    tr!("settings-last-button-none")
}
pub(super) fn nintendo_swap_switch() -> String {
    tr!("settings-nintendo-swap-switch")
}
pub(super) fn no_controller() -> String {
    tr!("settings-no-controller")
}
pub(super) fn adapter_free() -> String {
    tr!("settings-adapter-free")
}
pub(super) fn adapter_busy() -> String {
    tr!("settings-adapter-busy")
}
pub(super) fn adapter_no_access() -> String {
    tr!("settings-adapter-no-access")
}

pub(super) fn version_line() -> String {
    format!("wineo {}", wineo_core::version::VERSION)
}

/// The coverflow full screen switch. F11 works in any layout either way.
fn coverflow_rows<'a>(on: bool, locked: bool, palette: Palette) -> Element<'a, Message> {
    column![
        switch_row(
            "settings-coverflow-fullscreen",
            tr!("settings-coverflow-fullscreen"),
            on,
            None,
            |on| send(Event::GlobalCoverflowFullscreen(on)),
            None,
            locked,
            palette,
        ),
        text(tr!("settings-coverflow-note"))
            .size(13)
            .color(palette.muted),
    ]
    .spacing(12)
    .into()
}

/// What the switch sends where, and the line for each source that's waiting
/// or that stopped it.
fn lookup_rows<'a>(
    on: bool,
    status: &crate::game_lookup::Status,
    portable: bool,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let note = if portable {
        tr!("settings-portable-unused")
    } else {
        tr!("settings-lookup-note")
    };
    let mut rows = column![
        switch_row(
            LOOKUP_SWITCH_ID,
            tr!("settings-lookup"),
            on,
            None,
            |on| send(Event::GlobalLookup(on)),
            None,
            locked || portable,
            palette,
        ),
        text(note).size(13).color(palette.muted),
    ]
    .spacing(12);
    if let Some(progress) = status.progress {
        rows = rows.push(crate::progress::bar(
            progress.tried,
            progress.total,
            crate::game_lookup::words(progress),
            palette,
        ));
    }
    for waiting in &status.waiting {
        rows = rows.push(
            text(crate::game_lookup::waiting_line(waiting))
                .size(13)
                .color(palette.muted),
        );
    }
    if let Some(reason) = &status.stuck {
        let line = language::message(&reason.clone().without_stop())
            .within(|reason| tr!("settings-lookup-stopped", reason = reason));
        rows = rows.push(text(line).size(13).color(palette.warning));
    }
    rows.into()
}

pub(super) fn retroarch_quit_note() -> String {
    tr!("settings-retroarch-quit-note")
}

/// The switch that makes RetroArch quit with the game wineo started, so
/// its playtime ends there.
fn retroarch_rows<'a>(on: bool, locked: bool, palette: Palette) -> Element<'a, Message> {
    column![
        switch_row(
            "settings-retroarch-quit",
            tr!("settings-retroarch-quit"),
            on,
            None,
            |on| send(Event::GlobalRetroArchQuit(on)),
            None,
            locked,
            palette,
        ),
        text(retroarch_quit_note()).size(13).color(palette.muted),
    ]
    .spacing(12)
    .into()
}

/// The auto-import switch. It stays in place with a reason when it can't do
/// anything, like the other builds switch in a portable folder.
fn auto_import_rows<'a>(
    on: bool,
    steam_found: bool,
    portable: bool,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let note = if portable {
        tr!("settings-portable-unused")
    } else if !steam_found {
        tr!("settings-steam-not-found")
    } else {
        auto_import_note()
    };
    column![
        switch_row(
            "settings-auto-import",
            tr!("settings-auto-import"),
            on,
            None,
            |on| send(Event::GlobalAutoImport(on)),
            None,
            locked || portable || !steam_found,
            palette,
        ),
        text(note).size(13).color(palette.muted),
    ]
    .spacing(12)
    .into()
}

/// One saved API key's row: its status, notes, and controls. The SteamGridDB
/// and Steam keys share it, so both behave the same. Nothing here ever holds
/// a saved key; the typed one only reaches a secure input.
pub(super) struct KeyRow<'a> {
    /// Starts the buttons' ids.
    id: &'static str,
    label: String,
    status: String,
    override_note: Option<String>,
    warning: Option<Saying>,
    status_error: Option<&'a Saying>,
    result: Option<&'a Saying>,
    error: Option<&'a Saying>,
    hint: Option<String>,
    /// Whether a key is saved, so only the button that applies shows. None
    /// while unknown, or when a variable's key could hide a saved one,
    /// shows both.
    saved: Option<bool>,
    busy: Option<super::key_settings::Busy>,
    input_open: bool,
    input: &'a super::key_settings::Secret,
    placeholder: String,
    open: Event,
    cancel: Event,
    set: Event,
    remove: Event,
    text: fn(super::key_settings::Secret) -> Event,
}

fn saved(source: Option<KeySource>) -> Option<bool> {
    match source {
        None => Some(false),
        Some(KeySource::Keyring | KeySource::File) => Some(true),
        Some(KeySource::Variable) => None,
    }
}

fn status_or_checking(label: Option<String>, failed: bool) -> String {
    label.unwrap_or_else(|| {
        if failed {
            tr!("settings-key-status-unavailable")
        } else {
            tr!("pages-checking")
        }
    })
}

/// What differs between the key rows: the copy and the events they send.
struct KeyRowParts {
    id: &'static str,
    label: String,
    /// Said when a variable's key overrides the saved one.
    override_note: String,
    hint: Option<String>,
    placeholder: String,
    open: Event,
    cancel: Event,
    set: Event,
    remove: Event,
    text: fn(super::key_settings::Secret) -> Event,
}

fn provider_row<'a, S: KeyStatus>(
    settings: &'a super::key_settings::Settings<S>,
    paths: &Paths,
    parts: KeyRowParts,
) -> KeyRow<'a> {
    KeyRow {
        id: parts.id,
        label: parts.label,
        status: status_or_checking(
            settings.status.as_ref().map(|status| status.label(paths)),
            settings.status_error.is_some(),
        ),
        override_note: settings
            .status
            .as_ref()
            .is_some_and(|status| status.override_note())
            .then_some(parts.override_note),
        warning: settings.warning.clone().or_else(|| {
            settings
                .status
                .as_ref()
                .and_then(|status| status.warning(paths))
        }),
        status_error: settings.status_error.as_ref(),
        result: settings.result.as_ref(),
        error: settings.error.as_ref(),
        hint: parts.hint,
        saved: settings
            .status
            .as_ref()
            .and_then(|status| saved(status.source())),
        busy: settings.busy,
        input_open: settings.input_open,
        input: &settings.input,
        placeholder: parts.placeholder,
        open: parts.open,
        cancel: parts.cancel,
        set: parts.set,
        remove: parts.remove,
        text: parts.text,
    }
}

pub(super) fn steamgriddb_row<'a>(
    settings: &'a super::steamgriddb::Settings,
    paths: &Paths,
) -> KeyRow<'a> {
    provider_row(
        settings,
        paths,
        KeyRowParts {
            id: STEAMGRIDDB_KEY_ID,
            label: tr!("settings-steamgriddb-key"),
            override_note: tr!("settings-key-override", variable = "WINEO_STEAMGRIDDB_KEY"),
            hint: None,
            placeholder: tr!("settings-steamgriddb-key-placeholder"),
            open: Event::SteamGridDbKeySetOpen,
            cancel: Event::SteamGridDbKeySetCancel,
            set: Event::SteamGridDbKeySet,
            remove: Event::SteamGridDbKeyRemove,
            text: Event::SteamGridDbKeyText,
        },
    )
}

pub(super) fn steam_key_row<'a>(
    settings: &'a super::steam_key::Settings,
    paths: &Paths,
) -> KeyRow<'a> {
    provider_row(
        settings,
        paths,
        KeyRowParts {
            id: STEAM_KEY_ID,
            label: tr!("settings-steam-key"),
            override_note: tr!(
                "settings-key-override",
                variable = wineo_core::steam::key::KEY_VAR
            ),
            hint: Some(tr!(
                "settings-steam-key-hint",
                url = super::steam_key::KEY_PAGE
            )),
            placeholder: tr!("settings-steam-key-placeholder"),
            open: Event::SteamKeySetOpen,
            cancel: Event::SteamKeySetCancel,
            set: Event::SteamKeySet,
            remove: Event::SteamKeyRemove,
            text: Event::SteamKeyText,
        },
    )
}

impl KeyRow<'_> {
    fn busy_label(&self) -> Option<String> {
        self.busy.map(|busy| match busy {
            super::key_settings::Busy::Saving => tr!("settings-key-saving"),
            super::key_settings::Busy::Removing => tr!("settings-key-removing"),
        })
    }

    /// Every piece of text the row shows, in order.
    #[cfg(test)]
    pub(super) fn texts(&self) -> Vec<String> {
        let mut texts = vec![self.label.clone(), self.status.clone()];
        texts.extend(self.override_note.clone());
        texts.extend(self.warning.as_ref().map(Saying::whole));
        texts.extend(
            [
                self.status_error.map(Saying::whole),
                self.result.map(Saying::whole),
                self.error.map(Saying::whole),
            ]
            .into_iter()
            .flatten(),
        );
        texts.extend(self.busy_label());
        texts.extend(self.hint.clone());
        if self.input_open {
            texts.extend([
                self.placeholder.clone(),
                "Save".to_owned(),
                "Cancel".to_owned(),
            ]);
        } else {
            if self.saved != Some(true) {
                texts.push("Set key...".to_owned());
            }
            if self.saved != Some(false) {
                texts.push("Remove key".to_owned());
            }
        }
        texts
    }
}

pub(super) fn key_row<'a>(row_data: KeyRow<'a>, palette: Palette) -> Element<'a, Message> {
    let busy_label = row_data.busy_label();
    let KeyRow {
        id,
        label,
        status,
        override_note,
        warning,
        status_error,
        result,
        error,
        hint,
        saved,
        busy,
        input_open,
        input,
        placeholder,
        open,
        cancel,
        set,
        remove,
        text: on_text,
    } = row_data;
    let account = setting_row(
        label,
        text(status).color(palette.foreground).into(),
        None,
        palette,
    );
    let mut notes: Vec<Element<'a, Message>> = Vec::new();
    if let Some(note) = override_note {
        notes.push(text(note).size(13).color(palette.muted).into());
    }
    if let Some(warning) = warning {
        notes.push(text(warning).size(13).color(palette.warning).into());
    }
    if let Some(error) = status_error {
        notes.push(text(error).size(13).color(palette.danger).into());
    }
    if let Some(result) = result {
        notes.push(text(result).size(13).color(palette.muted).into());
    }
    if let Some(error) = error {
        notes.push(text(error).size(13).color(palette.danger).into());
    }
    if let Some(label) = busy_label {
        notes.push(busy_note(label, palette));
    }
    if let Some(hint) = hint {
        notes.push(text(hint).size(13).color(palette.muted).into());
    }
    let mut rows = column![with_notes(account, notes)].spacing(12);
    if input_open {
        let field = text_input(&placeholder, input.as_str())
            .id(key_field_id(id))
            .secure(true)
            .on_input_maybe(
                busy.is_none()
                    .then_some(move |value| send(on_text(super::key_settings::Secret::new(value)))),
            )
            .width(Fill)
            .padding([6, 10])
            .style(move |_, status| input_style(palette, status));
        rows = rows.push(
            row![
                tab_field(field, busy.is_none()),
                press::accent(
                    format!("{id}-save"),
                    tr!("pages-save"),
                    palette.primary,
                    busy.is_none() && !input.as_str().trim().is_empty(),
                    send(set),
                ),
                press::secondary(
                    format!("{id}-cancel"),
                    tr!("pages-cancel"),
                    busy.is_none(),
                    Press::then(send(cancel), Some(format!("{id}-set").into())),
                    palette,
                ),
            ]
            .spacing(8)
            .align_y(Center),
        );
    } else {
        let mut buttons = row![].spacing(8).align_y(Center);
        if saved != Some(true) {
            buttons = buttons.push(press::accent(
                format!("{id}-set"),
                tr!("settings-set-key"),
                palette.primary,
                busy.is_none(),
                Press::then(send(open), Some(key_field_id(id).into())),
            ));
        }
        if saved != Some(false) {
            buttons = buttons.push(press::secondary(
                format!("{id}-remove"),
                tr!("settings-remove-key"),
                busy.is_none(),
                send(remove),
                palette,
            ));
        }
        rows = rows.push(buttons);
    }
    rows.into()
}

fn key_field_id(id: &str) -> String {
    format!("{id}-field")
}

/// What a key or an account is waiting on, beside a spinner.
pub(super) fn busy_note(label: String, palette: Palette) -> Element<'static, Message> {
    row![
        crate::spinner::spinner(palette, 16.0),
        text(label).size(13).color(palette.muted),
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

fn gog_send(event: super::gog::Event) -> Message {
    send(Event::Gog(event))
}

/// Every piece of text the GOG row shows, in order. Never the pasted
/// address, which only the secure input holds.
#[cfg(test)]
pub(super) fn gog_texts(settings: &super::gog::Settings) -> Vec<String> {
    let mut texts = vec![
        "Account".to_owned(),
        status_or_checking(
            settings.status.as_ref().map(super::gog::Status::label),
            settings.status_error.is_some(),
        ),
    ];
    texts.extend(settings.warning.as_ref().map(Saying::whole));
    texts.extend(
        [
            settings.status_error.as_ref().map(Saying::whole),
            settings.result.as_ref().map(Saying::whole),
            settings.error.as_ref().map(Saying::whole),
        ]
        .into_iter()
        .flatten(),
    );
    texts.extend(settings.busy.map(|busy| busy.label().to_owned()));
    if settings.input_open {
        texts.push("Log in to GOG in your browser. If it doesn't open, go to:".to_owned());
        texts.extend(settings.login_url.clone());
        texts.push("Then copy the address of the page you land on.".to_owned());
        texts.extend(["Copy link", "Address", "Log in", "Cancel"].map(str::to_owned));
    } else {
        if settings.shows_login() {
            texts.push("Log in".to_owned());
        }
        if settings.shows_logout() {
            texts.push("Log out".to_owned());
        }
    }
    texts
}

/// Where GOG installs go and in which language. Both are form fields, saved
/// with the rest, unlike the login below them.
fn gog_install_rows<'a>(
    editor: &'a global::Editor,
    paths: &Paths,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let draft = &editor.form.draft;
    // GOG games live in the host library, so a portable folder has none.
    let portable = paths.portable_root().is_some();
    let off = locked || portable;
    let games = global::Field::GamesRoot;
    let placeholder = root_placeholder(games, paths);
    let mut rows = column![
        setting_row(
            games.label(),
            text_field(
                &placeholder,
                draft.field(games),
                off,
                move |value| send(Event::GlobalField(games, value)),
                palette,
            ),
            Some(press::secondary(
                "settings-gog-browse",
                tr!("pages-browse"),
                !off,
                send(Event::BrowseGamesRoot),
                palette,
            )),
            palette,
        ),
        setting_row(
            global::Field::GogLanguage.label(),
            text_field(
                wineo_core::gog::language::DEFAULT,
                draft.field(global::Field::GogLanguage),
                off,
                |value| send(Event::GlobalField(global::Field::GogLanguage, value)),
                palette,
            ),
            None,
            palette,
        ),
    ]
    .spacing(12);
    if portable {
        rows = rows.push(
            text(tr!("settings-portable-unused"))
                .size(13)
                .color(palette.muted),
        );
    } else if let Some(problem) = editor.form.gog_problem() {
        rows = rows.push(text(problem).size(12).color(palette.danger));
    } else {
        rows = rows.push(
            text(tr!("settings-gog-language-hint"))
                .size(12)
                .color(palette.muted),
        );
    }
    rows.into()
}

pub(super) fn gog_row<'a>(
    settings: &'a super::gog::Settings,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    use super::gog::Event as GogEvent;
    let status = status_or_checking(
        settings.status.as_ref().map(super::gog::Status::label),
        settings.status_error.is_some(),
    );
    let account = setting_row(
        tr!("settings-account"),
        text(status).color(palette.foreground).into(),
        None,
        palette,
    );
    let mut notes: Vec<Element<'a, Message>> = Vec::new();
    if let Some(warning) = &settings.warning {
        notes.push(text(warning).size(13).color(palette.warning).into());
    }
    if let Some(error) = &settings.status_error {
        notes.push(text(error).size(13).color(palette.danger).into());
    }
    if let Some(result) = &settings.result {
        notes.push(text(result).size(13).color(palette.muted).into());
    }
    if let Some(error) = &settings.error {
        notes.push(text(error).size(13).color(palette.danger).into());
    }
    if let Some(busy) = settings.busy {
        notes.push(busy_note(busy.label().to_string(), palette));
    }
    let mut rows = column![with_notes(account, notes)].spacing(12);
    let idle = settings.busy.is_none() && !locked;
    if settings.input_open {
        let intro = text(tr!("settings-gog-login-intro"))
            .size(13)
            .color(palette.muted);
        let link = settings.login_url.as_ref().map(|url| {
            row![
                // One long word, so it has to break mid-word to fit.
                text(url)
                    .size(13)
                    .color(palette.foreground)
                    .width(Fill)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                press::secondary(
                    "settings-gog-copy-link",
                    tr!("pages-copy-link"),
                    true,
                    gog_send(GogEvent::CopyLink),
                    palette,
                ),
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        });
        rows = rows.push(with_slot(intro.into(), link, 12.0));
        rows = rows.push(
            text(tr!("settings-gog-login-address"))
                .size(13)
                .color(palette.muted),
        );
        let field = text_input(
            &tr!("settings-gog-address-placeholder"),
            settings.input.as_str(),
        )
        .secure(true)
        .on_input_maybe(idle.then_some(|value| {
            gog_send(GogEvent::LoginText(super::key_settings::Secret::new(value)))
        }))
        .on_submit_maybe(
            (idle && !settings.input.as_str().trim().is_empty()).then(|| gog_send(GogEvent::Login)),
        )
        .width(Fill)
        .padding([6, 10])
        .style(move |_, status| input_style(palette, status));
        rows = rows.push(
            row![
                tab_field(field, idle),
                press::accent(
                    "settings-gog-submit",
                    tr!("pages-log-in"),
                    palette.primary,
                    idle && !settings.input.as_str().trim().is_empty(),
                    gog_send(GogEvent::Login),
                ),
                press::secondary(
                    "settings-gog-cancel",
                    tr!("pages-cancel"),
                    settings.busy.is_none(),
                    Press::then(
                        gog_send(GogEvent::LoginCancel),
                        Some("settings-gog-log-in".into()),
                    ),
                    palette,
                ),
            ]
            .spacing(8)
            .align_y(Center),
        );
    } else {
        let mut buttons = row![].spacing(8).align_y(Center);
        if settings.shows_login() {
            buttons = buttons.push(press::accent(
                "settings-gog-log-in",
                tr!("pages-log-in"),
                palette.primary,
                idle,
                gog_send(GogEvent::LoginOpen),
            ));
        }
        if settings.shows_logout() {
            buttons = buttons.push(press::secondary(
                "settings-gog-log-out",
                tr!("pages-log-out"),
                idle && settings.logged_in(),
                gog_send(GogEvent::Logout),
                palette,
            ));
        }
        rows = rows.push(buttons);
    }
    rows.into()
}

fn epic_send(event: super::epic::Event) -> Message {
    send(Event::Epic(event))
}

/// The Epic section: the account and the Legendary in use, then the
/// download offer, the login form, or the buttons.
pub(super) fn epic_row<'a>(
    settings: &'a super::epic::Settings,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    use super::epic::{Event as EpicEvent, Program};
    let status = status_or_checking(
        settings.status.as_ref().map(super::epic::Status::label),
        settings.status_error.is_some(),
    );
    let legendary: Element<'a, Message> = match &settings.status {
        Some(status) => text(status.legendary_label())
            .color(match status.legendary {
                Program::Unusable(_) => palette.danger,
                _ => palette.foreground,
            })
            .into(),
        None => text(status_or_checking(None, settings.status_error.is_some()))
            .color(palette.foreground)
            .into(),
    };
    let mut notes: Vec<Element<'a, Message>> = Vec::new();
    if let Some(error) = &settings.status_error {
        notes.push(text(error).size(13).color(palette.danger).into());
    }
    if let Some(result) = &settings.result {
        notes.push(text(result).size(13).color(palette.muted).into());
    }
    if let Some(error) = &settings.error {
        notes.push(text(error).size(13).color(palette.danger).into());
    }
    if let Some(busy) = settings.busy_line() {
        notes.push(busy_note(busy.to_string(), palette));
    }
    let mut rows = column![
        setting_row(
            tr!("settings-account"),
            text(status).color(palette.foreground).into(),
            None,
            palette,
        ),
        with_notes(
            setting_row(tr!("settings-legendary"), legendary, None, palette),
            notes
        ),
    ]
    .spacing(12);
    let idle = settings.busy.is_none() && !locked;
    if let Some(offer) = &settings.offer {
        let sequence = settings.busy_sequence.unwrap_or_default();
        rows = rows.push(
            offer
                .view(palette)
                .map(move |event| epic_send(EpicEvent::Offer(sequence, event))),
        );
    } else if settings.input_open {
        rows = rows.push(
            text(tr!("settings-epic-login-intro"))
                .size(13)
                .color(palette.muted),
        );
        rows = rows.push(
            row![
                text(wineo_core::epic::account::LOGIN_URL)
                    .size(13)
                    .color(palette.foreground)
                    .width(Fill)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                press::secondary(
                    "settings-epic-copy-link",
                    tr!("pages-copy-link"),
                    true,
                    epic_send(EpicEvent::CopyLink),
                    palette,
                ),
            ]
            .spacing(8)
            .align_y(Center),
        );
        rows = rows.push(
            text(tr!("settings-epic-login-code"))
                .size(13)
                .color(palette.muted),
        );
        let ready = idle && !settings.input.as_str().trim().is_empty();
        let field = text_input(
            &tr!("settings-epic-code-placeholder"),
            settings.input.as_str(),
        )
        .secure(true)
        .on_input_maybe(idle.then_some(|value| {
            epic_send(EpicEvent::LoginText(super::key_settings::Secret::new(
                value,
            )))
        }))
        .on_submit_maybe(ready.then(|| epic_send(EpicEvent::Login)))
        .width(Fill)
        .padding([6, 10])
        .style(move |_, status| input_style(palette, status));
        rows = rows.push(
            row![
                tab_field(field, idle),
                press::accent(
                    "settings-epic-submit",
                    tr!("pages-log-in"),
                    palette.primary,
                    ready,
                    epic_send(EpicEvent::Login)
                ),
                press::secondary(
                    "settings-epic-cancel",
                    tr!("pages-cancel"),
                    settings.busy.is_none(),
                    Press::then(
                        epic_send(EpicEvent::LoginCancel),
                        Some("settings-epic-log-in".into()),
                    ),
                    palette,
                ),
            ]
            .spacing(8)
            .align_y(Center),
        );
    } else {
        let mut buttons = row![].spacing(8).align_y(Center);
        if settings.shows_login() {
            buttons = buttons.push(press::accent(
                "settings-epic-log-in",
                tr!("pages-log-in"),
                palette.primary,
                idle,
                epic_send(EpicEvent::LoginOpen),
            ));
        }
        if settings.shows_logout() {
            buttons = buttons.push(press::secondary(
                "settings-epic-log-out",
                tr!("pages-log-out"),
                idle && settings.status.is_some(),
                epic_send(EpicEvent::Logout),
                palette,
            ));
        }
        rows = rows.push(buttons);
    }
    rows.into()
}

/// Finds the Steam key row, for the import page's link to it.
pub(super) fn locate_steam_key() -> iced::Task<crate::grid_motion::CardBounds> {
    crate::grid_motion::locate(
        iced::widget::Id::new(STEAM_KEY_ID),
        iced::widget::Id::new(SCROLL_ID),
    )
}

/// Finds the SteamGridDB key row, for the art page's link to it.
pub(super) fn locate_steamgriddb_key() -> iced::Task<crate::grid_motion::CardBounds> {
    crate::grid_motion::locate(
        iced::widget::Id::new(STEAMGRIDDB_KEY_ID),
        iced::widget::Id::new(SCROLL_ID),
    )
}

/// Scrolls the page so a located row sits near the top.
pub(super) fn scroll_to_row(bounds: crate::grid_motion::CardBounds) -> iced::Task<Message> {
    let top = bounds.card.y - bounds.viewport.y;
    iced::widget::operation::scroll_to(
        iced::widget::Id::new(SCROLL_ID),
        iced::widget::scrollable::AbsoluteOffset {
            x: 0.0,
            y: (top - 24.0).max(0.0),
        },
    )
}

fn indented(content: Element<'_, Message>) -> Element<'_, Message> {
    container(content)
        .padding(iced::Padding {
            left: 24.0,
            ..iced::Padding::ZERO
        })
        .into()
}

/// Starts the ids on a target's card. What follows it is never the end of
/// what follows another's, since a target's name can have dashes too.
fn target_id(target: &str) -> String {
    format!("settings-target-{target}")
}

fn target_event(target: &str, edit: TargetEdit) -> Message {
    send(Event::Target(target.to_owned(), edit))
}

fn targets<'a>(
    name: &'a str,
    editor: &'a Editor,
    page: &'a Page,
    locked: bool,
    resolving: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let mut cards = column![].spacing(12);
    if editor.form.draft.targets.is_empty() {
        cards = cards.push(
            text(tr!("settings-no-targets"))
                .size(13)
                .color(palette.muted),
        );
    }
    for target in editor.form.draft.targets.keys() {
        cards = cards.push(target_card(name, editor, page, target, locked, palette));
    }
    // One child however many cards there are, so adding keeps its focus.
    column![cards, add_target(editor, locked, resolving, palette)]
        .spacing(12)
        .into()
}

fn text_field<'a>(
    placeholder: &str,
    value: &str,
    locked: bool,
    on_input: impl Fn(String) -> Message + 'a,
    palette: Palette,
) -> Element<'a, Message> {
    let input = text_input(placeholder, value)
        .on_input_maybe((!locked).then_some(on_input))
        .width(Fill)
        .padding(FIELD_PADDING)
        .style(move |_, status| input_style(palette, status));
    tab_field(input, !locked)
}

/// The height `text_field` lays out to: its line at the app's default text
/// size, which is what a text input sizes from, plus its padding.
fn field_height() -> f32 {
    let line = iced::widget::text::LineHeight::default()
        .to_absolute(crate::DEFAULT_TEXT_SIZE.into())
        .0;
    line + f32::from(FIELD_PADDING[0]) * 2.0
}

fn stacked(lines: Vec<Element<'_, Message>>, spacing: f32) -> Column<'_, Message> {
    Column::with_children(lines).spacing(spacing)
}

/// `row` with a store or key row's `notes` under it, in one slot.
fn with_notes<'a>(
    row: Element<'a, Message>,
    notes: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let notes = (!notes.is_empty()).then(|| stacked(notes, 12.0).into());
    with_slot(row, notes, 12.0)
}

/// `row` with `next` under it, `gap` below, as if both were rows of their
/// own. `next` has a slot either way, so it coming or going doesn't move the
/// rows after it and drop their focus, which iced keeps by place.
pub(super) fn with_slot<'a>(
    row: Element<'a, Message>,
    next: Option<Element<'a, Message>>,
    gap: f32,
) -> Element<'a, Message> {
    let next: Element<'a, Message> = match next {
        Some(next) => container(next).padding(iced::Padding::ZERO.top(gap)).into(),
        None => Space::new().into(),
    };
    column![row, next].into()
}

fn target_card<'a>(
    name: &'a str,
    editor: &'a Editor,
    page: &'a Page,
    target: &'a str,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let form = &editor.form;
    let values = &form.draft.targets[target];
    let open = editor.open_cards.contains(target);
    let is_default = form.draft.default_target.as_deref() == Some(target);
    let marker = if open { "v" } else { ">" };
    let title = if is_default {
        tr!(
            "settings-target-header-default",
            marker = marker,
            target = target
        )
    } else {
        tr!("settings-target-header", marker = marker, target = target)
    };
    let content = button(
        row![
            text(title)
                .font(crate::fonts::semibold())
                .color(palette.foreground),
            text(values.exe.as_str()).size(13).color(palette.muted),
        ]
        .spacing(12)
        .align_y(Center),
    )
    .padding([4, 0])
    .style(|_, _| button::Style::default());
    let header = press::stop(
        format!("{}-header", target_id(target)),
        content,
        true,
        send(Event::Card(target.to_owned(), !open)),
    );
    let mut card = column![header].spacing(12);
    if open {
        card = card.push(indented(target_body(
            name, editor, page, target, is_default, locked, palette,
        )));
    }
    container(card)
        .padding(12)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(palette.background)
                .border(border::rounded(6).width(1).color(palette.border))
        })
        .into()
}

fn target_body<'a>(
    name: &'a str,
    editor: &'a Editor,
    page: &'a Page,
    target: &'a str,
    is_default: bool,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let form = &editor.form;
    let info = &editor.info;
    let caps = page.capabilities;
    let values = &form.draft.targets[target];
    let owned = || target.to_owned();
    let owner = target_id(target);
    let cwd = setting_row(
        tr!("settings-cwd"),
        text_field(
            &tr!("settings-cwd-placeholder"),
            &values.cwd,
            locked,
            move |cwd| target_event(target, TargetEdit::Cwd(cwd)),
            palette,
        ),
        Some(press::secondary(
            format!("{owner}-browse-cwd"),
            tr!("pages-browse"),
            !locked,
            send(Event::BrowsePath(Some(target.to_owned()), true)),
            palette,
        )),
        palette,
    );
    let mut rows = column![
        setting_row(
            tr!("settings-exe"),
            text_field(
                &tr!("settings-exe-placeholder"),
                &values.exe,
                locked,
                move |exe| target_event(target, TargetEdit::Exe(exe)),
                palette
            ),
            Some(press::secondary(
                format!("{owner}-browse-exe"),
                tr!("pages-browse"),
                !locked,
                send(Event::BrowsePath(Some(target.to_owned()), false)),
                palette,
            )),
            palette,
        ),
        setting_row(
            tr!("settings-args"),
            Chips {
                id: format!("{owner}-arguments"),
                items: &values.args,
                input: editor.target_args_input(target),
                placeholder: tr!("settings-args-placeholder").into(),
                error: None,
                on_input: Box::new(move |value| target_event(target, TargetEdit::ArgsInput(value))),
                on_add: target_event(target, TargetEdit::ArgsAdd),
                on_remove: Box::new(move |index| {
                    target_event(target, TargetEdit::ArgsRemove(index))
                }),
                keyed: chip_keyed,
                enabled: !locked,
            }
            .view(palette),
            None,
            palette,
        ),
    ]
    .spacing(12);
    let default = (form.draft.targets.len() > 1).then(|| {
        switch_row(
            format!("{owner}-default"),
            tr!("settings-default"),
            is_default,
            None,
            move |on| target_event(target, TargetEdit::Default(on)),
            None,
            locked,
            palette,
        )
    });
    rows = rows.push(with_slot(cwd, default, 12.0));
    // A hand-written entry in a portable folder can still be turned off.
    let refusal = editor.desktop_refusal().filter(|_| !values.desktop);
    if caps.has(Feature::DesktopEntries) {
        let entry = switch_row(
            format!("{owner}-desktop"),
            tr!("settings-desktop-entry"),
            values.desktop,
            None,
            move |on| target_event(target, TargetEdit::Desktop(on)),
            None,
            locked || refusal.is_some(),
            palette,
        );
        let refusal = refusal.map(|refusal| text(refusal).size(13).color(palette.muted).into());
        rows = rows.push(with_slot(entry, refusal, 12.0));
    }
    rows = rows.push(setting_row(
        tr!("settings-entry-name"),
        text_field(
            target,
            &values.name,
            locked,
            move |value| target_event(target, TargetEdit::Name(value)),
            palette,
        ),
        None,
        palette,
    ));
    let switches: &[Switch] = if info.native {
        &[Switch::Gamemode, Switch::Mangohud]
    } else {
        &Switch::ALL
    };
    for switch in switches.iter().filter(|switch| caps.has(switch.feature())) {
        let (on, source) = form.target_switch(target, *switch, &info.inherited);
        rows = rows.push(switch_row(
            format!("{owner}-{}", switch.key()),
            switch.label(),
            on,
            Some(source),
            move |on| target_event(target, TargetEdit::Switch(*switch, on)),
            (source == Source::Here).then(|| target_event(target, TargetEdit::Reset(*switch))),
            locked,
            palette,
        ));
    }
    let (on, source) = form.target_gamescope(target);
    let gamescope = caps.has(Feature::Gamescope);
    if gamescope {
        rows = rows.push(switch_row(
            format!("{owner}-gamescope"),
            tr!("settings-gamescope"),
            on,
            Some(source),
            move |on| target_event(target, TargetEdit::Gamescope(on)),
            (source == Source::Here).then(|| target_event(target, TargetEdit::GamescopeReset)),
            locked,
            palette,
        ));
    }
    if let Some(fields) = form.target_fields(target).filter(|_| gamescope) {
        if source == Source::Here {
            rows = rows.push(indented(gamescope_fields(
                &owner,
                page.menu.as_ref(),
                fields,
                editor.target_gamescope_args_input(target),
                locked,
                palette,
                move |edit| {
                    Event::Target(
                        owned(),
                        match edit {
                            FieldEdit::Text(field, value) => TargetEdit::FieldText(field, value),
                            FieldEdit::Choice(field, choice) => {
                                TargetEdit::FieldChoice(field, choice)
                            }
                            FieldEdit::GrabCursor(on) => TargetEdit::GrabCursor(on),
                            FieldEdit::ArgsInput(value) => TargetEdit::GamescopeArgsInput(value),
                            FieldEdit::ArgsAdd => TargetEdit::GamescopeArgsAdd,
                            FieldEdit::ArgsRemove(index) => TargetEdit::GamescopeArgsRemove(index),
                        },
                    )
                },
            )));
        } else {
            rows = rows.push(indented(inherited_fields(fields, target, locked, palette)));
        }
    }
    if values.own_hooks {
        rows = rows.push(
            text(tr!("settings-target-own-hooks"))
                .size(13)
                .color(palette.muted),
        );
    }
    rows = rows.push(remove_target(name, editor, caps, target, locked, palette));
    rows.into()
}

/// The environment's gamescope fields a target runs with, shown read-only.
/// Its own table would replace them all, so editing starts from a copy.
fn inherited_fields<'a>(
    fields: &GamescopeFields,
    target: &'a str,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(6);
    let mut any = false;
    for field in Field::ALL {
        let value = match field {
            Field::Filter | Field::Scaler | Field::Window => {
                fields.choice(field).0.map(str::to_owned)
            }
            Field::GrabCursor => fields.grab_cursor.then(|| tr!("settings-value-on")),
            Field::Args => (!fields.args.is_empty()).then(|| fields.args.join(" ")),
            _ => Some(fields.text(field).to_owned()).filter(|value| !value.is_empty()),
        };
        if let Some(value) = value {
            any = true;
            rows = rows.push(
                row![
                    text(field.label())
                        .color(palette.muted)
                        .width(LABEL_WIDTH - 24.0),
                    text(value).color(palette.muted),
                ]
                .spacing(12),
            );
        }
    }
    if !any {
        rows = rows.push(
            text(tr!("settings-gamescope-inherited-empty"))
                .size(13)
                .color(palette.muted),
        );
    }
    rows.push(press::secondary(
        format!("{}-edit-here", target_id(target)),
        tr!("settings-edit-here"),
        !locked,
        Press::then(
            target_event(target, TargetEdit::GamescopeHere),
            Some(field_id(&target_id(target), Field::ALL[0]).into()),
        ),
        palette,
    ))
    .into()
}

fn remove_target<'a>(
    name: &'a str,
    editor: &'a Editor,
    caps: Capabilities,
    target: &'a str,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let button_row = |content: Element<'a, Message>| -> Element<'a, Message> {
        row![Space::new().width(Fill), content]
            .spacing(8)
            .align_y(Center)
            .into()
    };
    if editor.removing.as_deref() != Some(target) {
        return button_row(press::secondary(
            format!("{}-remove", target_id(target)),
            tr!("settings-remove-target"),
            !locked,
            Press::then(
                target_event(target, TargetEdit::AskRemove),
                Some(format!("{}-keep", target_id(target)).into()),
            ),
            palette,
        ));
    }
    // Only what's saved has art or an entry on disk.
    let saved = editor.form.loaded.targets.get(target);
    let mut lines = column![
        text(tr!(
            "settings-remove-target-ask",
            target = target,
            name = name
        ))
        .color(palette.foreground)
    ]
    .spacing(4);
    if let Some(saved) = saved.filter(|saved| saved.desktop && caps.has(Feature::DesktopEntries)) {
        let entry = if saved.name.is_empty() {
            target
        } else {
            saved.name.as_str()
        };
        lines = lines.push(
            text(tr!("settings-remove-target-entry", entry = entry))
                .size(13)
                .color(palette.muted),
        );
    }
    if let Some(art) = editor
        .info
        .target_art
        .get(target)
        .filter(|_| saved.is_some())
    {
        lines = lines.push(
            text(tr!("settings-remove-target-art", art = art.as_str()))
                .size(13)
                .color(palette.muted),
        );
    }
    lines = lines.push(
        text(tr!("settings-remove-target-kept"))
            .size(13)
            .color(palette.muted),
    );
    let actions = row![
        Space::new().width(Fill),
        press::secondary(
            format!("{}-keep", target_id(target)),
            tr!("settings-keep-target"),
            true,
            Press::then(
                send(Event::KeepTarget),
                Some(format!("{}-remove", target_id(target)).into()),
            ),
            palette,
        ),
        press::accent(
            format!("{}-confirm", target_id(target)),
            tr!("pages-remove"),
            palette.danger,
            !locked,
            target_event(target, TargetEdit::Remove),
        ),
    ]
    .spacing(8)
    .align_y(Center);
    container(lines.push(actions).spacing(8))
        .padding(12)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(palette.surface)
                .border(border::rounded(6).width(1).color(palette.danger))
        })
        .into()
}

fn add_target(
    editor: &Editor,
    locked: bool,
    resolving: bool,
    palette: Palette,
) -> Element<'_, Message> {
    if !editor.add_open {
        return press::secondary(
            ADD_TARGET_ID,
            tr!("settings-add-target"),
            true,
            Press::then(send(Event::AddOpen(true)), Some(ADD_NAME_ID.into())),
            palette,
        );
    }
    let muted =
        |line: String| -> Element<'_, Message> { text(line).size(13).color(palette.muted).into() };
    let mut rows = column![
        text(tr!("settings-add-target-title"))
            .font(crate::fonts::semibold())
            .color(palette.foreground)
    ]
    .spacing(10);
    // One child whatever the scan finds, so what follows keeps its focus
    // when it lands, and the held back button does as the list grows.
    let mut found = column![].spacing(10);
    let mut toggle = None;
    match &editor.scan {
        _ if editor.info.native => {
            found = found.push(muted(tr!("settings-add-native")));
        }
        None | Some(Scan::Scanning) => {
            found = found.push(muted(tr!("settings-add-scanning")));
        }
        Some(Scan::NoPrefix) => {
            found = found.push(muted(tr!("settings-add-no-prefix")));
        }
        Some(Scan::Failed(error)) => {
            found = found.push(text(error.whole()).size(13).color(palette.danger));
        }
        Some(Scan::Programs {
            programs,
            held_back,
            unreadable,
        }) => {
            for notice in unreadable {
                found = found.push(muted(notice.whole()));
            }
            let mut shown: Vec<_> = programs.iter().collect();
            if editor.show_held_back {
                shown.extend(held_back);
            }
            if shown.is_empty() {
                found = found.push(muted(tr!("settings-add-nothing-found")));
            }
            for (index, program) in shown.into_iter().enumerate() {
                found = found.push(
                    row![
                        text(program.name.as_str())
                            .color(palette.foreground)
                            .width(LABEL_WIDTH),
                        text(program.exe.as_str())
                            .size(13)
                            .color(palette.muted)
                            .width(Fill),
                        press::secondary(
                            format!("settings-pick-{index}"),
                            tr!("settings-pick"),
                            !locked,
                            send(Event::ProgramPicked(program.clone())),
                            palette,
                        ),
                    ]
                    .spacing(12)
                    .align_y(Center),
                );
            }
            if !held_back.is_empty() {
                let label = if editor.show_held_back {
                    tr!("settings-hide-held-back")
                } else {
                    tr!("settings-show-held-back", count = held_back.len())
                };
                toggle = Some(press::secondary(
                    "settings-held-back",
                    label,
                    true,
                    send(Event::ShowHeldBack(!editor.show_held_back)),
                    palette,
                ));
            }
        }
    }
    rows = rows.push(with_slot(found.into(), toggle, 10.0));
    let new = &editor.new_target;
    let can_add = !locked && !resolving && editor.can_add_target();
    let path_hint = if editor.info.native {
        tr!("settings-add-path-hint-native")
    } else {
        tr!("settings-add-path-hint")
    };
    let name = text_input(&tr!("settings-add-name-placeholder"), &new.name)
        .id(ADD_NAME_ID)
        .on_input_maybe((!locked).then_some(|name| send(Event::NewTargetName(name))))
        .on_submit_maybe(can_add.then(|| send(Event::TargetAdd)))
        .width(Fill)
        .padding([6, 10])
        .style(move |_, status| input_style(palette, status));
    let problem = editor
        .form
        .new_target_problem(&new.name)
        .map(|problem| text(problem).size(12).color(palette.danger).into());
    rows = rows.push(with_slot(
        setting_row(
            tr!("settings-name"),
            tab_field(name, !locked),
            None,
            palette,
        ),
        problem,
        10.0,
    ));
    let path = text_input(&path_hint, &new.path)
        .on_input_maybe((!locked).then_some(|path| send(Event::NewTargetPath(path))))
        .on_submit_maybe(can_add.then(|| send(Event::TargetAdd)))
        .width(Fill)
        .padding([6, 10])
        .style(move |_, status| input_style(palette, status));
    let mut notes: Vec<Element<'_, Message>> = Vec::new();
    if let Some(error) = &editor.add_error {
        notes.push(text(error.whole()).size(12).color(palette.danger).into());
    }
    if let Some(name) = editor.duplicate_target() {
        notes.push(
            text(tr!("settings-add-exe-used", name = name))
                .size(12)
                .color(palette.muted)
                .into(),
        );
    }
    rows = rows.push(with_slot(
        setting_row(
            tr!("settings-exe"),
            tab_field(path, !locked),
            Some(press::secondary(
                "settings-add-browse",
                tr!("pages-browse"),
                !locked,
                send(Event::BrowsePath(None, false)),
                palette,
            )),
            palette,
        ),
        (!notes.is_empty()).then(|| stacked(notes, 10.0).into()),
        10.0,
    ));
    let checking = if resolving {
        tr!("pages-checking")
    } else {
        String::new()
    };
    rows = rows.push(
        row![
            text(checking).size(13).color(palette.muted),
            Space::new().width(Fill),
            press::secondary(
                "settings-add-cancel",
                tr!("pages-cancel"),
                true,
                Press::then(send(Event::AddOpen(false)), Some(ADD_TARGET_ID.into())),
                palette,
            ),
            press::accent(
                "settings-add-confirm",
                tr!("settings-add"),
                palette.primary,
                can_add,
                send(Event::TargetAdd)
            ),
        ]
        .spacing(8)
        .align_y(Center),
    );
    container(rows)
        .padding(12)
        .width(Fill)
        .style(move |_| {
            container::Style::default()
                .background(palette.background)
                .border(border::rounded(6).width(1).color(palette.border))
        })
        .into()
}

pub(super) fn build_id(component: Component) -> String {
    format!("settings-build-{}", component.as_str())
}

fn components<'a>(
    name: &'a str,
    editor: &'a Editor,
    menu: Option<&Menu>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(12);
    let mut notes = Vec::new();
    for component in Component::ALL {
        let selected = Build(editor.form.draft.build(component).map(str::to_owned));
        let is_set = selected.0.is_some();
        let control: Element<'_, Message> = if locked || !editor.build_enabled(name, component) {
            locked_choice(&selected.to_string(), palette)
        } else {
            let installed = match component {
                Component::Dxvk => &editor.info.dxvk_builds,
                Component::Vkd3d => &editor.info.vkd3d_builds,
            };
            let choices = form::build_choices(installed, selected.0.as_deref());
            choice(
                menu,
                build_id(component),
                choices,
                Some(&selected),
                move |build| Event::BuildPicked(component, build),
                palette,
            )
        };
        let refused = editor.build_refusal(name, component).is_some();
        let note: Option<Element<'_, Message>> = if refused && is_set {
            // Core refuses every save while this is set, so removing it is
            // the one thing left to do with it.
            Some(press::secondary(
                format!("{}-remove", build_id(component)),
                tr!("pages-remove"),
                !locked,
                send(Event::BuildRemoved(component)),
                palette,
            ))
        } else {
            (component == Component::Vkd3d && !editor.form.vkd3d_enabled()).then(|| {
                text(tr!("settings-needs-dxvk"))
                    .size(13)
                    .color(palette.muted)
                    .into()
            })
        };
        rows = rows.push(setting_row(
            super::form::component_label(component),
            control,
            note,
            palette,
        ));
        notes.extend(editor.build_refusal(name, component));
    }
    for note in notes {
        rows = rows.push(text(note).size(13).color(palette.muted));
    }
    if let Some(refusal) = &editor.build_refusal {
        rows = rows.push(text(refusal).size(13).color(palette.danger));
    }
    rows.into()
}

/// The tags' chips, which `chips` makes their ids from.
pub(super) const TAGS_ID: &str = "settings-tags";

fn list_chips(editor: &Editor, list: List, locked: bool, palette: Palette) -> Element<'_, Message> {
    let items = editor.form.draft.list(list);
    let input = editor.list_input(list);
    Chips {
        id: match list {
            List::Winetricks => "settings-winetricks",
            List::Tags => TAGS_ID,
        }
        .to_owned(),
        items,
        input,
        placeholder: match list {
            List::Winetricks => tr!("settings-winetricks-placeholder"),
            List::Tags => tr!("settings-tags-placeholder"),
        }
        .into(),
        error: list.problem(items, input).map(Saying::plain),
        on_input: Box::new(move |value| send(Event::ListInput(list, value))),
        on_add: send(Event::ListAdd(list)),
        on_remove: Box::new(move |index| send(Event::ListRemove(list, index))),
        keyed: chip_keyed,
        enabled: !locked,
    }
    .view(palette)
}

fn chip_keyed(message: Message, focus: iced::widget::Id) -> Message {
    press::keyed(message, Some(focus))
}

const ENV_KEY_WIDTH: f32 = 220.0;

/// The focus ids of a variable's name field and x.
pub(super) fn env_name_id(index: usize) -> String {
    format!("settings-env-{index}-name")
}
pub(super) fn env_remove_id(index: usize) -> String {
    format!("settings-env-{index}-remove")
}

fn env_rows<'a>(
    env: &'a [form::EnvRow],
    new: &'a form::EnvRow,
    problems: Vec<Option<String>>,
    new_problem: Option<String>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(8);
    let (name_placeholder, value_placeholder) = (
        tr!("settings-env-name-placeholder"),
        tr!("settings-env-value-placeholder"),
    );
    let field = |placeholder: &str, value: &str, width: iced::Length| {
        text_input(placeholder, value)
            .width(width)
            .padding([6, 10])
            .style(move |_, status| input_style(palette, status))
    };
    for (index, (row, problem)) in env.iter().zip(problems).enumerate() {
        let name = field(&name_placeholder, &row.key, ENV_KEY_WIDTH.into())
            .id(env_name_id(index))
            .on_input_maybe((!locked).then_some(move |key| send(Event::EnvKey(index, key))));
        let value = field(&value_placeholder, &row.value, Fill)
            .on_input_maybe((!locked).then_some(move |value| send(Event::EnvValue(index, value))));
        // The next variable takes this one's place, and its id.
        let next = if index + 1 < env.len() {
            env_remove_id(index)
        } else {
            NEW_ENV_ID.to_owned()
        };
        let line = row![
            tab_field(name, !locked),
            tab_field(value, !locked),
            press::secondary(
                env_remove_id(index),
                "x",
                !locked,
                Press::then(send(Event::EnvRemove(index)), Some(next.into())),
                palette,
            ),
        ]
        .spacing(8)
        .align_y(Center);
        let problem = problem.map(|problem| text(problem).size(12).color(palette.danger).into());
        rows = rows.push(with_slot(line.into(), problem, 8.0));
    }
    let problem = (!new.key.is_empty() || !new.value.is_empty())
        .then_some(new_problem)
        .flatten();
    let can_add = !locked && problem.is_none() && !new.key.is_empty();
    let name = field(&name_placeholder, &new.key, ENV_KEY_WIDTH.into())
        .id(NEW_ENV_ID)
        .on_input_maybe((!locked).then_some(|key| send(Event::NewEnvKey(key))))
        .on_submit_maybe(can_add.then(|| send(Event::EnvAdd)));
    let value = field(&value_placeholder, &new.value, Fill)
        .on_input_maybe((!locked).then_some(|value| send(Event::NewEnvValue(value))))
        .on_submit_maybe(can_add.then(|| send(Event::EnvAdd)));
    let line = row![
        tab_field(name, !locked),
        tab_field(value, !locked),
        press::secondary(
            "settings-env-add",
            "+",
            can_add,
            Press::then(send(Event::EnvAdd), Some(env_name_id(env.len()).into())),
            palette,
        ),
    ]
    .spacing(8)
    .align_y(Center);
    // A value typed before its name isn't an error yet.
    let problem = problem
        .filter(|_| !new.key.is_empty())
        .map(|problem| text(problem).size(12).color(palette.danger).into());
    // In a slot as the rows above are, so the typing goes on in the new
    // variable's field when Enter adds it.
    rows.push(with_slot(line.into(), problem, 8.0)).into()
}

/// The environment's three hooks. A target's own hooks aren't edited here,
/// so the section names the targets these don't reach.
fn hooks(editor: &Editor, locked: bool, palette: Palette) -> Element<'_, Message> {
    let draft = &editor.form.draft;
    let mut rows = column![
        text(tr!("settings-hooks-note"))
            .size(13)
            .color(palette.muted)
    ]
    .spacing(12);
    let own = draft.targets_with_own_hooks();
    if !own.is_empty() {
        rows = rows.push(
            text(tr!(
                "settings-hooks-targets",
                targets = crate::downloads_page::join(&own)
            ))
            .size(13)
            .color(palette.muted),
        );
    }
    for hook in Hook::ALL {
        let control = match draft.hook(hook) {
            HookText::Line(line) => text_field(
                "",
                line,
                locked,
                move |value| send(Event::Hook(hook, value)),
                palette,
            ),
            // As tall as a field, so the three rows keep an even pitch.
            HookText::SeveralLines => container(
                text(tr!("settings-hook-several-lines"))
                    .size(13)
                    .color(palette.muted),
            )
            .height(field_height())
            .align_y(Center)
            .into(),
        };
        rows = rows.push(setting_row(hook.label(), control, None, palette));
    }
    rows.into()
}

fn advanced(editor: &Editor, locked: bool, palette: Palette) -> Element<'_, Message> {
    let draft = &editor.form.draft;
    let info = &editor.info;
    let muted = |value: &str| -> Element<'_, Message> {
        text(value.to_owned()).color(palette.muted).into()
    };
    let unset = tr!("settings-unset");
    let field = |value: &str, id: &'static str, on_input: fn(String) -> Event| {
        let input = text_input(&unset, value)
            .id(id)
            .on_input_maybe((!locked).then_some(move |value| send(on_input(value))))
            .width(Fill)
            .padding([6, 10])
            .style(move |_, status| input_style(palette, status));
        tab_field(input, !locked)
    };
    let kind = if info.native {
        tr!("settings-kind-native")
    } else {
        tr!("settings-kind-wine")
    };
    let mut rows = column![setting_row(
        tr!("settings-kind"),
        muted(&kind),
        None,
        palette
    )]
    .spacing(12);
    if !info.native {
        rows = rows.push(setting_row(
            tr!("settings-prefix"),
            field(&draft.prefix, PREFIX_ID, Event::Prefix),
            None,
            palette,
        ));
        if let Some(problem) = editor.form.prefix_problem() {
            rows = rows.push(text(problem).size(12).color(palette.danger));
        }
    }
    if editor.protonfixes_shown() {
        rows = rows.push(setting_row(
            tr!("settings-game-id"),
            field(&draft.gameid, GAME_ID_ID, Event::GameId),
            None,
            palette,
        ));
        rows = rows.push(setting_row(
            tr!("settings-store"),
            field(&draft.store, STORE_ID, Event::Store),
            None,
            palette,
        ));
    }
    if let Some(heroic_id) = &info.heroic_id {
        rows = rows.push(setting_row(
            tr!("settings-heroic-id"),
            muted(heroic_id),
            None,
            palette,
        ));
    }
    rows.into()
}

/// A gamescope field edit, mapped to the page event for the environment or
/// a target.
enum FieldEdit {
    Text(Field, String),
    Choice(Field, Choice),
    GrabCursor(bool),
    ArgsInput(String),
    ArgsAdd,
    ArgsRemove(usize),
}

fn field_id(owner: &str, field: Field) -> String {
    format!("{owner}-gamescope-{}", field.key())
}

/// `owner` starts the controls' ids, since a target's card has these fields
/// too. `menu` is the page's open list.
fn gamescope_fields<'a>(
    owner: &str,
    menu: Option<&Menu>,
    fields: &'a GamescopeFields,
    args_input: &'a str,
    locked: bool,
    palette: Palette,
    on: impl Fn(FieldEdit) -> Event + Clone + 'a,
) -> Element<'a, Message> {
    let unset = tr!("settings-unset");
    let mut rows = Column::new().spacing(10);
    for field in Field::ALL {
        let on = on.clone();
        let control: Element<'_, Message> = match field {
            Field::Filter | Field::Scaler | Field::Window if locked => {
                locked_choice(&fields.choice(field).to_string(), palette)
            }
            Field::Filter | Field::Scaler | Field::Window => {
                let options: Vec<Choice> = std::iter::once(Choice(None))
                    .chain(field.choices().into_iter().map(|value| Choice(Some(value))))
                    .collect();
                choice(
                    menu,
                    field_id(owner, field),
                    options,
                    Some(&fields.choice(field)),
                    move |choice| on(FieldEdit::Choice(field, choice)),
                    palette,
                )
            }
            Field::GrabCursor => switch(
                field_id(owner, field),
                fields.grab_cursor,
                move |on_| send(on(FieldEdit::GrabCursor(on_))),
                locked,
            ),
            Field::Args => {
                let add = send(on(FieldEdit::ArgsAdd));
                let input = on.clone();
                Chips {
                    id: format!("{owner}-gamescope-args"),
                    items: &fields.args,
                    input: args_input,
                    placeholder: tr!("settings-gamescope-args-placeholder").into(),
                    error: None,
                    on_input: Box::new(move |value| send(input(FieldEdit::ArgsInput(value)))),
                    on_add: add,
                    on_remove: Box::new(move |index| send(on(FieldEdit::ArgsRemove(index)))),
                    keyed: chip_keyed,
                    enabled: !locked,
                }
                .view(palette)
            }
            _ => {
                let input = text_input(&unset, fields.text(field))
                    .id(field_id(owner, field))
                    .on_input_maybe(
                        (!locked).then_some(move |value| send(on(FieldEdit::Text(field, value)))),
                    )
                    .width(CONTROL_WIDTH)
                    .padding([6, 10])
                    .style(move |_, status| input_style(palette, status));
                tab_field(input, !locked)
            }
        };
        rows = rows.push(labeled(
            text(field.label())
                .color(palette.muted)
                .width(LABEL_WIDTH - 24.0),
            control,
            None,
        ));
    }
    rows.into()
}

pub(super) fn section<'a>(
    title: impl text::IntoFragment<'a>,
    content: Element<'a, Message>,
    palette: Palette,
) -> Element<'a, Message> {
    column![
        section_heading(title, palette),
        grouped_section(content, palette),
    ]
    .spacing(8)
    .into()
}

pub(super) fn setting_row<'a>(
    label: impl text::IntoFragment<'a>,
    control: Element<'a, Message>,
    note: Option<Element<'a, Message>>,
    palette: Palette,
) -> Element<'a, Message> {
    labeled(
        text(label).color(palette.foreground).width(LABEL_WIDTH),
        control,
        note,
    )
}

/// A label beside its control and note. A control that is fixed wide or
/// fills folds under the label when the line is too narrow for it, so it
/// never squeezes to nothing. One that sizes to its content (chips, text)
/// keeps the plain row, which already gives it whatever the label leaves.
fn labeled<'a>(
    label: impl Into<Element<'a, Message>>,
    control: Element<'a, Message>,
    note: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let width = control.as_widget().size().width;
    if matches!(width, Length::Fixed(_)) || width.fill_factor() > 0 {
        return fold_row(label.into(), control, note, CONTROL_WIDTH);
    }
    let mut line = row![label.into(), control].spacing(12).align_y(Center);
    if let Some(note) = note {
        line = line.push(note);
    }
    line.into()
}

#[allow(clippy::too_many_arguments)]
fn switch_row<'a>(
    id: impl Into<String>,
    label: impl text::IntoFragment<'a>,
    on: bool,
    source: Option<Source>,
    toggle: impl Fn(bool) -> Message + 'a,
    reset: Option<Message>,
    locked: bool,
    palette: Palette,
) -> Element<'a, Message> {
    let id = id.into();
    let label = text(label).color(palette.foreground).width(LABEL_WIDTH);
    let switch = container(switch(id.clone(), on, toggle, locked)).width(SWITCH_WIDTH);
    let shown = text(source.map(Source::label).unwrap_or_default())
        .size(13)
        .color(palette.muted)
        .width(SOURCE_WIDTH);
    // Such a row ends at its switch, so nothing needs to fold.
    if source.is_none() {
        return row![label, switch, shown]
            .spacing(12)
            .align_y(Center)
            .into();
    }
    // Only an overridden row can go back to inheriting.
    let reset = reset.map(|reset| {
        press::secondary(
            format!("{id}-reset"),
            tr!("pages-reset"),
            !locked,
            Press::then(reset, Some(id.into())),
            palette,
        )
    });
    let note = row![shown, reset].spacing(12).align_y(Center).wrap();
    fold_row(label.into(), switch.into(), Some(note.into()), SWITCH_WIDTH)
}

fn leave_prompt(palette: Palette) -> Element<'static, Message> {
    let card = container(
        column![
            text(tr!("settings-leave-title"))
                .size(16)
                .font(crate::fonts::semibold())
                .color(palette.foreground),
            row![
                Space::new().width(Fill),
                press::secondary(
                    press::KEEP_EDITING_ID,
                    tr!("settings-keep-editing"),
                    true,
                    send(Event::KeepEditing),
                    palette,
                ),
                press::accent(
                    press::DISCARD_ID,
                    tr!("pages-discard"),
                    palette.danger,
                    true,
                    send(Event::Discard)
                ),
            ]
            .spacing(8)
            .align_y(Center),
        ]
        .spacing(16),
    )
    .width(380)
    .padding(20)
    .style(move |_| {
        container::Style::default()
            .background(palette.background)
            .border(border::rounded(8).width(1).color(palette.border))
    });
    opaque(
        container(card)
            .center(Fill)
            .style(|_| container::Style::default().background(Color::BLACK.scale_alpha(0.5))),
    )
}

fn divider(palette: Palette) -> Element<'static, Message> {
    container(Space::new())
        .width(Fill)
        .height(1)
        .style(move |_| container::Style::default().background(palette.border))
        .into()
}

/// A pick list's value while the page is locked, since iced's pick list has
/// no disabled state.
pub(super) fn locked_choice(value: &str, palette: Palette) -> Element<'static, Message> {
    container(text(value.to_owned()).color(palette.muted))
        .width(CONTROL_WIDTH)
        .padding([5, 10])
        .style(move |_| {
            container::Style::default()
                .background(palette.surface)
                .border(border::rounded(4).width(1).color(palette.border))
        })
        .into()
}
