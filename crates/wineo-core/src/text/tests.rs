use std::io;
use std::path::Path;

use anyhow::{Context, anyhow};
use wineo_l10n::{find, with_catalog};

use super::{Message, Say, Text, Worded, all_of, any_of, count, list};
use crate::error::{Error, IoContext, chain};
use crate::paths::Paths;

mod held;
mod known;
mod testing;

const PSEUDO: &str = "en-x-pseudo";

/// `message` in a language that has only `catalog`.
fn worded(catalog: &'static str, message: &Message) -> Worded {
    with_catalog(PSEUDO, catalog, || message.worded(find(PSEUDO).unwrap()))
}

fn said(catalog: &'static str, message: &Message) -> String {
    let worded = worded(catalog, message);
    assert_eq!(worded.excerpt, None);
    worded.text
}

fn missing() -> io::Error {
    io::Error::from_raw_os_error(2)
}

const NOT_FOUND: &str = "No such file or directory (os error 2)";

const BASIC: &str = r#"
core-trash-config-missing = NO CONFIG
core-trash-inspecting = LOOKING { $path }
core-trash-syncing = SYNC { $path }
core-trash-id-invalid = BAD { $id }
core-trash-remove-shared = { $names } SHARE { $path }
core-list-comma = { ", " }
core-trash-remove-lost = LOST { $name }
core-trash-manifest-unreadable = { $file } UNREAD: { $error }
core-files-create = CREATE { $path }
core-error-library-unreadable = Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup.
core-steam-api-status = Steam answered with status { $status }
core-steam-appinfo-unreadable = appinfo.vdf can't be read: { $error }
"#;

#[test]
fn a_text_prints_its_english() {
    let id = "../x";
    assert_eq!(
        text!("core-trash-id-invalid", id).to_string(),
        "invalid trash ID `../x`"
    );
    assert_eq!(
        text!(
            "core-trash-remove-shared",
            path = Path::new("/p"),
            names = list(&["a", "b"], text!("core-list-comma")),
        )
        .to_string(),
        "prefix /p is also used by a, b"
    );
    assert_eq!(
        serde_json::to_string(&text!("core-trash-id-invalid", id = "x")).unwrap(),
        r#""invalid trash ID `x`""#
    );
    assert_eq!(
        Text::plain("as { $it } is\n").to_string(),
        "as { $it } is\n"
    );
}

/// Core's English can't be missing one a call site names, which a guard
/// holds; if it ever is, nothing the sentence knew is lost.
#[test]
fn a_sentence_with_no_english_shows_its_id_and_arguments() {
    let inner = text!("core-trash-id-invalid", id = "x");
    let error = Text::new(
        "core-none",
        vec![
            ("path", super::ToArg::to_arg(Path::new("/p"))),
            ("error", super::ToArg::to_arg(&inner)),
            ("count", super::ToArg::to_arg(&count(3_usize))),
        ],
    );
    assert_eq!(
        error.to_string(),
        "core-none (path: /p, error: invalid trash ID `x`, count: 3)"
    );
    assert_eq!(Text::new("core-none", Vec::new()).to_string(), "core-none");
    // An argument the message needs and doesn't get.
    assert_eq!(
        Text::new("core-trash-id-invalid", Vec::new()).to_string(),
        "core-trash-id-invalid"
    );
}

#[test]
fn a_sentence_is_worded_with_everything_in_it() {
    let error = Message::from(text!("core-trash-id-invalid", id = "x"));
    let outer = text!("core-trash-manifest-unreadable", file = "m", error).into();
    assert_eq!(said(BASIC, &outer), "m UNREAD: BAD x");
    let list = text!(
        "core-trash-remove-shared",
        path = Path::new("/p"),
        names = list(
            &[text!("core-trash-config-missing"), Text::plain("b")],
            text!("core-list-comma")
        )
    );
    assert_eq!(said(BASIC, &list.into()), "NO CONFIG, b SHARE /p");
}

/// `.say` on wineo's errors, with plain contexts, a typed one, and a front
/// end's own sentence between and around them.
#[test]
fn every_layer_is_worded_in_its_place() {
    let failed: Result<(), Error> = IoContext::context(Err(missing()), || {
        text!("core-files-create", path = Path::new("/a"))
    });
    let error = failed
        .say(|| text!("core-trash-inspecting", path = Path::new("/b")))
        .context("plain")
        .say(|| text!("core-trash-config-missing"))
        .say(|| text!("core-trash-remove-lost", name = "game"))
        .context("around")
        .unwrap_err();
    let english = format!(
        "around: game's last run was lost; clean it up with `wineo stop game` first: it has no config payload: plain: inspecting /b: failed to create /a: {NOT_FOUND}"
    );
    assert_eq!(format!("{error:#}"), english);
    let message = Message::of(&error);
    assert_eq!(message.to_string(), english);
    assert_eq!(
        said(BASIC, &message),
        format!("around: LOST game: NO CONFIG: plain: LOOKING /b: CREATE /a: {NOT_FOUND}")
    );
    // What's below still answers to its type.
    assert!(matches!(
        error.downcast_ref::<Error>(),
        Some(Error::Io { .. })
    ));
    assert_eq!(
        error
            .chain()
            .find_map(|cause| cause.downcast_ref::<io::Error>())
            .map(io::Error::kind),
        Some(io::ErrorKind::NotFound)
    );
}

#[test]
fn the_top_is_only_the_outermost_sentence() {
    let error = Err::<(), _>(missing())
        .say(|| text!("core-trash-config-missing"))
        .say(|| text!("core-trash-remove-lost", name = "game"))
        .unwrap_err();
    let top = Message::top(&error);
    assert_eq!(top.to_string(), error.to_string());
    assert_eq!(said(BASIC, &top), "LOST game");
    let error = Error::Io {
        context: text!("core-files-create", path = Path::new("/a")),
        source: missing(),
    };
    assert_eq!(said(BASIC, &Message::top_error(&error)), "CREATE /a");
    assert_eq!(
        said(BASIC, &Message::of_error(&error)),
        format!("CREATE /a: {NOT_FOUND}")
    );
}

#[test]
fn nothing_becomes_an_error_with_nothing_below_it() {
    let error = None::<()>
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    assert_eq!(error.chain().count(), 1);
    assert_eq!(said(BASIC, &Message::of(&error)), "NO CONFIG");
    assert_eq!(Some(4).say(|| Text::plain("never")).unwrap(), 4);
}

#[test]
fn a_failed_check_returns_its_sentence() {
    fn check() -> anyhow::Result<()> {
        fail!("core-trash-id-invalid", id = "x");
    }
    let error = check().unwrap_err();
    assert!(error.is::<Text>());
    assert_eq!(said(BASIC, &Message::of(&error)), "BAD x");
}

/// A message stored from an error, then returned as one again.
#[test]
fn a_stored_message_reads_the_same_twice() {
    let error = Err::<(), _>(missing())
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    let stored = Message::of(&error);
    for _ in 0..2 {
        let again = anyhow::Error::from(stored.clone());
        assert_eq!(format!("{again:#}"), stored.to_string());
        assert_eq!(
            said(BASIC, &Message::of(&again)),
            format!("NO CONFIG: {NOT_FOUND}")
        );
    }
}

fn io(path: &str) -> Error {
    Error::Io {
        context: text!("core-files-create", path = Path::new(path)),
        source: missing(),
    }
}

#[test]
fn a_boxed_core_error_is_read_as_usual() {
    let error = Error::LibraryUnreadable {
        newer_version: false,
        source: Box::new(io("/a")),
    };
    let top = error.to_string();
    assert_eq!(
        said(BASIC, &Message::of_error(&error)),
        format!("{top}: CREATE /a: {NOT_FOUND}")
    );
}

#[test]
fn a_whole_error_inside_a_variant_takes_its_place() {
    use crate::gog::covers::CoverError;
    let inner = Err::<(), _>(io("/a"))
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    let error = CoverError::Skipped(inner);
    let whole = format!("NO CONFIG: CREATE /a: {NOT_FOUND}");
    assert_eq!(said(BASIC, &Message::of_error(&error)), whole);
    // Its top is the whole chain in English, so it is here too.
    assert_eq!(said(BASIC, &Message::top_error(&error)), whole);
}

#[test]
fn a_transparent_variant_is_read_once() {
    let error = Error::Network(Box::new(io("/a")));
    assert_eq!(chain(&error), format!("failed to create /a: {NOT_FOUND}"));
    assert_eq!(
        said(BASIC, &Message::of_error(&error)),
        format!("CREATE /a: {NOT_FOUND}")
    );
    let error = anyhow::Error::from(error);
    assert_eq!(said(BASIC, &Message::top(&error)), "CREATE /a");
}

#[test]
fn a_refused_change_is_worded_wherever_its_type_is() {
    use crate::settings::{CheckError, RunnerChanged};
    use crate::targets::Refused;
    const REFUSED: &str = "
core-config-runner-changed = RUNNER CHANGED
core-config-runner-layouts = LAYOUTS
core-config-target-refused-name = BAD { $name }
core-config-target-refused-taken = TAKEN { $name }
";
    let mismatch = CheckError::RunnerKindMismatch {
        current: "a".to_owned(),
        changed: "b".to_owned(),
        kind: "Wine".to_owned(),
    };
    let worded = |error: anyhow::Error| said(REFUSED, &Message::of(&error));
    assert_eq!(worded(mismatch.into()), "LAYOUTS");
    assert_eq!(worded(RunnerChanged.into()), "RUNNER CHANGED");
    assert_eq!(worded(Refused::InvalidName("x y".into()).into()), "BAD x y");
    assert_eq!(worded(Refused::Taken("x".into()).into()), "TAKEN x");
}

/// English says these twice, as it always has. Another language says them
/// once.
#[test]
fn a_source_printed_and_declared_is_worded_once() {
    use crate::steam::api::ApiError;
    use crate::steam::appinfo::ReadError;
    use crate::steam::owned::OwnedError;
    let around = |error: anyhow::Error| {
        Message::of(
            &Err::<(), _>(error)
                .say(|| text!("core-trash-config-missing"))
                .unwrap_err(),
        )
    };
    let api = around(OwnedError::Api(ApiError::Status(503)).into());
    let status = "Steam answered with status 503";
    assert_eq!(
        api.to_string(),
        format!("it has no config payload: {status}: {status}")
    );
    assert_eq!(said(BASIC, &api), format!("NO CONFIG: {status}"));
    let read = around(ReadError::Io(missing()).into());
    assert_eq!(
        said(BASIC, &read),
        format!("NO CONFIG: appinfo.vdf can't be read: {NOT_FOUND}")
    );
}

/// What's below the printed source isn't printed with it.
#[test]
fn a_printed_source_leaves_its_own_source_to_be_read() {
    use crate::steam::appinfo::ReadError;
    #[derive(Debug, thiserror::Error)]
    #[error("no blocks")]
    struct Outer(#[source] Inner);
    #[derive(Debug, thiserror::Error)]
    #[error("bad sector")]
    struct Inner;
    let error = || ReadError::Io(io::Error::other(Outer(Inner)));
    let expected = "NO CONFIG: appinfo.vdf can't be read: no blocks: bad sector";
    let around = Err::<(), _>(error())
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    assert_eq!(said(BASIC, &Message::of(&around)), expected);
    let boxed = Error::Network(Box::new(Error::LibraryUnreadable {
        newer_version: false,
        source: Box::new(error()),
    }));
    let text = said(
        BASIC,
        &text!("core-trash-id-invalid", id = Message::of_error(&boxed)).into(),
    );
    assert!(
        text.ends_with(": appinfo.vdf can't be read: no blocks: bad sector"),
        "{text}"
    );
}

#[test]
fn a_type_nobody_knows_stays_in_english() {
    let error = Err::<(), _>(anyhow!("theirs"))
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    assert_eq!(said(BASIC, &Message::of(&error)), "NO CONFIG: theirs");
}

/// One sentence that can't be worded leaves the whole message in English,
/// never half of it.
#[test]
fn a_message_is_never_half_worded() {
    let error = Err::<(), _>(io("/a"))
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    let message = Message::of(&error);
    let english = message.to_string();
    for catalog in [
        // Missing, outside or inside.
        "core-trash-config-missing =\n    .gone = x\ncore-files-create = CREATE { $path }",
        "core-trash-config-missing = NO CONFIG\ncore-files-create =\n    .gone = x",
        // Asks for something it isn't given.
        "core-trash-config-missing = NO CONFIG\ncore-files-create = CREATE { $where }",
    ] {
        assert_eq!(said(catalog, &message), english, "{catalog}");
    }
    // One that leaves out its argument is still that language's.
    assert_eq!(
        said(
            "core-trash-config-missing = NO CONFIG\ncore-files-create = CREATE",
            &message
        ),
        format!("NO CONFIG: CREATE: {NOT_FOUND}")
    );
}

/// Pirate and Shakespearean have none of core's messages, and English is
/// what's stored.
#[test]
fn a_language_that_leaves_core_out_shows_its_english() {
    let message = Message::from(text!("core-trash-config-missing"));
    for tag in ["en-US", "en-x-pirate", "en-x-bard"] {
        let worded = with_catalog(tag, "core-trash-config-missing = WRONG", || {
            message.worded(find(tag).unwrap())
        });
        assert_eq!(worded.whole(), "it has no config payload", "{tag}");
    }
}

/// What English (UK) leaves out is this same English, so its errors are worded
/// a part at a time. Another language's stay whole.
#[test]
fn english_uk_is_worded_a_part_at_a_time() {
    // `$absent` stands for a part a language can't word.
    const PARTS: &str = r#"
core-trash-config-missing = BRITISH
core-list-and = { " AND " }
core-files-create = X { $absent }
core-trash-remove-shared = X { $absent }
core-trash-manifest-unreadable = X { $absent }
core-portable-library-unreadable = BRITISH { $name }: { $error }
core-list-comma = X { $absent }
core-list-last-and = X { $absent }
"#;
    let failed = Err::<(), _>(io("/a"))
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    let error = Message::of(&failed);
    let list = text!(
        "core-trash-remove-shared",
        path = Path::new("/p"),
        names = all_of(&[text!("core-trash-config-missing"), Text::plain("b")]),
    );
    let inside = text!(
        "core-trash-manifest-unreadable",
        file = "m",
        error = error.clone()
    );
    // A British sentence around a part it leaves to English, and British
    // items with the joiners left to it.
    let around = text!(
        "core-portable-library-unreadable",
        name = "game",
        error = text!("core-files-create", path = Path::new("/a")),
    );
    let three = text!(
        "core-trash-remove-shared",
        path = Path::new("/p"),
        names = all_of(&[
            text!("core-trash-config-missing"),
            Text::plain("b"),
            Text::plain("c")
        ]),
    );
    for (message, british) in [
        (
            around.into(),
            "BRITISH game: failed to create /a".to_owned(),
        ),
        (
            three.into(),
            "prefix /p is also used by BRITISH, b, and c".to_owned(),
        ),
        (error, format!("BRITISH: failed to create /a: {NOT_FOUND}")),
        (
            list.into(),
            "prefix /p is also used by BRITISH AND b".to_owned(),
        ),
        (
            inside.into(),
            format!("m can't be read: BRITISH: failed to create /a: {NOT_FOUND}"),
        ),
    ] {
        let worded = |tag| with_catalog(tag, PARTS, || message.worded(find(tag).unwrap()).whole());
        assert_eq!(worded("en-GB"), british);
        assert_eq!(worded("en-x-engwish"), message.to_string());
    }
}

#[test]
fn finishing_touches_are_done_to_every_wording() {
    let catalog = "core-files-create = CREATE { $path }..\n    now. ";
    let message = |path| Message::from(text!("core-files-create", path = Path::new(path)));
    let stopped = text!("core-library-restore", name = "a", error = message("/p"));
    assert_eq!(
        Message::from(stopped).without_stop().to_string(),
        "Can't restore a in library.toml: failed to create /p"
    );
    assert_eq!(
        said(catalog, &message("/p").without_end()),
        "CREATE /p..\nnow"
    );
    assert_eq!(said(catalog, &message("/p").spaced()), "CREATE /p.. now.");
    assert_eq!(
        said(catalog, &message("/p\n  q").one_line()),
        "CREATE /p q.. now."
    );
    assert_eq!(
        message("/p\n  q").one_line().to_string(),
        "failed to create /p q"
    );
    let home = tempfile::tempdir().unwrap();
    let at = home.path().to_owned();
    let paths = Paths::from_lookup(move |key| (key == "HOME").then(|| at.clone().into())).unwrap();
    let inside = home.path().join("x");
    let contracted = message(inside.to_str().unwrap()).contracted(&paths);
    assert_eq!(contracted.to_string(), "failed to create ~/x");
    assert_eq!(said(BASIC, &contracted), "CREATE ~/x");
}

#[test]
fn only_without_end_trims_whitespace() {
    let message = || Message::from(Text::plain("why.. \n."));
    assert_eq!(message().without_stop().to_string(), "why.. \n");
    assert_eq!(message().without_end().to_string(), "why");
}

#[test]
fn a_plural_takes_any_unsigned_number() {
    for picked in [
        count(1_u8),
        count(1_u16),
        count(1_u32),
        count(1_u64),
        count(1_usize),
    ] {
        assert_eq!(picked, count(1_u64));
    }
}

#[test]
fn messages_are_equal_by_their_english() {
    let named = Message::from(text!("core-trash-config-missing"));
    assert_eq!(
        named,
        Message::from(Text::plain("it has no config payload"))
    );
    assert_ne!(named, Message::from(Text::plain("other")));
    assert_eq!(
        serde_json::to_string(&named).unwrap(),
        r#""it has no config payload""#
    );
}

/// The notes no file could hold come after everything, however deep they
/// were and whatever a translation does.
#[test]
fn an_excerpt_survives_every_translation() {
    let notes = "  first { $line }\n\nlast \n";
    let warning = Message::from(text!("core-trash-config-missing")).with_excerpt(notes);
    let error = Err::<(), _>(io("/a"))
        .say(|| warning.clone())
        .say(|| text!("core-trash-remove-lost", name = "game"))
        .unwrap_err();
    let deep = Message::from(text!(
        "core-trash-manifest-unreadable",
        file = "m",
        error = Message::of(&error)
    ))
    .one_line();
    let english = Message::of(&error).to_string();
    assert_eq!(
        english,
        format!(
            "game's last run was lost; clean it up with `wineo stop game` first: it has no config payload\n{notes}: failed to create /a: {NOT_FOUND}"
        )
    );
    let good = worded(BASIC, &Message::of(&error));
    assert_eq!(
        good.text,
        format!("LOST game: NO CONFIG: CREATE /a: {NOT_FOUND}")
    );
    assert_eq!(good.excerpt.as_deref(), Some(notes));
    assert_eq!(
        good.within(|text| format!("<{text}>")),
        format!("<LOST game: NO CONFIG: CREATE /a: {NOT_FOUND}>\n{notes}")
    );
    // Leaving out every argument, the error with the notes among them.
    let bare = "core-trash-manifest-unreadable = NOTHING
core-trash-config-missing = NO CONFIG
core-trash-remove-lost = LOST
core-files-create = CREATE";
    assert_eq!(worded(bare, &deep).whole(), format!("NOTHING\n{notes}"));
    // English has them where they always were.
    let gone = "core-trash-config-missing =\n    .gone = x";
    assert_eq!(worded(gone, &Message::of(&error)).excerpt, None);
    assert_eq!(worded(gone, &Message::of(&error)).whole(), english);
}

#[test]
fn every_excerpt_is_kept_and_shown_last() {
    let twice = Message::from(text!("core-trash-config-missing"))
        .with_excerpt("one")
        .with_excerpt("two");
    assert_eq!(twice.to_string(), "it has no config payload\none\ntwo");
    let around = |text| format!("<{text}>");
    assert_eq!(
        worded(BASIC, &twice).within(around),
        "<NO CONFIG>\none\ntwo"
    );
    let plain = Message::from(Text::plain("theirs")).with_excerpt("one");
    assert_eq!(worded(BASIC, &plain).within(around), "<theirs>\none");
}

/// A sentence that leaves its argument out loses nothing that has to be
/// shown, whether the message was worded or stayed English.
#[test]
fn an_excerpt_survives_the_sentence_around_it() {
    const GONE: &str = "core-trash-config-missing =\n    .gone = x";
    let message = Message::from(text!("core-trash-config-missing"))
        .with_excerpt("a\n b")
        .one_line();
    let english = message.worded(wineo_l10n::EN_US);
    let fallback = worded(GONE, &message);
    for wording in [&worded(BASIC, &message), &fallback, &english] {
        let lost = wording.clone().within(|_| "LOST".to_owned());
        assert_eq!(lost, "LOST\na\n b");
        let mut excerpts = vec!["first".to_owned()];
        let lost = wording
            .clone()
            .within_apart(&mut excerpts, |_| "LOST".to_owned());
        assert_eq!(lost, "LOST");
        assert_eq!(excerpts, ["first", "a\n b"]);
    }
    // One that keeps it shows it once, where English has it.
    for wording in [fallback, english] {
        assert_eq!(
            wording.within(|text| format!("<{text}>")),
            "<it has no config payload a b>"
        );
    }
}

/// A sentence that goes on into another, and lines put together, keep what
/// must come last apart until the end.
#[test]
fn excerpts_stay_last_as_wordings_are_put_together() {
    let message = Message::from(text!("core-trash-config-missing")).with_excerpt("a\n b");
    let other = Worded::from("after  it".to_owned());
    let own = worded(BASIC, &message);
    let around = |text| format!("<{text}>");
    assert_eq!(
        own.clone().inside(around).inside(around).whole(),
        "<<NO CONFIG>>\na\n b"
    );
    let lines = Worded::lines([own.clone(), other.clone(), own.clone()]);
    assert_eq!(
        lines.clone().whole(),
        "NO CONFIG\nafter  it\nNO CONFIG\na\n b\na\n b"
    );
    assert_eq!(
        lines.one_line().within(around),
        "<NO CONFIG after it NO CONFIG>\na\n b\na\n b"
    );

    // English has it in place, and shows it apart only when it's left out.
    let english = message.worded(wineo_l10n::EN_US);
    let lines = Worded::lines([english.clone(), other]);
    assert_eq!(
        lines.clone().inside(around).whole(),
        "<it has no config payload\na\n b\nafter  it>"
    );
    assert_eq!(
        lines.one_line().inside(around).within(around),
        "<<it has no config payload a b after it>>"
    );
    let lost = english.inside(|_| "LOST".to_owned());
    assert_eq!(lost.clone().inside(around).whole(), "<LOST>\na\n b");
    assert_eq!(lost.within(|_| "GONE".to_owned()), "GONE\na\n b");
}

#[test]
fn a_message_travels_as_one_line() {
    let error = Err::<(), _>(io("/a"))
        .say(|| text!("core-trash-config-missing"))
        .unwrap_err();
    let message = Message::of(&error).with_excerpt("a\nb").spaced();
    let line = message.encode().unwrap();
    assert!(!line.contains('\n'), "{line}");
    let back = Message::decode(&line).unwrap();
    assert_eq!(back, message);
    let worded = worded(BASIC, &back);
    assert_eq!(worded.text, format!("NO CONFIG: CREATE /a: {NOT_FOUND}"));
    assert_eq!(worded.excerpt.as_deref(), Some("a\nb"));
}

/// A newer wineo's supervisor can send what this one doesn't know.
#[test]
fn an_unknown_part_leaves_the_english_half() {
    // This language could word each of them, so only the check stops it.
    const LATER: &str = "core-trash-id-invalid = BAD\ncore-trash-later = LATER";
    let message = Message::from(text!("core-trash-id-invalid", id = "x")).spaced();
    let line = message.encode().unwrap();
    assert_eq!(said(LATER, &Message::decode(&line).unwrap()), "BAD");
    for (known, unknown) in [
        ("core-trash-id-invalid", "core-trash-later"),
        ("[\"id\",", "[\"name\","),
        ("\"spaced\"", "\"shouted\""),
        ("{\"word\":", "{\"color\":"),
        ("\"english\":", "\"later\":1,\"english\":"),
    ] {
        let changed = line.replacen(known, unknown, 1);
        assert_ne!(changed, line, "{known}");
        let back = Message::decode(&changed).unwrap();
        assert_eq!(said(LATER, &back), "invalid trash ID `x`", "{unknown}");
    }
    // Whichever of the two came last would win.
    let doubled = line.replacen(
        r#"[["id",{"word":"x"}]"#,
        r#"[["id",{"word":"x"}],["id",{"word":"y"}]"#,
        1,
    );
    assert_ne!(doubled, line);
    let back = Message::decode(&doubled).unwrap();
    assert_eq!(said(LATER, &back), "invalid trash ID `x`");
    for broken in [
        "",
        "{}",
        "[]",
        "nope",
        &line[..line.len() - 1],
        r#"{"english":"SECRET"}"#,
        r#"{"english":"SECRET","layers":false}"#,
        r#"{"english":"SECRET","layers":{}}"#,
        r#"{"english":["SECRET"],"layers":[]}"#,
        r#"{"layers":[]}"#,
    ] {
        assert!(Message::decode(broken).is_none(), "{broken}");
    }
}

/// A reader stops at a depth the writer doesn't, and a message it can't read
/// is one nobody sees.
#[test]
fn a_message_too_deep_to_read_back_cant_be_encoded() {
    let deep = |levels| {
        (0..levels).fold(Message::from(Text::plain("x")), |error, _| {
            text!("core-trash-manifest-unreadable", file = "m", error).into()
        })
    };
    let line = deep(5).encode().unwrap();
    assert!(Message::decode(&line).is_some());
    assert_eq!(deep(100).encode(), None);
}

#[test]
fn a_path_that_isnt_text_cant_be_encoded() {
    use std::os::unix::ffi::OsStrExt;
    let path = Path::new(std::ffi::OsStr::from_bytes(b"/a\xff"));
    let message = Message::from(text!("core-files-create", path));
    assert_eq!(message.encode(), None);
    assert_eq!(message.to_string(), "failed to create /a\u{fffd}");
}

#[test]
fn a_language_picks_what_goes_between_a_lists_items() {
    const OWN: &str = r#"
core-trash-remove-shared = { $names } SHARE { $path }
core-list-comma = { " / " }
core-list-and = { " & " }
"#;
    let shared = |names: &[&str], between| {
        let path = Path::new("/p");
        Message::from(text!(
            "core-trash-remove-shared",
            path,
            names = list(names, between)
        ))
    };
    let commas = shared(&["a", "b", "c"], text!("core-list-comma"));
    let ands = shared(&["a", "b", "c"], text!("core-list-and"));
    assert_eq!(commas.to_string(), "prefix /p is also used by a, b, c");
    assert_eq!(ands.to_string(), "prefix /p is also used by a and b and c");
    assert_eq!(said(OWN, &commas), "a / b / c SHARE /p");
    assert_eq!(said(OWN, &ands), "a & b & c SHARE /p");

    // Without it the sentence stays English, unless there's nothing to part.
    const NONE: &str = "core-trash-remove-shared = { $names } SHARE { $path }";
    assert_eq!(said(NONE, &commas), commas.to_string());
    let one = shared(&["a"], text!("core-list-comma"));
    assert_eq!(said(NONE, &one), "a SHARE /p");
    let empty = shared(&[], text!("core-list-comma"));
    assert_eq!(said(NONE, &empty), " SHARE /p");

    // From a newer wineo, with something else between.
    let line = commas.encode().unwrap();
    assert_eq!(Message::decode(&line).unwrap(), commas);
    let later = line.replace("core-list-comma", "core-list-later");
    assert_ne!(later, line);
    let back = Message::decode(&later).unwrap();
    // This language could word it, so only the check stops it.
    const LATER: &str = r#"
core-trash-remove-shared = { $names } SHARE { $path }
core-list-later = { " / " }
"#;
    assert_eq!(said(LATER, &back), commas.to_string());
}

#[test]
fn a_list_ends_as_its_messages_say() {
    const OWN: &str = r#"
core-trash-remove-shared = { $names } SHARE { $path }
core-list-comma = { " / " }
core-list-and = { " & " }
core-list-last-and = { " /& " }
"#;
    let shared = |names: &[&str]| {
        Message::from(text!(
            "core-trash-remove-shared",
            path = Path::new("/p"),
            names = all_of(names)
        ))
    };
    for (names, english, own) in [
        (&[][..], "", ""),
        (&["a"], "a", "a"),
        (&["a", "b"], "a and b", "a & b"),
        (&["a", "b", "c"], "a, b, and c", "a / b /& c"),
        (&["a", "b", "c", "d"], "a, b, c, and d", "a / b / c /& d"),
    ] {
        let message = shared(names);
        assert_eq!(
            message.to_string(),
            format!("prefix /p is also used by {english}")
        );
        assert_eq!(said(OWN, &message), format!("{own} SHARE /p"));
        // Through a report too.
        let line = message.encode().unwrap();
        let back = Message::decode(&line).unwrap();
        assert_eq!(said(OWN, &back), format!("{own} SHARE /p"));
        assert_eq!(any_of(names).to_string(), english.replace("and", "or"));
    }

    // Each of the two an ending has is needed only where it shows.
    const NO_LAST: &str = r#"
core-trash-remove-shared = { $names } SHARE { $path }
core-list-comma = { " / " }
core-list-and = { " & " }
"#;
    assert_eq!(said(NO_LAST, &shared(&["a", "b"])), "a & b SHARE /p");
    let three = shared(&["a", "b", "c"]);
    assert_eq!(said(NO_LAST, &three), three.to_string());

    // From a newer wineo, ending another way.
    const LATER: &str = r#"
core-trash-remove-shared = { $names } SHARE { $path }
core-list-comma = { " / " }
core-list-and = { " & " }
core-list-last-and = { " /& " }
core-list-later = { " LATER " }
"#;
    let line = three.encode().unwrap();
    for known in ["core-list-last-and", "core-list-and"] {
        let later = line.replace(known, "core-list-later");
        assert_ne!(later, line);
        let back = Message::decode(&later).unwrap();
        assert_eq!(said(LATER, &back), three.to_string(), "{known}");
    }
}

/// Who runs from a game folder, and what it's in the way of, are worded
/// where the refusal is shown.
#[test]
fn a_game_folder_in_use_is_worded_whole() {
    use crate::gog::folder::{FolderError, InUseAction};
    const OWN: &str = r#"
core-gog-folder-in-use = { $count ->
    [one] { $holders } RUNS, { $action } { $name }
   *[other] { $holders } RUN, { $action } { $name }
}
core-gog-folder-in-use-unknown = { $name } BUSY
core-list-and = { " & " }
"#;
    for (holders, action, own) in [
        (&[][..], InUseAction::Update, "g BUSY"),
        (&["a"], InUseAction::Forget, "a RUNS, forget g"),
        (&["a", "b"], InUseAction::Repair, "a & b RUN, repair g"),
    ] {
        let error = FolderError::InUse {
            name: "g".to_owned(),
            holders: holders.iter().map(|name| (*name).to_owned()).collect(),
            action,
        };
        assert_eq!(said(OWN, &Message::of_error(&error)), own);
    }
}
