//! AppKit UI, confined to the main thread. The web view has no native bridge.
#![allow(unexpected_cfgs)]
use media_finder::Library;
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Object, Sel, BOOL, NO, YES},
    sel, sel_impl,
};
use std::{
    ffi::{CStr, CString},
    sync::{Arc, Mutex, OnceLock},
};

type Id = *mut Object;
const NIL: Id = std::ptr::null_mut();
static SESSION: OnceLock<Arc<Mutex<Library>>> = OnceLock::new();
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

unsafe fn string(text: &str) -> Id {
    let c = CString::new(text).unwrap();
    msg_send![class!(NSString),stringWithUTF8String:c.as_ptr()]
}

extern "C" fn quit_on_close(_: &Object, _: Sel, _: Id) -> BOOL {
    YES
}

extern "C" fn choose_folder(_: &Object, _: Sel, sender: Id) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        let Some(kind) = ["book", "movie", "music", "series"].get(tag as usize) else {
            return;
        };
        let panel: Id = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![panel,setCanChooseDirectories:YES];
        let _: () = msg_send![panel,setCanChooseFiles:NO];
        let _: () = msg_send![panel,setAllowsMultipleSelection:NO];
        let _: () = msg_send![panel,setMessage:string("Replace the current list with filenames from this folder. Files stay untouched.")];
        let ok: isize = msg_send![panel, runModal];
        if ok != 1 {
            return;
        }
        let url: Id = msg_send![panel, URL];
        let path: Id = msg_send![url, path];
        let ptr: *const libc::c_char = msg_send![path, UTF8String];
        if ptr.is_null() {
            return;
        }
        let Ok(path) = CStr::from_ptr(ptr).to_str() else {
            return;
        };
        match Library::load(vec![format!("{kind}={path}")]) {
            Ok(lib) => {
                *SESSION.get().unwrap().lock().unwrap() = lib;
                let app: Id = msg_send![class!(NSApplication), sharedApplication];
                let window: Id = msg_send![app, mainWindow];
                let view: Id = msg_send![window, contentView];
                let _: Id = msg_send![view, reload];
            }
            Err(_) => {
                let alert: Id = msg_send![class!(NSAlert), new];
                let _: () = msg_send![alert,setMessageText:string("Could not read this folder. Check access or choose a smaller folder.")];
                let _: isize = msg_send![alert, runModal];
                let _: () = msg_send![alert, release];
            }
        }
    }
}

unsafe fn submenu(bar: Id, title: &str) -> Id {
    let item: Id = msg_send![class!(NSMenuItem), new];
    let _: () = msg_send![bar,addItem:item];
    let menu: Id = msg_send![class!(NSMenu), alloc];
    let menu: Id = msg_send![menu,initWithTitle:string(title)];
    let _: () = msg_send![item,setSubmenu:menu];
    menu
}
unsafe fn item(menu: Id, title: &str, action: Sel, key: &str) -> Id {
    msg_send![menu,addItemWithTitle:string(title) action:action keyEquivalent:string(key)]
}
pub fn run(url: &str, library: Arc<Mutex<Library>>) {
    assert!(SESSION.set(library).is_ok());
    // Framework handles and the main window live for the duration of the app.
    unsafe {
        for path in [
            c"/System/Library/Frameworks/AppKit.framework/AppKit",
            c"/System/Library/Frameworks/WebKit.framework/WebKit",
        ] {
            assert!(!libc::dlopen(path.as_ptr(), libc::RTLD_NOW).is_null());
        }
        let _pool: Id = msg_send![class!(NSAutoreleasePool), new];
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let _: BOOL = msg_send![app,setActivationPolicy:0isize];
        let mut cls = ClassDecl::new("ALLMediaDelegate", class!(NSObject)).unwrap();
        cls.add_method(
            sel!(applicationShouldTerminateAfterLastWindowClosed:),
            quit_on_close as extern "C" fn(&Object, Sel, Id) -> BOOL,
        );
        cls.add_method(
            sel!(chooseFolder:),
            choose_folder as extern "C" fn(&Object, Sel, Id),
        );
        let delegate: Id = msg_send![cls.register(), new];
        let _: () = msg_send![app,setDelegate:delegate];
        let bar: Id = msg_send![class!(NSMenu), new];
        let menu = submenu(bar, "aLLMedia");
        item(menu, "Quit aLLMedia", sel!(terminate:), "q");
        let file = submenu(bar, "Library");
        for (n, title) in [
            "Open Books Folder…",
            "Open Movies Folder…",
            "Open Music Folder…",
            "Open Series Folder…",
        ]
        .iter()
        .enumerate()
        {
            let entry = item(file, title, sel!(chooseFolder:), "");
            let _: () = msg_send![entry,setTag:n as isize];
            let _: () = msg_send![entry,setTarget:delegate];
        }
        item(file, "Close", sel!(performClose:), "w");
        let edit = submenu(bar, "Edit");
        for (title, action, key) in [
            ("Cut", sel!(cut:), "x"),
            ("Copy", sel!(copy:), "c"),
            ("Paste", sel!(paste:), "v"),
            ("Select All", sel!(selectAll:), "a"),
        ] {
            item(edit, title, action, key);
        }
        let _: () = msg_send![app,setMainMenu:bar];
        let rect = Rect {
            x: 0.,
            y: 0.,
            w: 960.,
            h: 700.,
        };
        let window: Id = msg_send![class!(NSWindow), alloc];
        let window: Id =
            msg_send![window,initWithContentRect:rect styleMask:15usize backing:2usize defer:NO];
        let _: () = msg_send![window,setTitle:string("aLLMedia")];
        let config: Id = msg_send![class!(WKWebViewConfiguration), new];
        let storage: Id = msg_send![class!(WKWebsiteDataStore), nonPersistentDataStore];
        let _: () = msg_send![config,setWebsiteDataStore:storage];
        let view: Id = msg_send![class!(WKWebView), alloc];
        let view: Id = msg_send![view,initWithFrame:rect configuration:config];
        let _: () = msg_send![window,setContentView:view];
        let _: () = msg_send![window, center];
        let _: () = msg_send![window,makeKeyAndOrderFront:NIL];
        let _: () = msg_send![app,activateIgnoringOtherApps:YES];
        let location: Id = msg_send![class!(NSURL),URLWithString:string(url)];
        let request: Id = msg_send![class!(NSURLRequest),requestWithURL:location];
        let _: Id = msg_send![view,loadRequest:request];
        let _: () = msg_send![app, run];
    }
}

// Present a user-controlled file panel on AppKit's main thread. The web view
// receives only an opaque identifier, never the chosen filesystem path.
struct Panel {
    save_as: Option<String>,
    selected: Option<std::path::PathBuf>,
}
extern "C" fn panel_callback(ctx: *mut libc::c_void) {
    unsafe {
        let state = &mut *ctx.cast::<Panel>();
        let panel: Id = if let Some(name) = &state.save_as {
            let panel: Id = msg_send![class!(NSSavePanel), savePanel];
            let _: () = msg_send![panel,setNameFieldStringValue:string(name)];
            let _: () = msg_send![panel,setMessage:string("Choose a new name. Existing files will not be overwritten.")];
            panel
        } else {
            let panel: Id = msg_send![class!(NSOpenPanel), openPanel];
            let _: () = msg_send![panel,setCanChooseDirectories:NO];
            let _: () = msg_send![panel,setAllowsMultipleSelection:NO];
            let _: () = msg_send![panel,setMessage:string("Choose a local audio or video file.")];
            panel
        };
        let ok: isize = msg_send![panel, runModal];
        if ok != 1 {
            return;
        }
        let url: Id = msg_send![panel, URL];
        if url.is_null() {
            return;
        }
        let path: Id = msg_send![url, path];
        let ptr: *const libc::c_char = msg_send![path, UTF8String];
        if !ptr.is_null() {
            if let Ok(s) = CStr::from_ptr(ptr).to_str() {
                state.selected = Some(s.into());
            }
        }
    }
}
fn panel(save_as: Option<String>) -> Option<std::path::PathBuf> {
    extern "C" {
        #[link_name = "_dispatch_main_q"]
        static MAIN_QUEUE: libc::c_void;
        fn dispatch_sync_f(
            queue: *const libc::c_void,
            ctx: *mut libc::c_void,
            work: extern "C" fn(*mut libc::c_void),
        );
    }
    let mut state = Panel {
        save_as,
        selected: None,
    };
    // Called on the loopback worker with no session lock held.
    unsafe {
        dispatch_sync_f(
            std::ptr::addr_of!(MAIN_QUEUE),
            std::ptr::addr_of_mut!(state).cast(),
            panel_callback,
        );
    }
    state.selected
}
pub fn media_action(cap: Option<&str>, kind: &str) -> Option<serde_json::Value> {
    use std::io::{Read, Write};
    let session = SESSION.get()?;
    if let Some(key) = cap {
        let (file, name, size) = session.lock().ok()?.audio(key)?;
        let Some(dest) = panel(Some(name.clone())) else {
            return Some(serde_json::Value::Null);
        };
        if dest.extension() != std::path::Path::new(&name).extension() {
            return None;
        }
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest)
            .ok()?;
        if std::io::copy(&mut file.take(size), &mut output).ok()? != size {
            return None;
        }
        output.flush().ok()?;
        Some(serde_json::Value::Bool(true))
    } else {
        let Some(path) = panel(None) else {
            return Some(serde_json::Value::Null);
        };
        session.lock().ok()?.add_media(&path, kind)
    }
}
