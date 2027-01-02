use super::*;
use openctrl_picture::{NotRead, file, read_styles};

fn sign(color: u8) -> Vec<u8> {
    let mut picture = Pixmap::new(6, 4).unwrap();
    picture.data_mut().fill(color);
    file::png(&picture, 1.0).unwrap()
}

#[test]
fn own_styles_are_there_after_a_start() {
    let room = Room::new("styles");
    let text = "openctrl styles 1\nstyle लाल\n";
    assert_eq!(room.store().keep_own_styles(text), Ok(None));
    assert_eq!(room.store().own_styles().unwrap(), text);
}

/// Nobody can repair the file by voice. So it is out of the way, and nothing of it is thrown away.
#[test]
fn a_damaged_list_of_styles_does_not_stand_in_the_way() {
    let room = Room::new("damaged-styles");
    let new = "openctrl styles 1\n";
    fs::create_dir_all(&room.folder).unwrap();
    let damaged: [&[u8]; 3] = [b"\xff\xfe", b"openctrl styles 1\nstyle ", b"what is this"];
    for (number, bytes) in (1..).zip(damaged) {
        fs::write(room.folder.join("own-styles"), bytes).unwrap();
        let store = room.store();
        assert_eq!(
            read_styles(&store.own_styles().unwrap()),
            Err(NotRead::Broken)
        );
        let told = store.keep_own_styles(new).unwrap().unwrap();
        let aside = match number {
            1 => "own-styles-damaged".into(),
            number => format!("own-styles-damaged-{number}"),
        };
        assert!(told.contains(&aside), "{told}");
        assert_eq!(fs::read(room.folder.join(aside)).unwrap(), bytes);
        assert_eq!(store.own_styles().unwrap(), new);
        assert_eq!(store.keep_own_styles(new), Ok(None), "once is enough");
    }
    // What a newer one has written is not damaged, and nobody may replace it.
    let newer = "openctrl styles 2\nsomething else\n";
    fs::write(room.folder.join("own-styles"), newer).unwrap();
    is_plain(&room.store().keep_own_styles(new).unwrap_err());
    assert_eq!(room.store().own_styles().unwrap(), newer);
}

#[test]
fn own_pictures_have_names_that_one_can_say() {
    let room = Room::new("signs");
    let store = room.store();
    let add = |name: &str, color| store.add_own_picture(&room.file(name, &sign(color)));
    assert_eq!(add("Our sign.png", 10), Ok("Our sign".into()));
    assert_eq!(
        add("Our sign.png", 10),
        Ok("Our sign".into()),
        "the same again"
    );
    assert_eq!(add("our sign.png", 20), Ok("our sign 2".into()));
    assert_eq!(add("v1.2.png", 30), Ok("v1.2".into()));
    assert_eq!(
        room.store().own_pictures(),
        ["Our sign", "our sign 2", "v1.2"]
    );
    let color = |name: &str| Some(room.store().own_picture(name)?.data()[0]);
    assert_eq!(
        [color("Our sign"), color("our sign 2"), color("v1.2")],
        [10, 20, 30].map(Some)
    );
    assert_eq!(color("OUR SIGN"), Some(10));
    for nobody in ["", "Our", "../own-pictures/Our sign", "Our sign.png", "/"] {
        assert_eq!(color(nobody), None, "{nobody}");
    }
    // One that is broken does not cost the others.
    fs::write(room.folder.join("own-pictures").join("v1.2.png"), b"x").unwrap();
    assert_eq!((color("v1.2"), color("Our sign")), (None, Some(10)));
}
