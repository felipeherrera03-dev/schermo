//! Immagine RGBA in memoria e annotazioni (freccia, riquadro, evidenzia,
//! nascondi). Tutte le annotazioni sono "cotte" nei pixel: il file salvato e
//! gli appunti contengono solo il risultato finale.

use anyhow::{anyhow, Result};

/// Lato massimo accettato per una cattura (pixel).
pub const LATO_MAX: u32 = 16_384;
/// Numero massimo di pixel accettato (8K = 33 milioni).
pub const PIXEL_MAX: u64 = 40_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    /// RGBA 8 bit, riga per riga, sempre opaco (alfa 255).
    pub dati: Vec<u8>,
}

/// Rettangolo in pixel dell'immagine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retta {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RettaF {
    pub a: Pt,
    pub b: Pt,
}

impl RettaF {
    fn limiti(&self) -> (f32, f32, f32, f32) {
        (
            self.a.x.min(self.b.x),
            self.a.y.min(self.b.y),
            self.a.x.max(self.b.x),
            self.a.y.max(self.b.y),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Freccia {
        da: Pt,
        a: Pt,
        colore: [u8; 3],
        spessore: f32,
    },
    Riquadro {
        r: RettaF,
        colore: [u8; 3],
        spessore: f32,
    },
    Evidenzia {
        r: RettaF,
        colore: [u8; 3],
    },
    Nascondi {
        r: RettaF,
    },
}

/// Area modificata da un'operazione (x0, y0, x1, y1 esclusi), per aggiornare
/// solo quella parte della texture.
pub type Sporco = (u32, u32, u32, u32);

impl Rgba {
    pub fn nuova(w: u32, h: u32, colore: [u8; 3]) -> Self {
        let mut dati = Vec::with_capacity(w as usize * h as usize * 4);
        for _ in 0..(w as usize * h as usize) {
            dati.extend_from_slice(&[colore[0], colore[1], colore[2], 255]);
        }
        Self { w, h, dati }
    }

    /// Valida dimensioni e lunghezza dei dati (la cattura arriva da un altro
    /// processo: si controlla come se arrivasse da un estraneo).
    pub fn da_dati(w: u32, h: u32, dati: Vec<u8>) -> Result<Self> {
        if w == 0 || h == 0 || w > LATO_MAX || h > LATO_MAX || (w as u64 * h as u64) > PIXEL_MAX {
            return Err(anyhow!("dimensioni immagine non valide: {w}x{h}"));
        }
        if dati.len() as u64 != w as u64 * h as u64 * 4 {
            return Err(anyhow!("dati immagine di lunghezza errata"));
        }
        Ok(Self { w, h, dati })
    }

    fn idx(&self, x: u32, y: u32) -> usize {
        (y as usize * self.w as usize + x as usize) * 4
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = self.idx(x, y);
        [
            self.dati[i],
            self.dati[i + 1],
            self.dati[i + 2],
            self.dati[i + 3],
        ]
    }

    fn mescola(&mut self, x: u32, y: u32, colore: [u8; 3], alfa: f32) {
        if alfa <= 0.0 {
            return;
        }
        let a = alfa.min(1.0);
        let i = self.idx(x, y);
        for c in 0..3 {
            let v = self.dati[i + c] as f32 * (1.0 - a) + colore[c] as f32 * a;
            self.dati[i + c] = v.round().clamp(0.0, 255.0) as u8;
        }
    }

    /// Ritaglio; `None` se il rettangolo cade fuori o è vuoto.
    pub fn ritaglia(&self, r: Retta) -> Option<Rgba> {
        let x0 = r.x.max(0);
        let y0 = r.y.max(0);
        let x1 = (r.x.saturating_add(r.w)).min(self.w as i32);
        let y1 = (r.y.saturating_add(r.h)).min(self.h as i32);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let mut dati = Vec::with_capacity(w * h * 4);
        for y in y0 as u32..y1 as u32 {
            let i = self.idx(x0 as u32, y);
            dati.extend_from_slice(&self.dati[i..i + w * 4]);
        }
        Some(Rgba {
            w: w as u32,
            h: h as u32,
            dati,
        })
    }

    /// Porzione di pixel per aggiornare una texture.
    pub fn porzione(&self, s: Sporco) -> Vec<u8> {
        let (x0, y0, x1, y1) = s;
        let w = (x1 - x0) as usize;
        let mut v = Vec::with_capacity(w * (y1 - y0) as usize * 4);
        for y in y0..y1 {
            let i = self.idx(x0, y);
            v.extend_from_slice(&self.dati[i..i + w * 4]);
        }
        v
    }
}

/// Lato del blocco del mosaico per "Nascondi", in funzione dell'altezza
/// dell'immagine (schermi grandi o scalati hanno testo più grande).
pub fn blocco_nascondi(altezza: u32) -> u32 {
    (altezza / 80).max(16)
}

/// Mosaico a blocchi: ogni blocco diventa la media del suo colore. È una
/// perdita di informazione, non una sfocatura invertibile (una sfocatura
/// gaussiana leggera si può in parte ricostruire; la media di un blocco no).
fn nascondi(img: &mut Rgba, r: RettaF) -> Option<Sporco> {
    let (fx0, fy0, fx1, fy1) = r.limiti();
    let x0 = fx0.floor().max(0.0) as u32;
    let y0 = fy0.floor().max(0.0) as u32;
    let x1 = (fx1.ceil().max(0.0) as u32).min(img.w);
    let y1 = (fy1.ceil().max(0.0) as u32).min(img.h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    // Su regioni piccole il blocco copre tutta l'area: un solo colore.
    let b = blocco_nascondi(img.h).min(x1 - x0).min(y1 - y0).max(1);
    let mut by = y0;
    while by < y1 {
        let ey = (by + b).min(y1);
        let mut bx = x0;
        while bx < x1 {
            let ex = (bx + b).min(x1);
            let mut somma = [0u64; 3];
            for y in by..ey {
                for x in bx..ex {
                    let i = img.idx(x, y);
                    for (c, s) in somma.iter_mut().enumerate() {
                        *s += img.dati[i + c] as u64;
                    }
                }
            }
            let n = ((ex - bx) * (ey - by)) as u64;
            let medio = [
                (somma[0] / n) as u8,
                (somma[1] / n) as u8,
                (somma[2] / n) as u8,
            ];
            for y in by..ey {
                for x in bx..ex {
                    let i = img.idx(x, y);
                    img.dati[i..i + 3].copy_from_slice(&medio);
                }
            }
            bx = ex;
        }
        by = ey;
    }
    Some((x0, y0, x1, y1))
}

fn evidenzia(img: &mut Rgba, r: RettaF, colore: [u8; 3]) -> Option<Sporco> {
    let (fx0, fy0, fx1, fy1) = r.limiti();
    let x0 = fx0.floor().max(0.0) as u32;
    let y0 = fy0.floor().max(0.0) as u32;
    let x1 = (fx1.ceil().max(0.0) as u32).min(img.w);
    let y1 = (fy1.ceil().max(0.0) as u32).min(img.h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            img.mescola(x, y, colore, 0.4);
        }
    }
    Some((x0, y0, x1, y1))
}

fn riquadro(img: &mut Rgba, r: RettaF, colore: [u8; 3], spessore: f32) -> Option<Sporco> {
    let (fx0, fy0, fx1, fy1) = r.limiti();
    let s = spessore.round().max(1.0);
    let ox0 = (fx0 - s / 2.0).round().max(0.0) as u32;
    let oy0 = (fy0 - s / 2.0).round().max(0.0) as u32;
    let ox1 = ((fx1 + s / 2.0).round().max(0.0) as u32).min(img.w);
    let oy1 = ((fy1 + s / 2.0).round().max(0.0) as u32).min(img.h);
    if ox1 <= ox0 || oy1 <= oy0 {
        return None;
    }
    let ix0 = (fx0 + s / 2.0).round().max(0.0) as u32;
    let iy0 = (fy0 + s / 2.0).round().max(0.0) as u32;
    let ix1 = (fx1 - s / 2.0).round().max(0.0) as u32;
    let iy1 = (fy1 - s / 2.0).round().max(0.0) as u32;
    for y in oy0..oy1 {
        for x in ox0..ox1 {
            let dentro = x >= ix0 && x < ix1 && y >= iy0 && y < iy1;
            if !dentro {
                img.mescola(x, y, colore, 1.0);
            }
        }
    }
    Some((ox0, oy0, ox1, oy1))
}

fn dist_segmento(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 <= f32::EPSILON {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.x + t * dx, a.y + t * dy);
    ((p.x - qx).powi(2) + (p.y - qy).powi(2)).sqrt()
}

fn nel_triangolo(p: Pt, a: Pt, b: Pt, c: Pt) -> bool {
    let seg =
        |p1: Pt, p2: Pt, p3: Pt| (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y);
    let (d1, d2, d3) = (seg(p, a, b), seg(p, b, c), seg(p, c, a));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Lunghezza della punta della freccia per un dato spessore.
pub fn punta_freccia(spessore: f32) -> f32 {
    (spessore * 4.5).max(14.0)
}

fn freccia(img: &mut Rgba, da: Pt, a: Pt, colore: [u8; 3], spessore: f32) -> Option<Sporco> {
    let (dx, dy) = (a.x - da.x, a.y - da.y);
    let lung = (dx * dx + dy * dy).sqrt();
    if lung < 1.0 {
        return None;
    }
    let (ux, uy) = (dx / lung, dy / lung);
    let punta = punta_freccia(spessore).min(lung);
    let base = Pt {
        x: a.x - ux * punta,
        y: a.y - uy * punta,
    };
    let semi = punta * 0.45;
    let (nx, ny) = (-uy, ux);
    let t1 = Pt {
        x: base.x + nx * semi,
        y: base.y + ny * semi,
    };
    let t2 = Pt {
        x: base.x - nx * semi,
        y: base.y - ny * semi,
    };
    let margine = semi.max(spessore) + 2.0;
    let x0 = (da.x.min(a.x) - margine).floor().max(0.0) as u32;
    let y0 = (da.y.min(a.y) - margine).floor().max(0.0) as u32;
    let x1 = ((da.x.max(a.x) + margine).ceil().max(0.0) as u32).min(img.w);
    let y1 = ((da.y.max(a.y) + margine).ceil().max(0.0) as u32).min(img.h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mezzo = spessore / 2.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = Pt {
                x: x as f32 + 0.5,
                y: y as f32 + 0.5,
            };
            let asta = (mezzo + 0.5 - dist_segmento(p, da, base)).clamp(0.0, 1.0);
            // 3x3 campioni per i bordi della punta.
            let mut dentro = 0.0;
            for sy in 0..3 {
                for sx in 0..3 {
                    let q = Pt {
                        x: x as f32 + (sx as f32 + 0.5) / 3.0,
                        y: y as f32 + (sy as f32 + 0.5) / 3.0,
                    };
                    if nel_triangolo(q, a, t1, t2) {
                        dentro += 1.0 / 9.0;
                    }
                }
            }
            img.mescola(x, y, colore, asta.max(dentro));
        }
    }
    Some((x0, y0, x1, y1))
}

/// Applica un'operazione ai pixel. Restituisce l'area toccata.
pub fn applica(img: &mut Rgba, op: &Op) -> Option<Sporco> {
    match *op {
        Op::Freccia {
            da,
            a,
            colore,
            spessore,
        } => freccia(img, da, a, colore, spessore),
        Op::Riquadro {
            r,
            colore,
            spessore,
        } => riquadro(img, r, colore, spessore),
        Op::Evidenzia { r, colore } => evidenzia(img, r, colore),
        Op::Nascondi { r } => nascondi(img, r),
    }
}

/// Immagine finale: base + tutte le operazioni, nell'ordine in cui sono state fatte.
pub fn componi(base: &Rgba, ops: &[Op]) -> Rgba {
    let mut out = base.clone();
    for op in ops {
        applica(&mut out, op);
    }
    out
}

pub fn codifica_png(img: &Rgba) -> Result<Vec<u8>> {
    use image::{codecs::png::*, ImageEncoder};
    // Opaco: salviamo RGB (niente canale alfa, file più piccolo).
    let mut rgb = Vec::with_capacity(img.w as usize * img.h as usize * 3);
    for p in img.dati.chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Sub).write_image(
        &rgb,
        img.w,
        img.h,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(out)
}

pub fn codifica_jpeg(img: &Rgba, qualita: u8) -> Result<Vec<u8>> {
    use image::{codecs::jpeg::JpegEncoder, ImageEncoder};
    let mut rgb = Vec::with_capacity(img.w as usize * img.h as usize * 3);
    for p in img.dati.chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, qualita.clamp(1, 100)).write_image(
        &rgb,
        img.w,
        img.h,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(out)
}

#[cfg(test)]
mod test {
    use super::*;

    fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> RettaF {
        RettaF {
            a: Pt { x: x0, y: y0 },
            b: Pt { x: x1, y: y1 },
        }
    }

    #[test]
    fn ritaglio_dentro_e_fuori() {
        let img = Rgba::nuova(10, 8, [1, 2, 3]);
        let c = img
            .ritaglia(Retta {
                x: -5,
                y: 2,
                w: 8,
                h: 20,
            })
            .unwrap();
        assert_eq!((c.w, c.h), (3, 6));
        assert!(img
            .ritaglia(Retta {
                x: 20,
                y: 0,
                w: 3,
                h: 3
            })
            .is_none());
    }

    #[test]
    fn da_dati_rifiuta_misure_assurde() {
        assert!(Rgba::da_dati(0, 5, vec![]).is_err());
        assert!(Rgba::da_dati(20_000, 1, vec![0; 80_000]).is_err());
        assert!(Rgba::da_dati(2, 2, vec![0; 15]).is_err());
        assert!(Rgba::da_dati(2, 2, vec![0; 16]).is_ok());
    }

    #[test]
    fn riquadro_disegna_solo_il_bordo() {
        let mut img = Rgba::nuova(40, 40, [255, 255, 255]);
        applica(
            &mut img,
            &Op::Riquadro {
                r: r(10.0, 10.0, 30.0, 30.0),
                colore: [255, 0, 0],
                spessore: 2.0,
            },
        );
        assert_eq!(img.pixel(10, 20)[..3], [255, 0, 0]);
        assert_eq!(img.pixel(20, 20)[..3], [255, 255, 255]);
        assert_eq!(img.pixel(2, 2)[..3], [255, 255, 255]);
    }

    #[test]
    fn evidenzia_lascia_leggibile_il_nero() {
        let mut img = Rgba::nuova(20, 20, [0, 0, 0]);
        applica(
            &mut img,
            &Op::Evidenzia {
                r: r(0.0, 0.0, 10.0, 10.0),
                colore: [255, 230, 0],
            },
        );
        let p = img.pixel(5, 5);
        assert!(p[0] > 60 && p[0] < 140, "{p:?}");
        assert_eq!(img.pixel(15, 15)[..3], [0, 0, 0]);
    }

    #[test]
    fn freccia_colora_asta_e_punta() {
        let mut img = Rgba::nuova(100, 40, [255, 255, 255]);
        applica(
            &mut img,
            &Op::Freccia {
                da: Pt { x: 10.0, y: 20.0 },
                a: Pt { x: 90.0, y: 20.0 },
                colore: [0, 0, 255],
                spessore: 4.0,
            },
        );
        assert_eq!(img.pixel(40, 20)[..3], [0, 0, 255]);
        assert_eq!(img.pixel(85, 20)[..3], [0, 0, 255]);
        assert_eq!(img.pixel(40, 5)[..3], [255, 255, 255]);
        // La punta è più larga dell'asta.
        assert_ne!(img.pixel(75, 25)[..3], [255, 255, 255]);
    }

    /// Pattern ad alta frequenza (come il testo): dopo "Nascondi" ogni
    /// blocco è un solo colore, quindi l'originale non è ricostruibile.
    #[test]
    fn nascondi_e_una_perdita_di_informazione() {
        let mut img = Rgba::nuova(200, 100, [255, 255, 255]);
        for y in 0..100u32 {
            for x in 0..200u32 {
                // Due immagini diverse con la stessa media nel blocco.
                let nero = (x / 2 + y) % 2 == 0;
                if nero {
                    let i = img.idx(x, y);
                    img.dati[i..i + 3].copy_from_slice(&[0, 0, 0]);
                }
            }
        }
        let op = Op::Nascondi {
            r: r(16.0, 16.0, 176.0, 80.0),
        };
        applica(&mut img, &op);
        let b = blocco_nascondi(100);
        assert_eq!(b, 16);
        // Dentro ogni blocco tutti i pixel sono identici.
        for by in (16..80).step_by(b as usize) {
            for bx in (16..176).step_by(b as usize) {
                let rif = img.pixel(bx, by);
                for y in by..(by + b).min(80) {
                    for x in bx..(bx + b).min(176) {
                        assert_eq!(img.pixel(x, y), rif);
                    }
                }
            }
        }
        // Fuori dall'area nulla cambia.
        // (5/2 + 5) è dispari: il pixel originale era bianco.
        assert_eq!(img.pixel(5, 5)[..3], [255, 255, 255]);
    }

    #[test]
    fn nascondi_regione_piccola_diventa_un_colore() {
        let mut img = Rgba::nuova(50, 50, [255, 255, 255]);
        let i = img.idx(12, 12);
        img.dati[i..i + 3].copy_from_slice(&[0, 0, 0]);
        applica(
            &mut img,
            &Op::Nascondi {
                r: r(10.0, 10.0, 15.0, 15.0),
            },
        );
        let rif = img.pixel(10, 10);
        for y in 10..15 {
            for x in 10..15 {
                assert_eq!(img.pixel(x, y), rif);
            }
        }
    }

    #[test]
    fn codifica_png_e_jpeg_si_rileggono() {
        let img = Rgba::nuova(33, 17, [10, 200, 30]);
        let png = codifica_png(&img).unwrap();
        let d = image::load_from_memory(&png).unwrap().to_rgb8();
        assert_eq!(d.dimensions(), (33, 17));
        assert_eq!(d.get_pixel(5, 5).0, [10, 200, 30]);
        let jpg = codifica_jpeg(&img, 90).unwrap();
        assert!(image::load_from_memory(&jpg).is_ok());
    }
}
