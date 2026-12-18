//! Icona del programma, disegnata da codice (monocromatica, colore proprio
//! di Schermo): quattro angoli di ritaglio attorno a un punto.

/// Colore proprio di Schermo (verde petrolio).
pub const COLORE: [u8; 3] = [0x0E, 0x7C, 0x86];

/// RGBA `lato` x `lato`, sfondo trasparente.
pub fn rgba(lato: u32) -> Vec<u8> {
    let n = lato as i32;
    let mut v = vec![0u8; (lato * lato * 4) as usize];
    let sp = (n / 8).max(1); // spessore
    let marg = (n / 8).max(1);
    let braccio = (n * 3 / 8).max(2);
    let mut metti = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < n && y < n {
            let i = ((y * n + x) * 4) as usize;
            v[i..i + 4].copy_from_slice(&[COLORE[0], COLORE[1], COLORE[2], 255]);
        }
    };
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x.min(n - 1 - x), y.min(n - 1 - y));
            // Angoli: banda di spessore `sp` a `marg` dal bordo, lunga `braccio`.
            let lungo_x = dx >= marg && dx < marg + braccio && dy >= marg && dy < marg + sp;
            let lungo_y = dy >= marg && dy < marg + braccio && dx >= marg && dx < marg + sp;
            let c = n / 2;
            let punto = (x - c).abs() < (n / 10).max(1) + (n / 20)
                && (y - c).abs() < (n / 10).max(1) + (n / 20);
            if lungo_x || lungo_y || punto {
                metti(x, y);
            }
        }
    }
    v
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn disegna_qualcosa_a_tutte_le_misure() {
        for lato in [16, 20, 24, 32, 48, 64] {
            let v = rgba(lato);
            assert_eq!(v.len(), (lato * lato * 4) as usize);
            let pieni = v.chunks_exact(4).filter(|p| p[3] == 255).count();
            assert!(pieni > 0 && pieni < (lato * lato) as usize / 2, "{lato}");
        }
    }
}
