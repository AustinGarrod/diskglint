//! AppKit owns each sheet until its completion callback. Only paths and
//! scan snapshots cross the channel back to the application.
use super::{Event, Panel, PanelResult, Workers};
use block2::RcBlock;
use objc2::{ClassType, msg_send, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSModalResponse, NSModalResponseCancel, NSModalResponseOK, NSOpenPanel,
    NSSavePanel, NSWindow,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSURL, ns_string};
use objc2_uniform_type_identifiers::UTType;
use std::cell::Cell;

impl Workers {
    pub fn show_panel(&self, panel: Panel) {
        let Some((window, sheet)) = prepare(&panel) else {
            self.notify
                .send(Event::PanelClosed(panel, Err(UNAVAILABLE)));
            return;
        };
        // Release the retained sheet and snapshot on completion, even if
        // AppKit keeps the block around after dismissing the sheet.
        let pending = Cell::new(Some((sheet.clone(), self.notify.clone(), panel)));
        let callback = RcBlock::new(move |response| {
            if let Some((sheet, emit, panel)) = pending.take() {
                let result = selection(response, || sheet.URL());
                emit.send(Event::PanelClosed(panel, result));
            }
        });
        sheet.beginSheetModalForWindow_completionHandler(&window, &callback);
    }
}

const UNAVAILABLE: &str = "macOS couldn’t show the file dialog. Please try again.";

fn prepare(panel: &Panel) -> Option<(Retained<NSWindow>, Retained<NSSavePanel>)> {
    let mtm = MainThreadMarker::new()?;
    let app = NSApplication::sharedApplication(mtm);
    let window = app.mainWindow().or_else(|| app.keyWindow())?;
    if window.attachedSheet().is_some() {
        return None;
    }
    Some((window, make_sheet(panel, mtm)?))
}

fn make_sheet(panel: &Panel, _mtm: MainThreadMarker) -> Option<Retained<NSSavePanel>> {
    // The generated wrappers assume a non-null result. AppKit can actually
    // return nil when it fails to create the panel.
    let sheet = match panel {
        Panel::Folder => {
            // SAFETY: +openPanel takes no arguments and returns an autoreleased
            // NSOpenPanel. We are on the main thread and allow a nil result.
            let sheet: Option<Retained<NSOpenPanel>> =
                unsafe { msg_send![NSOpenPanel::class(), openPanel] };
            let sheet = sheet?;
            sheet.setCanChooseDirectories(true);
            sheet.setCanChooseFiles(false);
            sheet.setCanCreateDirectories(true);
            sheet.setMessage(Some(ns_string!("Choose a folder or volume to scan")));
            Retained::into_super(sheet)
        }
        Panel::Export(_) => {
            // SAFETY: +savePanel has the same ownership and threading
            // requirements as +openPanel and returns an NSSavePanel.
            let sheet: Option<Retained<NSSavePanel>> =
                unsafe { msg_send![NSSavePanel::class(), savePanel] };
            let sheet = sheet?;
            let csv = UTType::typeWithFilenameExtension(ns_string!("csv"))?;
            sheet.setAllowedContentTypes(&NSArray::from_retained_slice(&[csv]));
            sheet.setNameFieldStringValue(ns_string!("Diskglint.csv"));
            sheet.setMessage(Some(ns_string!("Export all items in this folder")));
            sheet
        }
    };
    Some(sheet)
}

fn selection(
    response: NSModalResponse,
    url: impl FnOnce() -> Option<Retained<NSURL>>,
) -> PanelResult {
    if response == NSModalResponseCancel {
        return Ok(None);
    }
    if response != NSModalResponseOK {
        return Err(UNAVAILABLE);
    }
    url()
        .filter(|url| url.isFileURL())
        .and_then(|url| url.to_file_path())
        .map(Some)
        .ok_or("macOS couldn’t provide a local path. Choose another location.")
}

#[test]
fn unavailable_panel_finishes_the_request() {
    // A thread without an AppKit window takes the same error path as
    // a failed panel factory, without displaying a picker in the suite.
    std::thread::spawn(|| {
        let workers = Workers::new(&eframe::egui::Context::default());
        workers.show_panel(Panel::Folder);
        assert!(
            workers
                .events
                .try_iter()
                .any(|event| matches!(event, Event::PanelClosed(Panel::Folder, Err(UNAVAILABLE))))
        );
    })
    .join()
    .unwrap();
}

#[test]
fn only_a_confirmed_panel_can_return_a_path() {
    use objc2_app_kit::NSModalResponseAbort;
    let unexpected = || panic!("Only ask an accepted panel for its URL");
    assert_eq!(selection(NSModalResponseCancel, unexpected), Ok(None));
    assert_eq!(
        selection(NSModalResponseAbort, unexpected),
        Err(UNAVAILABLE)
    );
    assert!(selection(NSModalResponseOK, || None).is_err());
    let path = std::path::PathBuf::from("/tmp/Studio/Report 1.csv");
    assert_eq!(
        selection(NSModalResponseOK, || NSURL::from_file_path(&path)),
        Ok(Some(path))
    );
}
