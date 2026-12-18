//! Finestra "Informazioni": schede arrotondate.

use super::stile::{self, Palette};
use crate::i18n::{t, tf};
use crate::settings;
use eframe::egui::{self, Context, Key, RichText, ViewportCommand};

pub fn ui(ctx: &Context) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    let imp = settings::carica();
    let pal = Palette::corrente(ctx);
    egui::TopBottomPanel::bottom("chiudi")
        .frame(
            egui::Frame::none()
                .fill(pal.panel)
                .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
        )
        .show(ctx, |ui| {
            if stile::primario(ui, &pal, &t("chiudi")).clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(pal.panel)
                .inner_margin(egui::Margin::symmetric(16.0, 16.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                stile::scheda(ui, &pal, |ui| {
                    ui.label(
                        RichText::new(t("app_nome"))
                            .heading()
                            .strong()
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new(tf(
                            "info_versione",
                            &[("versione", env!("CARGO_PKG_VERSION"))],
                        ))
                        .color(pal.dim),
                    );
                    ui.add_space(4.0);
                    ui.label(t("info_descrizione"));
                });
                stile::scheda(ui, &pal, |ui| {
                    ui.label(RichText::new(t("info_scorciatoie")).strong());
                    ui.label(format!("{}: {}", t("menu_area"), imp.area.testo()));
                    ui.label(format!("{}: {}", t("menu_intero"), imp.intero.testo()));
                });
                stile::scheda(ui, &pal, |ui| {
                    ui.label(RichText::new(t("info_privacy_titolo")).strong());
                    ui.label(t("info_privacy"));
                });
                stile::scheda(ui, &pal, |ui| {
                    ui.label(RichText::new(t("info_ocr_titolo")).strong());
                    ui.label(t("info_ocr"));
                });
            });
        });
}
