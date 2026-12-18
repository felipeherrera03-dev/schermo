//! Geometria della selezione sull'immagine congelata.

use super::immagine::Retta;

/// Lato minimo (pixel) per considerare valida un'area trascinata.
pub const MINIMO: i32 = 4;

/// Rettangolo tra due punti, portato dentro l'immagine; `None` se troppo piccolo.
pub fn area(a: (f32, f32), b: (f32, f32), larg: u32, alt: u32) -> Option<Retta> {
    let x0 = a.0.min(b.0).floor().clamp(0.0, larg as f32) as i32;
    let y0 = a.1.min(b.1).floor().clamp(0.0, alt as f32) as i32;
    let x1 = a.0.max(b.0).ceil().clamp(0.0, larg as f32) as i32;
    let y1 = a.1.max(b.1).ceil().clamp(0.0, alt as f32) as i32;
    if x1 - x0 < MINIMO || y1 - y0 < MINIMO {
        return None;
    }
    Some(Retta {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    })
}

/// Indice della finestra più in alto che contiene il punto (le finestre sono
/// già ordinate dalla più in alto).
pub fn finestra_sotto(finestre: &[Retta], p: (f32, f32)) -> Option<usize> {
    finestre.iter().position(|f| {
        p.0 >= f.x as f32
            && p.0 < (f.x + f.w) as f32
            && p.1 >= f.y as f32
            && p.1 < (f.y + f.h) as f32
    })
}

/// Prossima finestra con Tab (o precedente con Maiusc+Tab).
pub fn ciclo(attuale: Option<usize>, n: usize, indietro: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    Some(match (attuale, indietro) {
        (None, false) => 0,
        (None, true) => n - 1,
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
    })
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn area_normalizza_e_limita() {
        let r = area((50.0, 40.0), (10.2, 5.7), 100, 100).unwrap();
        assert_eq!(
            r,
            Retta {
                x: 10,
                y: 5,
                w: 40,
                h: 35
            }
        );
        let r = area((-20.0, -20.0), (500.0, 80.0), 100, 100).unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (0, 0, 100, 80));
        assert!(area((10.0, 10.0), (12.0, 50.0), 100, 100).is_none());
    }

    #[test]
    fn finestra_sopra_vince() {
        let f = [
            Retta {
                x: 10,
                y: 10,
                w: 20,
                h: 20,
            },
            Retta {
                x: 0,
                y: 0,
                w: 100,
                h: 100,
            },
        ];
        assert_eq!(finestra_sotto(&f, (15.0, 15.0)), Some(0));
        assert_eq!(finestra_sotto(&f, (50.0, 50.0)), Some(1));
        assert_eq!(finestra_sotto(&f, (150.0, 50.0)), None);
    }

    #[test]
    fn tab_gira_in_tondo() {
        assert_eq!(ciclo(None, 3, false), Some(0));
        assert_eq!(ciclo(Some(2), 3, false), Some(0));
        assert_eq!(ciclo(Some(0), 3, true), Some(2));
        assert_eq!(ciclo(None, 0, false), None);
    }
}
