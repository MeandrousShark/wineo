use std::cell::RefCell;
use std::ffi::OsString;

use super::*;
use crate::error::Error;
use crate::key_store::{
    KeySource, KeySpec, Keyring, Saved, find_key, key_file, remove_key, save_key,
};
use crate::paths::Paths;

fn code(code: i32) -> KeyringError {
    failure(code, || Some("The text macOS has.".to_owned()))
}

/// What a failure says.
fn said(error: KeyringError) -> String {
    match error {
        KeyringError::Failed(text) => text.to_string(),
        KeyringError::Unavailable => panic!("expected a failure"),
    }
}

const NO_KEYCHAIN: [i32; 2] = [-25291, -25307];
const REPORTED: [i32; 7] = [-128, -25293, -25308, -25315, -25294, -25295, -34018];

#[test]
fn only_having_no_keychain_is_unavailable() {
    for status in NO_KEYCHAIN {
        assert_eq!(code(status), KeyringError::Unavailable, "{status}");
    }
    for status in REPORTED {
        assert_ne!(code(status), KeyringError::Unavailable, "{status}");
    }
}

#[test]
fn each_failure_reads_plainly() {
    let locked = "Keychain is locked and macOS can't ask to unlock it here";
    assert_eq!(said(code(-25308)), locked);
    assert_eq!(said(code(-25315)), locked);
    assert_eq!(said(code(-128)), "the Keychain prompt was cancelled");
    assert_eq!(
        said(code(-25293)),
        "Keychain is locked or denied access to the key"
    );
    assert_eq!(
        said(code(-25295)),
        "Keychain: The text macOS has (error -25295)"
    );
    assert_eq!(said(failure(-25295, || None)), "Keychain error -25295");
}

#[test]
fn no_such_item_is_an_answer() {
    assert_eq!(unless_missing(-25300, None::<String>, || None), Ok(None));
    assert_eq!(unless_missing(-25300, false, || None), Ok(false));
    assert_eq!(
        unless_missing(-25291, false, || None),
        Err(KeyringError::Unavailable)
    );
    assert_eq!(unless_missing(-128, false, || None), Err(code(-128)));
}

#[test]
fn a_key_that_is_not_text_is_an_error_that_does_not_quote_it() {
    assert_eq!(key_text(Some(b"abc".to_vec())), Ok("abc".to_owned()));
    let err = key_text(Some(b"secret\xff".to_vec())).unwrap_err();
    assert!(!format!("{err:?}").contains("secret"));
    assert_eq!(said(err), "the saved key is not text");
}

#[test]
fn an_item_found_without_a_value_is_an_error() {
    assert_eq!(
        said(key_text(None).unwrap_err()),
        "Keychain found the key but gave no value for it"
    );
}

/// Answers every call as Keychain failing with one code would.
struct Failing(i32);

impl Keyring for Failing {
    fn get(&self) -> Result<Option<String>, KeyringError> {
        unless_missing(self.0, None, || None)
    }

    fn set(&self, _key: &str) -> Result<(), KeyringError> {
        Err(failure(self.0, || None))
    }

    fn delete(&self) -> Result<bool, KeyringError> {
        unless_missing(self.0, false, || None)
    }
}

const SPEC: KeySpec = KeySpec {
    env_var: None,
    account: "test",
    file_name: "test-key",
    label: "Test",
};

fn setup() -> (tempfile::TempDir, Paths) {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().to_owned();
    let paths =
        Paths::from_lookup(move |key| (key == "HOME").then(|| OsString::from(&root))).unwrap();
    (home, paths)
}

#[test]
fn without_a_keychain_the_key_file_stands_in() {
    for status in NO_KEYCHAIN {
        let (_home, paths) = setup();
        let keyring = Failing(status);
        let file = key_file(&SPEC, &paths);
        let saved = save_key(&SPEC, &paths, &keyring, "secret").unwrap();
        assert_eq!(saved, Saved::File(file.clone()), "{status}");
        let found = find_key(&SPEC, &paths, |_| None, &keyring)
            .unwrap()
            .unwrap();
        assert_eq!(
            (found.value.as_str(), found.source),
            ("secret", KeySource::File)
        );
        assert!(remove_key(&SPEC, &paths, &keyring).unwrap().file);
        assert!(!file.exists());
    }
}

#[test]
fn a_locked_or_refused_keychain_is_reported_and_writes_no_file() {
    for status in REPORTED {
        let (_home, paths) = setup();
        let keyring = Failing(status);
        let err = save_key(&SPEC, &paths, &keyring, "secret").unwrap_err();
        assert!(matches!(err, Error::Keyring(_)), "{status}: {err}");
        assert!(!format!("{err} {err:?}").contains("secret"), "{err:?}");
        assert!(!key_file(&SPEC, &paths).exists(), "{status}");
        for err in [
            find_key(&SPEC, &paths, |_| None, &keyring).unwrap_err(),
            remove_key(&SPEC, &paths, &keyring).unwrap_err(),
        ] {
            assert!(matches!(err, Error::Keyring(_)), "{status}: {err}");
        }
    }
}

/// A keychain that holds one key.
#[derive(Default)]
struct Holding(RefCell<Option<String>>);

impl Keyring for Holding {
    fn get(&self) -> Result<Option<String>, KeyringError> {
        Ok(self.0.borrow().clone())
    }

    fn set(&self, key: &str) -> Result<(), KeyringError> {
        self.0.replace(Some(key.to_owned()));
        Ok(())
    }

    fn delete(&self) -> Result<bool, KeyringError> {
        Ok(self.0.take().is_some())
    }
}

/// Keys saved on a Mac before wineo used Keychain are in the key file.
#[test]
fn a_key_from_before_keychain_reads_and_moves_when_it_is_saved_again() {
    let (_home, paths) = setup();
    let file = key_file(&SPEC, &paths);
    save_key(&SPEC, &paths, &Failing(-25291), "old").unwrap();
    let keychain = Holding::default();
    let find = || {
        let key = find_key(&SPEC, &paths, |_| None, &keychain)
            .unwrap()
            .unwrap();
        (key.value, key.source)
    };
    assert_eq!(find(), ("old".to_owned(), KeySource::File));
    // Reading alone doesn't move it.
    assert!(file.exists());

    let saved = save_key(&SPEC, &paths, &keychain, "new").unwrap();
    assert_eq!(saved, Saved::Keyring);
    assert!(!file.exists());
    assert_eq!(find(), ("new".to_owned(), KeySource::Keyring));
}
