use super::request;
use std::ffi::{c_char, CStr, CString};

// Swift passes three non-null UTF-8 strings and releases the result with am_free.
#[no_mangle]
unsafe extern "C" fn am_request(
    op: *const c_char,
    value: *const c_char,
    query: *const c_char,
) -> *mut c_char {
    let [op, value, query] = [op, value, query].map(|p| CStr::from_ptr(p).to_string_lossy());
    CString::new(request(&op, &value, &query))
        .unwrap_or_default()
        .into_raw()
}

#[no_mangle]
unsafe extern "C" fn am_free(p: *mut c_char) {
    drop(CString::from_raw(p));
}

#[cfg(target_os = "android")]
#[no_mangle]
extern "system" fn Java_org_allmedia_mobile_Core_request(
    mut env: jni::JNIEnv,
    _: jni::objects::JObject,
    op: jni::objects::JString,
    value: jni::objects::JString,
    query: jni::objects::JString,
) -> jni::sys::jstring {
    let [op, value, query] =
        [op, value, query].map(|s| env.get_string(&s).map(String::from).unwrap_or_default());
    env.new_string(request(&op, &value, &query))
        .map(|s| s.into_raw())
        .unwrap_or_default()
}
