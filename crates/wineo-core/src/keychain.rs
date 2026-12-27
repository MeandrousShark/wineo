//! Keychain on macOS. How its errors read lives here, away from the calls
//! themselves, so Linux tests it too.

use crate::key_store::KeyringError;
use crate::text::text;

#[cfg(target_os = "macos")]
mod system;
#[cfg(target_os = "macos")]
pub(crate) use system::KeychainKeyring;

/// The `OSStatus` codes from Security's `SecBase.h` that wineo tells apart.
mod status {
    pub const USER_CANCELED: i32 = -128;
    pub const NOT_AVAILABLE: i32 = -25291;
    pub const AUTH_FAILED: i32 = -25293;
    #[cfg(target_os = "macos")]
    pub const DUPLICATE_ITEM: i32 = -25299;
    pub const ITEM_NOT_FOUND: i32 = -25300;
    pub const NO_DEFAULT_KEYCHAIN: i32 = -25307;
    pub const INTERACTION_NOT_ALLOWED: i32 = -25308;
    pub const INTERACTION_REQUIRED: i32 = -25315;
}

/// What a failed Keychain call means. Only having no keychain at all is
/// `Unavailable`; a locked or refused one is reported, so the key never goes
/// to plain text without the user knowing. `describe` is macOS's own text
/// for the code, which never holds anything of the item's.
fn failure(code: i32, describe: impl FnOnce() -> Option<String>) -> KeyringError {
    let message = match code {
        status::NOT_AVAILABLE | status::NO_DEFAULT_KEYCHAIN => return KeyringError::Unavailable,
        status::INTERACTION_NOT_ALLOWED | status::INTERACTION_REQUIRED => {
            text!("core-keys-keychain-locked")
        }
        status::USER_CANCELED => text!("core-keys-keychain-cancelled"),
        status::AUTH_FAILED => text!("core-keys-keychain-denied"),
        _ => match describe() {
            Some(text) => text!(
                "core-keys-keychain-error",
                reason = text.trim_end_matches('.'),
                code
            ),
            None => text!("core-keys-keychain-error-bare", code),
        },
    };
    KeyringError::Failed(message)
}

/// `failure`, except that no such item is an answer and not an error.
fn unless_missing<T>(
    code: i32,
    missing: T,
    describe: impl FnOnce() -> Option<String>,
) -> Result<T, KeyringError> {
    if code == status::ITEM_NOT_FOUND {
        return Ok(missing);
    }
    Err(failure(code, describe))
}

/// An item's bytes as a key. An item that was found without any is not the
/// same as no item. The error never quotes them.
fn key_text(data: Option<Vec<u8>>) -> Result<String, KeyringError> {
    let data = data.ok_or_else(|| KeyringError::Failed(text!("core-keys-keychain-no-value")))?;
    String::from_utf8(data).map_err(|_| KeyringError::Failed(text!("core-keys-not-text")))
}

#[cfg(test)]
mod tests;
