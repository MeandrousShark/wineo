# Why a saved key or login couldn't be read, saved, or removed. All of these
# come after core-error-keyring, "the keyring failed: ".

core-keys-not-text = the saved key is not text

## Keychain, on a Mac. $code is the system's number for the error.

core-keys-keychain-locked = Keychain is locked and macOS can't ask to unlock it here
core-keys-keychain-cancelled = the Keychain prompt was cancelled
core-keys-keychain-denied = Keychain is locked or denied access to the key
# $reason is macOS's own words.
core-keys-keychain-error = Keychain: { $reason } (error { $code })
core-keys-keychain-error-bare = Keychain error { $code }
core-keys-keychain-no-value = Keychain found the key but gave no value for it
core-keys-keychain-not-key = Keychain gave something other than the saved key

## The Secret Service, on Linux. $reason is another program's own words.

core-keys-crypto = Crypto error: { $reason }
core-keys-crypto-padding = Crypto error: Unpad Error
core-keys-dbus = DBus error: { $reason }
core-keys-service-locked = Secret Service: object locked
core-keys-service-no-result = Secret Service: no result found
core-keys-service-dismissed = Secret Service: unlock prompt was dismissed
core-keys-service-closed = Secret Service: connection closed before the prompt completed
core-keys-service-missing = No DBus session or Secret Service provider found
core-keys-unexpected = Unexpected Error: { $reason }
