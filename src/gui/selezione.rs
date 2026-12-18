//! Selezione su immagine congelata: trascina per un'area, clic su una
//! finestra, Tab/Maiusc+Tab per scorrere le finestre, Invio per confermare,
//! F per tutto lo schermo, Esc o clic destro per annullare.

use crate::i18n::t;
use crate::logica::immagine::{Retta, Rgba};
use crate::logica::protocollo::Sessione;
use crate::logica::selezione;
use eframe::egui::{
    self, Align2, Color32, ColorImage, Context, CursorIcon, FontId, Key, Pos2, Rect, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};

pub struct Selezione {
    immagine: Rgba,
    finestre: Vec<Retta>,
    tex: TextureHandle,
    inizio: Option<Pos2>,
    /// Finestra scelta con Tab (la posizione del mouse ha la precedenza quando si muove).
    tab: Option<usize>,
    ultimo_mouse: Option<Pos2>,
}

impl Selezione {
    pub fn nuova(ctx: &Context, s: Sessione) -> Self {
        let img = ColorImage::from_rgba_unmultiplied(
            [s.immagine.w as usize, s.immagine.h as usize],
            &s.immagine.dati,
        );
        let tex = ctx.load_texture("schermo", img, TextureOptions::LINEAR);
        Self {
            immagine: s.immagine,
            finestre: s.finestre,
            tex,
            inizio: None,
            tab: None,
            ultimo_mouse: None,
        }
    }

    pub fn ritaglia(&self, r: Retta) -> Option<Rgba> {
        self.immagine.ritaglia(r)
    }

    /// `None` = continua; `Some(None)` = annullato; `Some(Some(r))` = scelta.
    pub fn ui(&mut self, ctx: &Context) -> Option<Option<Retta>> {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return Some(None);
        }
        let (iw, ih) = (self.immagine.w, self.immagine.h);
        let mut esito = None;
        let mut candidato: Option<Retta> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let fattore = Vec2::new(iw as f32 / rect.width(), ih as f32 / rect.height());
                let a_img = |p: Pos2| -> (f32, f32) {
                    (
                        (p.x - rect.min.x) * fattore.x,
                        (p.y - rect.min.y) * fattore.y,
                    )
                };
                let da_img = |x: f32, y: f32| -> Pos2 {
                    Pos2::new(rect.min.x + x / fattore.x, rect.min.y + y / fattore.y)
                };
                let r = ui.allocate_rect(rect, Sense::click_and_drag());
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                let p = ui.painter();
                p.image(self.tex.id(), rect, uv, Color32::WHITE);
                p.rect_filled(rect, 0.0, Color32::from_black_alpha(120));

                let mouse = ui.input(|i| i.pointer.latest_pos());
                if mouse != self.ultimo_mouse {
                    self.ultimo_mouse = mouse;
                    if self.inizio.is_none() {
                        self.tab = None;
                    }
                }
                if r.drag_started_by(egui::PointerButton::Primary) {
                    self.inizio = ui.input(|i| i.pointer.press_origin());
                }
                if let (Some(i), Some(m)) = (self.inizio, mouse) {
                    candidato = selezione::area(a_img(i), a_img(m), iw, ih);
                } else if let Some(t) = self.tab {
                    candidato = self.finestre.get(t).copied();
                } else if let Some(m) = mouse {
                    candidato = selezione::finestra_sotto(&self.finestre, a_img(m))
                        .and_then(|i| self.finestre.get(i).copied());
                }

                if r.drag_stopped() {
                    let fine = self.inizio.take();
                    if let (Some(i), Some(m)) = (fine, mouse) {
                        if let Some(a) = selezione::area(a_img(i), a_img(m), iw, ih) {
                            esito = Some(Some(a));
                        }
                    }
                } else if r.clicked() {
                    if let Some(c) = candidato {
                        esito = Some(Some(c));
                    }
                }
                if r.secondary_clicked() {
                    esito = Some(None);
                }

                if let Some(c) = candidato {
                    let sr = Rect::from_min_max(
                        da_img(c.x as f32, c.y as f32),
                        da_img((c.x + c.w) as f32, (c.y + c.h) as f32),
                    );
                    // Parte scelta senza velo.
                    p.with_clip_rect(sr)
                        .image(self.tex.id(), rect, uv, Color32::WHITE);
                    p.rect_stroke(
                        sr,
                        0.0,
                        Stroke::new(2.0_f32, super::stile::Palette::corrente(ctx).accent),
                    );
                    let etichetta = format!("{} × {}", c.w, c.h);
                    let pos = Pos2::new(sr.min.x, (sr.min.y - 8.0).max(rect.min.y + 22.0));
                    etichetta_su_fondo(p, pos, &etichetta);
                }
                etichetta_su_fondo_centro(
                    p,
                    Pos2::new(rect.center().x, rect.min.y + 40.0),
                    &t("selezione_aiuto"),
                );
            });

        // Tastiera.
        let (tab, indietro, invio, intero) = ctx.input(|i| {
            (
                i.key_pressed(Key::Tab),
                i.modifiers.shift,
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::F),
            )
        });
        if tab {
            self.tab = selezione::ciclo(self.tab, self.finestre.len(), indietro);
        }
        if intero {
            esito = Some(Some(Retta {
                x: 0,
                y: 0,
                w: iw as i32,
                h: ih as i32,
            }));
        } else if invio {
            if let Some(c) = candidato {
                esito = Some(Some(c));
            }
        }
        esito
    }
}

fn etichetta_su_fondo(p: &egui::Painter, pos: Pos2, testo: &str) {
    let g = p.layout_no_wrap(
        testo.to_string(),
        FontId::proportional(13.0),
        Color32::WHITE,
    );
    let r = Rect::from_min_size(
        Pos2::new(pos.x, pos.y - g.size().y - 8.0),
        g.size() + Vec2::new(12.0, 8.0),
    );
    p.rect_filled(r, 4.0, Color32::from_black_alpha(220));
    p.galley(r.min + Vec2::new(6.0, 4.0), g, Color32::WHITE);
}

fn etichetta_su_fondo_centro(p: &egui::Painter, centro: Pos2, testo: &str) {
    let g = p.layout_no_wrap(
        testo.to_string(),
        FontId::proportional(14.0),
        Color32::WHITE,
    );
    let r = Align2::CENTER_CENTER.anchor_size(centro, g.size() + Vec2::new(24.0, 14.0));
    p.rect_filled(r, 6.0, Color32::from_black_alpha(220));
    p.galley(r.min + Vec2::new(12.0, 7.0), g, Color32::WHITE);
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::logica::protocollo::Modo;
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput};

    fn trascina(b: PointerButton) -> Vec<Option<Retta>> {
        let ctx = Context::default();
        let (mut sel, mut esiti) = (None, Vec::new());
        let (da, a) = (Pos2::new(50.0, 60.0), Pos2::new(250.0, 160.0));
        let tasto = |pos, pressed| Event::PointerButton {
            pos,
            button: b,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for e in [
            None,
            Some(Event::PointerMoved(da)),
            Some(tasto(da, true)),
            Some(Event::PointerMoved(Pos2::new(120.0, 100.0))),
            Some(Event::PointerMoved(a)),
            Some(tasto(a, false)),
        ] {
            let ri = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 540.0))),
                events: e.into_iter().collect(),
                ..Default::default()
            };
            let _ = ctx.run(ri, |c| {
                let s = sel.get_or_insert_with(|| {
                    Selezione::nuova(
                        c,
                        Sessione {
                            modo: Modo::Area,
                            origine: (0, 0),
                            immagine: Rgba::nuova(960, 540, [0, 0, 0]),
                            finestre: Vec::new(),
                        },
                    )
                });
                esiti.extend(s.ui(c));
            });
        }
        esiti
    }

    #[test]
    fn l_area_parte_dove_si_preme_e_solo_col_tasto_sinistro() {
        let r = Retta {
            x: 50,
            y: 60,
            w: 200,
            h: 100,
        };
        assert_eq!(trascina(PointerButton::Primary), vec![Some(r)]);
        assert!(trascina(PointerButton::Secondary).is_empty());
    }
}
