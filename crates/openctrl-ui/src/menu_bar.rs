//! The icon in the menu bar of macOS.

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use objc2::rc::Retained;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSEventModifierFlags, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::{NSData, NSObject, NSSize, NSString, ns_string};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuChoice {
    Open,
    Quit,
}

/// The icon is there as long as this value lives.
pub struct MenuBar {
    choices: UnboundedReceiver<MenuChoice>,
    _item: Option<Retained<NSStatusItem>>,
    _target: Option<Retained<Target>>,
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
    pub fn new() -> MenuBar {
        let (send, choices) = unbounded();
        let Some(main) = MainThreadMarker::new() else {
            return MenuBar {
                choices,
                _item: None,
                _target: None,
            };
        };
        let target = Target::new(send, main);
        let menu = NSMenu::new(main);
        let add = |title: &str, action, key: &str, keys: NSEventModifierFlags| {
            let (title, key) = (NSString::from_str(title), NSString::from_str(key));
            // SAFETY: `target` has both methods and lives as long as the menu.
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
            item.setKeyEquivalentModifierMask(keys);
            menu.addItem(&item);
        };
        add(
            "Open openctrl",
            sel!(open:),
            " ",
            NSEventModifierFlags::Option,
        );
        menu.addItem(&NSMenuItem::separatorItem(main));
        add(
            "Quit openctrl",
            sel!(quit:),
            "q",
            NSEventModifierFlags::Command,
        );

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        item.setMenu(Some(&menu));
        if let Some(button) = item.button(main) {
            button.setAccessibilityLabel(Some(ns_string!("openctrl")));
            match icon() {
                Some(icon) => button.setImage(Some(&icon)),
                None => button.setTitle(ns_string!("openctrl")),
            }
        }
        MenuBar {
            choices,
            _item: Some(item),
            _target: Some(target),
        }
    }
}

impl MenuBar {
    /// A method and not the field, so that whoever waits for a choice also keeps the icon.
    pub async fn chosen(&mut self) -> Option<MenuChoice> {
        self.choices.next().await
    }
}

/// The logo in one colour. The system chooses which, to fit the menu bar.
fn icon() -> Option<Retained<NSImage>> {
    let source = include_bytes!("../../../assets/logo/openctrl-symbol.svg");
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(source))?;
    image.setSize(NSSize::new(18.0, 18.0));
    image.setTemplate(true);
    Some(image)
}
