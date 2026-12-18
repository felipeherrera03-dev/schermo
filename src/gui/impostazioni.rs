//! Finestra "Impostazioni".

use super::stile::{self, Palette};
use crate::i18n::t;
use crate::logica::scorciatoia::{tasti, Scorciatoia};
use crate::registro;
use crate::settings::{self, Impostazioni};
use eframe::egui::{self, Context, Key, RichText, ViewportCommand};

pub struct Finestra {
    imp: Impostazioni,
    avvio: bool,
    errore: Option<String>,
    tasti: Vec<String>,
}

impl Finestra {
    pub fn nuova() -> Self {
        Self {
            imp: settings::carica(),
            avvio: registro::avvio_automatico_attivo(),
            errore: None,
            tasti: tasti(),
        }
    }

    fn salva(&mut self) -> Result<(), String> {
        for sc in [&self.imp.area, &self.imp.intero] {
            sc.valida().map_err(|e| t(&format!("err_{e}")))?;
        }
        if self.imp.area == self.imp.intero {
            return Err(t("err_scorciatoie_uguali"));
        }
        let c = self.imp.cartella.trim().to_string();
        if !c.is_empty() && !std::path::Path::new(&c).is_absolute() {
            return Err(t("err_cartella_non_valida"));
        }
        self.imp.cartella = c;
        settings::salva(&self.imp).map_err(|_| t("err_impostazioni"))?;
        registro::imposta_avvio_automatico(self.avvio).map_err(|_| t("err_avvio_auto"))?;
        Ok(())
    }

    pub fn ui(&mut self, ctx: &Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let pal = Palette::corrente(ctx);
        egui::TopBottomPanel::bottom("pulsanti")
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| {
                if let Some(e) = &self.errore {
                    ui.label(RichText::new(e).color(pal.errore));
                }
                ui.horizontal(|ui| {
                    if stile::primario(ui, &pal, &t("salva")).clicked() {
                        match self.salva() {
                            Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                            Err(e) => self.errore = Some(e),
                        }
                    }
                    if stile::secondario(ui, &t("annulla")).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 16.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.campi(ui, &pal));
            });
    }

    fn campi(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        stile::scheda(ui, pal, |ui| {
            ui.label(RichText::new(t("imp_cartella")).strong());
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.imp.cartella)
                        .hint_text(t("imp_cartella_predefinita"))
                        .desired_width((ui.available_width() - 120.0).max(120.0)),
                );
                if stile::secondario(ui, &t("sfoglia")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        self.imp.cartella = p.display().to_string();
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new(t("imp_formato")).strong());
            let sel = usize::from(self.imp.formato == "jpg");
            if let Some(i) =
                stile::segmentato(ui, pal, &["PNG".to_string(), "JPEG".to_string()], sel)
            {
                self.imp.formato = if i == 1 { "jpg" } else { "png" }.to_string();
            }
            ui.add_enabled(
                self.imp.formato == "jpg",
                egui::Slider::new(&mut self.imp.qualita_jpeg, 50..=100).text(t("imp_qualita")),
            );
        });
        stile::scheda(ui, pal, |ui| {
            let elenco = self.tasti.clone();
            riga_scorciatoia(ui, &t("menu_area"), &mut self.imp.area, &elenco, pal);
            ui.add_space(4.0);
            riga_scorciatoia(ui, &t("menu_intero"), &mut self.imp.intero, &elenco, pal);
        });
        stile::scheda(ui, pal, |ui| {
            ui.checkbox(&mut self.imp.escludi_cronologia, t("imp_cronologia"));
            ui.checkbox(&mut self.avvio, t("imp_avvio"));
        });
        stile::scheda(ui, pal, |ui| {
            ui.label(RichText::new(t("imp_lingua")).strong());
            let sel = usize::from(self.imp.lingua == "en");
            if let Some(i) = stile::segmentato(
                ui,
                pal,
                &["Italiano".to_string(), "English".to_string()],
                sel,
            ) {
                self.imp.lingua = if i == 1 { "en" } else { "it" }.to_string();
            }
            ui.label(
                RichText::new(t("imp_lingua_nota"))
                    .size(12.5)
                    .color(pal.dim),
            );
        });
    }
}

fn riga_scorciatoia(
    ui: &mut egui::Ui,
    nome: &str,
    sc: &mut Scorciatoia,
    elenco: &[String],
    pal: &Palette,
) {
    ui.label(RichText::new(nome).strong());
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut sc.ctrl, "Ctrl");
        ui.checkbox(&mut sc.alt, "Alt");
        ui.checkbox(&mut sc.maiusc, "Maiusc");
        ui.checkbox(&mut sc.win, "Win");
        egui::ComboBox::from_id_source(nome)
            .selected_text(&sc.tasto)
            .width(80.0)
            .show_ui(ui, |ui| {
                for k in elenco {
                    ui.selectable_value(&mut sc.tasto, k.clone(), k);
                }
            });
        ui.label(RichText::new(format!("= {}", sc.testo())).color(pal.dim));
    });
}
