use super::*;
use form::{Hook, HookText};
use wineo_core::config::{EnvironmentConfig, HooksSetting};

const STEAM_GAME: &str =
    "# a Steam game\nkind = 'proxied'\nlauncher = 'steam'\napp_id = '1086940'\n";

fn text(paths: &Paths) -> String {
    fs::read_to_string(paths.environment_config("game")).unwrap()
}

fn saved_hooks(paths: &Paths) -> Option<HooksSetting> {
    let path = paths.environment_config("game");
    EnvironmentConfig::parse(&path, &fs::read_to_string(&path).unwrap())
        .unwrap()
        .hooks
}

fn hook(page: &mut Page, paths: &Paths, hook: Hook, value: &str) {
    let _ = page.update(paths, Event::Hook(hook, value.to_owned()));
}

fn shown(page: &Page, hook: Hook) -> &HookText {
    editor(page).form.draft.hook(hook)
}

/// Saves the draft and lands the reload, so the page reads what was written.
fn save_and_reload(page: &mut Page, paths: &Paths) {
    let applied = apply(page, paths);
    assert!(applied.failed.is_none(), "{:?}", applied.failed);
    saved(page, paths, &[], None);
    land(page, paths);
    assert!(!page.is_dirty(), "{:?}", editor(page).form.edits());
}

fn position(texts: &[String], wanted: &str) -> usize {
    texts
        .iter()
        .position(|text| text == wanted)
        .unwrap_or_else(|| panic!("{wanted:?} not in {texts:?}"))
}

#[test]
fn each_page_sets_and_clears_all_three_hooks() {
    for (original, after) in [
        (GAME, "Environment variables"),
        (NATIVE_GAME, "Environment variables"),
        (STEAM_GAME, "Tags"),
    ] {
        let (_root, paths) = setup();
        write(&paths, original);
        let mut page = page(&paths);
        let texts = page_texts(&page, &paths);
        let heading = position(&texts, "Hooks");
        assert!(position(&texts, after) < heading, "{texts:?}");
        if original != STEAM_GAME {
            assert!(heading < position(&texts, "Targets"), "{texts:?}");
        }
        assert_eq!(texts[heading + 1], "Shell commands, run with sh -c.");
        assert_eq!(
            [Hook::Before, Hook::Started, Hook::After].map(|hook| position(&texts, &hook.label())),
            [heading + 2, heading + 3, heading + 4],
        );
        for each in Hook::ALL {
            assert_eq!(shown(&page, each), &HookText::default());
        }

        hook(&mut page, &paths, Hook::Before, "mount /mnt/games");
        hook(&mut page, &paths, Hook::Started, " comet --token \"$T\" ");
        hook(&mut page, &paths, Hook::After, "umount /mnt/games");
        assert_eq!(page.changes(), 3);
        assert!(page.can_save(), "{:?}", page.problem());
        let edits = editor(&page).form.edits();
        assert_eq!(
            edits.pairs,
            [
                ("hooks.before".to_owned(), "mount /mnt/games".to_owned()),
                (
                    "hooks.started".to_owned(),
                    " comet --token \"$T\" ".to_owned()
                ),
                ("hooks.after".to_owned(), "umount /mnt/games".to_owned()),
            ]
        );
        assert!(edits.unset.is_empty());
        save_and_reload(&mut page, &paths);
        let written = text(&paths);
        assert!(written.starts_with(original), "{written}");
        let Some(HooksSetting::On(hooks)) = saved_hooks(&paths) else {
            panic!("{written}");
        };
        assert_eq!(hooks.before.as_deref(), Some("mount /mnt/games"));
        assert_eq!(hooks.started.as_deref(), Some(" comet --token \"$T\" "));
        assert_eq!(hooks.after.as_deref(), Some("umount /mnt/games"));
        assert_eq!(
            shown(&page, Hook::Started),
            &HookText::Line(" comet --token \"$T\" ".to_owned())
        );

        hook(&mut page, &paths, Hook::Started, "");
        assert_eq!(page.changes(), 1);
        let edits = editor(&page).form.edits();
        assert!(edits.pairs.is_empty());
        assert_eq!(edits.unset, ["hooks.started"]);
        save_and_reload(&mut page, &paths);
        let Some(HooksSetting::On(hooks)) = saved_hooks(&paths) else {
            panic!("{}", text(&paths));
        };
        assert_eq!(hooks.started, None);
        assert!(hooks.before.is_some() && hooks.after.is_some());
    }
}

#[test]
fn only_spaces_is_no_hook() {
    let (_root, paths) = setup();
    write(&paths, &format!("{NATIVE_GAME}\n[hooks]\nafter = 'sync'\n"));
    let mut page = page(&paths);
    hook(&mut page, &paths, Hook::Before, "   ");
    assert_eq!(page.changes(), 0);
    assert!(!page.is_dirty());
    assert_eq!(editor(&page).form.edits(), form::Edits::default());

    hook(&mut page, &paths, Hook::After, "  ");
    hook(&mut page, &paths, Hook::Started, "notify-send hi");
    assert_eq!(page.changes(), 2);
    let edits = editor(&page).form.edits();
    assert_eq!(
        edits.pairs,
        [("hooks.started".to_owned(), "notify-send hi".to_owned())]
    );
    assert_eq!(edits.unset, ["hooks.after"]);
    save_and_reload(&mut page, &paths);
    let Some(HooksSetting::On(hooks)) = saved_hooks(&paths) else {
        panic!("{}", text(&paths));
    };
    assert_eq!(
        (hooks.before, hooks.started.as_deref(), hooks.after),
        (None, Some("notify-send hi"), None)
    );
}

#[test]
fn clearing_every_hook_removes_the_whole_table() {
    for base in [GAME, NATIVE_GAME, STEAM_GAME] {
        clear_every_hook(base);
    }
}

fn clear_every_hook(base: &str) {
    let (_root, paths) = setup();
    write(
        &paths,
        &format!("{base}\n# mine\n[hooks]\nbefore = 'a'\nafter = 'b' # sync\n"),
    );
    let mut page = page(&paths);
    hook(&mut page, &paths, Hook::Before, "");
    hook(&mut page, &paths, Hook::After, " ");
    assert_eq!(page.changes(), 2);
    let edits = editor(&page).form.edits();
    assert!(edits.pairs.is_empty());
    assert_eq!(edits.unset, ["hooks"]);
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert!(!written.contains("hooks"), "{written}");
    assert!(written.starts_with(base), "{written}");
    assert_eq!(saved_hooks(&paths), None);
}

#[test]
fn hooks_false_shows_empty_fields_and_typing_makes_a_table() {
    for base in [NATIVE_GAME, STEAM_GAME] {
        hooks_false(base);
    }
}

fn hooks_false(base: &str) {
    let (_root, paths) = setup();
    let original = format!("{base}hooks = false # none here\n");
    write(&paths, &original);
    let mut page = page(&paths);
    for each in Hook::ALL {
        assert_eq!(shown(&page, each), &HookText::default());
    }
    // A save of something else leaves the `false` alone.
    let _ = page.update(&paths, Event::ListInput(List::Tags, "rpg".into()));
    let _ = page.update(&paths, Event::ListAdd(List::Tags));
    hook(&mut page, &paths, Hook::After, "x");
    hook(&mut page, &paths, Hook::After, "");
    assert_eq!(page.changes(), 1);
    save_and_reload(&mut page, &paths);
    assert!(text(&paths).contains("hooks = false # none here"));
    assert_eq!(saved_hooks(&paths), Some(HooksSetting::Off));

    hook(&mut page, &paths, Hook::Before, "mount /mnt/games");
    assert_eq!(page.changes(), 1);
    assert_eq!(
        editor(&page).form.edits().pairs,
        [("hooks.before".to_owned(), "mount /mnt/games".to_owned())]
    );
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert!(!written.contains("hooks = false"), "{written}");
    let Some(HooksSetting::On(hooks)) = saved_hooks(&paths) else {
        panic!("{written}");
    };
    assert_eq!(hooks.before.as_deref(), Some("mount /mnt/games"));
}

const SEVERAL_LINES: &str = "\n[hooks]\nbefore = '''\nmount /mnt/games\nnotify-send ready\n'''\nstarted = 'comet'\nafter = 'sync'\n";

#[test]
fn a_several_line_hook_is_shown_as_set_and_never_written() {
    for base in [NATIVE_GAME, STEAM_GAME] {
        several_lines(base);
    }
}

fn several_lines(base: &str) {
    let (_root, paths) = setup();
    let original = format!("{base}{SEVERAL_LINES}");
    write(&paths, &original);
    let mut page = page(&paths);
    assert_eq!(shown(&page, Hook::Before), &HookText::SeveralLines);
    let texts = page_texts(&page, &paths);
    let before = position(&texts, "Before launch");
    assert_eq!(texts[before + 1], "Set in the config (several lines).");
    assert_eq!(
        texts
            .iter()
            .filter(|text| *text == "Set in the config (several lines).")
            .count(),
        1
    );

    hook(&mut page, &paths, Hook::Before, "typed");
    assert_eq!(shown(&page, Hook::Before), &HookText::SeveralLines);
    assert!(!page.is_dirty());

    // Clearing the other two leaves it, rather than the whole table going.
    hook(&mut page, &paths, Hook::Started, "");
    hook(&mut page, &paths, Hook::After, "");
    assert_eq!(page.changes(), 2);
    let edits = editor(&page).form.edits();
    assert!(edits.pairs.is_empty());
    assert_eq!(edits.unset, ["hooks.started", "hooks.after"]);
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert!(
        written.contains("before = '''\nmount /mnt/games\nnotify-send ready\n'''"),
        "{written}"
    );
    let Some(HooksSetting::On(hooks)) = saved_hooks(&paths) else {
        panic!("{written}");
    };
    assert_eq!(
        hooks.before.as_deref(),
        Some("mount /mnt/games\nnotify-send ready\n")
    );
    assert_eq!((hooks.started, hooks.after), (None, None));
    assert_eq!(shown(&page, Hook::Before), &HookText::SeveralLines);
}

#[test]
fn a_hook_rewritten_over_several_lines_under_an_edit_asks_for_reload() {
    let (_root, paths) = setup();
    write(&paths, &format!("{NATIVE_GAME}\n[hooks]\nbefore = 'a'\n"));
    let mut page = page(&paths);
    hook(&mut page, &paths, Hook::Before, "typed");
    assert!(page.can_save());
    write(&paths, &format!("{NATIVE_GAME}{SEVERAL_LINES}"));
    check(&mut page, &paths);
    assert!(page.changed_on_disk);
    assert!(!page.can_save());
    let _ = page.update(&paths, Event::Reload);
    land(&mut page, &paths);
    assert!(!page.is_dirty());
    assert_eq!(shown(&page, Hook::Before), &HookText::SeveralLines);
}

const OWN_HOOKS: &str = r#"# my game
schema_version = 1
kind = 'native'

[hooks]
before = 'mount /mnt/games'

[targets.game]
exe = "/usr/bin/game"
default = true

[targets.editor]
exe = "/usr/bin/editor"

# its own
[targets.editor.hooks]
after = 'notify-send "Editor closed"' # told

[targets.server]
exe = "/usr/bin/server"
hooks = false # quiet
"#;

#[test]
fn targets_with_their_own_hooks_are_named_and_marked() {
    let (_root, paths) = setup();
    write(&paths, OWN_HOOKS);
    let mut page = page(&paths);
    let texts = page_texts(&page, &paths);
    let heading = position(&texts, "Hooks");
    assert_eq!(
        texts[heading + 2],
        "These don't apply to editor and server, whose hooks are set in the config."
    );
    let line = "Hooks are set for this target in the config.";
    for name in ["game", "editor", "server"] {
        let _ = page.update(&paths, Event::Card(name.into(), true));
    }
    let texts = page_texts(&page, &paths);
    assert_eq!(texts.iter().filter(|text| *text == line).count(), 2);
    let marked: Vec<usize> = texts
        .iter()
        .enumerate()
        .filter(|(_, text)| *text == line)
        .map(|(at, _)| at)
        .collect();
    let card = |name: &str| {
        position(
            &texts,
            &tr!("settings-target-header", marker = "v", target = name),
        )
    };
    let (editor_card, server_card) = (card("editor"), card("server"));
    assert!(
        editor_card < marked[0] && marked[0] < server_card,
        "{texts:?}"
    );
    assert!(server_card < marked[1], "{texts:?}");

    // One target is named alone, and none drops the line.
    write(&paths, &OWN_HOOKS.replace("hooks = false # quiet\n", ""));
    let page = super::page(&paths);
    let texts = page_texts(&page, &paths);
    assert!(
        texts.contains(
            &"These don't apply to editor, whose hooks are set in the config.".to_owned()
        )
    );
    write(&paths, NATIVE_GAME);
    let page = super::page(&paths);
    assert!(
        !page_texts(&page, &paths)
            .iter()
            .any(|text| text.starts_with("These don't apply"))
    );
}

#[test]
fn a_save_never_touches_a_targets_own_hooks() {
    let (_root, paths) = setup();
    write(&paths, OWN_HOOKS);
    let mut page = page(&paths);
    hook(&mut page, &paths, Hook::Started, "comet");
    target(
        &mut page,
        &paths,
        "editor",
        TargetEdit::Name("Editor".into()),
    );
    target(
        &mut page,
        &paths,
        "server",
        TargetEdit::Switch(Switch::Gamemode, true),
    );
    assert_eq!(page.changes(), 3);
    let edits = editor(&page).form.edits();
    assert_eq!(
        edits.pairs,
        [
            ("hooks.started".to_owned(), "comet".to_owned()),
            ("targets.editor.name".to_owned(), "Editor".to_owned()),
            ("targets.server.gamemode".to_owned(), "true".to_owned()),
        ]
    );
    assert!(edits.unset.is_empty());
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert!(
        written.contains(
            "# its own\n[targets.editor.hooks]\nafter = 'notify-send \"Editor closed\"' # told\n"
        ),
        "{written}"
    );
    assert!(written.contains("hooks = false # quiet\n"), "{written}");

    // Nor does clearing the environment's whole table.
    hook(&mut page, &paths, Hook::Before, "");
    hook(&mut page, &paths, Hook::Started, "");
    assert_eq!(editor(&page).form.edits().unset, ["hooks"]);
    save_and_reload(&mut page, &paths);
    let written = text(&paths);
    assert_eq!(saved_hooks(&paths), None);
    assert!(
        written
            .contains("[targets.editor.hooks]\nafter = 'notify-send \"Editor closed\"' # told\n"),
        "{written}"
    );
    assert!(written.contains("hooks = false # quiet\n"), "{written}");
    let config = wineo_core::environment::Environment::load(&paths, "game")
        .unwrap()
        .config;
    assert!(config.targets["editor"].hooks.is_some());
    assert_eq!(config.targets["server"].hooks, Some(HooksSetting::Off));
    assert_eq!(config.targets["game"].hooks, None);
}

#[test]
fn hook_fields_wait_while_the_page_is_locked() {
    let (_root, paths) = setup();
    write(&paths, NATIVE_GAME);
    let mut page = page(&paths);
    hook(&mut page, &paths, Hook::Before, "a");
    let _ = page.update(&paths, Event::Save);
    assert!(page.locked());
    hook(&mut page, &paths, Hook::After, "b");
    assert_eq!(shown(&page, Hook::After), &HookText::default());
}

/// The section in each of its states, under the pseudo-locale.
#[test]
fn the_hooks_section_is_all_from_catalogs() {
    use crate::language::sweep::Sweep;
    wineo_l10n::with_language("en-x-pseudo", || {
        let mut sweep = Sweep::default();
        for (place, config) in [
            (
                "hooks set over several lines",
                format!("{NATIVE_GAME}{SEVERAL_LINES}"),
            ),
            ("targets with their own hooks", OWN_HOOKS.to_owned()),
            ("a Steam game's hooks", STEAM_GAME.to_owned()),
        ] {
            let (_root, paths) = setup();
            write(&paths, &config);
            let mut page = page(&paths);
            for name in ["game", "editor", "server"] {
                let _ = page.update(&paths, Event::Card(name.into(), true));
            }
            let data = [
                "game",
                "editor",
                "server",
                "/usr/bin/game",
                "/usr/bin/editor",
                "/usr/bin/server",
                "mount /mnt/games",
            ];
            sweep.look(
                place,
                page.view(&paths, crate::theme::Palette::DARK),
                iced::Size::new(900.0, 3000.0),
                &data,
            );
        }
        sweep.done();
    });
}

/// The height of the row labelled `label`, in the page laid out 1000 px wide.
fn row_height(page: &Page, paths: &Paths, label: &str) -> f32 {
    use iced::advanced::Layout;
    use iced::advanced::widget::{Id, Operation};
    use std::sync::{Arc, Mutex};

    struct Labels(Arc<Mutex<Vec<(iced::Rectangle, String)>>>);
    impl Operation for Labels {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn text(&mut self, _id: Option<&Id>, bounds: iced::Rectangle, text: &str) {
            self.0.lock().unwrap().push((bounds, text.to_owned()));
        }
    }
    fn find(layout: Layout<'_>, label: iced::Rectangle, found: &mut Vec<f32>) {
        let children: Vec<_> = layout.children().collect();
        if children.len() >= 2 && children[0].bounds() == label {
            found.push(layout.bounds().height);
        }
        for child in children {
            find(child, label, found);
        }
    }
    let texts = Arc::new(Mutex::new(Vec::new()));
    let mut laid = crate::layout_probe::lay_out(
        page.view(paths, crate::theme::Palette::DARK),
        iced::Size::new(1000.0, 4000.0),
    );
    laid.run(Box::new(Labels(texts.clone())));
    let mut found = Vec::new();
    for (bounds, text) in texts.lock().unwrap().iter() {
        if text == label {
            find(Layout::new(&laid.node), *bounds, &mut found);
        }
    }
    assert_eq!(found.len(), 1, "{label}: {found:?}");
    found[0]
}

#[test]
fn the_several_lines_row_is_as_tall_as_a_field_row() {
    let (_root, paths) = setup();
    write(&paths, &format!("{NATIVE_GAME}{SEVERAL_LINES}"));
    let page = page(&paths);
    assert_eq!(shown(&page, Hook::Before), &HookText::SeveralLines);
    assert_eq!(shown(&page, Hook::Started), &HookText::Line("comet".into()));
    let field = row_height(&page, &paths, &Hook::Started.label());
    for hook in [Hook::After, Hook::Before] {
        let height = row_height(&page, &paths, &hook.label());
        // Lines are summed in f32, so equal rows can differ in the last bit.
        assert!(
            (height - field).abs() < 0.01,
            "{hook:?}: {height} vs {field}"
        );
    }
}
