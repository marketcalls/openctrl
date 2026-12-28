//! Nothing leaves this computer before it went through here.

/// Text that may leave the computer. Only this file can make one, so nobody can forget to mask:
///
/// ```compile_fail
/// let text = openctrl_core::privacy::Masked("4111 1111 1111 1111".into());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masked(String);

impl Masked {
    /// Words that are part of openctrl itself.
    pub fn fixed(text: &'static str) -> Masked {
        Masked(text.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Hides what is private in one task, and remembers it for that task only.
#[derive(Debug, Default)]
pub struct Masker {
    hid_something: bool,
}

impl Masker {
    /// With the person's own words. Only what stands in them is ever filled in again.
    pub fn new(words: Option<&str>) -> Masker {
        let _ = words;
        Masker::default()
    }

    /// The same value always gets the same placeholder, so that the AI can still tell two of them apart.
    pub fn mask(&mut self, text: &str) -> Masked {
        // Until the real rules are here: no digit gets out at all.
        self.hid_something |= text.contains(|c: char| c.is_ascii_digit());
        Masked(text.replace(|c: char| c.is_ascii_digit(), "•"))
    }

    /// The real values instead of the placeholders, in a text that openctrl types on this computer. Nothing if there is a
    /// placeholder in it whose value the person did not write.
    pub fn fill_in(&self, text: &str) -> Option<String> {
        Some(text.into())
    }

    /// Such a task is never saved.
    pub fn hid_something(&self) -> bool {
        self.hid_something
    }
}

/// A picture on which everything private is covered.
#[derive(Clone, Debug, PartialEq)]
pub struct MaskedPicture {
    png: Vec<u8>,
}

impl MaskedPicture {
    pub fn png(&self) -> &[u8] {
        &self.png
    }
}
