//! Cattura dello schermo con GDI (funziona anche in Desktop remoto e con
//! scalatura DPI 100-200%: il processo è per-monitor DPI aware, quindi
//! coordinate e pixel sono fisici).

use crate::logica::immagine::{Retta, Rgba};
use crate::sistema::Monitor;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible,
    GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// Copia un rettangolo del desktop (coordinate fisiche) in RGBA opaco.
pub fn cattura(m: &Monitor) -> Result<Rgba, String> {
    let (w, h) = (m.w, m.h);
    if w <= 0 || h <= 0 {
        return Err("monitor non valido".into());
    }
    // SAFETY: tutte le risorse GDI create qui sono rilasciate prima di
    // uscire; `bits` punta a un buffer di w*h*4 byte gestito dalla DIB
    // section, valido finché la bitmap esiste (la leggiamo prima di eliminarla).
    unsafe {
        let schermo = GetDC(None);
        if schermo.is_invalid() {
            return Err("GetDC".into());
        }
        let mem = CreateCompatibleDC(schermo);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // dall'alto in basso
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let esito = match bmp {
            Ok(bmp) if !bits.is_null() => {
                let vecchio = SelectObject(mem, bmp);
                let ok = BitBlt(mem, 0, 0, w, h, schermo, m.x, m.y, SRCCOPY | CAPTUREBLT).is_ok();
                let _ = GdiFlush();
                let r = if ok {
                    let n = w as usize * h as usize * 4;
                    let src = std::slice::from_raw_parts(bits as *const u8, n);
                    let mut dati = Vec::with_capacity(n);
                    for p in src.chunks_exact(4) {
                        dati.extend_from_slice(&[p[2], p[1], p[0], 255]);
                    }
                    Rgba::da_dati(w as u32, h as u32, dati).map_err(|e| e.to_string())
                } else {
                    Err("BitBlt".to_string())
                };
                SelectObject(mem, vecchio);
                let _ = DeleteObject(bmp);
                r
            }
            _ => Err("CreateDIBSection".to_string()),
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, schermo);
        esito
    }
}

struct Raccolta {
    monitor: Monitor,
    trovate: Vec<Retta>,
}

unsafe extern "system" fn per_finestra(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam è l'indirizzo del `Raccolta` vivo in `finestre_visibili`
    // (EnumWindows è sincrona, nessun altro thread lo tocca).
    let r = &mut *(lparam.0 as *mut Raccolta);
    if r.trovate.len() >= 200 || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let stile = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if stile & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
        return BOOL(1);
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        std::mem::size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return BOOL(1);
    }
    let mut nome = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut nome) as usize;
    let classe = String::from_utf16_lossy(&nome[..n.min(64)]);
    // Lo sfondo del desktop non è una "finestra" da catturare.
    if classe == "Progman" || classe == "WorkerW" {
        return BOOL(1);
    }
    let mut rc = RECT::default();
    let ok = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut rc as *mut RECT as *mut _,
        std::mem::size_of::<RECT>() as u32,
    )
    .is_ok()
        || GetWindowRect(hwnd, &mut rc).is_ok();
    if !ok {
        return BOOL(1);
    }
    let m = r.monitor;
    let (x0, y0) = (rc.left.max(m.x), rc.top.max(m.y));
    let (x1, y1) = (rc.right.min(m.x + m.w), rc.bottom.min(m.y + m.h));
    if x1 - x0 >= 20 && y1 - y0 >= 20 {
        r.trovate.push(Retta {
            x: x0 - m.x,
            y: y0 - m.y,
            w: x1 - x0,
            h: y1 - y0,
        });
    }
    BOOL(1)
}

/// Finestre visibili sul monitor, dalla più in alto, in pixel dell'immagine.
/// Non si leggono né titoli né contenuti: solo i rettangoli.
pub fn finestre_visibili(m: &Monitor) -> Vec<Retta> {
    let mut r = Raccolta {
        monitor: *m,
        trovate: Vec::new(),
    };
    // SAFETY: il puntatore resta valido per tutta la chiamata sincrona.
    unsafe {
        let _ = EnumWindows(Some(per_finestra), LPARAM(&mut r as *mut Raccolta as isize));
    }
    r.trovate
}
