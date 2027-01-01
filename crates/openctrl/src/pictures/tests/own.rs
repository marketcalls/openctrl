use super::*;
use openctrl_picture::file;

fn sign(color: u8) -> Vec<u8> {
    let mut picture = Pixmap::new(6, 4).unwrap();
    picture.data_mut().fill(color);
    file::png(&picture, 1.0).unwrap()
}

#[test]
fn own_styles_are_there_after_a_start() {
    let room = Room::new("styles");
    let text = "openctrl styles 1\nstyle लाल\n";
    room.store().keep_own_styles(text).unwrap();
    assert_eq!(room.store().own_styles().unwrap(), text);
    // Damaged on the disk, or made by somebody else.
    fs::write(room.folder.join("own-styles"), b"\xff\xfe").unwrap();
    is_plain(&room.store().own_styles().unwrap_err());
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
