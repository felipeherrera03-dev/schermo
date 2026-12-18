//! Editor: annotazioni semplici, copia, salvataggio, OCR del ritaglio.
//! Il lavoro lento (codifica, appunti, OCR) gira in un thread: l'interfaccia
//! resta libera e l'operazione si può annullare.

use super::stile::{self, Palette};
use crate::i18n::{t, tf};
use crate::logica::immagine::{
    applica, codifica_jpeg, codifica_png, componi, punta_freccia, Op, Pt, RettaF, Rgba,
};
use crate::logica::salvataggio::{nome_base, salva_con_nome, salva_nuovo};
use crate::settings::{self, Impostazioni};
use crate::{appunti, docengine, journal, sistema};
use eframe::egui::{
    self, Color32, ColorImage, Context, Event, Key, Modifiers, Pos2, Rect, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2, ViewportCommand, WindowLevel,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Strumento {
    Freccia,
    Riquadro,
    Evidenzia,
    Nascondi,
}

const COLORI: [([u8; 3], &str); 5] = [
    ([220, 38, 38], "colore_rosso"),
    ([250, 204, 21], "colore_giallo"),
    ([22, 163, 74], "colore_verde"),
    ([37, 99, 235], "colore_blu"),
    ([24, 24, 27], "colore_nero"),
];

enum Risultato {
    Salvato(PathBuf),
    Copiata,
    Testo { caratteri: usize, ripiego: bool },
    NessunTesto,
    Annullato,
    Errore(String),
}

struct Lavoro {
    rx: Receiver<Risultato>,
    annulla: Arc<AtomicBool>,
    etichetta: String,
}

enum Messaggio {
    Nessuno,
    Info(String),
    Errore(String),
}

pub struct Editor {
    base: Rgba,
    vista: Rgba,
    ops: Vec<Op>,
    rifatti: Vec<Op>,
    tex: TextureHandle,
    strumento: Strumento,
    colore: usize,
    trascina: Option<(Pt, Pt)>,
    messaggio: Messaggio,
    lavoro: Option<Lavoro>,
    /// Ci sono modifiche non ancora salvate né copiate.
    sporco: bool,
    chiusura_confermata: bool,
    imp: Impostazioni,
}

fn texture_options() -> TextureOptions {
    TextureOptions::LINEAR
}

impl Editor {
    pub fn nuovo(ctx: &Context, immagine: Rgba, imp: Impostazioni) -> Self {
        let img = ColorImage::from_rgba_unmultiplied(
            [immagine.w as usize, immagine.h as usize],
            &immagine.dati,
        );
        let tex = ctx.load_texture("cattura", img, texture_options());
        Self {
            vista: immagine.clone(),
            base: immagine,
            ops: Vec::new(),
            rifatti: Vec::new(),
            tex,
            strumento: Strumento::Freccia,
            colore: 0,
            trascina: None,
            messaggio: Messaggio::Nessuno,
            lavoro: None,
            sporco: false,
            chiusura_confermata: false,
            imp,
        }
    }

    /// Dalla selezione a schermo intero alla finestra dell'editor.
    pub fn prepara_finestra(&self, ctx: &Context, monitor: (i32, i32, i32, i32)) {
        let ppp = ctx.pixels_per_point();
        let (mx, my, mw, mh) = monitor;
        let larg = (self.vista.w as f32 / ppp + 48.0)
            .max(720.0)
            .min(mw as f32 / ppp * 0.92);
        let alt = (self.vista.h as f32 / ppp + 150.0)
            .max(520.0)
            .min(mh as f32 / ppp * 0.92);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::Title(t("editor_titolo")));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(560.0, 420.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(larg, alt)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
            (mx as f32 + (mw as f32 - larg * ppp) / 2.0) / ppp,
            (my as f32 + (mh as f32 - alt * ppp) / 2.0) / ppp,
        )));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn occupato(&self) -> bool {
        self.lavoro.is_some()
    }

    fn spessore(&self) -> f32 {
        (self.vista.h as f32 / 300.0).clamp(3.0, 10.0)
    }

    fn ricostruisci(&mut self) {
        self.vista = componi(&self.base, &self.ops);
        let img = ColorImage::from_rgba_unmultiplied(
            [self.vista.w as usize, self.vista.h as usize],
            &self.vista.dati,
        );
        self.tex.set(img, texture_options());
    }

    fn aggiungi(&mut self, op: Op) {
        if let Some(s) = applica(&mut self.vista, &op) {
            let img = ColorImage::from_rgba_unmultiplied(
                [(s.2 - s.0) as usize, (s.3 - s.1) as usize],
                &self.vista.porzione(s),
            );
            self.tex
                .set_partial([s.0 as usize, s.1 as usize], img, texture_options());
            self.ops.push(op);
            self.rifatti.clear();
            self.sporco = true;
        }
    }

    fn annulla_op(&mut self) {
        if let Some(op) = self.ops.pop() {
            self.rifatti.push(op);
            self.sporco = true;
            self.ricostruisci();
        }
    }

    /// Rifà l'ultima operazione annullata, conservando le altre da rifare.
    fn ripeti_op(&mut self) {
        if let Some(op) = self.rifatti.pop() {
            let resto = std::mem::take(&mut self.rifatti);
            self.aggiungi(op);
            self.rifatti = resto;
        }
    }

    fn cambia_strumento(&mut self, s: Strumento) {
        let giallo = 1;
        if s == Strumento::Evidenzia && self.colore == 0 {
            self.colore = giallo;
        } else if s != Strumento::Evidenzia && self.colore == giallo {
            self.colore = 0;
        }
        self.strumento = s;
    }

    fn avvia<F>(&mut self, ctx: &Context, etichetta: String, f: F)
    where
        F: FnOnce(&AtomicBool) -> Risultato + Send + 'static,
    {
        let (tx, rx) = channel();
        let annulla = Arc::new(AtomicBool::new(false));
        let a2 = annulla.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let r = f(&a2);
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.messaggio = Messaggio::Nessuno;
        self.lavoro = Some(Lavoro {
            rx,
            annulla,
            etichetta,
        });
    }

    fn copia(&mut self, ctx: &Context) {
        let img = self.vista.clone();
        let riservato = self.imp.escludi_cronologia;
        self.avvia(ctx, t("in_corso_copia"), move |annulla| {
            if annulla.load(Ordering::SeqCst) {
                return Risultato::Annullato;
            }
            match appunti::copia_immagine(&img, riservato) {
                Ok(()) => Risultato::Copiata,
                Err(e) => Risultato::Errore(e),
            }
        });
    }

    fn salva(&mut self, ctx: &Context) {
        let img = self.vista.clone();
        let imp = self.imp.clone();
        self.avvia(ctx, t("in_corso_salva"), move |annulla| {
            let jpg = imp.formato == "jpg";
            let dati = if jpg {
                codifica_jpeg(&img, imp.qualita_jpeg)
            } else {
                codifica_png(&img)
            };
            let dati = match dati {
                Ok(d) => d,
                Err(e) => return Risultato::Errore(e.to_string()),
            };
            if annulla.load(Ordering::SeqCst) {
                return Risultato::Annullato;
            }
            let dir = settings::cartella_catture(&imp, sistema::cartella_immagini());
            match salva_nuovo(
                &dir,
                &nome_base(&sistema::ora_locale()),
                if jpg { "jpg" } else { "png" },
                &dati,
            ) {
                Ok(p) => {
                    let _ = journal::registra("salvataggio", &p);
                    Risultato::Salvato(p)
                }
                Err(e) => Risultato::Errore(e.to_string()),
            }
        });
    }

    fn salva_con_nome(&mut self, ctx: &Context) {
        let dir = settings::cartella_catture(&self.imp, sistema::cartella_immagini());
        let mut dlg = rfd::FileDialog::new()
            .set_title(t("salva_con_nome"))
            .set_file_name(nome_base(&sistema::ora_locale()))
            .add_filter("PNG", &["png"])
            .add_filter("JPEG", &["jpg", "jpeg"]);
        if dir.is_dir() {
            dlg = dlg.set_directory(&dir);
        }
        let Some(scelto) = dlg.save_file() else {
            return;
        };
        let (a, b) = (self.vista.clone(), self.vista.clone());
        let q = self.imp.qualita_jpeg;
        self.avvia(ctx, t("in_corso_salva"), move |_| {
            match salva_con_nome(&scelto, || codifica_png(&a), || codifica_jpeg(&b, q)) {
                Ok(p) => {
                    let _ = journal::registra("salvataggio", &p);
                    Risultato::Salvato(p)
                }
                Err(e) => Risultato::Errore(e.to_string()),
            }
        });
    }

    fn copia_testo(&mut self, ctx: &Context) {
        let img = self.vista.clone();
        let riservato = self.imp.escludi_cronologia;
        self.avvia(
            ctx,
            t("in_corso_ocr"),
            move |annulla| match docengine::ocr_image(&img) {
                Ok(r) => {
                    if annulla.load(Ordering::SeqCst) {
                        return Risultato::Annullato;
                    }
                    let testo = r.testo.trim().to_string();
                    if testo.is_empty() {
                        return Risultato::NessunTesto;
                    }
                    match appunti::copia_testo(&testo, riservato) {
                        Ok(()) => Risultato::Testo {
                            caratteri: testo.chars().count(),
                            ripiego: r.ripiego,
                        },
                        Err(e) => Risultato::Errore(e),
                    }
                }
                Err(e) => Risultato::Errore(e),
            },
        );
    }

    fn raccogli(&mut self) {
        let Some(l) = &self.lavoro else { return };
        let r = match l.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Risultato::Errore(t("err_interno")),
        };
        self.lavoro = None;
        self.messaggio = match r {
            Risultato::Salvato(p) => {
                self.sporco = false;
                Messaggio::Info(tf("salvato_in", &[("percorso", &p.display().to_string())]))
            }
            Risultato::Copiata => {
                self.sporco = false;
                Messaggio::Info(t("copiata"))
            }
            Risultato::Testo { caratteri, ripiego } => {
                let mut s = tf("testo_copiato", &[("n", &caratteri.to_string())]);
                if ripiego {
                    s.push(' ');
                    s.push_str(&t("ocr_ripiego"));
                }
                Messaggio::Info(s)
            }
            Risultato::NessunTesto => Messaggio::Errore(t("ocr_vuoto")),
            Risultato::Annullato => Messaggio::Info(t("annullata")),
            Risultato::Errore(e) => Messaggio::Errore(e),
        };
    }

    fn scorciatoie(&mut self, ctx: &Context) {
        let (copia, salva, ocr, annulla, ripeti, n) = ctx.input_mut(|i| {
            // Ctrl+C arriva come evento Copy, non come tasto.
            let copia_evento = i.events.iter().any(|e| matches!(e, Event::Copy));
            let c = i.consume_key(Modifiers::COMMAND, Key::C) || copia_evento;
            let s = i.consume_key(Modifiers::COMMAND, Key::S);
            let o = i.consume_key(Modifiers::COMMAND, Key::T);
            let r = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y);
            let z = !r && i.consume_key(Modifiers::COMMAND, Key::Z);
            let n = [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
                .iter()
                .position(|k| i.consume_key(Modifiers::NONE, *k));
            (c, s, o, z, r, n)
        });
        if let Some(n) = n {
            self.cambia_strumento(
                [
                    Strumento::Freccia,
                    Strumento::Riquadro,
                    Strumento::Evidenzia,
                    Strumento::Nascondi,
                ][n],
            );
        }
        if self.occupato() {
            return;
        }
        if annulla {
            self.annulla_op();
        }
        if ripeti {
            self.ripeti_op();
        }
        if copia {
            self.copia(ctx);
        } else if salva {
            self.salva(ctx);
        } else if ocr {
            self.copia_testo(ctx);
        }
    }

    fn chiusura(&mut self, ctx: &Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.trascina.is_none() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.sporco && !self.chiusura_confermata
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            let r = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(t("app_nome"))
                .set_description(t("chiudi_senza_salvare"))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if r == rfd::MessageDialogResult::Yes {
                self.chiusura_confermata = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    pub fn ui(&mut self, ctx: &Context) {
        self.raccogli();
        if self.occupato() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.scorciatoie(ctx);
        self.chiusura(ctx);
        let pal = Palette::corrente(ctx);

        egui::TopBottomPanel::top("strumenti")
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| self.barra_strumenti(ui, &pal));

        egui::TopBottomPanel::bottom("azioni")
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| self.barra_azioni(ui, ctx, &pal));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 4.0)),
            )
            .show(ctx, |ui| self.tela(ui, &pal));
    }

    fn barra_strumenti(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal_wrapped(|ui| {
            let voci = [
                (Strumento::Freccia, "strumento_freccia"),
                (Strumento::Riquadro, "strumento_riquadro"),
                (Strumento::Evidenzia, "strumento_evidenzia"),
                (Strumento::Nascondi, "strumento_nascondi"),
            ];
            let nomi: Vec<String> = voci.iter().map(|(_, k)| t(k)).collect();
            let attuale = voci
                .iter()
                .position(|(s, _)| *s == self.strumento)
                .unwrap_or(0);
            if let Some(i) = stile::segmentato(ui, pal, &nomi, attuale) {
                self.cambia_strumento(voci[i].0);
            }
            ui.add_space(6.0);
            ui.add_enabled_ui(self.strumento != Strumento::Nascondi, |ui| {
                for (i, (rgb, nome)) in COLORI.iter().enumerate() {
                    let (rect, r) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    ui.painter().circle_filled(rect.center(), 9.0, col);
                    ui.painter()
                        .circle_stroke(rect.center(), 9.0, Stroke::new(1.0_f32, pal.dim));
                    if self.colore == i || r.has_focus() {
                        ui.painter().circle_stroke(
                            rect.center(),
                            12.0,
                            Stroke::new(2.0_f32, pal.accent),
                        );
                    }
                    let r = r.on_hover_text(t(nome));
                    if r.clicked() {
                        self.colore = i;
                    }
                }
            });
            ui.add_space(6.0);
            let libero = !self.occupato();
            if stile::secondario_se(ui, !self.ops.is_empty() && libero, &t("annulla_op")).clicked()
            {
                self.annulla_op();
            }
            if stile::secondario_se(ui, !self.rifatti.is_empty() && libero, &t("ripeti_op"))
                .clicked()
            {
                self.ripeti_op();
            }
        });
    }

    fn barra_azioni(&mut self, ui: &mut egui::Ui, ctx: &Context, pal: &Palette) {
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.occupato(), |ui| {
                if stile::primario(ui, pal, &t("copia_immagine")).clicked() {
                    self.copia(ctx);
                }
                if stile::secondario(ui, &t("salva")).clicked() {
                    self.salva(ctx);
                }
                if stile::secondario(ui, &t("salva_con_nome")).clicked() {
                    self.salva_con_nome(ctx);
                }
                if stile::secondario(ui, &t("copia_testo")).clicked() {
                    self.copia_testo(ctx);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(l) = &self.lavoro {
                ui.add(egui::Spinner::new().size(16.0).color(pal.accent));
                ui.label(&l.etichetta);
                if stile::secondario(ui, &t("annulla")).clicked() {
                    l.annulla.store(true, Ordering::SeqCst);
                }
            } else {
                match &self.messaggio {
                    Messaggio::Nessuno => {
                        ui.label(
                            egui::RichText::new(t("editor_suggerimento"))
                                .size(12.5)
                                .color(pal.dim),
                        );
                    }
                    Messaggio::Info(s) => {
                        ui.label(egui::RichText::new(s).size(12.5).color(pal.text));
                    }
                    Messaggio::Errore(s) => {
                        ui.label(egui::RichText::new(s).size(12.5).color(pal.errore));
                    }
                }
            }
        });
    }

    fn tela(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let ppp = ui.ctx().pixels_per_point();
        let scheda = ui.available_rect_before_wrap();
        ui.painter().rect_filled(scheda, 14.0, pal.card);
        ui.painter()
            .rect_stroke(scheda, 14.0, Stroke::new(1.0_f32, pal.hair));
        let area = scheda.shrink(14.0);
        let (iw, ih) = (self.vista.w as f32, self.vista.h as f32);
        // Mai oltre 1:1 (niente ingrandimenti sfocati), ma si riduce per entrare.
        let scala = ((area.width() * ppp) / iw)
            .min((area.height() * ppp) / ih)
            .clamp(0.05, 1.0);
        let dim = Vec2::new(iw * scala / ppp, ih * scala / ppp);
        let rect = Rect::from_center_size(area.center(), dim);
        let r = ui.interact(rect, ui.id().with("tela"), Sense::click_and_drag());
        ui.painter().image(
            self.tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        ui.painter()
            .rect_stroke(rect, 0.0, Stroke::new(1.0_f32, pal.hair));

        let a_img = |p: Pos2| -> Pt {
            Pt {
                x: ((p.x - rect.min.x) / rect.width() * iw).clamp(0.0, iw),
                y: ((p.y - rect.min.y) / rect.height() * ih).clamp(0.0, ih),
            }
        };
        let da_img = |p: Pt| -> Pos2 {
            Pos2::new(
                rect.min.x + p.x / iw * rect.width(),
                rect.min.y + p.y / ih * rect.height(),
            )
        };
        if !self.occupato() {
            if r.drag_started_by(egui::PointerButton::Primary) {
                if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                    let q = a_img(p);
                    self.trascina = Some((q, q));
                }
            }
            if r.dragged() {
                if let (Some(p), Some((a, _))) = (r.interact_pointer_pos(), self.trascina) {
                    self.trascina = Some((a, a_img(p)));
                }
            }
        }
        let col = COLORI[self.colore.min(COLORI.len() - 1)].0;
        let spessore = self.spessore();
        let sp_schermo = spessore * rect.width() / iw;
        if let Some((a, b)) = self.trascina {
            let ca = Color32::from_rgb(col[0], col[1], col[2]);
            let (pa, pb) = (da_img(a), da_img(b));
            let p = ui.painter().with_clip_rect(rect);
            match self.strumento {
                Strumento::Freccia => {
                    p.line_segment([pa, pb], Stroke::new(sp_schermo, ca));
                }
                Strumento::Riquadro => {
                    p.rect_stroke(Rect::from_two_pos(pa, pb), 0.0, Stroke::new(sp_schermo, ca));
                }
                Strumento::Evidenzia => {
                    p.rect_filled(
                        Rect::from_two_pos(pa, pb),
                        0.0,
                        Color32::from_rgba_unmultiplied(col[0], col[1], col[2], 100),
                    );
                }
                Strumento::Nascondi => {
                    p.rect_filled(
                        Rect::from_two_pos(pa, pb),
                        0.0,
                        Color32::from_black_alpha(150),
                    );
                    p.rect_stroke(
                        Rect::from_two_pos(pa, pb),
                        0.0,
                        Stroke::new(1.5_f32, Color32::WHITE),
                    );
                }
            }
        }
        if r.drag_stopped() {
            if let Some((a, b)) = self.trascina.take() {
                let area = RettaF { a, b };
                let (dx, dy) = ((b.x - a.x).abs(), (b.y - a.y).abs());
                let op = match self.strumento {
                    Strumento::Freccia if dx.hypot(dy) >= punta_freccia(spessore).min(8.0) => {
                        Some(Op::Freccia {
                            da: a,
                            a: b,
                            colore: col,
                            spessore,
                        })
                    }
                    Strumento::Riquadro if dx >= 4.0 && dy >= 4.0 => Some(Op::Riquadro {
                        r: area,
                        colore: col,
                        spessore,
                    }),
                    Strumento::Evidenzia if dx >= 4.0 && dy >= 4.0 => Some(Op::Evidenzia {
                        r: area,
                        colore: col,
                    }),
                    Strumento::Nascondi if dx >= 4.0 && dy >= 4.0 => Some(Op::Nascondi { r: area }),
                    _ => None,
                };
                if let Some(op) = op {
                    self.aggiungi(op);
                }
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use eframe::egui::{RawInput, Shape};

    /// Un percorso lungo nel messaggio va a capo, non esce dalla finestra.
    #[test]
    fn messaggio_lungo_resta_nella_finestra() {
        let ctx = Context::default();
        let schermo = Rect::from_min_size(Pos2::ZERO, Vec2::new(560.0, 420.0));
        let mut ed = None;
        let lungo = "Salvata in ".to_string() + &"cartella molto lunga ".repeat(12);
        let mut forme = Vec::new();
        for _ in 0..3 {
            let ri = RawInput {
                screen_rect: Some(schermo),
                ..Default::default()
            };
            let o = ctx.run(ri, |c| {
                let ed = ed.get_or_insert_with(|| {
                    Editor::nuovo(c, Rgba::nuova(64, 64, [0, 0, 0]), Impostazioni::default())
                });
                ed.messaggio = Messaggio::Info(lungo.clone());
                ed.ui(c);
            });
            forme = o.shapes;
        }
        let testo = forme
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == lungo => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()))
                }
                _ => None,
            })
            .expect("messaggio disegnato");
        assert!(schermo.contains_rect(testo), "{testo:?}");
    }
}
