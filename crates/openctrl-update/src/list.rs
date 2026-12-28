//! The signed list that comes with every release. It names one file per system with its size and checksum, so one signature
//! covers everything. The signature stands before the list in the same file, so the two always belong together.

use crate::{Trouble, Version};
use ed25519_dalek::{SIGNATURE_LENGTH, Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Larger lists or files are a mistake or an attack.
pub const LARGEST_LIST: u64 = 64 * 1024;
const LARGEST_FILE: u64 = 300 * 1024 * 1024;

/// A newer version that fits this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    pub version: Version,
    /// What changed, in the words of the release.
    pub notes: String,
    /// The name of the file to load.
    pub file: String,
    pub size: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct List {
    version: String,
    #[serde(default)]
    notes: String,
    files: BTreeMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    size: u64,
    sha256: String,
}

/// Reads the list. Nothing if there is no newer version, or none for this system yet.
pub fn read(
    signed: &[u8],
    key: &[u8; 32],
    system: &str,
    installed: Version,
) -> Result<Option<News>, Trouble> {
    let key = VerifyingKey::from_bytes(key).map_err(|_| Trouble::NotOurs)?;
    let (signature, list) = signed
        .split_first_chunk::<SIGNATURE_LENGTH>()
        .ok_or(Trouble::NotOurs)?;
    let signature = Signature::from_bytes(signature);
    key.verify_strict(list, &signature)
        .map_err(|_| Trouble::NotOurs)?;

    let list: List = serde_json::from_slice(list).map_err(|_| Trouble::NotOurs)?;
    let version: Version = list.version.parse().map_err(|_| Trouble::NotOurs)?;
    let mut files = list.files;
    let Some(file) = files.remove(system).filter(|_| version > installed) else {
        return Ok(None);
    };
    if !is_plain(&file.name) || file.size > LARGEST_FILE {
        return Err(Trouble::NotOurs);
    }
    Ok(Some(News {
        version,
        notes: list.notes,
        file: file.name,
        size: file.size,
        sha256: file.sha256,
    }))
}

/// A file that is what this project signed. Only [`News::check`] makes one, so nothing else can be installed.
pub struct Genuine(Vec<u8>);

impl Genuine {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl News {
    pub fn check(&self, file: Vec<u8>) -> Result<Genuine, Trouble> {
        if file.len() as u64 == self.size && sum(&file) == self.sha256 {
            Ok(Genuine(file))
        } else {
            Err(Trouble::NotOurs)
        }
    }
}

/// The name becomes a part of an address, so it is nothing but a name.
fn is_plain(name: &str) -> bool {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || b"-._".contains(&byte);
    name.starts_with(|first: char| first.is_ascii_alphanumeric()) && name.bytes().all(known)
}

/// Reads a public key from its 64 hexadecimal digits.
pub fn key(digits: &str) -> Option<[u8; 32]> {
    let digit = |byte: u8| char::from(byte).to_digit(16).map(|digit| digit as u8);
    let mut key = [0; 32];
    let (pairs, rest) = digits.as_bytes().as_chunks::<2>();
    if pairs.len() != key.len() || !rest.is_empty() {
        return None;
    }
    for (byte, [high, low]) in key.iter_mut().zip(pairs) {
        *byte = digit(*high)? << 4 | digit(*low)?;
    }
    Some(key)
}

fn sum(file: &[u8]) -> String {
    let sum = Sha256::digest(file);
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    /// Only for tests. The real one never comes near this repository.
    pub(crate) fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    pub(crate) fn list(file: &[u8]) -> String {
        let sum = sum(file);
        format!(
            r#"{{"version": "0.2.0", "notes": "Faster.", "later": 1, "files": {{
                "macos-arm64": {{"name": "openctrl-update-0.2.0-macos-arm64.tar.gz", "size": {}, "sha256": "{sum}"}}}}}}"#,
            file.len()
        )
    }

    pub(crate) fn sign(key: &SigningKey, list: &str) -> Vec<u8> {
        let signature = key.sign(list.as_bytes()).to_bytes();
        [&signature, list.as_bytes()].concat()
    }

    fn read_signed(list: &str, system: &str, installed: &str) -> Result<Option<News>, Trouble> {
        let key = test_key().verifying_key().to_bytes();
        read(&sign(&test_key(), list), &key, system, version(installed))
    }

    #[test]
    fn finds_a_newer_version_for_this_system() {
        let news = read_signed(&list(b"the app"), "macos-arm64", "0.1.9")
            .unwrap()
            .unwrap();
        assert_eq!(news.version, version("0.2.0"));
        assert_eq!(news.notes, "Faster.");
        assert_eq!(news.file, "openctrl-update-0.2.0-macos-arm64.tar.gz");
        assert!(news.check(b"the app".to_vec()).is_ok());
        assert!(news.check(b"The app".to_vec()).is_err());
        assert!(news.check(b"the app and more".to_vec()).is_err());
    }

    #[test]
    fn a_key_has_64_digits() {
        assert_eq!(key(&"0a".repeat(32)), Some([10; 32]));
        assert_eq!(key(&"fF".repeat(32)), Some([255; 32]));
        for wrong in [
            "",
            &"0a".repeat(31),
            &"0a".repeat(33),
            &"+a".repeat(32),
            &"ü".repeat(32),
        ] {
            assert_eq!(key(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_same_an_older_or_a_foreign_one_is_no_news() {
        let list = list(b"the app");
        assert_eq!(read_signed(&list, "macos-arm64", "0.2.0"), Ok(None));
        assert_eq!(read_signed(&list, "macos-arm64", "0.10.0"), Ok(None));
        assert_eq!(read_signed(&list, "windows-x64", "0.1.0"), Ok(None));
    }

    #[test]
    fn refuses_what_this_project_did_not_sign() {
        let list = list(b"the app");
        let key = test_key().verifying_key().to_bytes();
        let ours = sign(&test_key(), &list);
        let mut changed = ours.clone();
        *changed.last_mut().unwrap() ^= 1;
        for signed in [
            sign(&SigningKey::from_bytes(&[8; 32]), &list),
            changed,
            list.clone().into_bytes(),
            ours[..63].to_vec(),
            Vec::new(),
        ] {
            assert_eq!(
                read(&signed, &key, "macos-arm64", version("0.1.0")),
                Err(Trouble::NotOurs)
            );
        }
        assert!(read(&ours, &key, "macos-arm64", version("0.1.0")).is_ok());
    }

    #[test]
    fn refuses_a_signed_list_that_is_wrong() {
        let good = list(b"the app");
        for wrong in [
            good.replace("openctrl-update-0.2.0-macos-arm64.tar.gz", "../../evil"),
            good.replace("openctrl-update-0.2.0-macos-arm64.tar.gz", ""),
            good.replace("openctrl-update-0.2.0-macos-arm64.tar.gz", ".."),
            good.replace("\"size\": 7", "\"size\": 999999999999"),
            good.replace("\"0.2.0\"", "\"new\""),
            "{}".into(),
        ] {
            assert_ne!(wrong, good);
            assert_eq!(
                read_signed(&wrong, "macos-arm64", "0.1.0"),
                Err(Trouble::NotOurs)
            );
        }
    }
}
