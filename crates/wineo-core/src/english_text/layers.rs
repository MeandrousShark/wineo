//! Errors whose layers are unusual, each shown by its top alone and by both
//! ways the whole chain is joined.

use std::io;

use anyhow::{Context, anyhow};

use crate::error::{Error, Work, chain};
use crate::text::Text;

/// Top only, anyhow's `{:#}`, and `error::chain`.
#[track_caller]
fn shows<E>(make: impl Fn() -> E, top: &str, alternate: &str, chained: &str)
where
    E: std::error::Error + Send + Sync + 'static,
{
    assert_eq!(make().to_string(), top);
    assert_eq!(anyhow::Error::from(make()).to_string(), top);
    assert_eq!(format!("{:#}", anyhow::Error::from(make())), alternate);
    assert_eq!(chain(&make()), chained);
}

fn missing() -> io::Error {
    io::Error::from_raw_os_error(2)
}

#[test]
fn an_unreadable_library_holds_a_core_error() {
    let whole = "Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup.: failed to read /c/library.toml: No such file or directory (os error 2)";
    shows(
        || Error::LibraryUnreadable {
            newer_version: false,
            source: Box::new(Error::Io {
                context: Text::plain("failed to read /c/library.toml"),
                source: missing(),
            }),
        },
        "Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup.",
        whole,
        whole,
    );
    let newer = "library.toml was written by a newer wineo; update wineo to use it.: unsupported schema_version 9 in /c/library.toml\nA newer version of wineo wrote it; update wineo to use this file.";
    shows(
        || Error::LibraryUnreadable {
            newer_version: true,
            source: Box::new(Error::SchemaVersion {
                path: "/c/library.toml".into(),
                found: "9".into(),
            }),
        },
        "library.toml was written by a newer wineo; update wineo to use it.",
        newer,
        newer,
    );
}

/// A cover error prints its whole chain by itself and declares no source.
#[test]
fn a_cover_error_is_its_whole_chain_at_the_top() {
    use crate::gog::covers::CoverError;
    let inner = || {
        anyhow::Error::from(missing())
            .context("couldn't save it")
            .context("GOG has no cover for game 18446744073709551615")
    };
    let whole = "GOG has no cover for game 18446744073709551615: couldn't save it: No such file or directory (os error 2)";
    shows(|| CoverError::Unavailable(inner()), whole, whole, whole);
    shows(|| CoverError::Skipped(inner()), whole, whole, whole);
    assert_eq!(
        format!(
            "{:#}",
            anyhow::Error::from(CoverError::Skipped(inner())).context("no art")
        ),
        "no art: GOG has no cover for game 18446744073709551615: couldn't save it: No such file or directory (os error 2)"
    );
}

/// `transparent`, so a rate limit inside a network error is said once.
#[test]
fn a_network_error_is_read_through() {
    use crate::download::RateLimited;
    let limited = RateLimited::status(reqwest::StatusCode::FORBIDDEN);
    let text = "GitHub denied or rate-limited the request (403 Forbidden); try again later";
    assert_eq!(limited.to_string(), text);
    assert_eq!(limited.to_error().to_string(), text);
    assert_eq!(format!("{:#}", limited.to_error()), text);
    assert_eq!(
        format!("{:#}", limited.to_error().context("couldn't list releases")),
        "couldn't list releases: GitHub denied or rate-limited the request (403 Forbidden); try again later"
    );
    shows(
        || Error::Network(Box::new(limited.clone())),
        text,
        text,
        text,
    );
    // One with a cause of its own keeps it.
    let nested = "failed to read /x: No such file or directory (os error 2)";
    shows(
        || {
            Error::Network(Box::new(Error::Io {
                context: Text::plain("failed to read /x"),
                source: missing(),
            }))
        },
        "failed to read /x",
        nested,
        nested,
    );
}

/// These print their source and declare it too, so the whole chain says it
/// twice.
#[test]
fn a_source_printed_and_declared_is_said_twice() {
    use crate::steam::api::ApiError;
    use crate::steam::appinfo::ReadError;
    use crate::steam::owned::{LoadError, OwnedError};
    shows(
        || OwnedError::Api(ApiError::Status(503)),
        "Steam answered with status 503",
        "Steam answered with status 503: Steam answered with status 503",
        "Steam answered with status 503: Steam answered with status 503",
    );
    shows(
        || ReadError::Io(missing()),
        "appinfo.vdf can't be read: No such file or directory (os error 2)",
        "appinfo.vdf can't be read: No such file or directory (os error 2): No such file or directory (os error 2)",
        "appinfo.vdf can't be read: No such file or directory (os error 2): No such file or directory (os error 2)",
    );
    // This one holds an `OwnedError` without declaring it.
    shows(
        || LoadError(OwnedError::Api(ApiError::Rejected)),
        "Couldn't get owned games: Steam rejected the Web API key",
        "Couldn't get owned games: Steam rejected the Web API key",
        "Couldn't get owned games: Steam rejected the Web API key",
    );
    shows(
        || LoadError(OwnedError::Hidden),
        "Couldn't get owned games: the key can't see this library",
        "Couldn't get owned games: the key can't see this library",
        "Couldn't get owned games: the key can't see this library",
    );
}

#[test]
fn an_unknown_appinfo_format_is_padded_hex() {
    use crate::steam::appinfo::ReadError;
    super::each([
        (
            ReadError::UnknownMagic(0x29),
            "appinfo.vdf has an unknown format (0x00000029)",
        ),
        (
            ReadError::UnknownMagic(0x0756_4429),
            "appinfo.vdf has an unknown format (0x07564429)",
        ),
        (
            ReadError::TooLarge,
            "appinfo.vdf is larger than 1073741824 bytes",
        ),
        (
            ReadError::Malformed(Text::plain("an entry ends early")),
            "appinfo.vdf is malformed: an entry ends early",
        ),
    ]);
}

/// Another error's text, held as this one's own.
#[test]
fn a_flattened_error_has_no_layers() {
    let text = "game: failed to lock /l: Permission denied (os error 13)";
    shows(
        || Error::Unsettled(Text::plain(text).into()),
        text,
        text,
        text,
    );
    let several = "failed to start\nwine: could not load {kernel32}\n";
    shows(
        || Error::StartFailed(Text::plain(several).into()),
        several,
        several,
        several,
    );
}

/// Several contexts, with plain ones between wineo's own errors.
#[test]
fn contexts_are_joined_from_the_outside_in() {
    let error = || {
        let result: Result<(), Error> = Err(Error::Io {
            context: Text::plain("failed to read /c/a.toml"),
            source: missing(),
        });
        result
            .context("couldn't load a")
            .context(Error::Canceled(Work::Update))
            .with_context(|| "outer {brace}\nsecond line")
            .unwrap_err()
    };
    assert_eq!(error().to_string(), "outer {brace}\nsecond line");
    let whole = "outer {brace}\nsecond line: the update canceled: couldn't load a: failed to read /c/a.toml: No such file or directory (os error 2)";
    assert_eq!(format!("{:#}", error()), whole);
    assert_eq!(chain(error().as_ref()), whole);
    // The type is still found under what was put around it.
    assert!(error().is::<Error>());
    // An error remade from the top alone loses the rest.
    assert_eq!(
        format!("{:#}", anyhow!("{}", error())),
        "outer {brace}\nsecond line"
    );
}

/// A renewal error holds GOG's error as text, with nothing below it, and the
/// two `transparent` ones aren't said twice.
#[test]
fn a_gog_account_error_is_said_once() {
    use crate::gog::account::{AccountError, CallError};
    let keyring = "the keyring failed: locked";
    shows(
        || AccountError::Store(Error::Keyring(Text::plain("locked"))),
        keyring,
        keyring,
        keyring,
    );
    let paste = "That isn't the address GOG's login ended on, or a login code.";
    shows(
        || CallError::Account(AccountError::Paste(wineo_gog::PasteError::NotALogin)),
        paste,
        paste,
        paste,
    );
}
