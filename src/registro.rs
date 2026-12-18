//! Avvio automatico con Windows: un solo valore sotto HKCU\...\Run,
//! scritto solo se l'utente lo sceglie (Impostazioni o installer).

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const CHIAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALORE: PCWSTR = w!("Schermo");

pub fn avvio_automatico_attivo() -> bool {
    let mut dim = 0u32;
    // SAFETY: senza buffer RegGetValueW restituisce solo la dimensione.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            CHIAVE,
            VALORE,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut dim),
        ) == ERROR_SUCCESS
    }
}

/// Il comando registrato ha il percorso tra virgolette.
pub fn imposta_avvio_automatico(attivo: bool) -> Result<(), String> {
    // SAFETY: i buffer UTF-16 vivono per tutta la chiamata; scriviamo
    // solo sotto HKEY_CURRENT_USER.
    unsafe {
        if attivo {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\"", exe.display());
            let wide: Vec<u16> = cmd.encode_utf16().chain([0]).collect();
            let r = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                CHIAVE,
                VALORE,
                REG_SZ.0,
                Some(wide.as_ptr() as *const _),
                (wide.len() * 2) as u32,
            );
            if r != ERROR_SUCCESS {
                return Err(format!("registro {}", r.0));
            }
        } else {
            // Se il valore non esiste non è un errore.
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, CHIAVE, VALORE);
        }
    }
    Ok(())
}
