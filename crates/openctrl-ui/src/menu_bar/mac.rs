use crate::menu_bar::{MenuChoice, MenuChoices};
use futures::channel::mpsc::{UnboundedSender, unbounded};
use objc2::rc::Retained;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSEventModifierFlags, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::{NSData, NSObject, NSSize, NSString, ns_string};
use openctrl_core::settings::Keys;

/// The icon is there as long as this value lives.
pub struct MenuBar(Option<Shown>);

struct Shown {
    _icon: Retained<NSStatusItem>,
    _target: Retained<Target>,
    open: Retained<NSMenuItem>,
}

struct Choices(UnboundedSender<MenuChoice>);

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenctrlMenuTarget"]
    #[ivars = Choices]
    struct Target;

    impl Target {
        #[unsafe(method(open:))]
        fn open(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Open);
        }

        #[unsafe(method(picture:))]
        fn picture(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Picture);
        }

        #[unsafe(method(video:))]
        fn video(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Video);
        }

        #[unsafe(method(pictures:))]
        fn pictures(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Pictures);
        }

        #[unsafe(method(settings:))]
        fn settings(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Settings);
        }

        #[unsafe(method(updates:))]
        fn updates(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Updates);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: Option<&NSObject>) {
            self.send(MenuChoice::Quit);
        }
    }
);

impl Target {
    fn new(choices: UnboundedSender<MenuChoice>, main: MainThreadMarker) -> Retained<Target> {
        let target = Target::alloc(main).set_ivars(Choices(choices));
        // SAFETY: `init` of NSObject takes nothing and returns the object.
        unsafe { msg_send![super(target), init] }
    }

    fn send(&self, choice: MenuChoice) {
        let _ = self.ivars().0.unbounded_send(choice); // fails only while the app quits
    }
}

impl MenuBar {
    pub fn new(keys: Keys) -> (MenuBar, MenuChoices) {
        let (send, choices) = unbounded();
        let shown = MainThreadMarker::new().map(|main| show(send, main));
        let menu = MenuBar(shown);
        menu.show_keys(keys);
        (menu, MenuChoices(choices))
    }

    /// The keys that open the bar stand next to its name.
    pub fn show_keys(&self, keys: Keys) {
        let Some(shown) = &self.0 else { return };
        shown.open.setKeyEquivalentModifierMask(match keys {
            Keys::AltSpace => NSEventModifierFlags::Option,
            Keys::ControlAltSpace => NSEventModifierFlags::Control | NSEventModifierFlags::Option,
            Keys::ShiftAltSpace => NSEventModifierFlags::Shift | NSEventModifierFlags::Option,
            Keys::MainShiftSpace => NSEventModifierFlags::Shift | NSEventModifierFlags::Command,
        });
    }
}

fn show(send: UnboundedSender<MenuChoice>, main: MainThreadMarker) -> Shown {
    let target = Target::new(send, main);
    let menu = NSMenu::new(main);
    let add = |title: &str, action, key: &str| {
        let (title, key) = (NSString::from_str(title), NSString::from_str(key));
        // SAFETY: `target` has all of these methods and lives as long as the menu.
        let item = unsafe {
            let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(main),
                &title,
                Some(action),
                &key,
            );
            item.setTarget(Some(&target));
            item
        };
        item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        menu.addItem(&item);
        item
    };
    let open = add("Open openctrl", sel!(open:), " ");
    menu.addItem(&NSMenuItem::separatorItem(main));
    add("Take a picture", sel!(picture:), "");
    add("Record a video", sel!(video:), "");
    add("My pictures", sel!(pictures:), "");
    menu.addItem(&NSMenuItem::separatorItem(main));
    add("Settings…", sel!(settings:), ",");
    add("Check for updates…", sel!(updates:), "");
    menu.addItem(&NSMenuItem::separatorItem(main));
    add("Quit openctrl", sel!(quit:), "q");

    let icon_place =
        NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    icon_place.setMenu(Some(&menu));
    if let Some(button) = icon_place.button(main) {
        button.setAccessibilityLabel(Some(ns_string!("openctrl")));
        match icon() {
            Some(icon) => button.setImage(Some(&icon)),
            None => button.setTitle(ns_string!("openctrl")),
        }
    }
    Shown {
        _icon: icon_place,
        _target: target,
        open,
    }
}

/// The logo in one colour. The system chooses which, to fit the menu bar.
fn icon() -> Option<Retained<NSImage>> {
    let source = include_bytes!("../../../../assets/logo/openctrl-symbol.svg");
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(source))?;
    image.setSize(NSSize::new(18.0, 18.0));
    image.setTemplate(true);
    Some(image)
}
