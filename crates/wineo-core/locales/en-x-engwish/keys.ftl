# Why a saved key or login couldn't be read, saved, or removed. All of these
# come after core-error-keyring, "the keyring failed: ".

core-keys-not-text = the kept safe key is not text

## Keychain, on a Mac. $code is the system's number for the error.

core-keys-keychain-locked = Keychain is wocked and macOS can't ask to unwock it here
core-keys-keychain-cancelled = the Keychain pwompt was cancewed
core-keys-keychain-denied = Keychain is wocked or denied access to the key
# $reason is macOS's own words.
core-keys-keychain-error = Keychain: { $reason } (ewwor { $code })
core-keys-keychain-error-bare = Keychain ewwor { $code }
core-keys-keychain-no-value = Keychain found the key but gave no vawue for it
core-keys-keychain-not-key = Keychain gave something other than the kept safe key

## The Secret Service, on Linux. $reason is another program's own words.

core-keys-crypto = Cwypto ewwor: { $reason }
core-keys-dbus = DBus ewwor: { $reason }
core-keys-service-locked = Secwet Sewvice: object wocked
core-keys-service-no-result = Secwet Sewvice: no wesuwt found
core-keys-service-dismissed = Secwet Sewvice: unwock pwompt was dismissed
core-keys-service-closed = Secwet Sewvice: connection cwosed befowe the pwompt compweted
core-keys-service-missing = No DBus session or Secwet Sewvice pwovider found
core-keys-unexpected = Unexpected Ewwor: { $reason }
