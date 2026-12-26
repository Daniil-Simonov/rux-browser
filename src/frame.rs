//! The window without a caption: tabs take its place, as in other browsers.
//! Borders, shadow, snapping and animations stay native.
use tao::{platform::windows::WindowExtWindows, window::Window};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        let caption = GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        // On the whole screen the window has no caption to remove.
        if message != WM_NCCALCSIZE || wparam.0 == 0 || !caption {
            return DefSubclassProc(window, message, wparam, lparam);
        }
        let area = &raw mut (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
        let top = (*area).top;
        let result = DefSubclassProc(window, message, wparam, lparam);
        // A maximized window hangs over the screen edge by the width of its border.
        let border = if IsZoomed(window).as_bool() {
            let dpi = GetDpiForWindow(window);
            GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        } else {
            0
        };
        (*area).top = top + border;
        result
    }
}

pub fn remove_caption(window: &Window) {
    let handle = HWND(window.hwnd() as _);
    unsafe {
        // If this fails the window simply keeps its usual caption.
        let _ = SetWindowSubclass(handle, Some(procedure), 1, 0);
        let _ = SetWindowPos(
            handle,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
