//! Focus on hover, Windows ki built-in "active window tracking" se.
//! Setting Windows khud save karta hai, isliye restart ke baad bhi rehti hai.

use std::ffi::c_void;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETACTIVEWINDOWTRACKING,
    SPI_SETACTIVEWINDOWTRACKING, SPI_SETACTIVEWNDTRKTIMEOUT, SPI_SETACTIVEWNDTRKZORDER,
};

// Itni der hover karne pe focus badlega.
const DELAY_MS: usize = 150;

/// Note: in SET actions mein value hi pointer ki jagah jaati hai.
fn apply(action: u32, value: usize) {
    unsafe {
        SystemParametersInfoW(
            action,
            0,
            value as *mut c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

pub fn is_enabled() -> bool {
    let mut on: i32 = 0;
    unsafe {
        SystemParametersInfoW(
            SPI_GETACTIVEWINDOWTRACKING,
            0,
            &mut on as *mut i32 as *mut c_void,
            0,
        );
    }
    on != 0
}

pub fn set(on: bool) {
    if on {
        apply(SPI_SETACTIVEWNDTRKZORDER, 0); // focus do, upar mat lao
        apply(SPI_SETACTIVEWNDTRKTIMEOUT, DELAY_MS);
    }
    apply(SPI_SETACTIVEWINDOWTRACKING, on as usize);
}
