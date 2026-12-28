//! The person's API keys, in the key store of the system and nowhere else. Never put one into a file or a log.

/// Whose key it is, such as "openrouter" or the address of a service. It is only ever given to that one.
pub fn keep(whose: &str, key: &str) -> Result<(), String> {
    system::keep(whose, key.trim())
}

pub fn read(whose: &str) -> Result<Option<String>, String> {
    let key = system::read(whose)?;
    key.map(|key| String::from_utf8(key).map_err(|_| "The stored key is damaged.".into()))
        .transpose()
}

pub fn forget(whose: &str) -> Result<(), String> {
    system::forget(whose)
}

#[cfg(target_os = "macos")]
mod system {
    use security_framework::base::{Error, Result};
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

    #[test]
    #[ignore = "writes to the real key store and cleans up after itself"]
    fn a_key_is_kept_replaced_and_forgotten() {
        let whose = format!("test {}", std::process::id());
        assert_eq!(read(&whose), Ok(None));
        assert_eq!(forget(&whose), Ok(()), "nothing to forget");
        keep(&whose, " made-up-1\n").unwrap();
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
