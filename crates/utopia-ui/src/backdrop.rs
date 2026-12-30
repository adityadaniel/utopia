use gpui::{App, Global, Window};

use crate::appearance::{window_material, Choice, WindowMaterial};
use crate::theme::Theme;

#[derive(Default)]
struct Material(bool);

impl Global for Material {}

pub fn behind(cx: &App) -> bool {
    cx.try_global::<Material>().is_some_and(|m| m.0)
}

pub fn window_background() -> gpui::WindowBackgroundAppearance {
    if cfg!(target_os = "macos") {
        gpui::WindowBackgroundAppearance::Transparent
    } else {
        gpui::WindowBackgroundAppearance::Opaque
    }
}

pub fn follow_appearance(window: &Window, cx: &mut App) {
    let theme = Theme::for_window(window.appearance());
    cx.set_global(theme);
    follow_material(window, cx);
}

pub fn follow_material(window: &Window, cx: &mut App) {
    let dark = Theme::for_window(window.appearance()) == Theme::dark();
    let wanted = window_material(cx);
    let material = if wanted.offered() {
        wanted
    } else {
        WindowMaterial::default()
    };
    show(window, material, dark, cx);
}

pub fn has_glass() -> bool {
    #[cfg(target_os = "macos")]
    return mac::has_glass();
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg(target_os = "macos")]
fn show(window: &Window, material: WindowMaterial, dark: bool, cx: &mut App) {
    let Some(view) = mac::retained_view(window) else {
        return;
    };
    cx.set_global(Material(true));
    cx.spawn(async move |_| mac::show(view, material, dark))
        .detach();
}

#[cfg(not(target_os = "macos"))]
fn show(_: &Window, _: WindowMaterial, _: bool, _: &mut App) {}

#[cfg(target_os = "macos")]
mod mac {
    use gpui::Window;
    use objc::runtime::{Class, Object, BOOL, NO};
    use objc::{class, msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use crate::appearance::{Choice, WindowMaterial};

    const IDENTIFIER: &str = "utopia-backdrop-";
    const GLASS: &str = "NSGlassEffectView";
    const MATERIAL_SIDEBAR: isize = 7;
    const MATERIAL_UNDER_WINDOW: isize = 21;
    const BLEND_BEHIND_WINDOW: isize = 0;
    const STATE_FOLLOWS_WINDOW: isize = 0;
    const FLEXIBLE_SIZE: usize = 18;
    const ORDER_BELOW: isize = -1;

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
            // SAFETY: the string is the Objective-C encoding of CGRect, which `Rect` mirrors.
            unsafe { objc::Encoding::from_str("{CGRect={CGPoint=dd}{CGSize=dd}}") }
        }
    }

    pub fn retained_view(window: &Window) -> Option<usize> {
        let RawWindowHandle::AppKit(h) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let view = h.ns_view.as_ptr() as *mut Object;
        // SAFETY: `window` is open, so its view is alive; `show` releases it.
        let _: *mut Object = unsafe { msg_send![view, retain] };
        Some(view as usize)
    }

    pub fn has_glass() -> bool {
        Class::get(GLASS).is_some()
    }

    unsafe fn string(s: &str) -> *mut Object {
        let c = std::ffi::CString::new(s).unwrap_or_default();
        msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
    }

    unsafe fn existing(content: *mut Object) -> Option<*mut Object> {
        let views: *mut Object = msg_send![content, subviews];
        let count: usize = msg_send![views, count];
        for i in 0..count {
            let view: *mut Object = msg_send![views, objectAtIndex: i];
            let id: *mut Object = msg_send![view, identifier];
            if id.is_null() {
                continue;
            }
            let same: BOOL = msg_send![id, hasPrefix: string(IDENTIFIER)];
            if same != NO {
                return Some(view);
            }
        }
        None
    }

    unsafe fn effect(bounds: Rect, material: isize) -> *mut Object {
        let view: *mut Object = msg_send![class!(NSVisualEffectView), alloc];
        let view: *mut Object = msg_send![view, initWithFrame: bounds];
        let _: () = msg_send![view, setMaterial: material];
        let _: () = msg_send![view, setBlendingMode: BLEND_BEHIND_WINDOW];
        let _: () = msg_send![view, setState: STATE_FOLLOWS_WINDOW];
        view
    }

    unsafe fn glass(bounds: Rect) -> Option<*mut Object> {
        let view: *mut Object = msg_send![Class::get(GLASS)?, alloc];
        Some(msg_send![view, initWithFrame: bounds])
    }

    unsafe fn add(content: *mut Object, material: WindowMaterial, id: *mut Object) -> *mut Object {
        let bounds: Rect = msg_send![content, bounds];
        let view = match material {
            WindowMaterial::Sidebar => effect(bounds, MATERIAL_SIDEBAR),
            WindowMaterial::UnderWindow => effect(bounds, MATERIAL_UNDER_WINDOW),
            WindowMaterial::LiquidGlass => {
                glass(bounds).unwrap_or_else(|| effect(bounds, MATERIAL_UNDER_WINDOW))
            }
        };
        let _: () = msg_send![view, setIdentifier: id];
        let _: () = msg_send![view, setAutoresizingMask: FLEXIBLE_SIZE];
        let nil: *mut Object = std::ptr::null_mut();
        let _: () = msg_send![content, addSubview: view positioned: ORDER_BELOW relativeTo: nil];
        let _: () = msg_send![view, release];
        view
    }

    unsafe fn current(content: *mut Object, material: WindowMaterial) -> *mut Object {
        let wanted = string(&format!("{IDENTIFIER}{}", material.key()));
        if let Some(view) = existing(content) {
            let id: *mut Object = msg_send![view, identifier];
            let same: BOOL = msg_send![id, isEqualToString: wanted];
            if same != NO {
                return view;
            }
            let _: () = msg_send![view, removeFromSuperview];
        }
        add(content, material, wanted)
    }

    pub fn show(gpui_view: usize, material: WindowMaterial, dark: bool) {
        // SAFETY: runs on the main thread, and `retained_view` keeps the view alive until the
        // release here; the view of a closed window has no `window` and is left alone.
        unsafe {
            let gpui_view = gpui_view as *mut Object;
            let window: *mut Object = msg_send![gpui_view, window];
            let _: () = msg_send![gpui_view, release];
            if window.is_null() {
                return;
            }
            let content: *mut Object = msg_send![window, contentView];
            let view = current(content, material);
            let name = if dark {
                "NSAppearanceNameDarkAqua"
            } else {
                "NSAppearanceNameAqua"
            };
            let look: *mut Object = msg_send![class!(NSAppearance), appearanceNamed: string(name)];
            let _: () = msg_send![view, setAppearance: look];
        }
    }
}
