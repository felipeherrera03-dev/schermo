//! Scorciatoie globali: modello e validazione (senza chiamate Windows).

use serde::{Deserialize, Serialize};

pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;

/// Tasti ammessi, nell'ordine mostrato nelle Impostazioni.
pub fn tasti() -> Vec<String> {
    let mut v: Vec<String> = ('A'..='Z').map(|c| c.to_string()).collect();
    v.extend(('0'..='9').map(|c| c.to_string()));
    v.extend((1..=12).map(|n| format!("F{n}")));
    v.push("Stamp".to_string());
    v
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scorciatoia {
    pub ctrl: bool,
    pub alt: bool,
    pub maiusc: bool,
    pub win: bool,
    pub tasto: String,
}

impl Scorciatoia {
    pub fn nuova(ctrl: bool, alt: bool, maiusc: bool, tasto: &str) -> Self {
        Self {
            ctrl,
            alt,
            maiusc,
            win: false,
            tasto: tasto.to_string(),
        }
    }

    /// Codice tasto virtuale di Windows.
    pub fn vk(&self) -> Option<u32> {
        let t = self.tasto.as_str();
        match t {
            "Stamp" => Some(0x2C),
            _ if t.len() == 1 => {
                let c = t.chars().next()?;
                if c.is_ascii_uppercase() || c.is_ascii_digit() {
                    Some(c as u32)
                } else {
                    None
                }
            }
            _ if t.starts_with('F') => {
                let n: u32 = t[1..].parse().ok()?;
                (1..=12).contains(&n).then_some(0x70 + n - 1)
            }
            _ => None,
        }
    }

    pub fn modificatori(&self) -> u32 {
        (self.alt as u32 * MOD_ALT)
            | (self.ctrl as u32 * MOD_CONTROL)
            | (self.maiusc as u32 * MOD_SHIFT)
            | (self.win as u32 * MOD_WIN)
    }

    /// Una lettera o cifra da sola ruberebbe la digitazione a tutti i
    /// programmi: serve almeno Ctrl, Alt o Win. Solo F1-F12 e Stamp possono stare soli.
    pub fn valida(&self) -> Result<(), &'static str> {
        let vk = self.vk().ok_or("tasto_non_valido")?;
        let da_solo_ok = vk == 0x2C || (0x70..=0x7B).contains(&vk);
        if !da_solo_ok && !(self.ctrl || self.alt || self.win) {
            return Err("manca_modificatore");
        }
        Ok(())
    }

    pub fn testo(&self) -> String {
        let mut p = Vec::new();
        if self.ctrl {
            p.push("Ctrl");
        }
        if self.alt {
            p.push("Alt");
        }
        if self.maiusc {
            p.push("Maiusc");
        }
        if self.win {
            p.push("Win");
        }
        p.push(self.tasto.as_str());
        p.join("+")
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn codici_e_modificatori() {
        let s = Scorciatoia::nuova(true, true, false, "S");
        assert_eq!(s.vk(), Some(0x53));
        assert_eq!(s.modificatori(), MOD_CONTROL | MOD_ALT);
        assert_eq!(s.testo(), "Ctrl+Alt+S");
        assert_eq!(
            Scorciatoia::nuova(false, false, false, "F5").vk(),
            Some(0x74)
        );
        assert_eq!(
            Scorciatoia::nuova(false, false, false, "Stamp").vk(),
            Some(0x2C)
        );
        assert_eq!(Scorciatoia::nuova(true, false, false, "F13").vk(), None);
        assert_eq!(Scorciatoia::nuova(true, false, false, "s").vk(), None);
    }

    #[test]
    fn lettera_da_sola_o_con_solo_maiusc_non_va() {
        assert!(Scorciatoia::nuova(false, false, false, "S")
            .valida()
            .is_err());
        assert!(Scorciatoia::nuova(false, false, true, "S")
            .valida()
            .is_err());
        assert!(Scorciatoia::nuova(true, false, false, "S").valida().is_ok());
        assert!(Scorciatoia::nuova(false, false, false, "Stamp")
            .valida()
            .is_ok());
        assert!(Scorciatoia::nuova(false, false, false, "F9")
            .valida()
            .is_ok());
    }

    #[test]
    fn tutti_i_tasti_elencati_hanno_un_codice() {
        for t in tasti() {
            assert!(
                Scorciatoia::nuova(true, false, false, &t).vk().is_some(),
                "{t}"
            );
        }
    }
}
