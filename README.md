# Schermo

**English** · [Italiano](#italiano)

A small screenshot tool for Windows that lives in the tray. Capture an area, a window or the full screen, then draw arrows and boxes, highlight text, **hide sensitive data**, copy, save, or copy the text out of the image. No network, no temporary files.

![Schermo editor](docs/screenshot.png)

If Windows shows "Windows protected your PC", it is because the program is not signed yet: choose **More info** and then **Run anyway**, only if you downloaded it from this repository.

## How to use

- **Ctrl+Alt+S**: capture an area or a window. Drag for an area, click a window, Tab cycles windows, Enter confirms, F is full screen, Esc cancels.
- **Ctrl+Alt+D**: capture the full screen (the one where the mouse is).
- In the editor, keys **1–4** pick the tool (arrow, box, highlight, hide data), **Ctrl+C** copies the image, **Ctrl+S** saves it to `Pictures\Schermo` (never over an existing file), **Ctrl+T** copies the text found in the image (Windows OCR), **Esc** closes.
- Right-click the tray icon for the menu: open the folder, undo last save, settings, quit. Undo does not delete a file you edited after saving.

**Hide data** replaces the pixels with large blocks. The original pixels are gone from the file and from the clipboard, but a block mosaic over small text can sometimes be guessed. Do not rely on it alone for real secrets: crop them out of the picture instead.

## Build

Windows 10/11 and Rust stable.

```powershell
cargo build --release
cargo test
```

To keep your user name out of the binary, build with `$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"`.

Design notes and limits: [docs/STATO.md](docs/STATO.md). License: MIT.

---

## Italiano

Un piccolo programma per gli screenshot, che resta nell'area di notifica. Catturi un'area, una finestra o lo schermo intero, poi disegni frecce e riquadri, evidenzi, **nascondi i dati riservati**, copi, salvi o copi il testo dell'immagine. Nessuna rete, nessun file temporaneo.

**Come si usa:** **Ctrl+Alt+S** cattura un'area o una finestra, **Ctrl+Alt+D** lo schermo intero. Nell'editor i tasti 1-4 scelgono lo strumento, Ctrl+C copia, Ctrl+S salva in Immagini\Schermo, Ctrl+T copia il testo.

**Nascondi dati** sostituisce i pixel con blocchi grandi. Per dati davvero segreti non basta: ritaglia via quella parte dell'immagine.

Se Windows mostra «PC protetto da Windows», è perché il programma non è ancora firmato: scegli **Ulteriori informazioni** e poi **Esegui comunque**, solo se l'hai scaricato da questo repository.
