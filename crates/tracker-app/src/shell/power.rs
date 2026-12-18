//! Screen-lock probe (CoreGraphics). Same contract as Tauri `power::screen_locked`.
//! Wired in platform-services (2 s beat loop); kept here so the FFI lives in tracker-app.

#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub fn screen_locked() -> bool {
    use std::ffi::{c_char, c_void, CString};
    type CFTypeRef = *const c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGSessionCopyCurrentDictionary() -> CFTypeRef;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(
            alloc: CFTypeRef,
            s: *const c_char,
            encoding: u32,
        ) -> CFTypeRef;
        fn CFDictionaryGetValue(dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        fn CFGetTypeID(value: CFTypeRef) -> usize;
        fn CFBooleanGetTypeID() -> usize;
        fn CFBooleanGetValue(value: CFTypeRef) -> u8;
        fn CFRelease(value: CFTypeRef);
    }
    const UTF8: u32 = 0x0800_0100;
    let Ok(name) = CString::new("CGSSessionScreenIsLocked") else {
        return false;
    };
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return false;
        }
        let key = CFStringCreateWithCString(std::ptr::null(), name.as_ptr(), UTF8);
        let locked = if key.is_null() {
            false
        } else {
            let value = CFDictionaryGetValue(session, key);
            CFRelease(key);
            !value.is_null()
                && CFGetTypeID(value) == CFBooleanGetTypeID()
                && CFBooleanGetValue(value) != 0
        };
        CFRelease(session);
        locked
    }
}

#[cfg(not(target_os = "macos"))]
pub fn screen_locked() -> bool {
    false
}
