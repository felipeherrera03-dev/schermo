//! Messaggio tra il processo residente (cattura) e il processo interfaccia:
//! passa sullo stdin del figlio, mai su disco (l'immagine può contenere dati
//! riservati).
//!
//! Formato: "SCHM", versione(1), modo(1), origine x,y (i32), larghezza e
//! altezza (u32), numero finestre (u32), finestre (x,y,w,h i32 ciascuna),
//! pixel RGBA. Tutto little endian.

use super::immagine::{Retta, Rgba, LATO_MAX, PIXEL_MAX};
use anyhow::{anyhow, bail, Result};
use std::io::{Read, Write};

const MAGIA: &[u8; 4] = b"SCHM";
const VERSIONE: u8 = 1;
const FINESTRE_MAX: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Selezione di un'area o di una finestra sull'immagine congelata.
    Area,
    /// L'intero schermo va direttamente all'editor.
    Intero,
}

pub struct Sessione {
    pub modo: Modo,
    /// Angolo in alto a sinistra del monitor (coordinate fisiche del desktop).
    pub origine: (i32, i32),
    pub immagine: Rgba,
    /// Finestre visibili, dalla più in alto, in pixel dell'immagine.
    pub finestre: Vec<Retta>,
}

pub fn scrivi<W: Write>(w: &mut W, s: &Sessione) -> Result<()> {
    w.write_all(MAGIA)?;
    w.write_all(&[
        VERSIONE,
        match s.modo {
            Modo::Area => 0,
            Modo::Intero => 1,
        },
    ])?;
    w.write_all(&s.origine.0.to_le_bytes())?;
    w.write_all(&s.origine.1.to_le_bytes())?;
    w.write_all(&s.immagine.w.to_le_bytes())?;
    w.write_all(&s.immagine.h.to_le_bytes())?;
    let n = s.finestre.len().min(FINESTRE_MAX as usize);
    w.write_all(&(n as u32).to_le_bytes())?;
    for f in s.finestre.iter().take(n) {
        for v in [f.x, f.y, f.w, f.h] {
            w.write_all(&v.to_le_bytes())?;
        }
    }
    w.write_all(&s.immagine.dati)?;
    w.flush()?;
    Ok(())
}

fn leggi_u32<R: Read>(r: &mut R) -> Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn leggi_i32<R: Read>(r: &mut R) -> Result<i32> {
    Ok(leggi_u32(r)? as i32)
}

pub fn leggi<R: Read>(r: &mut R) -> Result<Sessione> {
    let mut testa = [0u8; 6];
    r.read_exact(&mut testa)?;
    if &testa[..4] != MAGIA || testa[4] != VERSIONE {
        bail!("messaggio di cattura non riconosciuto");
    }
    let modo = match testa[5] {
        0 => Modo::Area,
        1 => Modo::Intero,
        _ => bail!("modo di cattura sconosciuto"),
    };
    let origine = (leggi_i32(r)?, leggi_i32(r)?);
    let (w, h) = (leggi_u32(r)?, leggi_u32(r)?);
    // Controlli PRIMA di allocare: l'altezza e la larghezza arrivano da fuori.
    if w == 0 || h == 0 || w > LATO_MAX || h > LATO_MAX || (w as u64 * h as u64) > PIXEL_MAX {
        return Err(anyhow!("dimensioni della cattura non valide"));
    }
    let nf = leggi_u32(r)?;
    if nf > FINESTRE_MAX {
        bail!("troppe finestre nel messaggio");
    }
    let mut finestre = Vec::with_capacity(nf as usize);
    for _ in 0..nf {
        finestre.push(Retta {
            x: leggi_i32(r)?,
            y: leggi_i32(r)?,
            w: leggi_i32(r)?,
            h: leggi_i32(r)?,
        });
    }
    let mut dati = vec![0u8; w as usize * h as usize * 4];
    r.read_exact(&mut dati)?;
    Ok(Sessione {
        modo,
        origine,
        immagine: Rgba::da_dati(w, h, dati)?,
        finestre,
    })
}

#[cfg(test)]
mod test {
    use super::*;

    fn esempio() -> Sessione {
        Sessione {
            modo: Modo::Area,
            origine: (-1920, 40),
            immagine: Rgba::nuova(7, 5, [9, 8, 7]),
            finestre: vec![Retta {
                x: 1,
                y: 2,
                w: 3,
                h: 4,
            }],
        }
    }

    #[test]
    fn andata_e_ritorno() {
        let mut buf = Vec::new();
        scrivi(&mut buf, &esempio()).unwrap();
        let s = leggi(&mut buf.as_slice()).unwrap();
        assert_eq!(s.modo, Modo::Area);
        assert_eq!(s.origine, (-1920, 40));
        assert_eq!(s.immagine, esempio().immagine);
        assert_eq!(s.finestre.len(), 1);
    }

    #[test]
    fn rifiuta_intestazioni_ostili() {
        assert!(leggi(&mut &b"XXXX\x01\x00"[..]).is_err());
        // Dimensioni gigantesche: errore senza allocare.
        let mut buf = Vec::new();
        scrivi(&mut buf, &esempio()).unwrap();
        buf[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(leggi(&mut buf.as_slice()).is_err());
        // Troncato.
        let mut buf = Vec::new();
        scrivi(&mut buf, &esempio()).unwrap();
        buf.truncate(buf.len() - 3);
        assert!(leggi(&mut buf.as_slice()).is_err());
        // Troppe finestre dichiarate.
        let mut buf = Vec::new();
        scrivi(&mut buf, &esempio()).unwrap();
        buf[22..26].copy_from_slice(&100_000u32.to_le_bytes());
        assert!(leggi(&mut buf.as_slice()).is_err());
    }
}
