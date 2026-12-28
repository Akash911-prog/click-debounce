//! Alt + left drag se window move, Alt + Shift + left drag se resize.

use std::cell::Cell;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, GetWindowLongW, GetWindowRect, IsZoomed, SetWindowPos,
    WindowFromPoint, GA_ROOT, GWL_STYLE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, WS_THICKFRAME,
};

const MIN_SIZE: i32 = 120;

#[derive(Clone, Copy)]
struct Drag {
    hwnd: HWND,
    cursor: POINT,
    rect: RECT,
    resize: bool,
}

thread_local! {
    // Hook hamesha main thread pe chalta hai, toh lock ki zarurat nahi.
    static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
}

fn key_down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

/// Desktop aur taskbar ko drag nahi karna.
unsafe fn is_shell(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    let class = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        class.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// Ek unused key tap karo, taaki Alt chhodne pe app ka menu bar focus na ho.
unsafe fn mask_alt() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0xE8,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(0), key(KEYEVENTF_KEYUP)];
    SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
}

/// Left button down pe. `true` = click swallow karo.
pub fn start(cursor: POINT) -> bool {
    DRAG.set(None);
    if !key_down(VK_MENU) {
        return false;
    }
    unsafe {
        let hwnd = GetAncestor(WindowFromPoint(cursor), GA_ROOT);
        if hwnd.is_null() || IsZoomed(hwnd) != 0 || is_shell(hwnd) {
            return false;
        }
        let resize = key_down(VK_SHIFT);
        // Fixed size windows (dialogs wagairah) resize nahi hongi.
        if resize && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
            return false;
        }
        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return false;
        }
        DRAG.set(Some(Drag {
            hwnd,
            cursor,
            rect,
            resize,
        }));
        mask_alt();
    }
    true
}

/// Mouse move pe window ko move ya resize karo.
pub fn update(cursor: POINT) {
    let Some(d) = DRAG.get() else { return };
    let dx = cursor.x - d.cursor.x;
    let dy = cursor.y - d.cursor.y;
    let common = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;

    let (x, y, w, h, flags) = if d.resize {
        // Top-left fixed, bottom-right cursor ke saath.
        let w = (d.rect.right - d.rect.left + dx).max(MIN_SIZE);
        let h = (d.rect.bottom - d.rect.top + dy).max(MIN_SIZE);
        (0, 0, w, h, common | SWP_NOMOVE)
    } else {
        (d.rect.left + dx, d.rect.top + dy, 0, 0, common | SWP_NOSIZE)
    };
    unsafe {
        SetWindowPos(d.hwnd, std::ptr::null_mut(), x, y, w, h, flags);
    }
}

/// Left button up pe. `true` = release bhi swallow karo.
pub fn stop() -> bool {
    DRAG.take().is_some()
}
