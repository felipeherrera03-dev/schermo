//! Interfaccia egui. Vive solo nel processo figlio `schermo --ui <modo>`:
//! alla chiusura della finestra tutta la memoria grafica torna a Windows.

mod editor;
mod impostazioni;
mod info;
mod selezione;
mod stile;

use crate::i18n::t;
use crate::logica::protocollo::{self, Modo as ModoCattura, Sessione};
use crate::settings;
use eframe::egui;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Area,
    Intero,
    Impostazioni,
    Info,
}

impl Modo {
    pub fn da_testo(t: &str) -> Option<Modo> {
        match t {
            "area" => Some(Modo::Area),
            "intero" => Some(Modo::Intero),
            "impostazioni" => Some(Modo::Impostazioni),
            "info" => Some(Modo::Info),
            _ => None,
        }
    }
}

/// Messaggio di errore nativo (il figlio non ha console).
pub fn errore_nativo(testo: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(t("app_nome"))
        .set_description(testo)
        .show();
}

enum Fase {
    Selezione(Box<selezione::Selezione>),
    Modifica(Box<editor::Editor>),
    Impostazioni(Box<impostazioni::Finestra>),
    Info,
    Vuota,
}

struct App {
    fase: Fase,
    /// Origine e misura (pixel fisici) del monitor catturato.
    monitor: (i32, i32, i32, i32),
    cornice: u32,
    tema_scuro: Option<bool>,
}

impl App {
    fn nuova(cc: &eframe::CreationContext<'_>, modo: Modo, sessione: Option<Sessione>) -> Self {
        stile::carica_font(&cc.egui_ctx);
        let imp = settings::carica();
        let mut monitor = (0, 0, 0, 0);
        let fase = match (modo, sessione) {
            (Modo::Area, Some(s)) => {
                monitor = (
                    s.origine.0,
                    s.origine.1,
                    s.immagine.w as i32,
                    s.immagine.h as i32,
                );
                Fase::Selezione(Box::new(selezione::Selezione::nuova(&cc.egui_ctx, s)))
            }
            (Modo::Intero, Some(s)) => {
                monitor = (
                    s.origine.0,
                    s.origine.1,
                    s.immagine.w as i32,
                    s.immagine.h as i32,
                );
                Fase::Modifica(Box::new(editor::Editor::nuovo(
                    &cc.egui_ctx,
                    s.immagine,
                    imp,
                )))
            }
            (Modo::Impostazioni, _) => {
                Fase::Impostazioni(Box::new(impostazioni::Finestra::nuova()))
            }
            (Modo::Info, _) => Fase::Info,
            _ => Fase::Vuota,
        };
        Self {
            fase,
            monitor,
            cornice: 0,
            tema_scuro: None,
        }
    }
}

fn hwnd_di(frame: &eframe::Frame) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.cornice = self.cornice.saturating_add(1);
        let scuro = ctx.style().visuals.dark_mode;
        if self.tema_scuro != Some(scuro) {
            stile::applica(ctx);
            self.tema_scuro = Some(scuro);
        }
        match &mut self.fase {
            Fase::Selezione(s) => {
                // La selezione deve coprire esattamente il monitor, in pixel
                // fisici: lo si impone con Win32 nei primi fotogrammi (winit
                // può ancora aggiustare la scalatura).
                if self.cornice <= 4 {
                    if let Some(h) = hwnd_di(frame) {
                        let (x, y, w, hh) = self.monitor;
                        crate::sistema::posiziona(h, x, y, w, hh, true);
                        crate::sistema::in_primo_piano(h);
                    }
                    ctx.request_repaint();
                }
                if let Some(r) = s.ui(ctx) {
                    let preso = std::mem::replace(&mut self.fase, Fase::Vuota);
                    if let (Fase::Selezione(sel), Some(r)) = (preso, r) {
                        match sel.ritaglia(r) {
                            Some(img) => {
                                let ed = editor::Editor::nuovo(ctx, img, settings::carica());
                                ed.prepara_finestra(ctx, self.monitor);
                                self.fase = Fase::Modifica(Box::new(ed));
                            }
                            None => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                        }
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            Fase::Modifica(e) => e.ui(ctx),
            Fase::Impostazioni(f) => f.ui(ctx),
            Fase::Info => info::ui(ctx),
            Fase::Vuota => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
}

fn opzioni(modo: Modo, wgpu: bool) -> eframe::NativeOptions {
    let icona = egui::IconData {
        rgba: crate::logica::icona::rgba(64),
        width: 64,
        height: 64,
    };
    let mut vp = egui::ViewportBuilder::default()
        .with_title(t("app_nome"))
        .with_icon(Arc::new(icona));
    vp = match modo {
        Modo::Area => vp
            .with_decorations(false)
            .with_always_on_top()
            .with_position([0.0, 0.0])
            .with_inner_size([400.0, 300.0]),
        Modo::Intero => vp
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([560.0, 420.0]),
        Modo::Impostazioni => vp
            .with_title(t("impostazioni_titolo"))
            .with_inner_size([560.0, 640.0])
            .with_min_inner_size([480.0, 480.0]),
        Modo::Info => vp
            .with_title(t("info_titolo"))
            .with_inner_size([480.0, 520.0])
            .with_min_inner_size([420.0, 420.0]),
    };
    let mut o = eframe::NativeOptions {
        viewport: vp,
        renderer: if wgpu {
            eframe::Renderer::Wgpu
        } else {
            eframe::Renderer::Glow
        },
        centered: modo != Modo::Area,
        ..Default::default()
    };
    if wgpu {
        // Riserva per PC senza GPU o Desktop remoto: DirectX 12 con
        // l'adattatore software (WARP) se non c'è altro.
        o.wgpu_options.supported_backends = eframe::wgpu::Backends::DX12;
        o.wgpu_options.power_preference = eframe::wgpu::PowerPreference::LowPower;
    }
    o
}

pub fn esegui(modo: Modo) -> ExitCode {
    let sessione = match modo {
        Modo::Area | Modo::Intero => match protocollo::leggi(&mut std::io::stdin().lock()) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("schermo: sessione non letta: {e}");
                errore_nativo(&t("err_sessione"));
                return ExitCode::from(1);
            }
        },
        _ => None,
    };
    if let Some(s) = &sessione {
        debug_assert!(s.modo == ModoCattura::Area || s.modo == ModoCattura::Intero);
    }
    let condivisa = Arc::new(Mutex::new(sessione));
    let mut ultimo = String::new();
    for wgpu in [false, true] {
        let c = condivisa.clone();
        let r = eframe::run_native(
            &t("app_nome"),
            opzioni(modo, wgpu),
            Box::new(move |cc| {
                let s = c.lock().ok().and_then(|mut g| g.take());
                Ok(Box::new(App::nuova(cc, modo, s)))
            }),
        );
        match r {
            Ok(()) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("schermo: avvio interfaccia fallito: {e}");
                ultimo = e.to_string();
            }
        }
    }
    errore_nativo(&format!("{} ({ultimo})", t("err_grafica")));
    ExitCode::from(1)
}
