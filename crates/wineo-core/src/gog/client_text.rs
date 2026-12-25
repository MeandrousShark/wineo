//! What wineo-gog's errors say, as messages. That crate knows nothing of
//! catalogs, and its errors are never wrapped, so a cancel or a 404 is still
//! found by type.

use wineo_gog::{Endpoint, Error, ErrorKind, PasteError};

use crate::text::{Text, text};

pub(crate) fn error(error: &Error) -> Text {
    text!(
        "core-gog-request-failed",
        request = request(error.endpoint()),
        reason = reason(error.kind())
    )
}

/// What `core-gog-request-failed` picks its words by.
fn request(endpoint: Endpoint) -> &'static str {
    match endpoint {
        Endpoint::Setup => "setup",
        Endpoint::Token => "token",
        Endpoint::Owned => "owned",
        Endpoint::OwnedIds => "owned-ids",
        Endpoint::Product => "product",
        Endpoint::Link => "link",
        Endpoint::Builds => "builds",
        Endpoint::Playtime => "playtime",
        Endpoint::GameArt => "game-art",
        Endpoint::Profile => "profile",
        Endpoint::Download => "download",
        Endpoint::Checksum => "checksum",
        Endpoint::Cache => "cache",
        Endpoint::Repository => "repository",
        Endpoint::DepotManifest => "depot-manifest",
        Endpoint::Dependencies => "dependencies",
        Endpoint::SecureLink => "secure-link",
        Endpoint::Chunk => "chunk",
    }
}

pub(crate) fn reason(kind: ErrorKind) -> Text {
    match kind {
        ErrorKind::Server(status) | ErrorKind::Status(status) => {
            text!("core-gog-reason-status", status)
        }
        ErrorKind::Connect => text!("core-gog-reason-connect"),
        ErrorKind::Timeout => text!("core-gog-reason-timeout"),
        ErrorKind::Request => text!("core-gog-reason-request"),
        ErrorKind::InvalidGrant => text!("core-gog-reason-invalid-grant"),
        ErrorKind::Unauthorized => text!("core-gog-reason-unauthorized"),
        ErrorKind::RateLimited => text!("core-gog-reason-rate-limited"),
        ErrorKind::Body => text!("core-gog-reason-body"),
        ErrorKind::TooLarge => text!("core-gog-reason-too-large"),
        ErrorKind::Json => text!("core-gog-reason-json"),
        ErrorKind::Malformed => text!("core-gog-reason-malformed"),
        ErrorKind::UntrustedLink => text!("core-gog-reason-untrusted-link"),
        ErrorKind::Canceled => text!("core-gog-reason-canceled"),
        ErrorKind::Disk(error) => {
            text!(
                "core-gog-reason-disk",
                error = Text::plain(error.to_string())
            )
        }
        ErrorKind::WrongSize => text!("core-gog-reason-wrong-size"),
        ErrorKind::UnknownSize => text!("core-gog-reason-unknown-size"),
        ErrorKind::WrongChecksum => text!("core-gog-reason-wrong-checksum"),
        ErrorKind::WrongRange => text!("core-gog-reason-wrong-range"),
    }
}

pub(crate) fn paste(error: PasteError) -> Text {
    match error {
        PasteError::Empty => text!("core-gog-paste-empty"),
        PasteError::NotALogin => text!("core-gog-paste-not-a-login"),
        PasteError::NoCode => text!("core-gog-paste-no-code"),
    }
}

#[cfg(test)]
mod tests;
