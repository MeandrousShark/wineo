use std::collections::BTreeSet;

use wineo_l10n::with_language;

use super::*;
use crate::language::{CATALOGS, tr};

/// The id a catalog line starts a message with, as Fluent reads one: at
/// the start of the line, with or without spaces before the `=`.
fn message_id(line: &str) -> Option<&str> {
    let (id, _) = line.split_once('=')?;
    let id = id.trim_end_matches([' ', '\t']);
    let mut chars = id.chars();
    (chars.next()?.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    .then_some(id)
}

/// Every id `help.ftl` defines for `tag`, whatever it is named, so a stray
/// one that isn't a help id shows up as left over here: the usage guard test
/// skips this file because the code names these ids at runtime.
fn catalog_ids(tag: &str) -> Vec<String> {
    CATALOGS
        .iter()
        .filter(|catalog| catalog.tag == tag && catalog.file.ends_with("/help.ftl"))
        .flat_map(|catalog| catalog.source.lines())
        .filter_map(message_id)
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_help_text_has_a_message_and_no_message_is_left_over() {
    let tree: Vec<String> = texts(&Cli::command())
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let unique: BTreeSet<&String> = tree.iter().collect();
    assert_eq!(
        unique.len(),
        tree.len(),
        "two help texts share an id, so one would show the other's text"
    );
    for language in wineo_l10n::listed() {
        let tag = language.tag;
        let catalog = catalog_ids(tag);
        // English (UK) has only what it words differently, which the catalog
        // check holds it to.
        let missing: Vec<_> = tree
            .iter()
            .filter(|id| !language.partial && !catalog.contains(id))
            .collect();
        assert!(missing.is_empty(), "{tag} has no message for {missing:?}");
        let left_over: Vec<_> = catalog.iter().filter(|id| !tree.contains(id)).collect();
        assert!(
            left_over.is_empty(),
            "{tag} has help messages nothing in the command tree uses: {left_over:?}"
        );
    }
}

/// Each shown argument in `command`'s tree that has no help, by its id.
fn without_help(command: &Command, id: &str, found: &mut Vec<String>) {
    for arg in command.get_arguments().filter(|arg| !arg.is_hide_set()) {
        if arg
            .get_help()
            .is_none_or(|text| text.to_string().trim().is_empty())
        {
            found.push(arg_id(id, arg));
        }
    }
    for sub in command.get_subcommands() {
        without_help(sub, &command_id(id, sub.get_name()), found);
    }
}

#[test]
fn every_argument_says_what_it_is() {
    let mut found = Vec::new();
    without_help(&Cli::command(), ROOT, &mut found);
    assert!(found.is_empty(), "these arguments have no help: {found:?}");
}

#[test]
fn en_us_help_reads_exactly_as_clap_derives_it() {
    crate::language::register();
    let differ: Vec<_> = texts(&Cli::command())
        .into_iter()
        .filter_map(|(id, derived)| {
            let message = with_language("en-US", || message(&id));
            (message.as_deref() != Some(derived.as_str()))
                .then(|| format!("{id}: the code says {derived:?}, en-US says {message:?}"))
        })
        .collect();
    assert!(differ.is_empty(), "{differ:#?}");
}

/// Every command's path in the tree, root first.
fn paths(command: &Command, path: &mut Vec<String>, found: &mut Vec<Vec<String>>) {
    found.push(path.clone());
    for sub in command.get_subcommands() {
        path.push(sub.get_name().to_owned());
        paths(sub, path, found);
        path.pop();
    }
}

fn find<'a>(command: &'a mut Command, path: &[String]) -> &'a mut Command {
    path.iter().fold(command, |command, name| {
        command.find_subcommand_mut(name).unwrap()
    })
}

#[test]
fn en_us_help_renders_byte_for_byte_like_the_untranslated_command() {
    let mut english = Cli::command();
    english.build();
    let mut translated = with_language("en-US", command);
    translated.build();
    let mut all = Vec::new();
    paths(&english, &mut Vec::new(), &mut all);
    assert!(all.len() > 50, "{}", all.len());
    for path in &all {
        let want = find(&mut english, path);
        let (short, long) = (want.render_help(), want.render_long_help());
        let got = find(&mut translated, path);
        assert_eq!(got.render_help(), short, "{path:?} -h");
        assert_eq!(got.render_long_help(), long, "{path:?} --help");
    }
}

#[test]
fn pirate_help_comes_from_the_catalog_and_the_command_still_checks_out() {
    let translated = with_language("en-x-pirate", command);
    translated.clone().debug_assert();
    let english = texts(&Cli::command());
    let pirate = texts(&translated);
    assert_eq!(pirate.len(), english.len());
    for ((id, english), (pirate_id, pirate)) in english.iter().zip(&pirate) {
        assert_eq!(id, pirate_id);
        let message = with_language("en-x-pirate", || message(id));
        assert_eq!(Some(pirate), message.as_ref(), "{id}");
        assert_ne!(pirate, english, "{id} reads the same in Pirate English");
    }
}

#[test]
fn set_help_ends_with_how_to_name_an_emulator_setting() {
    let examples = "
  wineo set NAME emulation.options.Dolphin.Core.DSPHLE=False
  wineo set NAME emulation.options.video_smooth=true
";
    for language in wineo_l10n::listed() {
        let tag = language.tag;
        let mut command = with_language(tag, command);
        command.build();
        let set = command.find_subcommand_mut("set").unwrap();
        let heading = with_language(tag, || tr!("set-help-emulator"));
        let tip = format!("\n\n{heading}{examples}");
        let long = set.render_long_help().to_string();
        assert!(long.ends_with(&tip), "{tag}: {long}");
        let short = set.render_help().to_string();
        assert!(!short.contains("emulation.options"), "{tag}: {short}");
    }
    assert_eq!(
        with_language("en-US", || tr!("set-help-emulator")),
        "Emulator settings use the emulator's own names:"
    );
}

#[test]
fn a_message_the_catalogs_lack_keeps_the_derived_english() {
    // `translate` and `message_named` don't register the catalogs themselves.
    crate::language::register();
    let command = Command::new("rm")
        .about("Demo about")
        .arg(Arg::new("no_such_flag").long("flag").help("Demo flag"));
    let command = with_language("en-x-pirate", || translate(command, "help-rm"));
    let rm = with_language("en-x-pirate", || message("help-rm"));
    assert_eq!(command.get_about().map(ToString::to_string), rm);
    let flag = command.get_arguments().next().unwrap();
    assert_eq!(flag.get_help().unwrap().to_string(), "Demo flag");
}
