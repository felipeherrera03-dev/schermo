//! Riconoscimento del testo (OCR) con Windows.Media.Ocr: nessun download,
//! nessuna rete, nessun modello incluso. Il testo riconosciuto non viene
//! mai scritto su disco né nei log.

use crate::logica::immagine::Rgba;
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

pub struct RisultatoOcr {
    pub testo: String,
    /// Lingua usata (tag BCP-47).
    pub lingua: String,
    /// Vero se manca l'italiano e si è usata un'altra lingua.
    pub ripiego: bool,
}

fn motore() -> Result<(OcrEngine, String, bool), String> {
    for tag in ["it", "en-US", "en"] {
        let ok = Language::CreateLanguage(&HSTRING::from(tag))
            .ok()
            .filter(|l| OcrEngine::IsLanguageSupported(l).unwrap_or(false))
            .and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok());
        if let Some(e) = ok {
            return Ok((e, tag.to_string(), tag != "it"));
        }
    }
    if let Ok(e) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Ok((e, "profilo".to_string(), true));
    }
    Err(crate::i18n::t("err_ocr_lingue"))
}

/// Prepara i pixel BGRA: ingrandisce i ritagli piccoli (il testo da 12 px
/// si legge meglio a 2x) e riduce quelli oltre il limite del motore.
fn prepara(img: &Rgba, max_lato: u32) -> (u32, u32, Vec<u8>) {
    let (mut w, mut h) = (img.w, img.h);
    let scala = if w.max(h) > max_lato {
        Some(max_lato as f32 / w.max(h) as f32)
    } else if w.max(h) * 2 <= max_lato && (w as u64 * h as u64) <= 1_500_000 {
        Some(2.0)
    } else {
        None
    };
    let mut dati = img.dati.clone();
    if let Some(s) = scala {
        let (nw, nh) = (
            ((w as f32 * s) as u32).max(1),
            ((h as f32 * s) as u32).max(1),
        );
        if let Some(buf) = image::RgbaImage::from_raw(w, h, std::mem::take(&mut dati)) {
            let r = image::imageops::resize(&buf, nw, nh, image::imageops::FilterType::CatmullRom);
            dati = r.into_raw();
            w = nw;
            h = nh;
        }
    }
    for p in dati.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    (w, h, dati)
}

fn esegui(img: &Rgba) -> windows::core::Result<RisultatoOcr> {
    // Già inizializzato con altro modello di thread: va bene lo stesso.
    // SAFETY: nessun puntatore.
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let (engine, lingua, ripiego) =
        motore().map_err(|e| windows::core::Error::new(windows::core::HRESULT(-1), e))?;
    let max = OcrEngine::MaxImageDimension()?;
    let (w, h, bgra) = prepara(img, max);
    let scrittore = DataWriter::new()?;
    scrittore.WriteBytes(&bgra)?;
    let buffer = scrittore.DetachBuffer()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
    )?;
    let ris = engine.RecognizeAsync(&bmp)?.get()?;
    let mut righe = Vec::new();
    for riga in ris.Lines()? {
        righe.push(riga.Text()?.to_string());
    }
    Ok(RisultatoOcr {
        testo: righe.join("\n"),
        lingua,
        ripiego,
    })
}

/// OCR dell'immagine. Da chiamare in un thread di lavoro (può durare
/// qualche centinaio di millisecondi).
pub fn ocr_image(img: &Rgba) -> Result<RisultatoOcr, String> {
    esegui(img).map_err(|e| {
        let m = e.message();
        if m.contains("lingu") || m.contains("language") || e.code().0 == -1 {
            crate::i18n::t("err_ocr_lingue")
        } else {
            crate::i18n::t("err_ocr")
        }
    })
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn prepara_ingrandisce_piccoli_e_riduce_enormi() {
        let piccola = Rgba::nuova(100, 40, [0, 0, 0]);
        let (w, h, d) = prepara(&piccola, 2600);
        assert_eq!((w, h), (200, 80));
        assert_eq!(d.len(), 200 * 80 * 4);
        let grande = Rgba::nuova(4000, 100, [0, 0, 0]);
        let (w, _, _) = prepara(&grande, 2600);
        assert_eq!(w, 2600);
        // Ordine canali BGRA.
        let mut c = Rgba::nuova(2000, 1000, [0, 0, 0]);
        c.dati[0..3].copy_from_slice(&[1, 2, 3]);
        let (_, _, d) = prepara(&c, 2600);
        assert_eq!(&d[0..3], &[3, 2, 1]);
    }
}
