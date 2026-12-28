// Release build mein console window nahi aayegi.
#![windows_subsystem = "windows"]

mod drag;
mod focus;

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, Submenu};
use tray_icon::{Icon, TrayIconBuilder};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE,
};

// Release ke baad itne ms ke andar aaya naya press = bounce, ignore.
// Abhi bhi double click ho raha ho toh badha do (60-80), real clicks katne lagein toh ghata do.
static DEBOUNCE_MS: AtomicU32 = AtomicU32::new(60);
const PRESETS: [u32; 5] = [30, 40, 60, 80, 100];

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
                    if gap < DEBOUNCE_MS.load(Relaxed) {
                        SWALLOW_UP.store(true, Relaxed);
                        return 1; // click khaa gaye
                    }
                    if drag::start(info.pt) {
                        return 1;
                    }
                }
                WM_LBUTTONUP => {
                    if SWALLOW_UP.swap(false, Relaxed) {
                        return 1; // swallowed press ka release bhi khaao
                    }
                    LAST_UP.store(info.time, Relaxed);
                    if drag::stop() {
                        return 1;
                    }
                }
                // Move ko swallow nahi karna, warna cursor freeze ho jayega.
                WM_MOUSEMOVE => drag::update(info.pt),
                _ => {}
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

struct Tray {
    _icon: tray_icon::TrayIcon,
    presets: Vec<(CheckMenuItem, u32)>,
    focus_item: CheckMenuItem,
    quit_id: MenuId,
}

impl Tray {
    fn handle(&self, event: MenuEvent) {
        if event.id == self.quit_id {
            std::process::exit(0);
        }
        if event.id == *self.focus_item.id() {
            // Click pe tick khud flip ho chuka hai.
            focus::set(self.focus_item.is_checked());
            // Windows ne jo actually save kiya, wahi dikhao.
            self.focus_item.set_checked(focus::is_enabled());
            return;
        }
        let Some(&(_, ms)) = self.presets.iter().find(|(item, _)| *item.id() == event.id) else {
            return;
        };
        DEBOUNCE_MS.store(ms, Relaxed);
        // Sirf selected preset pe tick rahe.
        for (item, value) in &self.presets {
            item.set_checked(*value == ms);
        }
    }
}

fn build_tray() -> Tray {
    let rgba: Vec<u8> = vec![31, 224, 212, 255].repeat(16 * 16);
    let icon = Icon::from_rgba(rgba, 16, 16).unwrap();

    let menu = Menu::new();
    let submenu = Submenu::new("debounce", true);
    let current = DEBOUNCE_MS.load(Relaxed);
    let presets: Vec<(CheckMenuItem, u32)> = PRESETS
        .iter()
        .map(|&ms| {
            let item = CheckMenuItem::new(format!("{ms} ms"), true, ms == current, None);
            submenu.append(&item).unwrap();
            (item, ms)
        })
        .collect();
    let focus_item = CheckMenuItem::new("focus on hover", true, focus::is_enabled(), None);
    let quit_item = MenuItem::new("quit", true, None);
    menu.append(&submenu).unwrap();
    menu.append(&focus_item).unwrap();
    menu.append(&quit_item).unwrap();

    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Click Debounce (running)")
        .with_icon(icon)
        .build()
        .unwrap();

    Tray {
        _icon: tray_icon,
        presets,
        focus_item,
        quit_id: quit_item.id().clone(),
    }
}

fn main() {
    let tray = build_tray();
    unsafe {
        // Iske bina scaled displays pe window jump karegi.
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(null()), 0);
        if h.is_null() {
            return;
        }
        // Hook ko message loop chahiye, warna kaam nahi karega.
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                tray.handle(event);
            }
        }

        UnhookWindowsHookEx(h);
    }
}
