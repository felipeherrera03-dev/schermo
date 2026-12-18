# Schermo

Fai la foto di un pezzo di schermo, ci disegni sopra e la incolli nella mail. Puoi anche coprire i dati riservati e copiare il testo scritto nell'immagine.

![Schermo](docs/screenshot.png)

## Scaricare

[Scarica l'ultima versione](https://github.com/felipeherrera03-dev/schermo/releases/latest), per Windows 10 e 11. Windows può mostrare «PC protetto» perché il programma non è ancora firmato: premi **Ulteriori informazioni**, poi **Esegui comunque**.

## Come si usa

1. Apri il programma. Non compare nessuna finestra: trovi un'icona vicino all'orologio, a volte dietro la freccetta **^**.
2. Premi **Ctrl+Alt+S**. Lo schermo si scurisce: trascina il mouse sul pezzo che ti serve. **Ctrl+Alt+D** prende tutto lo schermo.
3. Disegna: **1** freccia, **2** riquadro, **3** evidenziatore, **4** nascondi dati.
4. **Ctrl+C** copia, **Ctrl+S** salva in Immagini\Schermo, **Ctrl+T** copia il testo, **Esc** chiude.

Per chiudere il programma: tasto destro sull'icona, **Esci**.

«Nascondi dati» sfoca a blocchi. Per password o dati molto delicati ritaglia via quella parte.

Guida passo passo: [docs/TUTORIAL.md](docs/TUTORIAL.md).

## English

A small offline screenshot tool for Windows that sits in the tray. Ctrl+Alt+S captures an area or window, Ctrl+Alt+D the full screen. Draw arrows and boxes, highlight, hide data, copy the text out of the image.

## Per chi sviluppa

```powershell
cargo build --release
cargo test
```

Licenza [MIT](LICENSE).
