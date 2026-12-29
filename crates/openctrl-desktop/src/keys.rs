//! The person's API keys, in the key store of the system and nowhere else. Never put one into a file or a log.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

static KNOWN: LazyLock<Known> = LazyLock::new(Known::default);

/// Whose key it is, such as "openrouter" or the address of a service. It is only ever given to that one.
pub fn keep(whose: &str, key: &str) -> Result<(), String> {
    system::keep(whose, key.trim())?;
    KNOWN.changed(whose, Some(key.trim()));
    Ok(())
}

/// The system may ask the person for their password before it gives the key away. So this is only for whoever uses the key now.
pub fn read(whose: &str) -> Result<Option<String>, String> {
    KNOWN.read(whose, || {
        let key = system::read(whose)?;
        key.map(|key| String::from_utf8(key).map_err(|_| "The stored key is damaged.".into()))
            .transpose()
    })
}

/// Never asks the person anything.
pub fn is_there(whose: &str) -> Result<bool, String> {
    system::is_there(whose)
}

pub fn forget(whose: &str) -> Result<(), String> {
    KNOWN.changed(whose, None);
    system::forget(whose)
}

/// The keys that were read since the start, so that the system asks the person at most once for each. They are only in the memory
/// of this program, as they are while they are used.
#[derive(Default)]
struct Known {
    keys: Mutex<Keys>,
    /// Held while the system asks. Two questions about the same key at the same time would confuse people.
    asking: Mutex<()>,
}

#[derive(Default)]
struct Keys {
    of: HashMap<String, String>,
    /// How often one was replaced or forgotten.
    changes: usize,
}

impl Known {
    fn read(
        &self,
        whose: &str,
        ask: impl FnOnce() -> Result<Option<String>, String>,
    ) -> Result<Option<String>, String> {
        let _one_by_one = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        let before = {
            let keys = self.keys();
            if let Some(key) = keys.of.get(whose) {
                return Ok(Some(key.clone()));
            }
            keys.changes
        };
        let key = ask()?;
        let mut keys = self.keys();
        if let Some(key) = &key
            && keys.changes == before
        {
            keys.of.insert(whose.into(), key.clone());
        }
        Ok(key)
    }

    fn changed(&self, whose: &str, key: Option<&str>) {
        let mut keys = self.keys();
        keys.changes += 1;
        match key {
            Some(key) => keys.of.insert(whose.into(), key.into()),
            None => keys.of.remove(whose),
        };
    }

    fn keys(&self) -> MutexGuard<'_, Keys> {
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use security_framework::base::{Error, Result};
    use security_framework::item::{ItemClass, ItemSearchOptions};
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };

    /// What the person sees in Keychain Access.
    const SERVICE: &str = "openctrl";
    /// `errSecItemNotFound`
    const NOT_THERE: i32 = -25300;

    pub fn keep(whose: &str, key: &str) -> std::result::Result<(), String> {
        set_generic_password(SERVICE, whose, key.as_bytes()).map_err(words)
    }

    pub fn read(whose: &str) -> std::result::Result<Option<Vec<u8>>, String> {
        found(get_generic_password(SERVICE, whose))
    }

    /// Looks only at what stands on the outside. For that, the system asks nobody.
    pub fn is_there(whose: &str) -> std::result::Result<bool, String> {
        let mut search = ItemSearchOptions::new();
        search.class(ItemClass::generic_password());
        search.service(SERVICE).account(whose).load_attributes(true);
        found(search.search()).map(|found| found.is_some_and(|it| !it.is_empty()))
    }

    pub fn forget(whose: &str) -> std::result::Result<(), String> {
        found(delete_generic_password(SERVICE, whose)).map(|_| ())
    }

    fn found<T>(result: Result<T>) -> std::result::Result<Option<T>, String> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.code() == NOT_THERE => Ok(None),
            Err(error) => Err(words(error)),
        }
    }

    fn words(error: Error) -> String {
        let why = error.message().unwrap_or_else(|| error.to_string());
        format!("The key store of your Mac says: {why}")
    }
}

#[cfg(target_os = "windows")]
mod system {
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };
    use windows::core::{Error, HSTRING, PWSTR, Result};

    /// What the person sees in Credential Manager.
    fn name(whose: &str) -> HSTRING {
        HSTRING::from(format!("openctrl {whose}"))
    }

    pub fn keep(whose: &str, key: &str) -> std::result::Result<(), String> {
        let (name, user) = (name(whose), HSTRING::from("API key"));
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_ptr().cast_mut()),
            UserName: PWSTR(user.as_ptr().cast_mut()),
            CredentialBlobSize: u32::try_from(key.len()).unwrap_or(u32::MAX),
            CredentialBlob: key.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..CREDENTIALW::default()
        };
        // SAFETY: the system only reads all of this, and all of it lives until after the call.
        unsafe { CredWriteW(&raw const credential, 0) }.map_err(words)
    }

    pub fn read(whose: &str) -> std::result::Result<Option<Vec<u8>>, String> {
        let mut stored: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `stored` is valid for writing.
        let result = unsafe { CredReadW(&name(whose), CRED_TYPE_GENERIC, None, &raw mut stored) };
        if found(result)?.is_none() {
            return Ok(None);
        }
        // SAFETY: after success it points to a credential whose key has this many bytes, until it is freed.
        unsafe {
            let length = (*stored).CredentialBlobSize as usize;
            let key = (length > 0)
                .then(|| std::slice::from_raw_parts((*stored).CredentialBlob, length).to_vec());
            CredFree(stored.cast());
            Ok(Some(key.unwrap_or_default()))
        }
    }

    /// Here the system asks nobody.
    pub fn is_there(whose: &str) -> std::result::Result<bool, String> {
        read(whose).map(|key| key.is_some())
    }

    pub fn forget(whose: &str) -> std::result::Result<(), String> {
        // SAFETY: only takes a name.
        found(unsafe { CredDeleteW(&name(whose), CRED_TYPE_GENERIC, None) }).map(|_| ())
    }

    fn found(result: Result<()>) -> std::result::Result<Option<()>, String> {
        match result {
            Ok(()) => Ok(Some(())),
            Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
            Err(error) => Err(words(error)),
        }
    }

    fn words(error: Error) -> String {
        format!("The key store of Windows says: {}", error.message())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// The system may ask the person for the password each time, and they had only one click for "Allow".
    #[test]
    fn a_key_is_read_only_once_after_each_start() {
        let (known, asked) = (Known::default(), Cell::new(0));
        let read = |whose: &str, answer: Result<Option<String>, String>| {
            known.read(whose, || {
                asked.set(asked.get() + 1);
                answer
            })
        };
        let key = |text: &str| Ok(Some(text.to_string()));
        assert_eq!(read("a", key("one")), key("one"));
        assert_eq!(read("a", key("other")), key("one"));
        assert_eq!(asked.get(), 1);
        // A key goes to nobody else.
        assert_eq!(read("b", key("two")), key("two"));
        // Whoever said no, or has no key yet, may do so a moment later.
        assert_eq!(read("c", Err("no".into())), Err("no".into()));
        assert_eq!(read("c", Ok(None)), Ok(None));
        assert_eq!(read("c", key("three")), key("three"));
        assert_eq!(asked.get(), 5);
        // A new one counts at once, and one that is gone is gone.
        known.changed("a", Some("new"));
        assert_eq!(read("a", key("old")), key("new"));
        known.changed("a", None);
        assert_eq!(read("a", Ok(None)), Ok(None));
        assert_eq!(read("b", key("other")), key("two"));
    }

    /// The question of the system can be open for minutes.
    #[test]
    fn a_key_that_was_replaced_while_the_system_asked_does_not_come_back() {
        let known = Known::default();
        let old = known.read("a", || {
            known.changed("a", None);
            Ok(Some("old".into()))
        });
        assert_eq!(old, Ok(Some("old".into())));
        assert_eq!(known.read("a", || Ok(None)), Ok(None));
    }

    #[test]
    #[ignore = "writes to the real key store and cleans up after itself"]
    fn a_key_is_kept_replaced_and_forgotten() {
        let whose = format!("test {}", std::process::id());
        assert_eq!(read(&whose), Ok(None));
        assert_eq!(is_there(&whose), Ok(false));
        assert_eq!(forget(&whose), Ok(()), "nothing to forget");
        keep(&whose, " made-up-1\n").unwrap();
        assert_eq!(is_there(&whose), Ok(true));
        assert_eq!(read(&whose), Ok(Some("made-up-1".into())));
        keep(&whose, "made-up-2").unwrap();
        let second = read(&whose);
        let other = read(&format!("{whose} other"));
        forget(&whose).unwrap();
        assert_eq!(second, Ok(Some("made-up-2".into())));
        assert_eq!(other, Ok(None), "a key goes to nobody else");
        assert_eq!(read(&whose), Ok(None));
    }
}
