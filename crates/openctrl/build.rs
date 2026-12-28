//! Gives the program its icon, name and version on Windows. The UI library adds the manifest, so there is none here: the linker
//! refuses two of a kind. openctrl-agent uses this file, too.

#[cfg(not(windows))]
pub fn main() {
    println!("cargo::rerun-if-changed=build.rs");
}

#[cfg(windows)]
pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::env::var;
    use std::path::Path;

    const ICON: &str = "../../assets/logo/openctrl.ico";
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={ICON}");
    let icon = Path::new(&var("CARGO_MANIFEST_DIR")?).join(ICON);
    let icon = icon.display().to_string().replace('\\', "/");
    let (name, about) = (var("CARGO_PKG_NAME")?, var("CARGO_PKG_DESCRIPTION")?);
    let version = var("CARGO_PKG_VERSION")?;
    let numbers = version.replace('.', ",");
    // The UI library looks for the icon under number 1. Windows shows FileDescription as the name, for example in Task Manager.
    let resource = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "{name}"
      VALUE "Comments", "{about}"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "openctrl"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "{name}.exe"
      VALUE "LegalCopyright", "Apache License 2.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let file = Path::new(&var("OUT_DIR")?).join("program.rc");
    std::fs::write(&file, resource)?;
    embed_resource::compile(&file, embed_resource::NONE).manifest_required()?;
    Ok(())
}
