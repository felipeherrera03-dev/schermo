//! Aspetto in stile Apple/Figma: pannelli grigio chiarissimo, schede bianche
//! arrotondate, pulsanti a capsula, un solo accento blu, Segoe UI dal sistema.
//! Stessa struttura in chiaro e in scuro; nessun gradiente.

use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Response, Rounding,
    Stroke, TextStyle, Ui, Vec2,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub scuro: bool,
    pub panel: Color32,
    pub card: Color32,
    pub btn: Color32,
    pub btn_hover: Color32,
    pub btn_active: Color32,
    pub hair: Color32,
    pub dim: Color32,
    pub text: Color32,
    pub accent: Color32,
    /// Blu del pulsante principale (con testo bianco).
    pub accent_btn: Color32,
    pub errore: Color32,
}

impl Palette {
    pub fn new(scuro: bool) -> Self {
        let c = |r: u8, g: u8, b: u8| Color32::from_rgb(r, g, b);
        if scuro {
            Self {
                scuro,
                panel: c(0x1c, 0x1c, 0x1e),
                card: c(0x2c, 0x2c, 0x2e),
                btn: c(0x3a, 0x3a, 0x3c),
                btn_hover: c(0x48, 0x48, 0x4a),
                btn_active: c(0x54, 0x54, 0x56),
                hair: c(0x3a, 0x3a, 0x3c),
                dim: c(0x98, 0x98, 0x9d),
                text: c(0xf5, 0xf5, 0xf7),
                accent: c(0x0a, 0x84, 0xff),
                accent_btn: c(0x00, 0x71, 0xe3),
                errore: c(0xff, 0x8a, 0x84),
            }
        } else {
            Self {
                scuro,
                panel: c(0xf5, 0xf5, 0xf7),
                card: c(0xff, 0xff, 0xff),
                btn: c(0xe8, 0xe8, 0xed),
                btn_hover: c(0xdd, 0xdd, 0xe3),
                btn_active: c(0xd2, 0xd2, 0xd9),
                hair: c(0xe3, 0xe3, 0xe8),
                dim: c(0x6e, 0x6e, 0x73),
                text: c(0x1d, 0x1d, 0x1f),
                accent: c(0x00, 0x71, 0xe3),
                accent_btn: c(0x00, 0x71, 0xe3),
                errore: c(0xc4, 0x1d, 0x2a),
            }
        }
    }

    pub fn corrente(ctx: &Context) -> Self {
        Self::new(ctx.style().visuals.dark_mode)
    }
}

pub fn carica_font(ctx: &Context) {
    let radice = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let Ok(dati) = std::fs::read(
        std::path::Path::new(&radice)
            .join("Fonts")
            .join("segoeui.ttf"),
    ) else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("segoeui".into(), FontData::from_owned(dati));
    if let Some(f) = fonts.families.get_mut(&FontFamily::Proportional) {
        f.insert(0, "segoeui".into());
    }
    ctx.set_fonts(fonts);
}

pub fn applica(ctx: &Context) {
    let pal = Palette::corrente(ctx);
    ctx.style_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = pal.panel;
        v.window_fill = pal.card;
        v.extreme_bg_color = pal.card;
        v.faint_bg_color = pal.panel;
        v.window_stroke = Stroke::new(1.0_f32, pal.hair);
        v.selection.bg_fill = pal.accent_btn;
        v.selection.stroke = Stroke::new(1.5_f32, pal.accent);
        v.hyperlink_color = pal.accent;
        let r = Rounding::same(9.0);
        // Pulsanti secondari: grigi, senza bordo.
        for (w, fill) in [
            (&mut v.widgets.inactive, pal.btn),
            (&mut v.widgets.hovered, pal.btn_hover),
            (&mut v.widgets.active, pal.btn_active),
            (&mut v.widgets.open, pal.btn_active),
        ] {
            w.rounding = r;
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.0_f32, pal.text);
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.rounding = r;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.hair);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
        v.window_rounding = Rounding::same(14.0);
        v.menu_rounding = Rounding::same(10.0);
        let ombra = eframe::epaint::Shadow {
            offset: Vec2::new(0.0, 8.0),
            blur: 24.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if pal.scuro { 110 } else { 38 }),
        };
        v.window_shadow = ombra;
        v.popup_shadow = ombra;
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.animation_time = 0.1;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.5));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(22.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
    });
}

/// Pulsante dell'azione principale: capsula blu, testo bianco.
pub fn primario(ui: &mut Ui, pal: &Palette, testo: &str) -> Response {
    ui.add(
        egui::Button::new(egui::RichText::new(testo).color(Color32::WHITE).strong())
            .fill(pal.accent_btn)
            .stroke(Stroke::NONE)
            .rounding(16.0)
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

/// Pulsante secondario: capsula grigia.
pub fn secondario(ui: &mut Ui, testo: &str) -> Response {
    secondario_se(ui, true, testo)
}

/// Come `secondario` ma attivabile/disattivabile.
pub fn secondario_se(ui: &mut Ui, attivo: bool, testo: &str) -> Response {
    ui.add_enabled(
        attivo,
        egui::Button::new(testo)
            .rounding(16.0)
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

/// Scheda bianca arrotondata con filo sottile.
pub fn scheda<R>(ui: &mut Ui, pal: &Palette, contenuto: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.hair))
        .rounding(14.0)
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contenuto(ui)
        })
        .inner
}

/// Controllo segmentato a capsula (come in macOS): una sola voce attiva.
/// Si usa anche da tastiera (Tab, poi Invio o Spazio).
pub fn segmentato(ui: &mut Ui, pal: &Palette, voci: &[String], scelta: usize) -> Option<usize> {
    let mut esito = None;
    egui::Frame::none()
        .fill(pal.btn)
        .rounding(12.0)
        .inner_margin(2.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                for (i, etichetta) in voci.iter().enumerate() {
                    let g = ui.painter().layout_no_wrap(
                        etichetta.clone(),
                        FontId::proportional(14.0),
                        pal.text,
                    );
                    let (rect, r) = ui.allocate_exact_size(
                        g.size() + Vec2::new(26.0, 10.0),
                        egui::Sense::click(),
                    );
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            i == scelta,
                            etichetta,
                        )
                    });
                    if i == scelta {
                        ui.painter().rect_filled(rect, 10.0, pal.card);
                    } else if r.hovered() {
                        ui.painter()
                            .rect_filled(rect, 10.0, pal.card.gamma_multiply(0.5));
                    }
                    if r.has_focus() {
                        ui.painter()
                            .rect_stroke(rect, 10.0, Stroke::new(2.0_f32, pal.accent));
                    }
                    ui.painter()
                        .galley(rect.center() - g.size() / 2.0, g, pal.text);
                    if r.clicked() {
                        esito = Some(i);
                    }
                }
            });
        });
    esito
}
