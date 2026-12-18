//! Testi dell'interfaccia da JSON incorporati (`it.json` / `en.json`).
//! Si sceglie la lingua una volta, all'avvio, con `init`; senza `init`
//! (test) vale l'italiano.

use std::collections::HashMap;
use std::sync::OnceLock;

pub static IT: &str = include_str!("i18n/it.json");
pub static EN: &str = include_str!("i18n/en.json");

static LINGUA: OnceLock<String> = OnceLock::new();

/// "it" o "en". Solo la prima chiamata ha effetto.
pub fn init(lingua: &str) {
    let _ = LINGUA.set(lingua.to_lowercase());
}

fn dict() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| {
        let en = LINGUA.get().is_some_and(|l| l.starts_with("en"));
        serde_json::from_str(if en { EN } else { IT }).unwrap_or_default()
    })
}

/// Traduzione per chiave; se manca, restituisce la chiave stessa.
pub fn t(chiave: &str) -> String {
    dict()
        .get(chiave)
        .cloned()
        .unwrap_or_else(|| chiave.to_string())
}

/// Come `t`, sostituendo i segnaposto `{nome}`.
pub fn tf(chiave: &str, valori: &[(&str, &str)]) -> String {
    let mut s = t(chiave);
    for (k, v) in valori {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn it_e_en_hanno_le_stesse_chiavi() {
        let it: HashMap<String, String> = serde_json::from_str(IT).unwrap();
        let en: HashMap<String, String> = serde_json::from_str(EN).unwrap();
        let mut a: Vec<_> = it.keys().collect();
        let mut b: Vec<_> = en.keys().collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);
        assert!(it.values().all(|v| !v.trim().is_empty()));
    }

    #[test]
    fn segnaposto_sostituiti() {
        assert_eq!(tf("info_versione", &[("versione", "9.9")]), "Versione 9.9");
    }
}
