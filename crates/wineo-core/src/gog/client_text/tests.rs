use wineo_gog::fake;

use super::*;
use crate::gog::account::{AccountError, CallError};
use crate::text::{Message, Say};

const ENDPOINTS: [Endpoint; 18] = [
    Endpoint::Setup,
    Endpoint::Token,
    Endpoint::Owned,
    Endpoint::OwnedIds,
    Endpoint::Product,
    Endpoint::Link,
    Endpoint::Builds,
    Endpoint::Playtime,
    Endpoint::GameArt,
    Endpoint::Profile,
    Endpoint::Download,
    Endpoint::Checksum,
    Endpoint::Cache,
    Endpoint::Repository,
    Endpoint::DepotManifest,
    Endpoint::Dependencies,
    Endpoint::SecureLink,
    Endpoint::Chunk,
];

const KINDS: [ErrorKind; 19] = [
    ErrorKind::Connect,
    ErrorKind::Timeout,
    ErrorKind::Request,
    ErrorKind::InvalidGrant,
    ErrorKind::Unauthorized,
    ErrorKind::RateLimited,
    ErrorKind::Server(503),
    ErrorKind::Status(404),
    ErrorKind::Body,
    ErrorKind::TooLarge,
    ErrorKind::Json,
    ErrorKind::Malformed,
    ErrorKind::UntrustedLink,
    ErrorKind::Canceled,
    ErrorKind::Disk(std::io::ErrorKind::PermissionDenied),
    ErrorKind::WrongSize,
    ErrorKind::UnknownSize,
    ErrorKind::WrongChecksum,
    ErrorKind::WrongRange,
];

/// wineo-gog words its errors itself, for anyone without the catalogs, and
/// the two never drift apart.
#[test]
fn each_error_says_what_wineo_gog_does() {
    for endpoint in ENDPOINTS {
        let failed = fake::error(endpoint, ErrorKind::Connect);
        assert_eq!(error(&failed).to_string(), failed.to_string());
    }
    for kind in KINDS {
        assert_eq!(reason(kind).to_string(), kind.to_string());
        let failed = fake::error(Endpoint::Link, kind);
        assert_eq!(error(&failed).to_string(), failed.to_string());
    }
    for pasted in [PasteError::Empty, PasteError::NotALogin, PasteError::NoCode] {
        assert_eq!(paste(pasted).to_string(), pasted.to_string());
    }
}

const CATALOG: &str = "
core-gog-request-failed = { $request } BROKE: { $reason }
core-gog-reason-status = STATUS { $status }
core-gog-reason-canceled = STOPPED
core-gog-paste-empty = NOTHING
";

fn said(message: &Message) -> String {
    let tag = "en-x-pseudo";
    let language = wineo_l10n::find(tag).unwrap();
    wineo_l10n::with_catalog(tag, CATALOG, || message.worded(language).whole())
}

/// However it's passed on, another language words it once, and its type is
/// still there for what looks for a cancel or a 404.
#[test]
fn an_error_is_worded_wherever_it_is_and_still_found_by_type() {
    let missing = || fake::error(Endpoint::Builds, ErrorKind::Status(404));
    let canceled = || fake::error(Endpoint::Download, ErrorKind::Canceled);
    let around = anyhow::Error::from(missing()).context("plain");
    assert_eq!(
        said(&Message::of(&around)),
        "plain: builds BROKE: STATUS 404"
    );
    let under = Err::<(), _>(canceled())
        .say(|| text!("core-gog-paste-empty"))
        .unwrap_err();
    assert_eq!(
        said(&Message::of(&under)),
        "NOTHING: download BROKE: STOPPED"
    );
    for (error, kind) in [
        (around, ErrorKind::Status(404)),
        (under, ErrorKind::Canceled),
    ] {
        let found = error.downcast_ref::<Error>().expect("found by its type");
        assert_eq!(found.kind(), kind);
    }

    for error in [
        AccountError::Temporary(missing()),
        AccountError::Gog(missing()),
    ] {
        let error = CallError::Account(error);
        assert_eq!(said(&Message::of_error(&error)), "builds BROKE: STATUS 404");
    }
    let request = CallError::Request(canceled());
    assert_eq!(
        said(&Message::of_error(&request)),
        "download BROKE: STOPPED"
    );
    let pasted = AccountError::Paste(PasteError::Empty);
    assert_eq!(said(&Message::of_error(&pasted)), "NOTHING");
}
