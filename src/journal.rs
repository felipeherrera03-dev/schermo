//! Registro delle catture salvate: una riga JSON per file creato in
//! `%APPDATA%\Schermo\journal.jsonl`. Serve a "Annulla ultimo salvataggio",
//! che rimuove SOLO file elencati qui (creati da Schermo).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voce {
    pub ts_secs: u64,
    pub azione: String,
    pub percorso: PathBuf,
    /// Dimensione e data del file al salvataggio (voci vecchie: assente).
    #[serde(default)]
    pub impronta: Option<(u64, u64)>,
}

/// (dimensione, data di modifica in ms): "Annulla" non cancella file cambiati dopo.
fn impronta(p: &std::path::Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let ms = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some((m.len(), u64::try_from(ms).ok()?))
}

/// Righe massime tenute (il registro non deve crescere all'infinito).
const MAX_VOCI: usize = 200;

pub fn percorso() -> PathBuf {
    crate::settings::cartella_dati().join("journal.jsonl")
}

fn adesso() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn leggi() -> Vec<Voce> {
    std::fs::read_to_string(percorso())
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<Voce>(l).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn riscrivi(voci: &[Voce]) -> Result<()> {
    let mut testo = String::new();
    for v in voci {
        testo.push_str(&serde_json::to_string(v)?);
        testo.push('\n');
    }
    crate::settings::scrivi_atomico(&percorso(), testo.as_bytes())
}

/// Registra un file creato. Non blocca mai il lavoro principale (errori
/// restituiti, il chiamante può ignorarli).
pub fn registra(azione: &str, file: &Path) -> Result<()> {
    let dir = crate::settings::cartella_dati();
    std::fs::create_dir_all(&dir)?;
    let voce = Voce {
        ts_secs: adesso(),
        azione: azione.to_string(),
        percorso: file.to_path_buf(),
        impronta: impronta(file),
    };
    let mut voci = leggi();
    if voci.len() >= MAX_VOCI {
        voci.drain(..voci.len() - MAX_VOCI + 1);
        voci.push(voce);
        return riscrivi(&voci);
    }
    let riga = serde_json::to_string(&voce)? + "\n";
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(percorso())?;
    f.write_all(riga.as_bytes())?;
    Ok(())
}

pub fn c_e_qualcosa_da_annullare() -> bool {
    !leggi().is_empty()
}

fn estensione_nostra(p: &Path) -> bool {
    matches!(
        p.extension().map(|e| e.to_string_lossy().to_lowercase()),
        Some(e) if e == "png" || e == "jpg"
    )
}

/// Annulla l'ultima cattura salvata: toglie il file (se c'è ancora) e la
/// riga dal registro. Restituisce il percorso rimosso. Non segue
/// collegamenti simbolici e rifiuta file che non sono immagini nostre.
pub fn annulla_ultimo() -> Result<Option<PathBuf>> {
    let mut voci = leggi();
    let Some(ultima) = voci.pop() else {
        return Ok(None);
    };
    let mut rimosso = None;
    let meta = std::fs::symlink_metadata(&ultima.percorso);
    if let Ok(m) = meta {
        if m.is_file() && estensione_nostra(&ultima.percorso) {
            if ultima.impronta.is_some() && impronta(&ultima.percorso) != ultima.impronta {
                // Il file è cambiato dopo il salvataggio: si toglie solo la voce.
                if voci.is_empty() {
                    let _ = std::fs::remove_file(percorso());
                } else {
                    riscrivi(&voci)?;
                }
                anyhow::bail!(crate::i18n::t("err_annulla_modificato"));
            }
            std::fs::remove_file(&ultima.percorso)
                .with_context(|| crate::i18n::t("err_annulla"))?;
            rimosso = Some(ultima.percorso.clone());
        }
    }
    if voci.is_empty() {
        let _ = std::fs::remove_file(percorso());
    } else {
        riscrivi(&voci)?;
    }
    Ok(rimosso)
}

#[cfg(test)]
mod test {
    use super::*;

    // Un solo test: SCHERMO_APPDATA è globale al processo.
    #[test]
    fn registra_e_annulla() {
        let d = std::env::temp_dir().join(format!("schermo_jr_{}", std::process::id()));
        std::env::set_var("SCHERMO_APPDATA", &d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.png");
        let b = d.join("b.png");
        let esterno = d.join("documento.docx");
        for f in [&a, &b, &esterno] {
            std::fs::write(f, b"x").unwrap();
        }
        registra("salvataggio", &a).unwrap();
        registra("salvataggio", &b).unwrap();
        registra("salvataggio", &esterno).unwrap();
        // Un file che non è un'immagine nostra non viene mai cancellato.
        assert_eq!(annulla_ultimo().unwrap(), None);
        assert!(esterno.exists());
        assert_eq!(annulla_ultimo().unwrap(), Some(b.clone()));
        assert!(!b.exists() && a.exists());
        // Modificato dopo il salvataggio: non si cancella, la voce sparisce.
        std::fs::write(&a, b"modificato dall'utente").unwrap();
        let errore = annulla_ultimo().unwrap_err().to_string();
        assert_eq!(errore, crate::i18n::t("err_annulla_modificato"));
        assert!(a.exists());
        assert!(!c_e_qualcosa_da_annullare());
        assert_eq!(annulla_ultimo().unwrap(), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
