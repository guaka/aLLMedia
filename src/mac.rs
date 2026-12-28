//! Small synchronous ABI used only by the AppKit target. Requests and
//! responses never leave the process. Long operations run on worker queues.
use crate::{books, desktop::Desktop};
use media_finder::Library;
use sha2::{Digest, Sha256};
use std::ffi::{c_char, CStr, CString};
use std::sync::OnceLock;

static SESSION: OnceLock<Desktop> = OnceLock::new();

#[cfg(test)]
#[path = "../tests/desktop/bridge.rs"]
mod bridge;

#[cfg(not(test))]
extern "C" {
    fn am_run(icon: *const u8, size: usize);
}
#[cfg(test)]
use bridge::am_run;

pub fn run(library: Library) {
    assert!(SESSION.set(Desktop::new(library)).is_ok());
    let icon = include_bytes!("../scripts/AppIcon.icns");
    unsafe { am_run(icon.as_ptr(), icon.len()) };
}

// The caller lends a NUL-terminated JSON string for this call and releases
// the returned UTF-8 string exactly once with am_release.
#[no_mangle]
unsafe extern "C" fn am_call(input: *const c_char) -> *mut c_char {
    std::panic::catch_unwind(|| {
        let data = serde_json::from_slice(CStr::from_ptr(input).to_bytes()).ok()?;
        let result = SESSION.get()?.action(&data)?;
        Some(CString::new(result.to_string()).ok()?.into_raw())
    }).ok().flatten().unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
unsafe extern "C" fn am_release(value: *mut c_char) {
    drop(CString::from_raw(value));
}

// Keep the book byte buffer alive for the synchronous consumer. Avoid
// serializing entire books or giving the UI arbitrary filesystem access.
#[no_mangle]
unsafe extern "C" fn am_read(
    id: *const c_char, downloaded: bool, pdf: bool,
    consume: extern "C" fn(*const u8, usize, *const c_char, *mut libc::c_void),
    context: *mut libc::c_void,
) {
    let _ = std::panic::catch_unwind(|| {
        let id = CStr::from_ptr(id).to_str().ok()?;
        let bytes = match (downloaded, pdf) {
            (true, true) => return None,
            (true, false) => books::read(id)?,
            (false, true) => SESSION.get()?.library.lock().ok()?.pdf(id)?,
            (false, false) => SESSION.get()?.library.lock().ok()?.epub(id)?,
        };
        let key = CString::new(format!("{:x}", Sha256::digest(&bytes))).ok()?;
        consume(bytes.as_ptr(), bytes.len(), key.as_ptr(), context);
        Some(())
    });
}
