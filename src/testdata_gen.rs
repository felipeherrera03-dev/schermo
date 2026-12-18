//! Dati di prova SINTETICI generati da codice (mai schermate reali).

use crate::logica::immagine::{Retta, Rgba};
use crate::logica::protocollo::{scrivi, Modo, Sessione};
use anyhow::Result;
use std::path::Path;

/// Cifre 3x5, una riga per 3 bit (bit alto = sinistra).
const CIFRE: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

pub fn riempi(img: &mut Rgba, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
    for yy in y.max(0)..(y + h).min(img.h as i32) {
        for xx in x.max(0)..(x + w).min(img.w as i32) {
            let i = (yy as usize * img.w as usize + xx as usize) * 4;
            img.dati[i..i + 3].copy_from_slice(&c);
        }
    }
}

/// Scrive cifre (e spazi) con il carattere a blocchi; restituisce la larghezza usata.
pub fn cifre(img: &mut Rgba, x: i32, y: i32, scala: i32, testo: &str, c: [u8; 3]) -> i32 {
    let mut cx = x;
    for ch in testo.chars() {
        if let Some(d) = ch.to_digit(10) {
            for (r, riga) in CIFRE[d as usize].iter().enumerate() {
                for col in 0..3 {
                    if riga & (4 >> col) != 0 {
                        riempi(img, cx + col * scala, y + r as i32 * scala, scala, scala, c);
                    }
                }
            }
        }
        cx += 4 * scala;
    }
    cx - x
}

/// Schermata finta: sfondo, finestra con barra del titolo, righe "di testo"
/// e un riquadro con un numero riservato (IBAN finto fatto di cifre).
pub fn schermata(w: u32, h: u32) -> Rgba {
    let mut img = Rgba::nuova(w, h, [32, 96, 128]);
    let (wi, hi) = (w as i32, h as i32);
    riempi(
        &mut img,
        wi / 10,
        hi / 10,
        wi * 8 / 10,
        hi * 8 / 10,
        [250, 250, 250],
    );
    riempi(&mut img, wi / 10, hi / 10, wi * 8 / 10, 30, [225, 225, 225]);
    for riga in 0..8 {
        let larg = wi * 6 / 10 - riga * 17 % 90;
        riempi(&mut img, wi / 8, hi / 5 + riga * 26, larg, 9, [90, 90, 90]);
    }
    cifre(
        &mut img,
        wi / 8,
        hi * 3 / 4,
        5,
        "4929 3011 9988 7654",
        [0, 0, 0],
    );
    img
}

/// Rettangolo dove `schermata` mette il numero riservato.
pub fn area_riservata(w: u32, h: u32) -> Retta {
    Retta {
        x: w as i32 / 8 - 4,
        y: h as i32 * 3 / 4 - 4,
        w: 19 * 4 * 5 + 8,
        h: 5 * 5 + 8,
    }
}

pub fn generate_all(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let img = schermata(960, 540);
    std::fs::write(
        dir.join("schermata.png"),
        crate::logica::immagine::codifica_png(&img)?,
    )?;
    for (nome, modo) in [
        ("sessione_area.bin", Modo::Area),
        ("sessione_intero.bin", Modo::Intero),
    ] {
        let s = Sessione {
            modo,
            origine: (0, 0),
            immagine: img.clone(),
            finestre: vec![Retta {
                x: 96,
                y: 54,
                w: 768,
                h: 432,
            }],
        };
        let mut f = std::fs::File::create(dir.join(nome))?;
        scrivi(&mut f, &s)?;
    }
    Ok(())
}
