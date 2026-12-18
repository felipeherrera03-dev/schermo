//! Misure (escluse dalla suite normale):
//!   cargo test --release --test perf -- --ignored --nocapture

use schermo::logica::immagine::*;
use schermo::testdata_gen::schermata;
use std::time::Instant;

#[test]
#[ignore = "solo misure"]
fn perf_annotazioni_e_codifica_4k() {
    let base = schermata(3840, 2160);
    let t = Instant::now();
    let ops = [
        Op::Nascondi {
            r: RettaF {
                a: Pt {
                    x: 400.0,
                    y: 1500.0,
                },
                b: Pt {
                    x: 1800.0,
                    y: 1700.0,
                },
            },
        },
        Op::Evidenzia {
            r: RettaF {
                a: Pt { x: 400.0, y: 400.0 },
                b: Pt {
                    x: 2000.0,
                    y: 500.0,
                },
            },
            colore: [250, 204, 21],
        },
        Op::Freccia {
            da: Pt { x: 100.0, y: 100.0 },
            a: Pt {
                x: 2000.0,
                y: 1200.0,
            },
            colore: [220, 38, 38],
            spessore: 7.0,
        },
    ];
    let fin = componi(&base, &ops);
    let t_ann = t.elapsed();
    let t = Instant::now();
    let png = codifica_png(&fin).unwrap();
    let t_png = t.elapsed();
    #[cfg(windows)]
    let ram = schermo::sistema::picco_ram_mb();
    #[cfg(not(windows))]
    let ram = 0.0;
    println!(
        "PERF 4K: annotazioni {:.0} ms, PNG {:.0} ms ({} KB), RAM di picco {:.0} MB (limiti: operazioni > 300 ms mostrano avanzamento; RAM <= 300 MB)",
        t_ann.as_secs_f64() * 1000.0,
        t_png.as_secs_f64() * 1000.0,
        png.len() / 1024,
        ram
    );
    assert!(ram < 300.0);
}
