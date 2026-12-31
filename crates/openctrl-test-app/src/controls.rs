//! `--controls`: a window with one of every kind of control that openctrl has to read and use.

use crate::mac::report_about;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject, Sel};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityImageRole, NSAlert, NSAlertFirstButtonReturn, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSButton,
    NSControlTextEditingDelegate, NSEvent, NSEventModifierFlags, NSMenu, NSMenuItem, NSPopUpButton,
    NSSavePanel, NSScrollView, NSSecureTextField, NSSlider, NSTableColumn, NSTableView,
    NSTableViewAnimationOptions, NSTableViewDataSource, NSTableViewDelegate, NSTextDelegate,
    NSTextField, NSTextFieldDelegate, NSTextView, NSTextViewDelegate, NSTrackingArea,
    NSTrackingAreaOptions, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSIndexSet, NSInteger, NSNotification, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString, NSTimer, NSURL, ns_string,
};
use std::cell::{OnceCell, RefCell};
use std::time::Duration;

/// Tests look for this and must never find it.
const SECRET: &str = "open sesame";

pub struct Wishes {
    /// 200 more buttons.
    pub many: bool,
    /// A text that changes ten times a second.
    pub ticking: bool,
    /// A window that can get any size and go away into the Dock.
    pub movable: bool,
    /// A large empty area with a button over it. It tells where the mouse was.
    pub sheet: bool,
}

struct Parts {
    wishes: Wishes,
    main: Things,
    people: RefCell<Vec<&'static str>>,
}

/// Set once, when the window opens.
#[derive(Default)]
struct Things {
    window: OnceCell<Retained<NSWindow>>,
    other: OnceCell<Retained<NSWindow>>,
    message: OnceCell<Retained<NSTextView>>,
    status: OnceCell<Retained<NSTextField>>,
    clock: OnceCell<Retained<NSTextField>>,
    table: OnceCell<Retained<NSTableView>>,
}

define_class!(
    // SAFETY: NSView may be subclassed, and this type has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct Canvas;

    /// Reports what the mouse does here.
    impl Canvas {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let kind = if event.clickCount() > 1 {
                "double_clicked"
            } else {
                "clicked"
            };
            report_about(kind, "Canvas", None);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _: &NSEvent) {
            report_about("dragged", "Canvas", None);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _: &NSEvent) {
            report_about("released", "Canvas", None);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, _: &NSEvent) {
            report_about("right_clicked", "Canvas", None);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, _: &NSEvent) {
            report_about("hovered", "Canvas", None);
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }
    }
);

define_class!(
    // SAFETY: NSView may be subclassed, and this type has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct Sheet;

    /// Reports the place of the mouse, from the top left corner.
    impl Sheet {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.tell("sheet_down", event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.tell("sheet_held", event);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.tell("sheet_up", event);
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl Sheet {
    fn tell(&self, what: &str, event: &NSEvent) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        report_about(what, &format!("{} {}", at.x.round(), at.y.round()), None);
    }
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this type has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            self.open();
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowDidBecomeKey:))]
        fn became_key(&self, _: &NSNotification) {
            report_about("focused", "Controls", None);
        }
    }

    unsafe impl NSControlTextEditingDelegate for Delegate {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, note: &NSNotification) {
            let field = note.object().and_then(|it| it.downcast::<NSTextField>().ok());
            let Some(field) = field else { return };
            let name = field.accessibilityLabel().map_or(String::new(), |it| it.to_string());
            let count = field.stringValue().to_string().chars().count();
            report_about("changed", &name, Some(count));
        }
    }

    unsafe impl NSTextFieldDelegate for Delegate {}

    unsafe impl NSTextDelegate for Delegate {
        #[unsafe(method(textDidChange:))]
        fn message_changed(&self, _: &NSNotification) {
            let Some(message) = self.ivars().main.message.get() else { return };
            let count = message.string().to_string().chars().count();
            report_about("changed", "Message", Some(count));
        }
    }

    unsafe impl NSTextViewDelegate for Delegate {}

    unsafe impl NSTableViewDataSource for Delegate {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn rows(&self, _: &NSTableView) -> NSInteger {
            self.ivars().people.borrow().len() as NSInteger
        }
    }

    unsafe impl NSTableViewDelegate for Delegate {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn cell(
            &self,
            _: &NSTableView,
            _: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            self.person(row as usize)
        }
    }

    impl Delegate {
        #[unsafe(method(pressed:))]
        fn pressed(&self, sender: &AnyObject) {
            // SAFETY: only buttons send this, and each of them has a title.
            let title: Option<Retained<NSString>> = unsafe { msg_send![sender, title] };
            report_about("pressed", &title.map_or(String::new(), |it| it.to_string()), None);
        }

        #[unsafe(method(moved:))]
        fn moved(&self, slider: &NSSlider) {
            report_about("moved", "Volume", Some(slider.doubleValue().round() as usize));
        }

        #[unsafe(method(deletePerson:))]
        fn delete_person(&self, button: &NSView) {
            let Some(table) = self.ivars().main.table.get() else { return };
            let row = table.rowForView(button);
            if let Some(person) = self.ivars().people.borrow().get(row as usize) {
                report_about("deleted", person, None);
            }
        }

        /// The rows below move up, right under a pointer that was meant for the first.
        #[unsafe(method(removeFirst:))]
        fn remove_first(&self, _: &AnyObject) {
            self.ivars().people.borrow_mut().remove(0);
            if let Some(table) = self.ivars().main.table.get() {
                table.removeRowsAtIndexes_withAnimation(
                    &NSIndexSet::indexSetWithIndex(0),
                    NSTableViewAnimationOptions::EffectNone,
                );
            }
            report_about("pressed", "Remove first", None);
        }

        #[unsafe(method(askInSheet:))]
        fn ask_in_sheet(&self, _: &AnyObject) {
            let Some(window) = self.ivars().main.window.get() else { return };
            let answer = RcBlock::new(report_answer);
            self.question().beginSheetModalForWindow_completionHandler(window, Some(&answer));
            report_about("pressed", "Ask", None);
        }

        /// Comes back only after the person has answered.
        #[unsafe(method(askInWindow:))]
        fn ask_in_window(&self, _: &AnyObject) {
            report_about("pressed", "Ask and wait", None);
            report_answer(self.question().runModal());
        }

        #[unsafe(method(hang:))]
        fn hang(&self, _: &AnyObject) {
            report_about("pressed", "Hang", None);
            std::thread::sleep(Duration::from_secs(2));
        }

        #[unsafe(method(later:))]
        fn later(&self, _: &AnyObject) {
            report_about("pressed", "Later", None);
            for step in 1..5 {
                self.after(0.07 * f64::from(step), sel!(almost:));
            }
            self.after(0.35, sel!(ready:));
        }

        #[unsafe(method(almost:))]
        fn almost(&self, _: &NSTimer) {
            if let Some(status) = self.ivars().main.status.get() {
                self.say(&format!("{}.", status.stringValue()));
            }
        }

        #[unsafe(method(ready:))]
        fn ready(&self, _: &NSTimer) {
            self.say("Ready");
            report_about("ready", "Status", None);
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            if let Some(clock) = self.ivars().main.clock.get() {
                let tenths = clock.tag() + 1;
                clock.setTag(tenths);
                let time = format!("0:{:02}.{}", tenths / 10 % 60, tenths % 10);
                clock.setStringValue(&NSString::from_str(&time));
            }
        }

        #[unsafe(method(stealSoon:))]
        fn steal_soon(&self, _: &AnyObject) {
            report_about("pressed", "Steal the focus", None);
            self.after(0.2, sel!(steal:));
        }

        #[unsafe(method(steal:))]
        fn steal(&self, _: &NSTimer) {
            let window = self.window("Other window", rect(260.0, 260.0, 300.0, 80.0));
            let field = self.field("Other", rect(20.0, 20.0, 260.0, 24.0));
            if let Some(content) = window.contentView() {
                content.addSubview(&field);
            }
            window.setInitialFirstResponder(Some(&field));
            window.makeKeyAndOrderFront(None);
            self.ivars().main.other.get_or_init(|| window);
            report_about("stolen", "Other", None);
        }

        #[unsafe(method(savePanel:))]
        fn save_panel(&self, _: &AnyObject) {
            let Some(window) = self.ivars().main.window.get() else { return };
            let panel = NSSavePanel::savePanel(self.mtm());
            // An empty folder, so that no list of a person's files is shown to a test.
            let folder = std::env::temp_dir().join(format!("openctrl-test-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&folder);
            let folder = NSString::from_str(&folder.to_string_lossy());
            panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&folder)));
            panel.setNameFieldStringValue(ns_string!("Untitled"));
            let answer = RcBlock::new(|_| report_about("closed", "Save panel", None));
            panel.beginSheetModalForWindow_completionHandler(window, &answer);
            report_about("pressed", "Save as file", None);
        }
    }
);

impl Delegate {
    fn new(wishes: Wishes, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Parts {
            wishes,
            main: Things::default(),
            people: RefCell::new(vec!["Alice", "Bob", "Carol"]),
        });
        // SAFETY: the usual way to create an object.
        unsafe { msg_send![super(this), init] }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
    fn open(&self) {
        let main = self.mtm();
        let things = &self.ivars().main;
        let sheet = self.ivars().wishes.sheet;
        let width = if sheet { 1160.0 } else { 640.0 };
        let window = self.window("openctrl test controls", rect(180.0, 160.0, width, 600.0));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.setAcceptsMouseMovedEvents(true);
        let Some(content) = window.contentView() else {
            return;
        };
        let add = |view: &NSView| content.addSubview(view);

        let label = NSTextField::labelWithString(ns_string!("Name"), main);
        label.setFrame(rect(20.0, 560.0, 80.0, 20.0));
        add(&label);
        let name = self.field("Name", rect(110.0, 558.0, 200.0, 24.0));
        // SAFETY: a view of the same window.
        unsafe { name.setAccessibilityTitleUIElement(Some(&label)) };
        add(&name);

        let password = NSSecureTextField::initWithFrame(
            NSSecureTextField::alloc(main),
            rect(110.0, 526.0, 200.0, 24.0),
        );
        password.setStringValue(&NSString::from_str(SECRET));
        password.setAccessibilityLabel(Some(ns_string!("Secret word")));
        add(&password);

        add(&self.message(rect(20.0, 430.0, 290.0, 84.0)));

        let send = self.button("Send", sel!(pressed:));
        send.setKeyEquivalent(ns_string!("\r"));
        self.place(
            &content,
            20.0,
            392.0,
            &[
                send,
                self.button("Later", sel!(later:)),
                self.button("Hang", sel!(hang:)),
            ],
        );
        self.place(
            &content,
            20.0,
            360.0,
            &[
                self.button("Ask", sel!(askInSheet:)),
                self.button("Ask and wait", sel!(askInWindow:)),
            ],
        );
        self.place(
            &content,
            20.0,
            328.0,
            &[
                self.button("Remove first", sel!(removeFirst:)),
                self.button("Steal the focus", sel!(stealSoon:)),
            ],
        );
        let off = self.button("Switched off", sel!(pressed:));
        off.setEnabled(false);
        self.place(
            &content,
            20.0,
            296.0,
            &[off, self.button("Save as file", sel!(savePanel:))],
        );

        // SAFETY: the target lives as long as the app and has this method.
        let loud = unsafe {
            NSButton::checkboxWithTitle_target_action(
                ns_string!("Loud"),
                Some(self),
                Some(sel!(pressed:)),
                main,
            )
        };
        loud.setFrame(rect(20.0, 264.0, 100.0, 20.0));
        add(&loud);
        // SAFETY: as above.
        let volume = unsafe {
            NSSlider::sliderWithValue_minValue_maxValue_target_action(
                20.0,
                0.0,
                100.0,
                Some(self),
                Some(sel!(moved:)),
                main,
            )
        };
        volume.setAccessibilityLabel(Some(ns_string!("Volume")));
        volume.setFrame(rect(130.0, 264.0, 180.0, 20.0));
        add(&volume);
        let color = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(main),
            rect(20.0, 228.0, 140.0, 26.0),
            false,
        );
        color.addItemsWithTitles(&NSArray::from_slice(&[
            ns_string!("Red"),
            ns_string!("Green"),
            ns_string!("Blue"),
        ]));
        color.setAccessibilityLabel(Some(ns_string!("Color")));
        add(&color);
        // No name at all.
        let nameless = self.button("", sel!(pressed:));
        nameless.setFrame(rect(180.0, 228.0, 40.0, 26.0));
        add(&nameless);

        let canvas: Retained<Canvas> = {
            let this = Canvas::alloc(main).set_ivars(());
            // SAFETY: the usual way to create a view.
            unsafe { msg_send![super(this), initWithFrame: rect(20.0, 120.0, 290.0, 90.0)] }
        };
        canvas.setAccessibilityElement(true);
        // SAFETY: a constant of the system.
        canvas.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
        canvas.setAccessibilityLabel(Some(ns_string!("Canvas")));
        // SAFETY: the owner is the view that holds the area.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                canvas.bounds(),
                NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::ActiveAlways,
                Some(&canvas),
                None,
            )
        };
        canvas.addTrackingArea(&area);
        add(&canvas);
        if sheet {
            let sheet: Retained<Sheet> = {
                let this = Sheet::alloc(main).set_ivars(());
                // SAFETY: the usual way to create a view.
                unsafe { msg_send![super(this), initWithFrame: rect(660.0, 100.0, 480.0, 400.0)] }
            };
            sheet.setAccessibilityElement(true);
            // SAFETY: a constant of the system.
            sheet.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
            add(&sheet);
            let pencil = self.button("Pencil", sel!(pressed:));
            pencil.setFrame(rect(850.0, 460.0, 100.0, 26.0));
            add(&pencil);
        }

        let status = NSTextField::labelWithString(ns_string!("Waiting"), main);
        status.setFrame(rect(20.0, 90.0, 120.0, 20.0));
        // SAFETY: called on the main thread, like everything here.
        unsafe { status.setMenu(Some(&self.menu("Status", &[("Forget it", "", "")]))) };
        add(&status);
        let clock = NSTextField::labelWithString(ns_string!("0"), main);
        clock.setFrame(rect(150.0, 90.0, 120.0, 20.0));
        if self.ivars().wishes.ticking {
            add(&clock);
            self.every(0.1, sel!(tick:));
        }

        add(&self.people(rect(330.0, 430.0, 290.0, 150.0)));
        add(&self.pages(rect(330.0, 120.0, 290.0, 290.0)));

        window.setInitialFirstResponder(Some(&name));
        self.menus();
        things.status.get_or_init(|| status);
        things.clock.get_or_init(|| clock);
        let window = things.window.get_or_init(|| window);
        #[allow(deprecated)] // the newer call may leave the app in the background
        NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
        window.makeKeyAndOrderFront(None);
    }

    fn window(&self, title: &str, frame: NSRect) -> Retained<NSWindow> {
        let mut style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        if self.ivars().wishes.movable {
            style |= NSWindowStyleMask::Resizable | NSWindowStyleMask::Miniaturizable;
        }
        // SAFETY: the window is kept in `Things`, and releasing it on close is turned off below.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(self.mtm()),
                frame,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: only this value owns the window.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(title));
        window
    }

    fn field(&self, name: &str, frame: NSRect) -> Retained<NSTextField> {
        let field = NSTextField::textFieldWithString(&NSString::new(), self.mtm());
        field.setFrame(frame);
        field.setAccessibilityLabel(Some(&NSString::from_str(name)));
        // SAFETY: the delegate lives as long as the app.
        unsafe { field.setDelegate(Some(ProtocolObject::from_ref(self))) };
        field
    }

    fn button(&self, title: &str, action: Sel) -> Retained<NSButton> {
        // SAFETY: the target lives as long as the app and has all these methods.
        unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                Some(self),
                Some(action),
                self.mtm(),
            )
        }
    }

    /// In one line, from the left.
    fn place(&self, content: &NSView, mut x: f64, y: f64, buttons: &[Retained<NSButton>]) {
        for button in buttons {
            let width = button.fittingSize().width.max(70.0);
            button.setFrame(rect(x, y, width, 26.0));
            content.addSubview(button);
            x += width + 8.0;
        }
    }

    fn message(&self, frame: NSRect) -> Retained<NSScrollView> {
        let main = self.mtm();
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(main), frame);
        let text = NSTextView::initWithFrame(NSTextView::alloc(main), rect(0.0, 0.0, 280.0, 84.0));
        text.setAccessibilityLabel(Some(ns_string!("Message")));
        // What a person typed has to arrive as it is, for the count to be right.
        text.setAutomaticSpellingCorrectionEnabled(false);
        text.setAutomaticQuoteSubstitutionEnabled(false);
        text.setAutomaticDashSubstitutionEnabled(false);
        text.setAutomaticTextReplacementEnabled(false);
        text.setDelegate(Some(ProtocolObject::from_ref(self)));
        scroll.setHasVerticalScroller(true);
        scroll.setDocumentView(Some(&text));
        self.ivars().main.message.get_or_init(|| text);
        scroll
    }

    fn person(&self, row: usize) -> Option<Retained<NSView>> {
        let person = *self.ivars().people.borrow().get(row)?;
        let main = self.mtm();
        let cell = NSView::initWithFrame(NSView::alloc(main), rect(0.0, 0.0, 280.0, 24.0));
        let name = NSTextField::labelWithString(&NSString::from_str(person), main);
        name.setFrame(rect(0.0, 2.0, 120.0, 18.0));
        let button = self.button("Delete", sel!(deletePerson:));
        button.setFrame(rect(180.0, 0.0, 80.0, 22.0));
        cell.addSubview(&name);
        cell.addSubview(&button);
        Some(cell)
    }

    fn people(&self, frame: NSRect) -> Retained<NSScrollView> {
        let main = self.mtm();
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(main), frame);
        let table =
            NSTableView::initWithFrame(NSTableView::alloc(main), rect(0.0, 0.0, 280.0, 150.0));
        let column =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(main), ns_string!("person"));
        column.setWidth(280.0);
        table.addTableColumn(&column);
        table.setHeaderView(None);
        table.setRowHeight(26.0);
        table.setAccessibilityLabel(Some(ns_string!("People")));
        // SAFETY: both live as long as the app.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(self)));
            table.setDelegate(Some(ProtocolObject::from_ref(self)));
        }
        scroll.setDocumentView(Some(&table));
        table.reloadData();
        self.ivars().main.table.get_or_init(|| table);
        scroll
    }

    /// Something to scroll, with 200 buttons if a test wants to see what gets left out.
    fn pages(&self, frame: NSRect) -> Retained<NSScrollView> {
        let main = self.mtm();
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(main), frame);
        let height = 2000.0;
        let page = NSView::initWithFrame(NSView::alloc(main), rect(0.0, 0.0, 270.0, height));
        for line in 0..80 {
            let text = NSString::from_str(&format!("Line {}", line + 1));
            let label = NSTextField::labelWithString(&text, main);
            label.setFrame(rect(4.0, height - 22.0 * f64::from(line + 1), 60.0, 18.0));
            page.addSubview(&label);
        }
        if self.ivars().wishes.many {
            for number in 0..200 {
                let button = self.button(&format!("Button {}", number + 1), sel!(pressed:));
                let (row, column) = (number / 10, number % 10);
                let x = 60.0 + 20.0 * f64::from(column);
                button.setFrame(rect(x, height - 14.0 * f64::from(row + 1), 19.0, 13.0));
                page.addSubview(&button);
            }
        }
        scroll.setHasVerticalScroller(true);
        scroll.setDocumentView(Some(&page));
        page.scrollPoint(NSPoint::new(0.0, height));
        scroll.setAccessibilityLabel(Some(ns_string!("Pages")));
        scroll
    }

    fn menus(&self) {
        let main = self.mtm();
        let bar = NSMenu::new(main);
        for (title, items) in [
            ("Test", &[("Quit", "q", "")][..]),
            (
                "File",
                &[
                    ("Save", "s", ""),
                    ("Save As\u{2026}", "s", "shift"),
                    ("Send Now", "\r", "shift"),
                ],
            ),
            (
                "Edit",
                &[
                    ("Undo", "z", ""),
                    ("Copy", "c", ""),
                    ("Paste", "v", ""),
                    ("Select All", "a", ""),
                    ("Move to Bin", "\u{8}", ""),
                    ("Next", "\u{f703}", "alt"),
                ],
            ),
            ("View", &[("Bigger", "+", "")]),
        ] {
            let menu = self.menu(title, items);
            let holder = NSMenuItem::new(main);
            holder.setTitle(&NSString::from_str(title));
            holder.setSubmenu(Some(&menu));
            bar.addItem(&holder);
        }
        NSApplication::sharedApplication(main).setMainMenu(Some(&bar));
    }

    /// With the key that chooses an item, and what is held besides Command.
    fn menu(&self, title: &str, items: &[(&str, &str, &str)]) -> Retained<NSMenu> {
        let main = self.mtm();
        let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str(title));
        menu.setAutoenablesItems(false);
        for (title, key, held) in items {
            let action = match *title {
                "Quit" => sel!(terminate:),
                "Copy" => sel!(copy:),
                "Paste" => sel!(paste:),
                "Select All" => sel!(selectAll:),
                _ => sel!(pressed:),
            };
            // SAFETY: both actions exist, and the target lives as long as the app.
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(main),
                    &NSString::from_str(title),
                    Some(action),
                    &NSString::from_str(key),
                )
            };
            let mut mask = NSEventModifierFlags::Command;
            match *held {
                "shift" => mask |= NSEventModifierFlags::Shift,
                "alt" => mask |= NSEventModifierFlags::Option,
                _ => {}
            }
            item.setKeyEquivalentModifierMask(mask);
            if action == sel!(pressed:) {
                // SAFETY: as above.
                unsafe { item.setTarget(Some(self)) };
            }
            menu.addItem(&item);
        }
        menu
    }

    fn question(&self) -> Retained<NSAlert> {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(ns_string!("Delete 3 files?"));
        alert.setInformativeText(ns_string!("This cannot be undone."));
        alert.addButtonWithTitle(ns_string!("OK"));
        alert.addButtonWithTitle(ns_string!("Cancel"));
        alert
    }

    fn say(&self, words: &str) {
        if let Some(status) = self.ivars().main.status.get() {
            status.setStringValue(&NSString::from_str(words));
        }
    }

    fn after(&self, seconds: f64, call: Sel) {
        self.timer(seconds, call, false);
    }

    fn every(&self, seconds: f64, call: Sel) {
        self.timer(seconds, call, true);
    }

    fn timer(&self, seconds: f64, call: Sel, again: bool) {
        // SAFETY: the target lives as long as the app and has all these methods.
        unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                seconds, self, call, None, again,
            );
        }
    }
}

fn report_answer(answer: NSInteger) {
    let pressed = if answer == NSAlertFirstButtonReturn {
        "OK"
    } else {
        "Cancel"
    };
    report_about("answered", pressed, None);
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub fn run(wishes: Wishes) {
    let main = MainThreadMarker::new().expect("main runs on the main thread");
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = Delegate::new(wishes, main);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
