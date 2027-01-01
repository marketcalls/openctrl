use crate::menu_bar::{ForVideo, MenuChoice, MenuChoices};
use crate::shortcut;
use futures::channel::mpsc::unbounded;
use openctrl_core::settings::Keys;
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The icon is there as long as this value lives.
pub struct MenuBar(Option<Shown>);

struct Shown {
    _icon: TrayIcon,
    open: MenuItem,
    video: MenuItem,
    for_video: ForVideo,
}

impl MenuBar {
    pub fn new(keys: Keys) -> (MenuBar, MenuChoices) {
        let (send, choices) = unbounded();
        let shown = build(move |choice| {
            let _ = send.unbounded_send(choice); // fails only while the app quits
        });
        if let Err(error) = &shown {
            eprintln!("openctrl could not show its icon next to the clock: {error}");
        }
        let menu = MenuBar(shown.ok());
        menu.show_keys(keys);
        (menu, MenuChoices(choices))
    }

    /// The keys that open the bar stand next to its name.
    pub fn show_keys(&self, keys: Keys) {
        if let Some(shown) = &self.0 {
            let keys = shortcut::name(keys).replace(' ', "");
            shown.open.set_text(format!("Open openctrl\t{keys}"));
        }
    }

    /// The item that begins a video ends it while one runs.
    pub fn show_recording(&self, now: bool) {
        if let Some(shown) = &self.0 {
            shown.for_video.records(now);
            shown.video.set_text(shown.for_video.name());
        }
    }
}

fn build(
    chosen: impl Fn(MenuChoice) + Clone + Send + Sync + 'static,
) -> Result<Shown, Box<dyn std::error::Error>> {
    let open = MenuItem::new("Open openctrl", true, None);
    let picture = MenuItem::new("Take a picture", true, None);
    let for_video = ForVideo::default();
    let video = MenuItem::new(for_video.name(), true, None);
    let pictures = MenuItem::new("My pictures", true, None);
    let settings = MenuItem::new("Settings…", true, None);
    let updates = MenuItem::new("Check for updates…", true, None);
    let quit = MenuItem::new("Quit openctrl", true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &open,
        &PredefinedMenuItem::separator(),
        &picture,
        &video,
        &pictures,
        &PredefinedMenuItem::separator(),
        &settings,
        &updates,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let (from_menu, now) = (chosen.clone(), for_video.clone());
    let choices = [
        (open.id().clone(), MenuChoice::Open),
        (picture.id().clone(), MenuChoice::Picture),
        (video.id().clone(), MenuChoice::Video),
        (pictures.id().clone(), MenuChoice::Pictures),
        (settings.id().clone(), MenuChoice::Settings),
        (updates.id().clone(), MenuChoice::Updates),
        (quit.id().clone(), MenuChoice::Quit),
    ];
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some((_, choice)) = choices.iter().find(|(id, _)| *id == event.id) {
            from_menu(match choice {
                MenuChoice::Video => now.choice(),
                other => *other,
            });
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
    let icon = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("openctrl")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    Ok(Shown {
        _icon: icon,
        open,
        video,
        for_video,
    })
}
