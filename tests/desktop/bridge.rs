use super::*;
use serde_json::{json, Value};

// The native controls suite exercises the AppKit side of this handoff.
pub(super) unsafe extern "C" fn am_run(icon: *const u8, size: usize) {
    let bytes = std::slice::from_raw_parts(icon, size);
    assert!(bytes.starts_with(b"icns"));
    assert!(SESSION.get().is_some());
}

fn call(input: &str) -> Option<Value> {
    let request = CString::new(input).unwrap();
    // Both strings live through the synchronous call. Copy the response
    // before handing ownership back to the same API as AppKit.
    unsafe {
        let response = am_call(request.as_ptr());
        if response.is_null() {
            return None;
        }
        let data = CStr::from_ptr(response).to_bytes().to_owned();
        am_release(response);
        Some(serde_json::from_slice(&data).unwrap())
    }
}

type Book = Option<(Vec<u8>, String)>;
extern "C" fn consume(
    data: *const u8,
    size: usize,
    key: *const c_char,
    context: *mut libc::c_void,
) {
    unsafe {
        let bytes = std::slice::from_raw_parts(data, size).to_owned();
        let id = CStr::from_ptr(key).to_string_lossy().into_owned();
        *context.cast::<Book>() = Some((bytes, id));
    }
}
fn read(id: &str, downloaded: bool, pdf: bool) -> Book {
    let id = CString::new(id).unwrap();
    let mut result: Book = None;
    unsafe {
        am_read(
            id.as_ptr(),
            downloaded,
            pdf,
            consume,
            std::ptr::addr_of_mut!(result).cast(),
        );
    }
    result
}

#[test]
fn bridge_borrows_books_and_rejects_bad_requests() {
    assert!(call("{}").is_none());
    // With no test-runner flags the program can consume the real argv.
    // Filtered runs must not treat a test name as a media directory.
    if std::env::args_os().len() == 1 {
        crate::main().unwrap();
    } else {
        run(Library::load(vec![]).unwrap());
    }
    assert!(call("invalid").is_none());
    let answer = call(r#"{"action":"route","message":"help"}"#).unwrap();
    assert!(answer["answer"].is_string());
    let mut nonce = [0; 8];
    getrandom::getrandom(&mut nonce).unwrap();
    let dir = std::env::temp_dir().join(format!("books-{}", u64::from_ne_bytes(nonce)));
    std::fs::create_dir(&dir).unwrap();
    for (name, pdf, bytes) in [
        ("本.pdf", true, b"%PDF-1.7".as_slice()),
        ("Text.epub", false, b"PK\x03\x04book data"),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, bytes).unwrap();
        let mut library = SESSION.get().unwrap().library.lock().unwrap();
        library.add_paths(&[file], "book").unwrap();
        let query = json!({"kind":"book","q":name.split('.').next().unwrap(),"ai":false});
        let result = library.query(&query.to_string()).unwrap();
        drop(library);
        let id = result["items"][0]["media"].as_str().unwrap();
        assert!(read(id, false, !pdf).is_none());
        assert_eq!(
            read(id, false, pdf),
            Some((bytes.to_vec(), format!("{:x}", Sha256::digest(bytes))))
        );
    }
    assert!(read("invalid", true, false).is_none());
    assert!(read("invalid", true, true).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
