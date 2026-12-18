//! Appunti di Windows: immagine (DIB + PNG) e testo.
//!
//! Dati riservati: se richiesto, si segnala a Windows di non salvare il
//! contenuto nella cronologia (Win+V) né di sincronizzarlo con altri
//! dispositivi. Gli appunti restano comunque leggibili da qualunque
//! programma dell'utente finché non vengono sostituiti: è nella natura
//! degli appunti.

use crate::logica::immagine::{codifica_png, Rgba};
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;

/// Chiude gli appunti anche in caso di errore.
struct Aperti;

impl Aperti {
    fn apri() -> Result<Self, String> {
        for _ in 0..20 {
            // SAFETY: nessun puntatore; HWND nullo = finestra della task corrente.
            if unsafe { OpenClipboard(HWND::default()) }.is_ok() {
                return Ok(Aperti);
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        Err(crate::i18n::t("err_appunti_occupati"))
    }
}

impl Drop for Aperti {
    fn drop(&mut self) {
        // SAFETY: gli appunti sono aperti da questo thread (vedi `apri`).
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn metti(formato: u32, dati: &[u8]) -> Result<(), String> {
    // SAFETY: memoria globale mobile riempita sotto lock; se
    // SetClipboardData riesce la proprietà passa a Windows, altrimenti la
    // liberiamo noi.
    unsafe {
        let h: HGLOBAL =
            GlobalAlloc(GMEM_MOVEABLE, dati.len().max(1)).map_err(|e| e.to_string())?;
        let p = GlobalLock(h);
        if p.is_null() {
            let _ = GlobalFree(h);
            return Err("GlobalLock".into());
        }
        std::ptr::copy_nonoverlapping(dati.as_ptr(), p as *mut u8, dati.len());
        let _ = GlobalUnlock(h);
        if SetClipboardData(formato, HANDLE(h.0)).is_err() {
            let _ = GlobalFree(h);
            return Err(crate::i18n::t("err_appunti_occupati"));
        }
    }
    Ok(())
}

fn segna_riservato() {
    // I formati documentati per escludere un contenuto da cronologia e cloud.
    // SAFETY: stringhe statiche; il valore DWORD 0 è quello previsto.
    unsafe {
        for nome in [
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
            w!("ExcludeClipboardContentFromMonitorProcessing"),
        ] {
            let f = RegisterClipboardFormatW(nome);
            if f != 0 {
                let _ = metti(f, &0u32.to_le_bytes());
            }
        }
    }
}

/// DIB a 32 bit dall'alto verso il basso invertito (formato classico CF_DIB).
fn dib(img: &Rgba) -> Vec<u8> {
    let mut v = Vec::with_capacity(40 + img.dati.len());
    v.extend_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&(img.w as i32).to_le_bytes());
    v.extend_from_slice(&(img.h as i32).to_le_bytes()); // positivo = dal basso
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&32u16.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    v.extend_from_slice(&(img.dati.len() as u32).to_le_bytes());
    v.extend_from_slice(&[0u8; 16]);
    let riga = img.w as usize * 4;
    for y in (0..img.h as usize).rev() {
        for p in img.dati[y * riga..(y + 1) * riga].chunks_exact(4) {
            v.extend_from_slice(&[p[2], p[1], p[0], 0]);
        }
    }
    v
}

pub fn copia_immagine(img: &Rgba, riservato: bool) -> Result<(), String> {
    let png = codifica_png(img).map_err(|e| e.to_string())?;
    let bitmap = dib(img);
    let _a = Aperti::apri()?;
    // SAFETY: appunti aperti; svuotarli ci rende proprietari del contenuto.
    unsafe {
        EmptyClipboard().map_err(|e| e.to_string())?;
        metti(CF_DIB, &bitmap)?;
        let f = RegisterClipboardFormatW(w!("PNG"));
        if f != 0 {
            metti(f, &png)?;
        }
    }
    if riservato {
        segna_riservato();
    }
    Ok(())
}

pub fn copia_testo(testo: &str, riservato: bool) -> Result<(), String> {
    let wide: Vec<u16> = testo.encode_utf16().chain([0]).collect();
    // SAFETY: reinterpretazione di u16 come byte, stessa memoria, lunghezza doppia.
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
    let _a = Aperti::apri()?;
    // SAFETY: appunti aperti.
    unsafe { EmptyClipboard().map_err(|e| e.to_string())? };
    metti(CF_UNICODETEXT, bytes)?;
    if riservato {
        segna_riservato();
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn dib_ha_righe_capovolte_e_canali_bgr() {
        let mut img = Rgba::nuova(2, 2, [0, 0, 0]);
        img.dati[0..4].copy_from_slice(&[10, 20, 30, 255]); // alto-sinistra
        let d = dib(&img);
        assert_eq!(d.len(), 40 + 16);
        // La prima riga del DIB è l'ultima dell'immagine (nera).
        assert_eq!(&d[40..44], &[0, 0, 0, 0]);
        // L'alto-sinistra sta nella terza cella, ordine B,G,R.
        assert_eq!(&d[48..52], &[30, 20, 10, 0]);
    }
}
