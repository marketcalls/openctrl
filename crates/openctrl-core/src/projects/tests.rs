use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder for one test, which is gone after it.
struct Place(PathBuf);

impl Place {
    fn new() -> Place {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("openctrl-projects-{}-{number}", std::process::id());
        let place = std::env::temp_dir().join(name);
        fs::create_dir_all(&place).unwrap();
        Place(place)
    }

    fn projects(&self) -> Projects {
        Projects::new(self.0.join("projects"))
    }

    fn file(&self, path: &str) -> PathBuf {
        self.0.join("projects").join(path)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn at(project: &str, file: &str) -> At {
    At {
        project: project.into(),
        file: file.into(),
    }
}

#[test]
fn a_file_is_written_and_read_again() {
    let place = Place::new();
    let projects = place.projects();
    let page = at("snake", "index.html");
    let script = at("snake", "parts/of the game/Spiel für 2 (neu).js");
    projects.write(&page, b"<p>one</p>").unwrap();
    projects.write(&script, "let a = 1;\n".as_bytes()).unwrap();
    projects.write(&page, b"<p>two</p>").unwrap();
    assert_eq!(projects.read(&page).unwrap(), "<p>two</p>");
    assert_eq!(projects.read(&script).unwrap(), "let a = 1;\n");
    let files = projects.files("snake").unwrap();
    let names: Vec<_> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["index.html", script.file.as_str()]);
    assert_eq!(files[0].1, 10);
    // Nothing is left of the way there.
    let left = fs::read_dir(place.file("snake")).unwrap().count();
    assert_eq!(left, 2);
}

#[test]
fn only_a_page_is_there_for_the_browser() {
    let place = Place::new();
    let projects = place.projects();
    for file in ["a.html", "b/C.HTM", "game.js", "picture.svg"] {
        projects.write(&at("snake", file), b"x").unwrap();
    }
    for file in ["a.html", "b/C.HTM"] {
        let path = place.file("snake").join(file);
        assert_eq!(projects.page("snake", file), Ok(path));
    }
    for file in ["game.js", "picture.svg", "none.html", "b"] {
        assert!(projects.page("snake", file).is_err(), "{file}");
    }
}

/// Windows opens no folder like this.
#[cfg(unix)]
#[test]
fn the_project_that_was_worked_on_last_is_named_first() {
    let place = Place::new();
    let projects = place.projects();
    for (project, seconds) in [("a", 20), ("b", 30), ("c", 10)] {
        projects.write(&at(project, "a.txt"), b"x").unwrap();
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        let folder = File::open(place.file(project)).unwrap();
        folder.set_modified(time).unwrap();
    }
    assert_eq!(projects.all(), ["b", "a", "c"]);
}

#[test]
fn a_name_never_leads_out_of_the_project() {
    let place = Place::new();
    let projects = place.projects();
    projects.write(&at("snake", "a.txt"), b"a").unwrap();
    fs::write(place.0.join("secret.txt"), "secret").unwrap();
    for file in [
        "",
        " ",
        ".",
        "..",
        "../secret.txt",
        "../../secret.txt",
        "a/../../b.txt",
        "a/./b.txt",
        "a//b.txt",
        "/etc/hosts",
        "a/",
        "C:/a.txt",
        "a.txt:hidden",
        "a\\b.txt",
        "~/../a.txt",
        "a\0.txt",
        "a\n.txt",
        "a\u{202e}txt.js",
        "a*.txt",
        "a?.txt",
        "a|b.txt",
        "a<b>.txt",
        "a\".txt",
        "a.txt.",
        "a.txt ",
        " a.txt",
    ] {
        assert!(check_file(file).is_err(), "{file:?}");
        assert!(
            projects.write(&at("snake", file), b"x").is_err(),
            "{file:?}"
        );
        assert!(projects.read(&at("snake", file)).is_err(), "{file:?}");
        assert!(projects.page("snake", file).is_err(), "{file:?}");
    }
    for project in [
        "", "..", ".", "a/b", "/tmp", ".git", "a\\b", "C:", "con", "a ", "x.app",
    ] {
        assert!(
            projects.write(&at(project, "a.txt"), b"x").is_err(),
            "{project:?}"
        );
        assert!(projects.files(project).is_err(), "{project:?}");
        assert!(projects.folder(project).is_err(), "{project:?}");
    }
    assert_eq!(fs::read_dir(place.0.join("projects")).unwrap().count(), 1);
}

#[test]
fn nothing_hidden_is_written_but_the_list_of_what_to_leave_out() {
    for file in [
        ".env",
        ".vscode/tasks.json",
        ".idea/workspace.xml",
        ".git/hooks/pre-commit",
        "a/.hidden",
        ".gitignore/a.txt",
        "a/.gitignore.js",
    ] {
        assert!(check_file(file).is_err(), "{file}");
    }
    for file in [".gitignore", "a/.gitignore"] {
        assert_eq!(check_file(file), Ok(()), "{file}");
    }
    // What somebody else hid there is not told either.
    let place = Place::new();
    let projects = place.projects();
    projects.write(&at("snake", ".gitignore"), b"a").unwrap();
    fs::write(place.file("snake/.secret"), "b").unwrap();
    fs::create_dir(place.file("snake/.git")).unwrap();
    fs::write(place.file("snake/.git/config"), "c").unwrap();
    let files = projects.files("snake").unwrap();
    assert_eq!(files, [(".gitignore".to_owned(), 1)]);
}

#[test]
fn a_kind_that_starts_something_is_refused() {
    let refused = "a.command a.app b.app/Contents/a.txt a.bat a.cmd a.exe a.com a.scr a.lnk a.url a.webloc a.desktop \
                   a.workflow a.scpt a.ps1 a.vbs a.reg a.msi a.pkg a.dmg a.jar a.hta a.EXE a.Bat a.png.exe a.wsf a.jse \
                   a.sh a.tool a.terminal a.appimage a.mobileconfig a.inetloc a.fileloc a.msc a.cpl a.dll a.chm a.sln \
                   a.code-workspace a.xcodeproj/a.txt a.library-ms a.settingcontent-ms build.rs src/Build.rs desktop.ini \
                   a.inf a.url. a.csproj a.docm a.shortcut";
    for file in refused.split_whitespace() {
        assert!(check_file(file).is_err(), "{file}");
    }
    let fine = "index.html game.js style.css app.py main.rs a.c a.cpp a.java a.kt a.swift a.go a.ts a.tsx a.json a.toml \
                a.yaml a.md a.txt a.csv a.svg a.png a.sql README LICENSE Makefile Cargo.toml package.json a.min.js \
                command.js app/a.js exe.txt src/lib.rs";
    for file in fine.split_whitespace() {
        assert_eq!(check_file(file), Ok(()), "{file}");
    }
}

/// An AI that writes one as text leaves a file behind that no app opens.
#[test]
fn a_file_of_the_office_kind_is_never_written_as_text() {
    let place = Place::new();
    let projects = place.projects();
    for (files, instead) in [
        ("a.pptx b/a.PPTX a.ppt a.odp a.potx a.ppsx", "make_slides"),
        ("a.docx a.doc a.odt a.pages", "for text documents"),
        ("a.xlsx a.xls a.ods a.numbers", "for tables"),
    ] {
        for file in files.split_whitespace() {
            let tried = projects.write(&at("talk", file), b"A title");
            let why = tried.expect_err(file);
            assert!(why.contains(instead), "{file}: {why}");
        }
    }
    assert!(!projects.is_there("talk"));
    for file in ["a.csv", "a.txt", "a.md", "pptx.py", "slides.html"] {
        assert_eq!(projects.write(&at("talk", file), b"a"), Ok(()), "{file}");
    }
}

#[test]
fn a_name_that_windows_takes_for_a_device_is_refused() {
    for file in [
        "con",
        "CON.txt",
        "nul.js",
        "aux/a.js",
        "prn .txt",
        "com1.txt",
        "LPT9",
        "com\u{b9}.txt",
        "conin$",
        "CONOUT$.txt",
    ] {
        assert!(check_file(file).is_err(), "{file}");
    }
    for file in [
        "console.js",
        "com.txt",
        "com10.txt",
        "auxiliary.txt",
        "null.js",
    ] {
        assert_eq!(check_file(file), Ok(()), "{file}");
    }
}

#[test]
fn there_is_an_end_to_size_number_and_depth() {
    let place = Place::new();
    let projects = place.projects();
    let much = vec![b'a'; MOST_BYTES];
    projects.write(&at("big", "a.txt"), &much).unwrap();
    let more = vec![b'a'; MOST_BYTES + 1];
    assert!(projects.write(&at("big", "b.txt"), &more).is_err());
    fs::write(place.file("big/c.txt"), &more).unwrap();
    assert!(projects.read(&at("big", "c.txt")).is_err());
    let deep = |folders: usize| "a/".repeat(folders) + "a.txt";
    assert_eq!(check_file(&deep(MOST_FOLDERS)), Ok(()));
    assert!(check_file(&deep(MOST_FOLDERS + 1)).is_err());
    projects
        .write(&at("deep", &deep(MOST_FOLDERS)), b"x")
        .unwrap();
    let files = projects.files("deep").unwrap();
    assert_eq!(files, [(deep(MOST_FOLDERS), 1)]);
    let long = |letters: usize| "a".repeat(letters - 4) + ".txt";
    assert_eq!(check_file(&long(LONGEST)), Ok(()));
    assert!(check_file(&long(LONGEST + 1)).is_err());
    let full = place.file("full");
    fs::create_dir_all(&full).unwrap();
    for number in 0..MOST_FILES {
        fs::write(full.join(format!("{number}.txt")), "").unwrap();
    }
    assert!(projects.write(&at("full", "one more.txt"), b"x").is_err());
    projects.write(&at("full", "7.txt"), b"x").unwrap(); // it is there already
}

#[cfg(unix)]
#[test]
fn a_link_leads_nowhere() {
    use std::os::unix::fs::symlink;
    let place = Place::new();
    let projects = place.projects();
    projects.write(&at("snake", "a.txt"), b"a").unwrap();
    let outside = place.0.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.txt"), "secret").unwrap();
    symlink(&outside, place.file("snake/folder")).unwrap();
    symlink(outside.join("secret.txt"), place.file("snake/file.txt")).unwrap();
    symlink(&outside, place.file("whole")).unwrap();
    for file in [
        at("snake", "folder/secret.txt"),
        at("snake", "folder/new.txt"),
        at("snake", "file.txt"),
        at("whole", "secret.txt"),
        at("whole", "new.txt"),
    ] {
        assert!(projects.write(&file, b"x").is_err(), "{file:?}");
        assert!(projects.read(&file).is_err(), "{file:?}");
    }
    assert!(projects.folder("whole").is_err());
    assert_eq!(projects.all(), ["snake"]);
    let files = projects.files("snake").unwrap();
    assert_eq!(files, [("a.txt".to_owned(), 1)]);
    assert_eq!(
        fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "secret"
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn a_file_can_never_be_run() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new();
    let projects = place.projects();
    let tool = at("tool", "run me.py");
    projects.write(&tool, b"print(1)").unwrap();
    let path = place.file("tool/run me.py");
    let mode = || fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode() & 0o111, 0);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    projects.write(&tool, b"print(2)").unwrap();
    assert_eq!(mode() & 0o111, 0);
}

/// Whoever reads a pipe waits for ever.
#[cfg(unix)]
#[test]
fn only_a_real_file_is_read() {
    let place = Place::new();
    let projects = place.projects();
    projects.write(&at("snake", "a.txt"), b"a").unwrap();
    let pipe = place.file("snake/pipe.txt");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    assert!(projects.read(&at("snake", "pipe.txt")).is_err());
    fs::create_dir(place.file("snake/folder.txt")).unwrap();
    assert!(projects.read(&at("snake", "folder.txt")).is_err());
    assert!(projects.write(&at("snake", "folder.txt"), b"x").is_err());
    fs::write(place.file("snake/data.txt"), [0xff, 0xfe, 0]).unwrap();
    assert!(projects.read(&at("snake", "data.txt")).is_err());
}

#[test]
fn one_passage_is_changed_and_only_if_it_is_there_once() {
    let text = "let a = 1;\nlet b = 1;\n";
    assert_eq!(
        changed(text, "a = 1", "a = 2").unwrap(),
        "let a = 2;\nlet b = 1;\n"
    );
    assert_eq!(changed(text, "let b = 1;\n", "").unwrap(), "let a = 1;\n");
    assert!(
        changed(text, " = 1", " = 2")
            .unwrap_err()
            .contains("more than once")
    );
    assert!(
        changed(text, "c = 1", "c = 2")
            .unwrap_err()
            .contains("not in it")
    );
    assert!(changed(text, "", "x").is_err());
    // They overlap, so nobody knows which one is meant.
    assert!(changed("aaa", "aa", "b").is_err());
    // Another system ends its lines in another way, and an AI does not see that.
    let windows = "let a = 1;\r\nlet b = 1;\r\n";
    let new = changed(windows, "1;\nlet b", "2;\nlet c").unwrap();
    assert_eq!(new, "let a = 2;\r\nlet c = 1;\r\n");
}

#[test]
fn a_long_file_is_read_in_pieces() {
    let line = |number: usize| format!("line {number} {}\n", "x".repeat(90));
    let text: String = (1..=500).map(line).collect();
    let first = piece(&text, 1).unwrap();
    assert!(first.text.starts_with("line 1 ") && first.text.len() <= MOST_AT_ONCE);
    let next = first.next.unwrap();
    assert!(
        first
            .text
            .trim_end()
            .lines()
            .last()
            .unwrap()
            .starts_with(&format!("line {} ", next - 1))
    );
    let mut whole = first.text.to_owned();
    let mut from = Some(next);
    while let Some(line) = from {
        let more = piece(&text, line).unwrap();
        whole += more.text;
        from = more.next;
    }
    assert_eq!(whole, text);
    assert!(piece(&text, 501).is_none() && piece(&text, 0).is_none());
    // One line can be longer than a piece. Its beginning is all there is.
    let long = "y".repeat(MOST_AT_ONCE * 2) + "\nend";
    let first = piece(&long, 1).unwrap();
    assert_eq!(
        (first.text.len(), first.next, first.is_cut),
        (MOST_AT_ONCE, Some(2), true)
    );
    assert_eq!(piece("", 1).unwrap().text, "");
}

/// An address in a page could carry away what the AI read elsewhere.
#[test]
fn a_page_that_leads_to_another_site_is_noticed() {
    let site = |text: &str| leads_to(text);
    assert_eq!(
        site("<script src=\"https://cdn.example.com/a.js\">"),
        ["cdn.example.com"]
    );
    assert_eq!(
        site("fetch('HTTP://a.example/x?y='+z); ws://b.example"),
        ["a.example", "b.example"]
    );
    assert_eq!(site("url(//c.example/x.png)"), ["c.example"]);
    assert_eq!(site("'https:' + '//d.example/'"), ["d.example"]);
    for fine in [
        "<svg xmlns=\"http://www.w3.org/2000/svg\">",
        "// a remark\nlet a = 1; //another one",
        "a = b //c",
        "<script src=\"game.js\"></script>",
        "http://localhost:3000/ http://127.0.0.1:8080",
    ] {
        assert_eq!(site(fine), [""; 0], "{fine}");
    }
}
