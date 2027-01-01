//! What the person keeps for the next picture: their own styles, and their own pictures for symbols and watermarks.

use super::files;
use openctrl_core::private_file::{rename, replace};
use openctrl_picture::{NotRead, Pixmap, file, read_styles};
use openctrl_ui::NEWER_STYLES;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const STYLES: &str = "own-styles";
const PICTURES: &str = "own-pictures";
/// In bytes. Nobody has that many styles.
const LONGEST: usize = 4 << 20;
/// In pixels. A symbol is small, and every picture that shows it keeps a copy.
const LARGEST: u32 = 4_096;
/// More nobody can tell apart.
const MOST: usize = 500;

pub struct Own {
    styles: PathBuf,
    pictures: PathBuf,
}

impl Own {
    pub fn new(folder: &Path) -> Own {
        Own {
            styles: folder.join(STYLES),
            pictures: folder.join(PICTURES),
        }
    }

    pub fn styles(&self) -> Result<String, String> {
        match fs::read(&self.styles) {
            // What is no text is damaged, and whoever reads the styles sees that, too.
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(String::new()),
            // Its folder is missing, or is none.
            Err(why) if why.kind() == ErrorKind::NotADirectory => Ok(String::new()),
            Err(_) => Err("I could not read your own styles. Say it again in a moment.".into()),
        }
    }

    /// If those before were damaged, the answer says where they are now.
    pub fn keep_styles(&self, text: &str) -> Result<Option<String>, String> {
        if text.len() > LONGEST {
            return Err("These are too many styles. Delete some of them first.".into());
        }
        let before = self.styles()?;
        let aside = match read_styles(&before) {
            Err(NotRead::Newer) => return Err(NEWER_STYLES.into()),
            Err(NotRead::Broken) if !before.trim().is_empty() => {
                let aside = self.put_styles_aside().map_err(|why| not_kept(&why))?;
                Some(format!(
                    "The list of your own styles was damaged, so I began a new one. The old one is still in the folder of openctrl, as \
                     “{aside}”."
                ))
            }
            _ => None,
        };
        replace(&self.styles, text.as_bytes()).map_err(|why| not_kept(&why))?;
        Ok(aside)
    }

    /// Under the first name that is free.
    fn put_styles_aside(&self) -> io::Result<String> {
        let names = (1..MOST).map(|number| match number {
            1 => format!("{STYLES}-damaged"),
            number => format!("{STYLES}-damaged-{number}"),
        });
        for name in names {
            let aside = self.styles.with_file_name(&name);
            if !aside.try_exists()? {
                rename(&self.styles, &aside)?;
                return Ok(name);
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// By name.
    pub fn names(&self) -> Vec<String> {
        let files = fs::read_dir(&self.pictures).into_iter().flatten().flatten();
        let names = files.filter_map(|file| {
            let path = file.path();
            let is_one = path.extension().is_some_and(|it| it == "png");
            is_one.then(|| path.file_stem()?.to_str().map(str::to_owned))?
        });
        let mut names: Vec<_> = names.take(MOST).collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    /// The name can come from a file of somebody else, so it is looked up and never becomes a path by itself.
    pub fn picture(&self, name: &str) -> Option<Arc<Pixmap>> {
        let names = self.names();
        let same = names.iter().find(|it| *it == name);
        let alike = || {
            let name = name.to_lowercase();
            names.iter().find(|it| it.to_lowercase() == name)
        };
        let (picture, _) = files::picture(&self.file(same.or_else(alike)?)).ok()?;
        Some(Arc::new(picture))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.pictures.join(format!("{name}.png"))
    }

    /// It is written anew, so nothing else that was in the file comes along. Two with the same name get a number.
    pub fn add(&self, from: &Path) -> Result<String, String> {
        let (picture, scale) = files::picture(from)?;
        if picture.width().max(picture.height()) > LARGEST {
            return Err(
                "This picture is too large for a symbol. Say “open the file” to make it smaller, and save it.".into(),
            );
        }
        let names = self.names();
        if names.len() >= MOST {
            return Err("You have too many own pictures already.".into());
        }
        let wish = from.file_stem().and_then(|it| it.to_str());
        let wish = wish
            .and_then(file::name)
            .unwrap_or_else(|| "Picture".into());
        let numbered = (1..).map(|number| match number {
            1 => wish.clone(),
            number => format!("{wish} {number}"),
        });
        for name in numbered.take(MOST + 1) {
            let Some(there) = names
                .iter()
                .find(|it| it.to_lowercase() == name.to_lowercase())
            else {
                let bytes = file::png(&picture, scale).ok_or("This picture cannot be kept.")?;
                let kept = replace(&self.file(&name), &bytes);
                return kept.map(|()| name).map_err(|why| not_kept(&why));
            };
            if self
                .picture(there)
                .is_some_and(|it| it.data() == picture.data())
            {
                return Ok(there.clone());
            }
        }
        Err("There are too many pictures with this name. Give the file another name first.".into())
    }
}

fn not_kept(why: &io::Error) -> String {
    use ErrorKind::{QuotaExceeded, StorageFull};
    match why.kind() {
        StorageFull | QuotaExceeded => {
            "I could not keep that, because the disk is full.\nDelete something that you do not need, and say it again."
        }
        _ => "I could not keep that, because the folder of openctrl did not take it.\nSay it again in a moment.",
    }
    .into()
}
