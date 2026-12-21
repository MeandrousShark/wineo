//! The Keychain calls.

use core_foundation::data::CFData;
use security_framework::base::Error;
use security_framework::item::{
    ItemAddOptions, ItemAddValue, ItemClass, ItemSearchOptions, ItemUpdateOptions, ItemUpdateValue,
    Location, SearchResult, update_item,
};
use security_framework::os::macos::keychain::SecKeychain;

use super::{failure, status, text, unless_missing};
use crate::key_store::{KeySpec, Keyring, KeyringError};

const SERVICE: &str = "wineo";

/// One generic password in a keychain, found by its service and account.
///
/// Every call names the one keychain it is about. Without that, macOS would
/// read and delete through the whole search list, System keychain included,
/// but add only to the default one.
pub(crate) struct KeychainKeyring {
    account: String,
    label: String,
    /// The default keychain when None.
    keychain: Option<SecKeychain>,
}

fn failed(err: Error) -> KeyringError {
    failure(err.code(), || err.message())
}

impl KeychainKeyring {
    /// The item holding the key a spec describes, in the default keychain.
    pub(crate) fn for_spec(spec: &KeySpec) -> Self {
        Self {
            account: spec.account.to_owned(),
            label: spec.label.to_owned(),
            keychain: None,
        }
    }

    /// The same item in `keychain`, so a test can use one of its own.
    #[cfg(test)]
    fn in_keychain(spec: &KeySpec, keychain: SecKeychain) -> Self {
        Self {
            keychain: Some(keychain),
            ..Self::for_spec(spec)
        }
    }

    fn keychain(&self) -> Result<SecKeychain, KeyringError> {
        match &self.keychain {
            Some(keychain) => Ok(keychain.clone()),
            None => SecKeychain::default().map_err(failed),
        }
    }

    fn item_in(&self, keychain: &SecKeychain) -> ItemSearchOptions {
        let mut item = ItemSearchOptions::new();
        item.keychains(std::slice::from_ref(keychain))
            .class(ItemClass::generic_password())
            .service(SERVICE)
            .account(&self.account);
        item
    }
}

impl Keyring for KeychainKeyring {
    fn get(&self) -> Result<Option<String>, KeyringError> {
        let keychain = self.keychain()?;
        let found = match self.item_in(&keychain).load_data(true).search() {
            Ok(found) => found,
            Err(err) => return unless_missing(err.code(), None, || err.message()),
        };
        match found.into_iter().next() {
            Some(SearchResult::Data(data)) => text(data).map(Some),
            Some(_) => Err(KeyringError::Failed(
                "Keychain gave something other than the saved key".to_owned(),
            )),
            None => Ok(None),
        }
    }

    fn set(&self, key: &str) -> Result<(), KeyringError> {
        let keychain = self.keychain()?;
        let data = CFData::from_buffer(key.as_bytes());
        let mut item = ItemAddOptions::new(ItemAddValue::Data {
            class: ItemClass::generic_password(),
            data: data.clone(),
        });
        item.set_service(SERVICE)
            .set_account_name(&self.account)
            .set_label(&self.label)
            .set_location(Location::FileKeychain(keychain.clone()));
        match item.add() {
            Err(err) if err.code() == status::DUPLICATE_ITEM => {
                let mut update = ItemUpdateOptions::new();
                update.set_value(ItemUpdateValue::Data(data));
                update_item(&self.item_in(&keychain), &update).map_err(failed)
            }
            added => added.map_err(failed),
        }
    }

    fn delete(&self) -> Result<bool, KeyringError> {
        let keychain = self.keychain()?;
        match self.item_in(&keychain).delete() {
            Ok(()) => Ok(true),
            Err(err) => unless_missing(err.code(), false, || err.message()),
        }
    }
}

#[cfg(test)]
mod tests {
    use security_framework::os::macos::keychain::CreateOptions;

    use super::*;

    /// Works on a keychain file it makes in a temp folder and never opens the
    /// default keychain. macOS adds a new keychain to the user's search list
    /// only when its path has `/login.keychain` in it, so the name matters.
    /// Prompts are off for this process, so a mistake fails and doesn't wait.
    #[test]
    #[ignore = "makes a real keychain file in a temp folder"]
    fn round_trips_through_a_throwaway_keychain() {
        let _no_prompts = SecKeychain::disable_user_interaction().unwrap();
        let root = tempfile::tempdir().unwrap();
        let keychain = CreateOptions::new()
            .password("throwaway")
            .create(root.path().join("wineo-test.keychain"))
            .unwrap();
        let spec = |account| KeySpec {
            env_var: None,
            account,
            file_name: "test-round-trip",
            label: "wineo test key",
        };
        let keyring = KeychainKeyring::in_keychain(&spec("test-round-trip"), keychain.clone());
        let other = KeychainKeyring::in_keychain(&spec("test-other"), keychain.clone());

        assert_eq!(keyring.get(), Ok(None));
        assert_eq!(keyring.delete(), Ok(false));

        keyring.set("first").unwrap();
        other.set("untouched").unwrap();
        assert_eq!(keyring.get(), Ok(Some("first".to_owned())));
        let labelled = keyring
            .item_in(&keychain)
            .label("wineo test key")
            .load_attributes(true)
            .search()
            .unwrap();
        assert_eq!(labelled.len(), 1);

        keyring.set("second").unwrap();
        assert_eq!(keyring.get(), Ok(Some("second".to_owned())));

        assert_eq!(keyring.delete(), Ok(true));
        assert_eq!(keyring.get(), Ok(None));
        assert_eq!(keyring.delete(), Ok(false));
        assert_eq!(other.get(), Ok(Some("untouched".to_owned())));
    }
}
