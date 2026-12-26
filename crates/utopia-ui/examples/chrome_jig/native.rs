use gpui::Window;
use objc::runtime::{Class, Object, BOOL, NO, YES};
use objc::{class, msg_send, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use utopia_ui::theme::{TRAFFIC_LIGHT_X, TRAFFIC_LIGHT_Y};

use crate::look::Backdrop;

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

unsafe impl objc::Encode for Rect {
    fn encode() -> objc::Encoding {
        unsafe { objc::Encoding::from_str("{CGRect={CGPoint=dd}{CGSize=dd}}") }
    }
}

const BACKDROP_ID: &str = "chrome-jig-backdrop";

#[derive(Clone, Copy, PartialEq)]
pub struct Native {
    pub backdrop: Backdrop,
    pub dark: bool,
    pub follows_focus: bool,
}

pub fn view_of(window: &Window) -> Option<usize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr() as usize),
        _ => None,
    }
}

pub fn has_glass() -> bool {
    Class::get("NSGlassEffectView").is_some()
}

unsafe fn string(s: &str) -> *mut Object {
    let c = std::ffi::CString::new(s).expect("no NUL in a jig string");
    msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
}

unsafe fn remove_backdrop(content: *mut Object) {
    let views: *mut Object = msg_send![content, subviews];
    let views: *mut Object = msg_send![views, copy];
    let count: usize = msg_send![views, count];
    let wanted = string(BACKDROP_ID);
    for i in 0..count {
        let view: *mut Object = msg_send![views, objectAtIndex: i];
        let id: *mut Object = msg_send![view, identifier];
        if id.is_null() {
            continue;
        }
        let same: BOOL = msg_send![id, isEqualToString: wanted];
        if same != NO {
            let _: () = msg_send![view, removeFromSuperview];
        }
    }
    let _: () = msg_send![views, release];
}

unsafe fn add_backdrop(content: *mut Object, view: *mut Object) {
    let _: () = msg_send![view, setIdentifier: string(BACKDROP_ID)];
    let _: () = msg_send![view, setAutoresizingMask: 18usize];
    let below: isize = -1;
    let nil: *mut Object = std::ptr::null_mut();
    let _: () = msg_send![content, addSubview: view positioned: below relativeTo: nil];
    let _: () = msg_send![view, release];
}

unsafe fn place_traffic_lights(window: *mut Object) {
    let mask: usize = msg_send![window, styleMask];
    if mask & 2 == 0 {
        return;
    }
    let mut x = f64::from(TRAFFIC_LIGHT_X);
    for kind in 0..3usize {
        let button: *mut Object = msg_send![window, standardWindowButton: kind];
        if button.is_null() {
            return;
        }
        let bar: *mut Object = msg_send![button, superview];
        let bar: Rect = msg_send![bar, frame];
        let mut frame: Rect = msg_send![button, frame];
        let step = if kind < 2 {
            let next: *mut Object = msg_send![window, standardWindowButton: kind + 1];
            let next: Rect = msg_send![next, frame];
            next.x - frame.x
        } else {
            0.
        };
        frame.x = x;
        frame.y = bar.h - f64::from(TRAFFIC_LIGHT_Y) - frame.h;
        let _: () = msg_send![button, setFrame: frame];
        x += step;
    }
}

pub fn apply(view: usize, look: Native) {
    let view = view as *mut Object;
    unsafe {
        let window: *mut Object = msg_send![view, window];
        if window.is_null() {
            return;
        }
        let name = if look.dark {
            "NSAppearanceNameDarkAqua"
        } else {
            "NSAppearanceNameAqua"
        };
        let appearance: *mut Object =
            msg_send![class!(NSAppearance), appearanceNamed: string(name)];
        let _: () = msg_send![window, setAppearance: appearance];

        let content: *mut Object = msg_send![window, contentView];
        remove_backdrop(content);
        let bounds: Rect = msg_send![content, bounds];
        if let Some(material) = look.backdrop.material() {
            let effect: *mut Object = msg_send![class!(NSVisualEffectView), alloc];
            let effect: *mut Object = msg_send![effect, initWithFrame: bounds];
            let _: () = msg_send![effect, setMaterial: material];
            let _: () = msg_send![effect, setBlendingMode: 0isize];
            let state: isize = if look.follows_focus { 0 } else { 1 };
            let _: () = msg_send![effect, setState: state];
            add_backdrop(content, effect);
        } else if look.backdrop == Backdrop::Glass {
            if let Some(class) = Class::get("NSGlassEffectView") {
                let glass: *mut Object = msg_send![class, alloc];
                let glass: *mut Object = msg_send![glass, initWithFrame: bounds];
                add_backdrop(content, glass);
            }
        }
        place_traffic_lights(window);
        let _: () = msg_send![window, setHasShadow: YES];
        let _: () = msg_send![window, invalidateShadow];
    }
}

pub fn keep_in_front() {
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut Object = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        for i in 0..count {
            let window: *mut Object = msg_send![windows, objectAtIndex: i];
            let _: () = msg_send![window, setHidesOnDeactivate: NO];
            let _: () = msg_send![window, orderFrontRegardless];
            let level: isize = msg_send![window, level];
            if level < 3 {
                let title: *mut Object = msg_send![window, title];
                let length: usize = msg_send![title, length];
                let front: isize = if length == 0 { 3 } else { 4 };
                let _: () = msg_send![window, setLevel: front];
            }
        }
    }
}

pub fn save_window(view: usize, path: &str) -> Option<()> {
    use core_graphics::display::{CGDisplay, CGRectNull};
    use core_graphics::window::{
        kCGWindowImageBoundsIgnoreFraming, kCGWindowListOptionIncludingWindow,
    };
    // SAFETY: called on the main thread with no GPUI window borrowed; the preview window
    // stays open until the pictures are done.
    let number: isize = unsafe {
        let view = view as *mut Object;
        let layer: *mut Object = msg_send![view, layer];
        let _: () = msg_send![view, displayLayer: layer];
        let window: *mut Object = msg_send![view, window];
        msg_send![window, windowNumber]
    };
    let image = CGDisplay::screenshot(
        // SAFETY: a constant rectangle that CoreGraphics exports.
        unsafe { CGRectNull },
        kCGWindowListOptionIncludingWindow,
        number as u32,
        kCGWindowImageBoundsIgnoreFraming,
    )?;
    let (w, h, row) = (image.width(), image.height(), image.bytes_per_row());
    let data = image.data();
    let mut rgb = Vec::with_capacity(w * h * 3);
    for line in data.bytes().chunks(row).take(h) {
        for p in line[..w * 4].chunks(4) {
            rgb.extend([p[2], p[1], p[0]]);
        }
    }
    let file = std::fs::File::create(path).ok()?;
    let mut png = png::Encoder::new(file, w as u32, h as u32);
    png.set_color(png::ColorType::Rgb);
    png.write_header().ok()?.write_image_data(&rgb).ok()
}
