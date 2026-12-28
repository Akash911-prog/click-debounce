// Release build mein console window nahi aayegi.
#![windows_subsystem = "windows"]

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::thread;

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIconBuilder};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_LBUTTONUP,
};

// Release ke baad itne ms ke andar aaya naya press = bounce, ignore.
// Abhi bhi double click ho raha ho toh badha do (60-80), real clicks katne lagein toh ghata do.
const DEBOUNCE_MS: u32 = 60;

static LAST_UP: AtomicU32 = AtomicU32::new(0);
static SWALLOW_UP: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);

        // Software se inject kiye hue clicks (macros, AHK, etc.) ko mat chhedo.
        if info.flags & LLMHF_INJECTED == 0 {
            match wparam as u32 {
                WM_LBUTTONDOWN => {
                    let gap = info.time.wrapping_sub(LAST_UP.load(Relaxed));
                    if gap < DEBOUNCE_MS {
                        SWALLOW_UP.store(true, Relaxed);
                        return 1; // click khaa gaye
                    }
                }
                WM_LBUTTONUP => {
                    if SWALLOW_UP.swap(false, Relaxed) {
                        return 1; // swallowed press ka release bhi khaao
                    }
                    LAST_UP.store(info.time, Relaxed);
                }
                _ => {}
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

fn run_tray() -> tray_icon::TrayIcon {
    let rgba: Vec<u8> = vec![31, 224, 212, 255].repeat(16 * 16);
    let icon = Icon::from_rgba(rgba, 16, 16).unwrap();

    let menu = Menu::new();
    let quit_item = MenuItem::new("quit", true, None);
    let _ = menu.append(&quit_item).unwrap();

    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Click Debounce (running)")
        .with_icon(icon)
        .build()
        .unwrap();

    let quit_id = quit_item.id().clone();
    thread::spawn(move || {
        while let Ok(event) = MenuEvent::receiver().recv() {
            if event.id == quit_id {
                std::process::exit(0);
            }
        }
    });

    tray_icon
}

fn main() {
    let _tray = run_tray();
    unsafe {
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(null()), 0);
        if h.is_null() {
            return;
        }
        // Hook ko message loop chahiye, warna kaam nahi karega.
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(h);
    }
}
