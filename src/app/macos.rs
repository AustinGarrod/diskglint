//! Extend the application/Services menu installed by winit. AppKit invokes
//! actions on the main thread, sometimes inside a nested panel event loop.
//! Queue them for eframe so no menu callback borrows or mutates the app.
use super::*;
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::Sel, sel,
};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol, NSString};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy)]
enum Command {
    Settings,
    Open,
    Rescan,
    Export,
    Reveal,
    Trash,
    Find,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Back,
    Forward,
    Parent,
    Details,
    Help,
}

impl Command {
    fn editor_action(self) -> Option<Sel> {
        match self {
            Self::Undo => Some(sel!(undo:)),
            Self::Redo => Some(sel!(redo:)),
            Self::Cut => Some(sel!(cut:)),
            Self::Copy => Some(sel!(copy:)),
            Self::Paste => Some(sel!(paste:)),
            Self::SelectAll => Some(sel!(selectAll:)),
            _ => None,
        }
    }

    fn enabled(self, app: &App, editing: bool) -> bool {
        let ready = app.loaded && app.running.is_none() && !app.picking;
        let idle = ready && app.dialog.is_none();
        let browsing = idle && app.data.is_some() && app.requested.is_none();
        match self {
            Self::Settings | Self::Open | Self::Rescan | Self::Help => idle,
            Self::Find => idle && app.data.is_some(),
            Self::Export | Self::Reveal | Self::Details => browsing,
            Self::Trash => {
                browsing
                    && !editing
                    && app.selected != ROOT
                    && app.data.as_ref().is_some_and(|d| {
                        d.list.position(app.selected).is_some()
                            && !d.index.tree[app.selected].partial()
                    })
            }
            Self::Back => browsing && !editing && !app.back.is_empty(),
            Self::Forward => browsing && !editing && !app.forward.is_empty(),
            Self::Parent => {
                browsing && !editing && app.data.as_ref().is_some_and(|d| d.index.scope != ROOT)
            }
            Self::Copy => browsing || (ready && (editing || app.dialog.is_some())),
            _ => ready && editing,
        }
    }
}

struct Action {
    command: Command,
    enabled: Cell<bool>,
    pending: Rc<RefCell<Vec<Command>>>,
    ctx: Context,
}

define_class!(
    // SAFETY: NSObject has no additional subclass requirements. Menu actions
    // and the queue are confined to AppKit's main thread.
    #[unsafe(super = NSObject)]
    #[name = "DiskglintMenuTarget"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Action]
    struct MenuTarget;

    // SAFETY: NSObjectProtocol has no additional requirements.
    unsafe impl NSObjectProtocol for MenuTarget {}

    impl MenuTarget {
        #[unsafe(method(validateMenuItem:))]
        fn validate(&self, _: &NSMenuItem) -> bool {
            self.ivars().enabled.get()
        }

        #[unsafe(method(activateDiskglintItem:))]
        fn activate(&self, _: &NSMenuItem) {
            let action = self.ivars();
            if action.enabled.get() {
                action.pending.borrow_mut().push(action.command);
                action.ctx.request_repaint();
            }
        }
    }
);

pub(super) struct MenuBar {
    // NSMenuItem holds a weak reference to its target.
    items: Vec<(Retained<NSMenuItem>, Retained<MenuTarget>)>,
    pending: Rc<RefCell<Vec<Command>>>,
    panel: Cell<bool>,
    title: RefCell<String>,
}

impl MenuBar {
    pub(super) fn install(ctx: &Context) -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        let mtm = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(mtm);
        let bar = app.mainMenu()?;
        let application = bar.itemAtIndex(0)?.submenu()?;
        let mut result = Self {
            items: vec![],
            pending: Rc::default(),
            panel: Cell::new(false),
            title: RefCell::new("Diskglint".to_owned()),
        };
        let submenu = |name: &str| {
            let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(name));
            let item = NSMenuItem::new(mtm);
            item.setSubmenu(Some(&menu));
            bar.addItem(&item);
            menu
        };
        let separator = || NSMenuItem::separatorItem(mtm);
        let item = |title: &str, key: &str, selector: Sel| {
            // SAFETY: every selector here is a one-argument AppKit action
            // accepting the sending NSMenuItem, or our own matching method.
            unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(title),
                    Some(selector),
                    &NSString::from_str(key),
                )
            }
        };
        let mut add = |menu: &NSMenu, title: &str, key: &str, command: Command| {
            let action = Action {
                command,
                enabled: Cell::new(false),
                pending: result.pending.clone(),
                ctx: ctx.clone(),
            };
            let target = MenuTarget::alloc(mtm).set_ivars(action);
            // SAFETY: NSObject.init initializes the allocated subclass.
            let target: Retained<MenuTarget> = unsafe { msg_send![super(target), init] };
            let entry = item(title, key, sel!(activateDiskglintItem:));
            // SAFETY: the target implements this action and is retained above.
            unsafe { entry.setTarget(Some(&target)) };
            if matches!(command, Command::Settings) {
                menu.insertItem_atIndex(&entry, 2.min(menu.numberOfItems()));
                menu.insertItem_atIndex(&separator(), 3.min(menu.numberOfItems()));
            } else {
                menu.addItem(&entry);
            }
            result.items.push((entry, target));
        };
        use Command::*;
        add(&application, "Settings…", ",", Settings);
        let file = submenu("File");
        add(&file, "Open Folder…", "o", Open);
        add(&file, "Rescan", "r", Rescan);
        add(&file, "Show in Finder", "", Reveal);
        add(&file, "Move to Trash…", "\u{8}", Trash);
        file.addItem(&separator());
        add(&file, "Export Folder as CSV…", "e", Export);
        file.addItem(&separator());
        file.addItem(&item("Close Window", "w", sel!(performClose:)));

        let edit = submenu("Edit");
        add(&edit, "Undo", "z", Undo);
        add(&edit, "Redo", "Z", Redo);
        edit.addItem(&separator());
        add(&edit, "Cut", "x", Cut);
        add(&edit, "Copy", "c", Copy);
        add(&edit, "Paste", "v", Paste);
        add(&edit, "Select All", "a", SelectAll);
        edit.addItem(&separator());
        add(&edit, "Find…", "f", Find);

        let go = submenu("Go");
        add(&go, "Back", "[", Back);
        add(&go, "Forward", "]", Forward);
        add(&go, "Enclosing Folder", "\u{f700}", Parent);
        go.addItem(&separator());
        add(&go, "Scan Details", "", Details);

        let window = submenu("Window");
        window.addItem(&item("Minimize", "m", sel!(performMiniaturize:)));
        window.addItem(&item("Zoom", "", sel!(performZoom:)));
        window.addItem(&separator());
        window.addItem(&item("Bring All to Front", "", sel!(arrangeInFront:)));
        app.setWindowsMenu(Some(&window));
        let help = submenu("Help");
        add(&help, "Diskglint Help", "?", Help);
        app.setHelpMenu(Some(&help));
        Some(result)
    }

    // Switch before a native panel starts accepting events, including
    // events delivered in AppKit's nested run loop.
    pub(super) fn set_panel(&self, showing: bool) {
        if self.panel.replace(showing) == showing {
            return;
        }
        for (item, target) in &self.items {
            let action = target.ivars();
            if showing {
                action.enabled.set(false);
            }
            if let Some(selector) = action.command.editor_action() {
                // SAFETY: all selectors take one sender. A nil target asks
                // AppKit for the sheet's first responder. The retained
                // menu target implements the application's selector.
                unsafe {
                    if showing {
                        item.setTarget(None);
                        item.setAction(Some(selector));
                    } else {
                        item.setAction(Some(sel!(activateDiskglintItem:)));
                        item.setTarget(Some(target));
                    }
                }
            }
        }
    }
}

impl App {
    pub(super) fn update_menu(&self, ctx: &Context) {
        let Some(menu) = &self.menu else { return };
        menu.set_panel(self.picking);
        let editing = ctx.text_edit_focused();
        for (_, target) in &menu.items {
            let action = target.ivars();
            action.enabled.set(action.command.enabled(self, editing));
        }
        let title = self.data.as_ref().map_or_else(
            || "Diskglint".to_owned(),
            |data| {
                format!(
                    "{} — Diskglint",
                    display_name(&data.index.tree.name(data.index.scope))
                )
            },
        );
        if title != *menu.title.borrow() {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            menu.title.replace(title);
        }
    }

    pub(super) fn menu_input(&mut self, ctx: &Context, input: &mut RawInput) {
        let Some(menu) = &self.menu else { return };
        let commands = menu.pending.take();
        for command in commands {
            if !command.enabled(self, ctx.text_edit_focused()) {
                continue;
            }
            use Command::*;
            match command {
                Settings => self.dialog = Some(Dialog::Preferences(self.prefs.clone(), None)),
                Open => self.pick(),
                Rescan => self.refresh(ROOT),
                Reveal => self.reveal(self.selected),
                Trash => self.confirm(self.selected, Removal::Recycle),
                Export => self.export(),
                Find => self.focus_search = true,
                Details => self.dialog = Some(Dialog::Issues),
                Back => self.history(true),
                Forward => self.history(false),
                Parent => self.up(),
                Help => self.dialog = Some(Dialog::Help),
                Copy => input.events.push(egui::Event::Copy),
                Cut => input.events.push(egui::Event::Cut),
                Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
                Undo | Redo | SelectAll => {
                    let key = if matches!(command, SelectAll) {
                        Key::A
                    } else {
                        Key::Z
                    };
                    let modifiers = Modifiers {
                        mac_cmd: true,
                        command: true,
                        shift: matches!(command, Redo),
                        ..Modifiers::NONE
                    };
                    for pressed in [true, false] {
                        input.events.push(egui::Event::Key {
                            key,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers,
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command::*, *};

    #[test]
    fn native_commands_respect_selection_editor_and_modal_state() {
        let (_dir, mut harness) = crate::app::tests::fixture();
        let app = harness.state_mut();
        assert!(Open.enabled(app, false) && Settings.enabled(app, false));
        assert!(!Trash.enabled(app, false));
        app.selected = app.data.as_ref().unwrap().list.rows[0];
        assert!(Trash.enabled(app, false));
        assert!(!Trash.enabled(app, true));
        assert!(Paste.enabled(app, true));
        assert!(!Paste.enabled(app, false));
        app.dialog = Some(Dialog::Preferences(app.prefs.clone(), None));
        assert!(Copy.enabled(app, true));
        assert!(!Open.enabled(app, true) && !Export.enabled(app, true));
        assert!(!Trash.enabled(app, false));
        app.dialog = None;
        app.begin_panel();
        assert!(!Trash.enabled(app, false));
        assert!(!Rescan.enabled(app, false) && !Paste.enabled(app, true));
    }
}
