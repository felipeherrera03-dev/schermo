//! Genera i dati di prova sintetici in testdata/schermo.
fn main() -> std::process::ExitCode {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join("schermo");
    match schermo::testdata_gen::generate_all(&dir) {
        Ok(()) => {
            println!("Creati in {}", dir.display());
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Errore: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
