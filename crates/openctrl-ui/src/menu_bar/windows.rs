use crate::menu_bar::MenuChoice;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The icon is there as long as this value lives.
pub struct MenuBar {
    choices: UnboundedReceiver<MenuChoice>,
    _icon: Option<TrayIcon>,
}

impl MenuBar {
    pub fn new() -> MenuBar {
        let (send, choices) = unbounded();
        let icon = build(move |choice| {
            let _ = send.unbounded_send(choice); // fails only while the app quits
        });
        if let Err(error) = &icon {
            eprintln!("openctrl could not show its icon next to the clock: {error}");
        }
        MenuBar {
            choices,
            _icon: icon.ok(),
        }
    }

    /// A method and not the field, so that whoever waits for a choice also keeps the icon.
    pub async fn chosen(&mut self) -> Option<MenuChoice> {
        self.choices.next().await
    }
}

fn build(
    chosen: impl Fn(MenuChoice) + Clone + Send + Sync + 'static,
) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let open = MenuItem::new("Open openctrl\tAlt+Space", true, None);
    let quit = MenuItem::new("Quit openctrl", true, None);
    let menu = Menu::new();
    menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit])?;
    let (open, quit, from_menu) = (open.id().clone(), quit.id().clone(), chosen.clone());
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id == open {
            from_menu(MenuChoice::Open);
        } else if event.id == quit {
            from_menu(MenuChoice::Quit);
        }
    })));
    TrayIconEvent::set_event_handler(Some(move |event| {
        // Up and not down, or the release would click into the window that just opened.
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            chosen(MenuChoice::Open);
        }
    }));
    let picture = include_bytes!("../../../../assets/logo/openctrl-32.png");
    let picture = image::load_from_memory(picture)?.into_rgba8();
    let (width, height) = picture.dimensions();
    let icon = Icon::from_rgba(picture.into_raw(), width, height)?;
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("openctrl")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    Ok(tray)
}
