//! Checks the signed list of a release and its files the way an installed app does, before anybody can load them.
//! Usage: check-signed folder key-in-hexadecimal 0.1.0

use openctrl_update::{Version, read};
use std::error::Error;
use std::path::Path;

const SYSTEMS: [&str; 2] = ["macos-arm64", "windows-x64"];

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [folder, key, version] = &given[..] else {
        return Err("usage: check-signed folder key 0.1.0".into());
    };
    let folder = Path::new(folder);
    let key = openctrl_update::key(key).ok_or("this is not a public key")?;
    let list = std::fs::read(folder.join("openctrl-latest"))?;
    let oldest: Version = "0.0.0".parse().map_err(|_| "no version")?;
    for system in SYSTEMS {
        match read(&list, &key, system, oldest).map_err(|why| format!("{system}: {why:?}"))? {
            Some(news) if news.version.to_string() == *version => {
                news.check(std::fs::read(folder.join(&news.file))?)
                    .map_err(|why| format!("{}: {why:?}", news.file))?;
                println!("{system}: {} is what was signed", news.file);
            }
            Some(news) => return Err(format!("the list is about {}", news.version).into()),
            None => println!("{system}: nothing in this release"),
        }
    }
    Ok(())
}
