//! The output on the operator's own monitor (M1-03c): a window that covers it
//! or is hidden, and never takes the keyboard from the operator window.
//!
//! Unsafe code U-05 of docs/security.md.
use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes},
};

/// A Wayland window can neither be hidden nor refuse the keyboard.
pub fn possible(_el: &ActiveEventLoop) -> bool {
    #[cfg(target_os = "linux")]
    if winit::platform::wayland::ActiveEventLoopExtWayland::is_wayland(_el) {
        return false;
    }
    true
}

pub fn attributes(attributes: WindowAttributes) -> WindowAttributes {
    let attributes = attributes.with_visible(false);
    // An X11 window manager would give a new window the keyboard.
    #[cfg(target_os = "linux")]
    let attributes =
        winit::platform::x11::WindowAttributesExtX11::with_override_redirect(attributes, true);
    attributes
}

/// Neither the pointer nor a click belongs to the audience.
pub fn quiet(window: &Window) {
    window.set_cursor_visible(false);
    #[cfg(windows)]
    refuse_activation(window);
}

#[cfg(not(windows))]
pub fn show(window: &Window, front: bool) {
    window.set_visible(front);
}

#[cfg(windows)]
#[allow(unsafe_code)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongW(window: isize, index: i32) -> i32;
    fn SetWindowLongW(window: isize, index: i32, value: i32) -> i32;
    fn SetWindowPos(
        window: isize,
        after: isize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}

#[cfg(windows)]
fn handle(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// A click would give the window the keyboard. Disabled instead, it would beep
/// and keep the pointer.
#[cfg(windows)]
#[allow(unsafe_code)]
fn refuse_activation(window: &Window) {
    const EXTENDED_STYLE: i32 = -20;
    const NO_ACTIVATE: i32 = 0x0800_0000;
    let Some(handle) = handle(window) else {
        return;
    };
    // SAFETY: integers only; the handle is of a live window of this thread.
    unsafe {
        let style = GetWindowLongW(handle, EXTENDED_STYLE);
        SetWindowLongW(handle, EXTENDED_STYLE, style | NO_ACTIVATE);
    }
}

/// winit shows a window without activating it only the first time.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn show(window: &Window, front: bool) {
    const TOPMOST: isize = -1;
    const NO_SIZE: u32 = 0x1;
    const NO_MOVE: u32 = 0x2;
    const NO_ACTIVATE: u32 = 0x10;
    const SHOW: u32 = 0x40;
    const HIDE: u32 = 0x80;
    let Some(handle) = handle(window) else {
        return;
    };
    let flags = NO_SIZE | NO_MOVE | NO_ACTIVATE | if front { SHOW } else { HIDE };
    // SAFETY: integers only; the handle is of a live window of this thread.
    unsafe {
        SetWindowPos(handle, TOPMOST, 0, 0, 0, 0, flags);
    }
}
