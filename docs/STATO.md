# Schermo - STATO

Ultimo aggiornamento: 2026-12-15.

## Cosa fa

Programma residente nell'area di notifica (l'unico della famiglia). Cattura area,
finestra o schermo intero con scorciatoia globale; editor con freccia, riquadro,
evidenzia, nascondi dati; copia immagine (appunti), salva (PNG/JPEG), "Salva con
nome", "Copia testo" (OCR Windows.Media.Ocr, italiano con ripiego sull'inglese).
Nessuna rete. Nessun file temporaneo con immagini.

## Architettura

- `schermo.exe` senza argomenti = processo residente (`tray.rs`): finestra
  nascosta, icona (Shell_NotifyIconW v4), `RegisterHotKey`, `GetMessageW`
  bloccante. Solo Win32 (crate `windows`); niente egui/OpenGL qui.
  Cattura GDI (`BitBlt` + `CAPTUREBLT`, DIB section) del monitor sotto il mouse,
  processo per-monitor DPI v2: pixel fisici a 100-200%.
- Le finestre vivono in un figlio `schermo.exe --ui area|intero|impostazioni|info`.
  L'immagine passa sullo **stdin** del figlio (`logica/protocollo.rs`), mai su
  disco. Alla chiusura il figlio restituisce tutta la RAM grafica.
  Selezione e editor sono la stessa finestra egui: dopo la scelta passa da
  schermo intero senza bordi a finestra normale (comandi viewport).
- Istanza singola: mutex `Local\SchermoIstanzaUnica` + named pipe con SID utente.
  Un secondo avvio apre le Impostazioni nella prima istanza.
- `logica/` senza egui/Win32: immagine e annotazioni (rasterizzatore proprio,
  stesso codice per anteprima e file), salvataggio, protocollo, scorciatoie, geometria.
- `docengine/mod.rs`: `ocr_image` (Windows.Media.Ocr, lingua it, poi en-US/en,
  poi lingue del profilo; ingrandisce ritagli piccoli, riduce oltre il limite del motore).
- `journal.rs` (JSONL, "Annulla ultimo salvataggio" dal menu), `settings.rs`
  (config.toml, scrittura atomica), `i18n.rs` (it.json/en.json, test di parità chiavi).

## Ipotesi fatte (da confermare)

- Registrazione video con ffmpeg: NON inclusa (non prevista dalla bozza né da
  AGENTS.md per Schermo in modo specifico). Nessun `components.rs`, nessun `ai.rs`.
- Scorciatoie predefinite Ctrl+Alt+S (area/finestra) e Ctrl+Alt+D (schermo intero).
- "Schermo intero" = il monitor dove si trova il mouse (non tutti i monitor insieme).
- Il menu contestuale di Esplora risorse non serve (Schermo non apre file).
- Cartella predefinita: Immagini\Schermo.
- Nessun `log.rs`: per privacy il programma non scrive log.

## Deviazioni dallo stack (motivate)

- eframe 0.28 con renderer **glow + wgpu**: si prova prima glow (leggero); se il
  contesto OpenGL non parte (PC senza GPU, Desktop remoto) si riprova con wgpu
  su DirectX 12 (adattatore WARP). Costo: exe 10,5 MB (installer 5,05 MB).
- Senza feature `accesskit` di eframe (meno dimensione): lettori di schermo non
  supportati nell'interfaccia egui. Tastiera sì.
- Aggiunti `raw-window-handle` (HWND per posizionare la selezione in pixel fisici),
  `anyhow`, `serde_json`, `toml`; dev: `ab_glyph` (testo sintetico per il test OCR).
- Niente pdfium, ureq, rust_xlsxwriter: non servono.
- `clippy::chunks_exact_to_as_chunks` permesso a livello di crate (lint nuovo).

## Sicurezza: revisione e controllo (skill codice-sicuro, revisione-codice, pentest)

Corretto/messo per costruzione:
1. **Nascondi dati**: mosaico a media di blocco (>=16 px, `h/80` su schermi grandi),
   non sfocatura gaussiana (invertibile in parte). Test: nessun pixel nero del
   testo nel PNG salvato, colori ridotti al numero di blocchi, regione diversa
   dall'originale. Le annotazioni sono "cotte" nei pixel prima di copiare/salvare.
2. **Appunti**: formati `CanIncludeInClipboardHistory`=0, `CanUploadToCloudClipboard`=0,
   `ExcludeClipboardContentFromMonitorProcessing` (opzione attiva di default).
   Resta: qualunque programma dell'utente può leggere gli appunti finché ci sono.
3. **File temporanei**: nessuno per le immagini (stdin + memoria). Le impostazioni
   e il journal usano `.tmp` + sync + rinomina.
4. **Salvataggio**: `create_new` (mai sopra file esistenti, " (2)"...), nome pulito
   (caratteri vietati, bidi, nomi riservati), percorso <= 240, cartella assoluta.
   "Salva con nome" riscrive l'estensione (png/jpg) e non sovrascrive nemmeno se
   l'utente conferma "sostituisci" nel dialogo di Windows.
5. **Journal/annulla**: toglie solo il file elencato, solo se regolare (niente
   collegamenti), solo `.png/.jpg`; test che un `.docx` nel journal non viene toccato.
6. **Named pipe**: nome con SID, `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS`,
   buffer 64 byte, solo 4 parole fisse (nessun percorso/dato), client con
   `SECURITY_IDENTIFICATION`. Se la pipe è già occupata da altri il residente avvisa.
7. **stdin del figlio**: header validato prima di allocare (lato <= 16384, <= 40 Mpx,
   <= 512 finestre); test con intestazioni ostili e dati troncati.
8. **Scorciatoie**: lettera/cifra sole rifiutate (servono Ctrl/Alt/Win); conflitto
   con altro programma segnalato in italiano. `AllowSetForegroundWindow` solo per
   il PID del figlio.
9. **Registro**: solo HKCU\...\Run, valore `Schermo` con percorso tra virgolette,
   solo se l'utente lo sceglie (Impostazioni o casella dell'installer, non spuntata);
   rimosso alla disinstallazione. Nessun'altra chiave.
10. **Variabili d'ambiente**: `SCHERMO_APPDATA` vale solo nelle build di sviluppo.
11. **Privacy**: la cattura non legge né salva titoli/contenuti delle finestre (solo
    rettangoli); l'OCR non scrive il testo su disco.

Non risolto / rischio residuo (minore): scritture concorrenti del journal da più
editor aperti insieme (append; la riscrittura oltre 200 voci potrebbe perdere una
riga); il PNG negli appunti è codificato in memoria e raddoppia temporaneamente la
RAM dell'immagine; il residente non protegge da un altro processo *dello stesso
utente* (stesso livello di fiducia).

Pentest: eseguiti solo i controlli statici (grep unwrap/expect/unsafe: nessun
`unwrap`/`expect` fuori dai test; `unsafe` solo nei moduli Win32, commentato) e i
test di unità/integrazione sui casi ostili elencati sopra. **DA PROVARE SU WINDOWS**
(non eseguiti): occupare la pipe prima di Schermo da un altro processo, messaggi da
100 MB sulla pipe, `cargo audit`/`cargo deny` (non installati/eseguiti), avvio con
DLL finte accanto all'exe.

## Risultati (macchina di sviluppo, non il PC di riferimento)

- `cargo build --release`: ok. `cargo test`: 32 unitari + 4 integrazione ok (OCR
  reale su testo Segoe UI: letto "2024" con lingua it). `cargo clippy --all-targets -- -D warnings`: pulito.
  `cargo fmt --check`: ok.
- `scripts\misura.ps1`: exe 10,49 MB; residente a riposo working set 1,2 MB (dopo
  trim; 11,6 MB subito dopo l'avvio), memoria privata 1,9 MB, CPU 0 %; finestra
  Informazioni 0,13 s (RAM 84 MB con GL), editor con cattura sintetica 0,28 s (102 MB).
  "Pronta" = la finestra esiste (MainWindowHandle), non è un tempo di primo disegno.
- `tests/perf.rs` (4K sintetico): annotazioni 113 ms, PNG 38 ms, picco 93 MB.
- Installer (ISCC trovato in `%LOCALAPPDATA%\Programs\Inno Setup 6`): compilato,
  `dist\schermo-setup.exe` 5,05 MB. **Non installato né disinstallato** durante la verifica.

## Stile (Apple/Figma, 2026-12-15)

- Palette chiaro/scuro del riferimento in `src/gui/stile.rs` (`Palette`): pannello #F5F5F7 / #1C1C1E, scheda bianca / #2C2C2E, testo #1D1D1F / #F5F5F7, un solo accento blu #0071E3 / #0A84FF. Si segue il tema di Windows; nessun gradiente, nessuna emoji.
- Pulsante principale a capsula blu (angolo 16), secondari a capsula grigia senza bordo; Segoe UI dal sistema, corpo 14,5.
- Editor: barra strumenti con controllo segmentato (Freccia/Riquadro/Evidenzia/Nascondi, usabile da tastiera con Tab + Invio/Spazio, anello di focus blu), pallini colore, Annulla/Ripeti grigi; l'immagine sta in una scheda arrotondata (14) con filo sottile.
- Impostazioni e Informazioni: contenuti in schede arrotondate; formato e lingua come controllo segmentato.
- Invariati: selezione area, scorciatoie, tray, processo residente (solo Win32, nessuna GUI a riposo), protocollo stdin.
- Verificato: build release, 32 unit + 4 integrazione, clippy -D warnings, fmt; residente a riposo 0,4 MB di working set dopo 6 s (misura unica). Schermate prodotte con harness fuori schermo (finestra a x=-3000, immagine sintetica, copia fuori dal repo), non con cattura reale.
- Non verificato: aspetto su schermi ad alta densità o con scala diversa; la tastiera sul controllo segmentato è provata solo leggendo il codice, non premendo i tasti.

## NON verificato (da provare a mano)

- Selezione con mouse (trascinamento, clic su finestra, Tab/Invio/F/Esc), passaggio
  da selezione a editor, precisione del mapping a 125/150/200 % e con monitor misti:
  il codice è scritto per usare pixel fisici, ma non l'ho provato con un utente al mouse.
- Cattura reale con scorciatoia (per regola: nessuna acquisizione dello schermo dell'utente),
  menu dell'icona, notifiche a fumetto, scorciatoia già occupata.
- Desktop remoto e PC senza GPU (percorso wgpu/WARP): non provati.
- Incolla in Word/Paint/Outlook, flag cronologia appunti, avvio automatico dal registro,
  installazione/disinstallazione, lettori di schermo.
- Il secondo avvio che apre le Impostazioni nella prima istanza: provato (compare il
  figlio `--ui impostazioni`).
- Tema scuro: segue il tema di Windows tramite eframe, non controllato a vista.

## Limiti noti

- Annotazioni solo con mouse (la tastiera copre strumenti, annulla, copia, salva, OCR, selezione finestre).
- Nessuna icona incorporata nell'exe (l'icona del tray e della finestra è disegnata da codice); i collegamenti usano l'icona predefinita.
- Nessun ritardo di cattura, nessuna cattura multi-monitor unica.
- L'OCR dipende dal pacchetto lingua di Windows (messaggio con i passi se manca).
- Massimo 3 catture aperte insieme (RAM).
