//! What the windows with pictures have at the top. It is their title bar, too, so the three buttons of a Mac stand in it, and on
//! Windows openctrl draws those itself.

use crate::editors::Sign;
use crate::parts::{pressable, reachable};
use crate::theme::Theme;
use gpui::{
    AnyElement, App, Bounds, DisplayId, Div, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Role, Size, Stateful,
    StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBounds, WindowControlArea,
    WindowOptions, div, point, prelude::FluentBuilder, px, size, svg,
};

const MAC: bool = cfg!(target_os = "macos");

pub const WIDTH: f32 = 1440.0;
pub const HEIGHT: f32 = 900.0;
pub const LEAST_WIDTH: f32 = 900.0;
pub const LEAST_HEIGHT: f32 = 600.0;

/// How high the bar is.
pub const BAR: f32 = 52.0;
/// The three buttons of a Mac stand before the first thing in it.
pub const BESIDE_THE_BUTTONS: f32 = 78.0;
/// Each of the three buttons of Windows, so that they stand as the design shows them.
const WINDOW_BUTTON: f32 = 38.0;

/// For a window that has such a bar, on this display or else on the first one. It is as large as the design shows it, or as much of
/// that as fits.
pub fn options(title: &'static str, display: Option<DisplayId>, cx: &App) -> WindowOptions {
    let shown = display.and_then(|id| cx.find_display(id));
    let shown = shown.or_else(|| cx.primary_display());
    let (size_of_it, least) = sizes(shown.map(|display| display.visible_bounds().size));
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            display, size_of_it, cx,
        ))),
        display_id: display,
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(18.0), px(19.0))),
        }),
        window_min_size: Some(least),
        ..Default::default()
    }
}

/// How large the window is at first, and how small it can become. On a small display, or with everything enlarged, both fit into the
/// `room` that the task bar or the dock leaves: whatever hangs over the edge can only be reached by moving the window.
fn sizes(room: Option<Size<Pixels>>) -> (Size<Pixels>, Size<Pixels>) {
    /// One sees what lies behind it.
    const AROUND: f32 = 80.0;
    let Some(room) = room else {
        return (
            size(px(WIDTH), px(HEIGHT)),
            size(px(LEAST_WIDTH), px(LEAST_HEIGHT)),
        );
    };
    let side = |wanted: f32, least: f32, room: Pixels| {
        let room = f32::from(room);
        let least = least.min(room);
        (px(wanted.min(room - AROUND).max(least)), px(least))
    };
    let (width, least_width) = side(WIDTH, LEAST_WIDTH, room.width);
    let (height, least_height) = side(HEIGHT, LEAST_HEIGHT, room.height);
    (size(width, height), size(least_width, least_height))
}

/// Whether those of a Mac are in it now.
pub fn has_buttons_before(window: &Window) -> bool {
    MAC && !window.is_fullscreen()
}

/// A button without a ground of its own. It stays readable when there is nothing to take back.
pub fn quiet(name: &'static str, sign: Sign, works: bool, theme: &Theme) -> Stateful<Div> {
    let theme = *theme;
    reachable(pressable(name, name), &theme)
        .debug_selector(move || name.into())
        .h(px(34.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(7.0))
        .pl(px(10.0))
        .pr(px(11.0))
        .rounded(px(6.0))
        .when(works, |button| {
            button
                .hover(|button| button.bg(theme.quiet))
                .active(|button| button.opacity(0.85))
        })
        .when(!works, |button| button.opacity(0.5))
        .text_size(px(14.0))
        .line_height(px(20.0))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(sign.draw(px(17.0), theme.text))
        .child(name)
}

/// Windows itself does what they say, and shows its menu for snapping at the middle one.
pub fn window_buttons(window: &Window, theme: &Theme) -> AnyElement {
    let theme = *theme;
    let button = |name: &'static str, path: &str, area: WindowControlArea| {
        let source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{path}" fill="none" stroke="black" stroke-width="1.3"/></svg>"#
        );
        let hover = match area {
            WindowControlArea::Close => theme.danger,
            _ => theme.quiet_hover,
        };
        div()
            .id(name)
            .role(Role::Button)
            .aria_label(name)
            .debug_selector(move || name.into())
            .window_control_area(area)
            .w(px(WINDOW_BUTTON))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .hover(move |button| button.bg(hover))
            .child(
                svg()
                    .data(source.as_bytes())
                    .size(px(16.0))
                    .text_color(theme.text),
            )
    };
    let larger = match window.is_maximized() {
        true => "M3.5 5.5H10.5V12.5H3.5ZM5.5 5.5V3.5H12.5V10.5H10.5",
        false => "M3 3H13V13H3Z",
    };
    div()
        .h_full()
        .flex_none()
        .flex()
        .pl(px(15.0))
        .child(button("Minimize", "M3 8H13", WindowControlArea::Min))
        .child(button("Maximize", larger, WindowControlArea::Max))
        .child(button(
            "Close",
            "M3 3L13 13M13 3L3 13",
            WindowControlArea::Close,
        ))
        .into_any_element()
}

/// On Windows the system moves it. On a Mac the window has to ask for it.
pub fn moves_the_window(bar: Stateful<Div>) -> Stateful<Div> {
    if !MAC {
        return bar.window_control_area(WindowControlArea::Drag);
    }
    bar.on_mouse_down(
        MouseButton::Left,
        |event: &MouseDownEvent, window, _| match event.click_count {
            2 => window.titlebar_double_click(),
            _ => window.start_window_move(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 150 percent on a display of 1366 x 768, for example, leaves 911 x 470 above the task bar.
    #[test]
    fn it_fits_on_a_small_display() {
        for (width, height) in [(960.0, 500.0), (911.0, 470.0), (800.0, 560.0)] {
            let room = size(px(width), px(height));
            let (first, least) = sizes(Some(room));
            for it in [first, least] {
                assert!(it.width <= room.width && it.height <= room.height, "{it:?}");
            }
            assert!(least.width <= first.width && least.height <= first.height);
        }
        let (first, least) = sizes(Some(size(px(2560.0), px(1400.0))));
        assert_eq!(first, size(px(WIDTH), px(HEIGHT)));
        assert_eq!(least, size(px(LEAST_WIDTH), px(LEAST_HEIGHT)));
    }
}
