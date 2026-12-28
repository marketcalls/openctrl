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
