//! Piccoli wrapper Win32 di uso generale. Tutto l'`unsafe` è qui e nei
//! moduli gemelli (capture, appunti, registro, single_instance, tray).

use crate::logica::salvataggio::DataOra;
use std::path::PathBuf;
use windows::core::PWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
};

/// Monitor: rettangolo intero e area di lavoro, in pixel fisici del desktop.
#[derive(Clone, Copy, Debug)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub lavoro: (i32, i32, i32, i32),
}

/// Pixel fisici anche con scalatura 100-200%: va chiamata prima di tutto.
pub fn imposta_dpi() {
    // SAFETY: chiamata senza puntatori; se fallisce (già impostata dal
    // manifest o dal toolkit) non cambia nulla.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn ora_locale() -> DataOra {
    // SAFETY: GetLocalTime non ha precondizioni.
    let t = unsafe { GetLocalTime() };
    DataOra {
        anno: t.wYear,
        mese: t.wMonth,
        giorno: t.wDay,
        ore: t.wHour,
        minuti: t.wMinute,
        secondi: t.wSecond,
    }
}

pub fn cartella_immagini() -> Option<PathBuf> {
    // SAFETY: il puntatore restituito è una stringa UTF-16 allocata da COM;
    // la copiamo e poi la liberiamo con CoTaskMemFree.
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Riporta il working set al minimo: la RAM a riposo del processo residente
/// resta di pochi MB anche dopo una cattura.
pub fn riduci_memoria() {
    // SAFETY: -1/-1 chiede a Windows di ridurre il working set; nessun puntatore.
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn monitor_sotto_cursore() -> Option<Monitor> {
    // SAFETY: strutture locali inizializzate, cbSize impostato.
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        let hm = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hm, &mut mi).as_bool() {
            return None;
        }
        let r = mi.rcMonitor;
        let l = mi.rcWork;
        Some(Monitor {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
            lavoro: (l.left, l.top, l.right - l.left, l.bottom - l.top),
        })
    }
}

/// Posiziona una finestra in pixel fisici (la selezione deve coprire
/// esattamente il monitor, qualunque sia la scalatura).
pub fn posiziona(hwnd: isize, x: i32, y: i32, w: i32, h: i32, in_primo_piano: bool) {
    // SAFETY: hwnd è la finestra del nostro processo ottenuta da eframe.
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut _),
            if in_primo_piano {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

/// Apre una cartella in Esplora risorse (percorso assoluto di Windows,
/// non quello cercato nel PATH).
pub fn apri_cartella(p: &std::path::Path) {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let _ = std::process::Command::new(PathBuf::from(root).join("explorer.exe"))
        .arg(p)
        .spawn();
}

/// Picco di working set del processo, in MB (per le misure).
pub fn picco_ram_mb() -> f64 {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    // SAFETY: struttura locale con cb impostato.
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb).is_ok() {
            return c.PeakWorkingSetSize as f64 / 1_048_576.0;
        }
    }
    0.0
}

/// Porta la finestra davanti (la selezione parte da una scorciatoia
/// pressata in un altro programma).
pub fn in_primo_piano(hwnd: isize) {
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    // SAFETY: hwnd è una nostra finestra; se Windows rifiuta non succede nulla.
    unsafe {
        let _ = SetForegroundWindow(HWND(hwnd as *mut _));
    }
}
