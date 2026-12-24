//! What a failed GOG request says, word for word. Plan 0084 moves these into
//! the catalogs, and they must read the same after it.

use super::*;

#[test]
fn a_failure_names_the_request_and_its_reason() {
    for (endpoint, request) in [
        (Endpoint::Setup, "GOG client setup failed: can't reach GOG"),
        (Endpoint::Token, "GOG token request failed: can't reach GOG"),
        (
            Endpoint::Owned,
            "GOG owned games request failed: can't reach GOG",
        ),
        (
            Endpoint::OwnedIds,
            "GOG owned products request failed: can't reach GOG",
        ),
        (
            Endpoint::Product,
            "GOG product request failed: can't reach GOG",
        ),
        (
            Endpoint::Link,
            "GOG download link request failed: can't reach GOG",
        ),
        (
            Endpoint::Builds,
            "GOG build list request failed: can't reach GOG",
        ),
        (
            Endpoint::Playtime,
            "GOG playtime request failed: can't reach GOG",
        ),
        (
            Endpoint::GameArt,
            "GOG artwork request failed: can't reach GOG",
        ),
        (
            Endpoint::Profile,
            "GOG profile request failed: can't reach GOG",
        ),
        (
            Endpoint::Download,
            "GOG file download failed: can't reach GOG",
        ),
        (
            Endpoint::Checksum,
            "GOG checksum request failed: can't reach GOG",
        ),
        (
            Endpoint::Cache,
            "GOG download cache failed: can't reach GOG",
        ),
        (
            Endpoint::Repository,
            "GOG build manifest request failed: can't reach GOG",
        ),
        (
            Endpoint::DepotManifest,
            "GOG depot manifest request failed: can't reach GOG",
        ),
        (
            Endpoint::Dependencies,
            "GOG redistributables request failed: can't reach GOG",
        ),
        (
            Endpoint::SecureLink,
            "GOG secure link request failed: can't reach GOG",
        ),
        (
            Endpoint::Chunk,
            "GOG chunk download failed: can't reach GOG",
        ),
    ] {
        assert_eq!(
            Error::new(endpoint, ErrorKind::Connect).to_string(),
            request
        );
    }
}

#[test]
fn each_reason() {
    for (kind, reason) in [
        (ErrorKind::Connect, "can't reach GOG"),
        (ErrorKind::Timeout, "GOG didn't answer in time"),
        (ErrorKind::Request, "the request didn't go through"),
        (ErrorKind::InvalidGrant, "GOG no longer accepts this login"),
        (ErrorKind::Unauthorized, "GOG rejected the login"),
        (ErrorKind::RateLimited, "GOG is limiting requests"),
        (ErrorKind::Server(503), "GOG answered with status 503"),
        (ErrorKind::Status(404), "GOG answered with status 404"),
        (ErrorKind::Body, "GOG's answer couldn't be read"),
        (ErrorKind::TooLarge, "GOG's answer is too large"),
        (ErrorKind::Json, "GOG's answer isn't valid JSON"),
        (
            ErrorKind::Malformed,
            "GOG's answer isn't shaped as expected",
        ),
        (
            ErrorKind::UntrustedLink,
            "the download link doesn't point at GOG",
        ),
        (ErrorKind::Canceled, "the download was canceled"),
        (
            ErrorKind::Disk(io::ErrorKind::PermissionDenied),
            "a cached file couldn't be read or written: permission denied",
        ),
        (
            ErrorKind::WrongSize,
            "the file doesn't match its expected size",
        ),
        (
            ErrorKind::UnknownSize,
            "GOG's download server didn't say how large the file is",
        ),
        (
            ErrorKind::WrongChecksum,
            "the file doesn't match GOG's checksum",
        ),
        (
            ErrorKind::WrongRange,
            "GOG's download server sent the wrong part of the file",
        ),
    ] {
        assert_eq!(kind.to_string(), reason);
    }
}

#[test]
fn a_paste_that_isnt_a_login_says_what_to_paste() {
    use crate::PasteError;
    assert_eq!(PasteError::Empty.to_string(), "Nothing was pasted.");
    assert_eq!(
        PasteError::NoCode.to_string(),
        "That address has no login code. Log in again and paste the address you land on."
    );
}
