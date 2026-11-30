//! Timing and platform preferences shared by UI transitions (DESIGN.md §2.6).

use gpui::{App, Global};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReduceMotion {
    #[default]
    System,
    On,
    Off,
}

impl Global for ReduceMotion {}

pub fn set_reduce_motion(cx: &mut App, value: ReduceMotion) {
    cx.set_global(value);
}

pub(crate) fn reduce_motion(cx: &App) -> bool {
    match cx.try_global::<ReduceMotion>().copied().unwrap_or_default() {
        ReduceMotion::System => system_reduce_motion(),
        ReduceMotion::On => true,
        ReduceMotion::Off => false,
    }
}

pub(crate) fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// macOS "Reduce motion" (DESIGN.md §2.6). Read when a transition starts.
#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)] // objc 0.2's msg_send! checks a cfg this crate does not declare
fn system_reduce_motion() -> bool {
    use objc::runtime::{Class, Object, BOOL, NO};
    use objc::{msg_send, sel, sel_impl};
    let Some(cls) = Class::get("NSWorkspace") else {
        return false;
    };
    // SAFETY: `sharedWorkspace` and `accessibilityDisplayShouldReduceMotion` are plain
    // getters on AppKit's singleton (macOS 10.12+); a nil workspace is checked first.
    unsafe {
        let ws: *mut Object = msg_send![cls, sharedWorkspace];
        if ws.is_null() {
            return false;
        }
        let on: BOOL = msg_send![ws, accessibilityDisplayShouldReduceMotion];
        on != NO
    }
}

#[cfg(not(target_os = "macos"))]
fn system_reduce_motion() -> bool {
    false
}

pub(crate) fn ease_in_out_sine(t: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * t.clamp(0., 1.)).cos()
}
