//! Nomi dei file e salvataggio: mai sopra un file esistente.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Lunghezza massima di un percorso completo (AGENTS.md).
pub const PERCORSO_MAX: usize = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataOra {
    pub anno: u16,
    pub mese: u16,
    pub giorno: u16,
    pub ore: u16,
    pub minuti: u16,
    pub secondi: u16,
}

/// Errori già in italiano, con cosa fare.
#[derive(Debug, PartialEq, Eq)]
pub enum ErroreSalvataggio {
    PercorsoLungo,
    CartellaNonValida,
    Permesso,
    DiscoPieno,
    Occupato,
    Altro(String),
}

impl std::fmt::Display for ErroreSalvataggio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::i18n::t;
        match self {
            Self::PercorsoLungo => f.write_str(&t("err_percorso_lungo")),
            Self::CartellaNonValida => f.write_str(&t("err_cartella_non_valida")),
            Self::Permesso => f.write_str(&t("err_permesso")),
            Self::DiscoPieno => f.write_str(&t("err_disco_pieno")),
            Self::Occupato => f.write_str(&t("err_occupato")),
            Self::Altro(s) => write!(f, "{} ({s})", t("err_salvataggio")),
        }
    }
}

impl std::error::Error for ErroreSalvataggio {}

fn da_io(e: &std::io::Error) -> ErroreSalvataggio {
    match (e.kind(), e.raw_os_error()) {
        (_, Some(112)) | (_, Some(39)) => ErroreSalvataggio::DiscoPieno,
        (_, Some(32)) | (_, Some(33)) => ErroreSalvataggio::Occupato,
        (std::io::ErrorKind::PermissionDenied, _) => ErroreSalvataggio::Permesso,
        (std::io::ErrorKind::NotFound | std::io::ErrorKind::AlreadyExists, _) => {
            ErroreSalvataggio::CartellaNonValida
        }
        _ => ErroreSalvataggio::Altro(e.kind().to_string()),
    }
}

/// Nome senza estensione: "Schermo 2026-12-14 15.30.22" (niente due punti,
/// vietati in Windows).
pub fn nome_base(d: &DataOra) -> String {
    format!(
        "Schermo {:04}-{:02}-{:02} {:02}.{:02}.{:02}",
        d.anno, d.mese, d.giorno, d.ore, d.minuti, d.secondi
    )
}

const RISERVATI: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Ripulisce un nome file scelto dall'utente: via caratteri vietati, di
/// controllo e bidi, punti/spazi finali, nomi riservati.
pub fn pulisci_nome(nome: &str) -> String {
    let s: String = nome
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                && !matches!(*c as u32, 0x200E | 0x200F | 0x202A..=0x202E | 0x2066..=0x2069)
        })
        .collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    let radice = s.split('.').next().unwrap_or("").to_uppercase();
    if s.is_empty() || RISERVATI.contains(&radice.as_str()) {
        return "Schermo".to_string();
    }
    s
}

/// Scrive `dati` in un file NUOVO `<cartella>/<base>[ (n)].<ext>`.
/// La riserva del nome è la creazione esclusiva (`create_new`): niente
/// corsa tra "esiste?" e "scrivi", niente sovrascritture.
pub fn salva_nuovo(
    cartella: &Path,
    base: &str,
    ext: &str,
    dati: &[u8],
) -> Result<PathBuf, ErroreSalvataggio> {
    if !cartella.is_absolute() {
        return Err(ErroreSalvataggio::CartellaNonValida);
    }
    std::fs::create_dir_all(cartella).map_err(|e| da_io(&e))?;
    for n in 1..=999u32 {
        let nome = if n == 1 {
            format!("{base}.{ext}")
        } else {
            format!("{base} ({n}).{ext}")
        };
        let percorso = cartella.join(nome);
        if percorso.as_os_str().len() > PERCORSO_MAX {
            return Err(ErroreSalvataggio::PercorsoLungo);
        }
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&percorso)
        {
            Ok(mut f) => {
                let r = f.write_all(dati).and_then(|_| f.sync_all());
                if let Err(e) = r {
                    drop(f);
                    // File nostro appena creato e incompleto: lo togliamo.
                    let _ = std::fs::remove_file(&percorso);
                    return Err(da_io(&e));
                }
                return Ok(percorso);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(da_io(&e)),
        }
    }
    Err(ErroreSalvataggio::Altro("troppe copie".into()))
}

/// Per "Salva con nome": cartella e nome dal percorso scelto; estensione
/// forzata a png/jpg.
pub fn salva_con_nome(
    scelto: &Path,
    png: impl FnOnce() -> anyhow::Result<Vec<u8>>,
    jpg: impl FnOnce() -> anyhow::Result<Vec<u8>>,
) -> Result<PathBuf, ErroreSalvataggio> {
    let cartella = scelto
        .parent()
        .filter(|p| p.is_absolute())
        .ok_or(ErroreSalvataggio::CartellaNonValida)?;
    let stem = scelto
        .file_stem()
        .map(|s| pulisci_nome(&s.to_string_lossy()))
        .unwrap_or_else(|| "Schermo".into());
    let e = scelto
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if matches!(e.as_str(), "jpg" | "jpeg") {
        let dati = jpg().map_err(|e| ErroreSalvataggio::Altro(e.to_string()))?;
        salva_nuovo(cartella, &stem, "jpg", &dati)
    } else {
        let dati = png().map_err(|e| ErroreSalvataggio::Altro(e.to_string()))?;
        salva_nuovo(cartella, &stem, "png", &dati)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn tmp(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("schermo_t_{nome}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn nome_senza_caratteri_vietati() {
        let n = nome_base(&DataOra {
            anno: 2026,
            mese: 1,
            giorno: 5,
            ore: 9,
            minuti: 3,
            secondi: 7,
        });
        assert_eq!(n, "Schermo 2026-01-05 09.03.07");
        assert!(!n.contains(':'));
    }

    #[test]
    fn pulizia_nomi_ostili() {
        assert_eq!(pulisci_nome("a<b>c:d\"e/f\\g|h?i*j"), "abcdefghij");
        assert_eq!(pulisci_nome("CON"), "Schermo");
        assert_eq!(pulisci_nome("nul.txt"), "Schermo");
        assert_eq!(pulisci_nome("..\\..\\x. "), "....x");
        assert_eq!(pulisci_nome("fatt\u{202E}gpj.exe"), "fattgpj.exe");
        assert_eq!(pulisci_nome("  . "), "Schermo");
    }

    #[test]
    fn mai_sopra_un_file_esistente() {
        let d = tmp("nuovo");
        let a = salva_nuovo(&d, "Prova", "png", b"uno").unwrap();
        let b = salva_nuovo(&d, "Prova", "png", b"due").unwrap();
        let c = salva_nuovo(&d, "Prova", "png", b"tre").unwrap();
        assert_eq!(a.file_name().unwrap(), "Prova.png");
        assert_eq!(b.file_name().unwrap(), "Prova (2).png");
        assert_eq!(c.file_name().unwrap(), "Prova (3).png");
        assert_eq!(std::fs::read(&a).unwrap(), b"uno");
        assert_eq!(std::fs::read(&b).unwrap(), b"due");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn percorso_lungo_e_relativo_rifiutati() {
        let d = tmp("lungo");
        let base = "x".repeat(260);
        assert_eq!(
            salva_nuovo(&d, &base, "png", b"x").unwrap_err(),
            ErroreSalvataggio::PercorsoLungo
        );
        assert_eq!(
            salva_nuovo(Path::new("relativa"), "a", "png", b"x").unwrap_err(),
            ErroreSalvataggio::CartellaNonValida
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn con_nome_forza_estensione_e_non_sovrascrive() {
        let d = tmp("connome");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("foto.png"), b"originale").unwrap();
        let p =
            salva_con_nome(&d.join("foto.exe"), || Ok(b"nuovo".to_vec()), || Ok(vec![])).unwrap();
        assert_eq!(p.file_name().unwrap(), "foto (2).png");
        assert_eq!(std::fs::read(d.join("foto.png")).unwrap(), b"originale");
        let j = salva_con_nome(
            &d.join("foto.JPG"),
            || Ok(vec![]),
            || Ok(b"jpegdati".to_vec()),
        )
        .unwrap();
        assert_eq!(j.file_name().unwrap(), "foto.jpg");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod test_cartella {
    use super::*;

    #[test]
    fn cartella_che_e_un_file_da_errore_comprensibile() {
        let f = std::env::temp_dir().join(format!("schermo_t_file_{}", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        assert_eq!(
            salva_nuovo(&f, "a", "png", b"x").unwrap_err(),
            ErroreSalvataggio::CartellaNonValida
        );
        let _ = std::fs::remove_file(&f);
    }
}
