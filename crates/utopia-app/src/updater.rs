#[cfg(target_os = "macos")]
mod imp {
    use objc::runtime::{Class, Object, BOOL, YES};
    use objc::{class, msg_send, sel, sel_impl};
    use std::ffi::{CStr, CString};
    use std::os::raw::c_char;
    use std::ptr;
    use std::sync::atomic::{AtomicPtr, Ordering};

    static CONTROLLER: AtomicPtr<Object> = AtomicPtr::new(ptr::null_mut());

    pub fn start() {
        unsafe {
            let bundle: *mut Object = msg_send![class!(NSBundle), mainBundle];
            if bundle.is_null() {
                return;
            }
            let identifier: *mut Object = msg_send![bundle, bundleIdentifier];
            if identifier.is_null() || nsstring(identifier) != "app.utopia.Utopia" {
                return;
            }
            let feed: *mut Object =
                msg_send![bundle, objectForInfoDictionaryKey: nsstr("SUFeedURL")];
            if feed.is_null() {
                return;
            }
            let path: *mut Object = msg_send![bundle, privateFrameworksPath];
            if path.is_null() {
                return;
            }
            let framework_path = format!("{}/Sparkle.framework", nsstring(path));
            let framework: *mut Object =
                msg_send![class!(NSBundle), bundleWithPath: nsstr(&framework_path)];
            if framework.is_null() {
                eprintln!("utopia: Sparkle.framework is not in the app bundle");
                return;
            }
            let loaded: BOOL = msg_send![framework, load];
            if loaded != YES {
                eprintln!("utopia: could not load Sparkle.framework");
                return;
            }
            let Some(class) = Class::get("SPUStandardUpdaterController") else {
                eprintln!("utopia: Sparkle has no SPUStandardUpdaterController");
                return;
            };
            let allocated: *mut Object = msg_send![class, alloc];
            let controller: *mut Object = msg_send![
                allocated,
                initWithStartingUpdater: YES
                updaterDelegate: ptr::null_mut::<Object>()
                userDriverDelegate: ptr::null_mut::<Object>()
            ];
            if controller.is_null() {
                eprintln!("utopia: Sparkle could not start its updater");
                return;
            }
            CONTROLLER.store(controller, Ordering::SeqCst);
        }
    }

    pub fn check_now() {
        let controller = CONTROLLER.load(Ordering::SeqCst);
        if controller.is_null() {
            eprintln!("utopia: this build has no updater to check with");
            return;
        }
        unsafe {
            let _: () = msg_send![controller, checkForUpdates: ptr::null_mut::<Object>()];
        }
    }

    unsafe fn nsstr(s: &str) -> *mut Object {
        let c = CString::new(s).expect("no interior NUL in an Info.plist key or path");
        msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
    }

    unsafe fn nsstring(s: *mut Object) -> String {
        let utf8: *const c_char = msg_send![s, UTF8String];
        if utf8.is_null() {
            return String::new();
        }
        CStr::from_ptr(utf8).to_string_lossy().into_owned()
    }
}

#[cfg(target_os = "macos")]
pub use imp::{check_now, start};

#[cfg(not(target_os = "macos"))]
pub fn start() {}

#[cfg(not(target_os = "macos"))]
pub fn check_now() {
    eprintln!("utopia: automatic updates need macOS");
}
