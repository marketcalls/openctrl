use super::*;
use objc2_core_foundation::CFString;
use objc2_core_graphics::{CGBitmapContextCreateImage, kCGColorSpaceDisplayP3};

fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

fn listed(number: u32, pid: u32, layer: i64, place: Place) -> Listed {
    Listed {
        number,
        pid,
        layer,
        place,
    }
}

fn display(place: Place, scale: f32) -> Display {
    Display { place, scale }
}

fn numbers(plan: &Plan) -> Vec<u32> {
    let orders = plan.orders.iter();
    let numbers = orders.filter_map(|it| match it.of {
        Source::Window(number) => Some(number),
        Source::Display(..) => None,
    });
    numbers.collect()
}

#[test]
fn a_window_comes_with_its_menus_and_nothing_else() {
    let window = place(-700.0, 100.0, 400.0, 300.0);
    let on_screen = [
        // A submenu, the menu that it opened from, and the bars of the system.
        listed(1, 7, 101, place(-250.0, 200.0, 100.0, 90.0)),
        listed(2, 7, 101, place(-400.0, 150.0, 150.0, 100.0)),
        listed(3, 7, 25, place(-500.0, 90.0, 30.0, 24.0)),
        // Another document of the same app, and a menu of another app.
        listed(4, 7, 0, place(-650.0, 120.0, 400.0, 300.0)),
        listed(5, 8, 101, place(-650.0, 120.0, 50.0, 50.0)),
        // A palette far away.
        listed(6, 7, 3, place(300.0, 0.0, 80.0, 300.0)),
        listed(9, 7, 0, window),
        listed(10, 7, 101, place(-700.0, 100.0, 50.0, 50.0)),
    ];
    let displays = [
        display(place(0.0, 0.0, 1000.0, 600.0), 2.0),
        display(place(-800.0, 0.0, 800.0, 600.0), 1.0),
    ];
    let plan = of_window(9, &on_screen, &displays).unwrap();
    assert_eq!(numbers(&plan), [9, 2, 1], "from the back to the front");
    assert_eq!(plan.place, place(-700.0, 100.0, 550.0, 300.0));
    assert_eq!((plan.scale, plan.size), (1.0, (550, 300)));
    let spot = plan.orders[2].spot;
    assert_eq!((spot.left, spot.top, spot.width), (450, 100, 100));
    assert_eq!(of_window(77, &on_screen, &displays), Err(Trouble::Gone));
    assert!(of_window(9, &on_screen, &[]).is_err());
}

#[test]
fn a_window_beyond_the_edge_of_the_display_is_there_as_a_whole() {
    let displays = [
        display(place(0.0, 0.0, 1000.0, 600.0), 2.0),
        display(place(2000.0, 0.0, 1000.0, 600.0), 1.0),
    ];
    for window in [
        place(900.0, 500.0, 300.0, 200.0),
        place(-5000.0, 0.0, 300.0, 200.0),
    ] {
        let plan = of_window(1, &[listed(1, 7, 0, window)], &displays).unwrap();
        assert_eq!((plan.place, plan.size), (window, (600, 400)));
    }
}

/// An image as the system makes one. Its colors are as weak as their pixel is thin.
fn image(width: usize, pixels: &[[u8; 4]], space: &CFString) -> Image {
    let mut rgba: Vec<u8> = pixels.concat();
    let rows = pixels.len() / width;
    let space = CGColorSpace::with_name(Some(space)).unwrap();
    // SAFETY: `rgba` has four bytes for each pixel, and it lives longer than the context. The image is a copy.
    let image = unsafe {
        let info = CGImageAlphaInfo::PremultipliedLast.0;
        let data = rgba.as_mut_ptr().cast();
        let context =
            CGBitmapContextCreate(data, width, rows, 8, width * 4, Some(&space), info).unwrap();
        CGBitmapContextCreateImage(Some(&context))
    };
    Image(image.unwrap())
}

fn spot_at(left: u32, top: u32, width: u32, height: u32) -> Spot {
    Spot {
        left,
        top,
        width,
        height,
    }
}

#[test]
fn the_parts_lie_over_each_other_and_keep_their_colors() {
    // SAFETY: a constant of the system.
    let space = unsafe { kCGColorSpaceSRGB };
    let (red, blue) = ([200, 0, 0, 255], [0, 0, 200, 255]);
    // The window: a red line above a blue one. The menu beside it: half as strong as it seems.
    let window = image(2, &[red, red, blue, blue], space);
    let menu = image(2, &[[0, 100, 0, 128], [0, 100, 0, 128]], space);
    let images = [(spot_at(0, 0, 2, 2), window), (spot_at(1, 1, 2, 1), menu)];
    let rgba = drawn((3, 3), &images).unwrap();
    let pixels = rgba.as_chunks::<4>().0;
    assert_eq!(pixels[..3], [red, red, [0; 4]]);
    assert_eq!(pixels[3], blue);
    let [over, alone] = [pixels[4], pixels[5]];
    assert!(over[1].abs_diff(100) <= 1 && over[2].abs_diff(100) <= 1 && over[3] == 255);
    assert!(alone[1].abs_diff(199) <= 1 && alone[3] == 128, "{alone:?}");
    assert_eq!(pixels[6..], [[0; 4]; 3], "below is nothing");
    assert_eq!(drawn((0, 3), &images), None);
}

/// Many displays show more colors than a picture file usually holds.
#[test]
fn the_colors_of_a_display_become_those_of_every_program() {
    // SAFETY: a constant of the system.
    let space = unsafe { kCGColorSpaceDisplayP3 };
    let shown = image(2, &[[128, 128, 128, 255], [200, 100, 50, 255]], space);
    let rgba = drawn((2, 1), &[(spot_at(0, 0, 2, 1), shown)]).unwrap();
    assert!(rgba[..3].iter().all(|it| it.abs_diff(128) <= 1));
    let orange = &rgba[4..7];
    assert!(
        orange[0] > 205 && orange[1] < 98 && orange[2] < 45,
        "{orange:?}"
    );
}

/// All that can be seen on this screen is only counted here, and never kept or shown.
mod on_this_screen {
    use super::*;
    use crate::taking::trial::differs;

    fn all() -> Subject {
        Subject {
            of: Of::Screen,
            pointer: false,
            without: Vec::new(),
        }
    }

    fn shoot(subject: &Subject) -> Shot {
        let begin = Instant::now();
        let shot = MacCamera.shoot(subject).unwrap();
        println!("{shot:?} after {:?}", begin.elapsed());
        shot
    }

    /// Of a hundred pixels.
    fn empty(shot: &Shot) -> usize {
        let pixels = shot.rgba.as_chunks::<4>().0.iter();
        pixels.filter(|it| it[3] == 0).count() * 400 / shot.rgba.len()
    }

    #[test]
    #[ignore = "takes a picture of the screen"]
    fn every_display_is_there_with_all_its_pixels() {
        let shown = MacCamera.shown().unwrap();
        println!(
            "{} displays, {} windows, {} of them beside another one",
            shown.displays.len(),
            shown.windows.len(),
            shown.windows.iter().filter(|it| it.is_beside).count()
        );
        let whole = shown.displays.iter().map(|it| it.place).reduce(around);
        let shot = shoot(&all());
        let whole = whole.unwrap();
        assert_eq!(shot.place(), whole);
        assert_eq!(shot.width as f32, whole.width * shot.scale());
        for it in &shown.displays {
            let alone = shoot(&Subject {
                of: Of::Area(it.place),
                ..all()
            });
            assert_eq!(alone.width as f32, it.place.width * it.scale);
            assert_eq!(alone.height as f32, it.place.height * it.scale);
            assert_eq!(empty(&alone), 0);
        }
    }

    /// As for a second display with fewer pixels: what is asked for in a larger size fills all of it.
    #[test]
    #[ignore = "takes a picture of the screen"]
    fn a_display_with_fewer_pixels_is_made_larger() {
        let displays = arrange::displays_with_scale();
        let part = place(displays[0].place.x, displays[0].place.y, 300.0, 200.0);
        let mut plan = of_screen(part, &displays[..1], &[]).unwrap();
        plan.size = (plan.size.0 * 2, plan.size.1 * 2);
        plan.orders[0].spot.width *= 2;
        plan.orders[0].spot.height *= 2;
        let rgba = drawn(plan.size, &images(&plan.orders, false).unwrap()).unwrap();
        let shot = Shot::of_one(plan.size, rgba, part, plan.scale * 2.0).unwrap();
        println!("{shot:?}");
        assert_eq!(empty(&shot), 0);
    }

    #[test]
    #[ignore = "takes a picture of the screen"]
    fn a_window_is_the_same_alone_and_on_the_screen_and_can_be_left_out() {
        let shown = MacCamera.shown().unwrap();
        let front = shown.windows.iter().find(|it| !it.is_beside).unwrap();
        let alone = shoot(&Subject {
            of: Of::Window(front.number),
            ..all()
        });
        let inside = place(
            front.place.x + 40.0,
            front.place.y + 40.0,
            front.place.width - 80.0,
            front.place.height - 80.0,
        );
        let there = Subject {
            of: Of::Area(inside),
            ..all()
        };
        let (on_screen, cut) = (shoot(&there), alone.cut_to(inside).unwrap());
        println!("{} of 100 pixels differ alone", differs(&on_screen, &cut));
        let without = shoot(&Subject {
            without: vec![front.number],
            ..there
        });
        println!("{} of 100 differ without it", differs(&on_screen, &without));
        println!("{} of 100 are empty alone", empty(&alone));
    }

    #[test]
    #[ignore = "takes a picture of the screen"]
    fn the_pointer_is_drawn_in() {
        let (without, with) = (
            shoot(&all()),
            shoot(&Subject {
                pointer: true,
                ..all()
            }),
        );
        let changed = without.rgba.iter().zip(&with.rgba);
        println!("{} bytes differ", changed.filter(|(a, b)| a != b).count());
    }
}
