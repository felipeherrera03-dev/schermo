//! Impostazioni in `%APPDATA%\Schermo\config.toml`.
//! (La cartella si può cambiare con `SCHERMO_APPDATA` solo nelle build di
//! sviluppo e nei test.)

use crate::logica::scorciatoia::Scorciatoia;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Impostazioni {
    /// Vuoto = Immagini\Schermo.
    pub cartella: String,
    /// "png" | "jpg"
    pub formato: String,
    pub qualita_jpeg: u8,
    pub area: Scorciatoia,
    pub intero: Scorciatoia,
    /// Chiede a Windows di non tenere l'immagine copiata nella cronologia
    /// degli appunti (Win+V) né di sincronizzarla.
    pub escludi_cronologia: bool,
    /// "it" | "en"
    pub lingua: String,
}

impl Default for Impostazioni {
    fn default() -> Self {
        Self {
            cartella: String::new(),
            formato: "png".into(),
            qualita_jpeg: 90,
            area: Scorciatoia::nuova(true, true, false, "S"),
            intero: Scorciatoia::nuova(true, true, false, "D"),
            escludi_cronologia: true,
            lingua: "it".into(),
        }
    }
}

impl Impostazioni {
    /// Riporta a valori sensibili ciò che arriva da un file modificabile a mano.
    pub fn sistema(mut self) -> Self {
        let d = Impostazioni::default();
        if self.formato != "png" && self.formato != "jpg" {
            self.formato = d.formato;
        }
        self.qualita_jpeg = self.qualita_jpeg.clamp(50, 100);
        if self.area.valida().is_err() {
            self.area = d.area.clone();
        }
        if self.intero.valida().is_err() || self.intero == self.area {
            self.intero = d.intero;
            if self.intero == self.area {
                self.area = d.area;
            }
        }
        if self.lingua != "it" && self.lingua != "en" {
            self.lingua = d.lingua;
        }
        self
    }
}

pub fn cartella_dati() -> PathBuf {
    // anche nelle prove in release: altrimenti scriverebbero nei dati veri dell'utente
    if cfg!(any(test, debug_assertions)) {
        if let Ok(d) = std::env::var("SCHERMO_APPDATA") {
            return PathBuf::from(d);
        }
    }
    match std::env::var("APPDATA") {
        Ok(a) => PathBuf::from(a).join("Schermo"),
        Err(_) => PathBuf::from(".schermo"),
    }
}

pub fn percorso() -> PathBuf {
    cartella_dati().join("config.toml")
}

pub fn carica() -> Impostazioni {
    match std::fs::read_to_string(percorso()) {
        Ok(t) => toml::from_str::<Impostazioni>(&t)
            .unwrap_or_default()
            .sistema(),
        Err(_) => Impostazioni::default(),
    }
}

/// Scrittura atomica: file temporaneo nella stessa cartella, sync, rinomina.
/// Un'interruzione a metà lascia il vecchio file intatto.
pub fn scrivi_atomico(dest: &std::path::Path, dati: &[u8]) -> Result<()> {
    let dir = dest.parent().context("percorso senza cartella")?;
    std::fs::create_dir_all(dir)?;
    let tmp = dest.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(dati)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

pub fn salva(i: &Impostazioni) -> Result<()> {
    let testo = toml::to_string_pretty(i).context("serializzazione impostazioni")?;
    scrivi_atomico(&percorso(), testo.as_bytes())
}

/// Cartella di salvataggio effettiva.
pub fn cartella_catture(i: &Impostazioni, immagini: Option<PathBuf>) -> PathBuf {
    if !i.cartella.trim().is_empty() {
        return PathBuf::from(i.cartella.trim());
    }
    match immagini {
        Some(p) => p.join("Schermo"),
        None => std::env::temp_dir().join("Schermo"),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn andata_e_ritorno_toml() {
        let i = Impostazioni {
            cartella: r"C:\Temp\Catture è".into(),
            formato: "jpg".into(),
            ..Default::default()
        };
        let t = toml::to_string_pretty(&i).unwrap();
        assert_eq!(toml::from_str::<Impostazioni>(&t).unwrap(), i);
    }

    #[test]
    fn file_manomesso_torna_ai_valori_sensati() {
        let t = r#"formato = "exe"
qualita_jpeg = 3
lingua = "xx"
[area]
ctrl = false
alt = false
maiusc = false
win = false
tasto = "S"
"#;
        let i = toml::from_str::<Impostazioni>(t).unwrap().sistema();
        assert_eq!(i.formato, "png");
        assert_eq!(i.qualita_jpeg, 50);
        assert_eq!(i.lingua, "it");
        assert_eq!(i.area, Impostazioni::default().area);
        assert_ne!(i.area, i.intero);
    }

    #[test]
    fn toml_rotto_da_default() {
        assert!(toml::from_str::<Impostazioni>("= = =").is_err());
    }

    #[test]
    fn scrittura_atomica_non_lascia_tmp() {
        let d = std::env::temp_dir().join(format!("schermo_cfg_{}", std::process::id()));
        let f = d.join("config.toml");
        scrivi_atomico(&f, b"a = 1").unwrap();
        scrivi_atomico(&f, b"a = 2").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "a = 2");
        assert!(!f.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cartella_predefinita_sotto_immagini() {
        let i = Impostazioni::default();
        let p = cartella_catture(&i, Some(PathBuf::from(r"C:\U\Immagini")));
        assert_eq!(p, PathBuf::from(r"C:\U\Immagini\Schermo"));
    }
}
