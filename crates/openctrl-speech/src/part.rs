//! The part of a file that is already here.

use crate::store::Trouble;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, BufReader, Read, Seek, Write};
use std::path::Path;

/// Stays open from the first byte until it is unpacked, so what is unpacked is what was checked.
pub struct Part {
    file: File,
    hash: Sha256,
    have: u64,
}

impl Part {
    /// Goes on with what is there. Only one at a time can have it.
    pub fn open(path: &Path, size: u64) -> Result<Part, Trouble> {
        let mut part = Part {
            file: Part::hold(path)?,
            hash: Sha256::new(),
            have: 0,
        };
        if part.file.metadata()?.len() > size {
            part.restart()?;
        }
        part.read_again()?;
        Ok(part)
    }

    /// Some disks know no locks. There it is only not noticed.
    pub fn hold(path: &Path) -> Result<File, Trouble> {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        let file = options.open(path)?;
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => Err(Trouble::Busy),
            _ => Ok(file),
        }
    }

    fn read_again(&mut self) -> io::Result<()> {
        let mut some = vec![0; 1024 * 1024];
        loop {
            let count = self.file.read(&mut some)?;
            if count == 0 {
                return Ok(());
            }
            self.hash.update(&some[..count]);
            self.have += count as u64;
        }
    }

    pub fn have(&self) -> u64 {
        self.have
    }

    pub fn add(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)?;
        self.hash.update(bytes);
        self.have += bytes.len() as u64;
        Ok(())
    }

    pub fn restart(&mut self) -> io::Result<()> {
        self.file.set_len(0)?;
        self.file.rewind()?;
        self.hash.reset();
        self.have = 0;
        Ok(())
    }

    /// Whether this is the whole file and the right one. After it, the file is read from its start.
    pub fn is(&mut self, sha256: &str) -> io::Result<bool> {
        self.file.rewind()?;
        Ok(hex(&self.hash.finalize_reset()) == sha256)
    }

    pub fn reader(&self) -> impl Read {
        BufReader::with_capacity(256 * 1024, &self.file)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
