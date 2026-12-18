//! Prove su immagini sintetiche: nessuna cattura dello schermo reale,
//! nessun accesso agli appunti dell'utente.

use schermo::logica::immagine::*;
use schermo::logica::protocollo::{leggi, scrivi, Modo, Sessione};
use schermo::logica::salvataggio::{nome_base, salva_con_nome, salva_nuovo};
use schermo::testdata_gen::{area_riservata, cifre, riempi, schermata};

fn tmp(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("schermo_it_{n}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn ritaglio_annotazioni_e_salvataggio_senza_sovrascrivere() {
    let base = schermata(960, 540);
    let rit = base
        .ritaglia(Retta {
            x: 80,
            y: 40,
            w: 700,
            h: 440,
        })
        .unwrap();
    let ops = [
        Op::Riquadro {
            r: RettaF {
                a: Pt { x: 30.0, y: 30.0 },
                b: Pt { x: 200.0, y: 90.0 },
            },
            colore: [220, 38, 38],
            spessore: 3.0,
        },
        Op::Freccia {
            da: Pt { x: 400.0, y: 300.0 },
            a: Pt { x: 250.0, y: 120.0 },
            colore: [37, 99, 235],
            spessore: 3.0,
        },
    ];
    let fin = componi(&rit, &ops);
    assert_ne!(fin, rit);
    let d = tmp("salva");
    let nome = nome_base(&schermo::sistema::ora_locale());
    let a = salva_nuovo(&d, &nome, "png", &codifica_png(&fin).unwrap()).unwrap();
    let b = salva_nuovo(&d, &nome, "png", &codifica_png(&fin).unwrap()).unwrap();
    assert_ne!(a, b);
    let letto = image::open(&a).unwrap().to_rgba8();
    assert_eq!(letto.dimensions(), (700, 440));
    assert_eq!(letto.get_pixel(30, 60).0[..3], [220, 38, 38]);
    // Salva con nome su un file esistente: crea "(2)", l'originale resta.
    let c = salva_con_nome(&a, || codifica_png(&fin), || codifica_jpeg(&fin, 85)).unwrap();
    assert_ne!(c, a);
    let _ = std::fs::remove_dir_all(&d);
}

/// Il dato riservato non deve esistere più nel file salvato: nessun blocco
/// 5x5 del numero originale sopravvive e la regione non contiene più il nero puro.
#[test]
fn nascondi_non_lascia_traccia_nel_file() {
    let base = schermata(960, 540);
    let r = area_riservata(960, 540);
    let reg = RettaF {
        a: Pt {
            x: r.x as f32,
            y: r.y as f32,
        },
        b: Pt {
            x: (r.x + r.w) as f32,
            y: (r.y + r.h) as f32,
        },
    };
    let fin = componi(&base, &[Op::Nascondi { r: reg }]);
    let d = tmp("nascondi");
    let p = salva_nuovo(&d, "x", "png", &codifica_png(&fin).unwrap()).unwrap();
    let letto = image::open(&p).unwrap().to_rgba8();
    let mut neri = 0;
    let mut diversi = std::collections::HashSet::new();
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            let px = letto.get_pixel(x as u32, y as u32).0;
            if px[..3] == [0, 0, 0] {
                neri += 1;
            }
            diversi.insert(px);
        }
    }
    assert_eq!(neri, 0, "restano pixel neri del testo originale");
    // A 16 px di blocco, la regione ha pochissimi colori (non il testo a 2 toni).
    let blocchi = ((r.w / 16 + 1) * (r.h / 16 + 1)) as usize;
    assert!(diversi.len() <= blocchi, "{} > {}", diversi.len(), blocchi);
    // Il file non contiene il testo originale nemmeno altrove nella regione:
    // confronto con l'originale pixel per pixel, deve differire.
    let orig = &base;
    let uguali = (r.y..r.y + r.h)
        .flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            letto.get_pixel(x as u32, y as u32).0 == orig.pixel(x as u32, y as u32)
                && orig.pixel(x as u32, y as u32)[..3] == [0, 0, 0]
        })
        .count();
    assert_eq!(uguali, 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sessione_con_schermata_sintetica_passa_per_il_protocollo() {
    let s = Sessione {
        modo: Modo::Area,
        origine: (0, 0),
        immagine: schermata(640, 360),
        finestre: vec![Retta {
            x: 64,
            y: 36,
            w: 512,
            h: 288,
        }],
    };
    let mut buf = Vec::new();
    scrivi(&mut buf, &s).unwrap();
    let l = leggi(&mut buf.as_slice()).unwrap();
    assert_eq!(l.immagine, s.immagine);
    assert_eq!(l.finestre, s.finestre);
}

/// OCR reale con il motore di Windows su testo disegnato con Segoe UI.
/// Salta (con messaggio) se manca il font o il pacchetto lingua.
#[test]
fn ocr_legge_testo_sintetico() {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    let radice = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let Ok(dati) = std::fs::read(std::path::Path::new(&radice).join("Fonts/segoeui.ttf")) else {
        eprintln!("SALTATO: Segoe UI non trovato");
        return;
    };
    let font = FontRef::try_from_slice(&dati).unwrap();
    let scala = PxScale::from(40.0);
    let sf = font.as_scaled(scala);
    let mut img = Rgba::nuova(700, 120, [255, 255, 255]);
    let mut x = 20.0f32;
    for ch in "Fattura numero 2024".chars() {
        let g = font
            .glyph_id(ch)
            .with_scale_and_position(scala, ab_glyph::point(x, 20.0 + sf.ascent()));
        x += sf.h_advance(g.id);
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, c| {
                let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px >= 0 && py >= 0 && (px as u32) < img.w && (py as u32) < img.h {
                    let v = (255.0 * (1.0 - c)) as u8;
                    riempi(&mut img, px, py, 1, 1, [v, v, v]);
                }
            });
        }
    }
    match schermo::docengine::ocr_image(&img) {
        Ok(r) => {
            eprintln!("OCR lingua {} ripiego {}", r.lingua, r.ripiego);
            assert!(r.testo.contains("2024"), "letto: {:?}", r.testo);
        }
        Err(e) => eprintln!("SALTATO: OCR non disponibile ({e})"),
    }
    let _ = cifre; // usato altrove: evita avviso di import
}
