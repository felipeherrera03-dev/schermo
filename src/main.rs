//! Schermo: senza argomenti resta nell'area di notifica; `--ui <modo>` è il
//! processo interfaccia lanciato dal residente (selezione, editor,
//! impostazioni, informazioni).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use schermo::{gui, i18n, settings, single_instance, sistema, tray};
    use std::process::ExitCode;

    sistema::imposta_dpi();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => match single_instance::acquisisci() {
            single_instance::Istanza::Primaria(g) => ExitCode::from(tray::esegui(g) as u8),
            single_instance::Istanza::Secondaria => {
                // Già in esecuzione: si apre la finestra delle impostazioni
                // così l'utente vede che il programma è attivo.
                single_instance::invia("impostazioni");
                ExitCode::SUCCESS
            }
        },
        [a, modo] if a == "--ui" => {
            i18n::init(&settings::carica().lingua);
            match gui::Modo::da_testo(modo) {
                Some(m) => gui::esegui(m),
                None => ExitCode::from(2),
            }
        }
        _ => ExitCode::from(2),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Schermo funziona solo su Windows.");
}
