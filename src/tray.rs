//! Processo residente: icona nell'area di notifica, scorciatoie globali,
//! cattura. Solo Win32 nativo: niente egui, niente OpenGL qui. Le finestre
//! (selezione, editor, impostazioni) vivono in un processo figlio
//! (`schermo --ui ...`) che a chiusura restituisce tutta la sua memoria.
//! A riposo il thread è bloccato in GetMessageW: 0% CPU.

use crate::logica::icona;
use crate::logica::protocollo::{self, Modo, Sessione};
use crate::settings::Impostazioni;
use crate::{capture, i18n, journal, settings, single_instance, sistema};
use std::cell::RefCell;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
    KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetMenuDefaultItem, SetTimer, TrackPopupMenu, TranslateMessage, HICON,
    ICONINFO, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, SM_CXSMICON, TPM_BOTTOMALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_NULL, WM_TIMER,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

const WM_TRAY: u32 = WM_APP + 1;
const WM_PIPE: u32 = WM_APP + 2;
const WM_FIGLIO_FINITO: u32 = WM_APP + 3;
const NIN_SELECT: u32 = 0x400;
const NIN_KEYSELECT: u32 = 0x401;
const TIMER_CATTURA: usize = 1;
const MOD_NOREPEAT: u32 = 0x4000;

const ID_AREA: usize = 101;
const ID_INTERO: usize = 102;
const ID_CARTELLA: usize = 103;
const ID_ANNULLA: usize = 104;
const ID_IMPOSTAZIONI: usize = 105;
const ID_INFO: usize = 106;
const ID_ESCI: usize = 107;

/// Finestre di cattura aperte insieme: ognuna costa RAM (immagine + interfaccia).
const FIGLI_MAX: usize = 3;

static FIGLI_CATTURA: AtomicUsize = AtomicUsize::new(0);
static IMPOSTAZIONI_APERTE: AtomicBool = AtomicBool::new(false);
static INFO_APERTE: AtomicBool = AtomicBool::new(false);

struct Stato {
    hwnd: isize,
    imp: Impostazioni,
    icona: isize,
    msg_taskbar: u32,
    pendente: Option<Modo>,
}

thread_local! {
    static STATO: RefCell<Option<Stato>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn copia_wide<const N: usize>(dest: &mut [u16; N], s: &str) {
    for (d, c) in dest.iter_mut().zip(s.encode_utf16().take(N - 1)) {
        *d = c;
    }
}

fn crea_icona() -> HICON {
    // SAFETY: bitmap create e liberate qui; CreateIconIndirect copia i dati.
    unsafe {
        let lato = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
        let mut bgra = icona::rgba(lato);
        for p in bgra.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        let colore = CreateBitmap(
            lato as i32,
            lato as i32,
            1,
            32,
            Some(bgra.as_ptr() as *const _),
        );
        let maschera = CreateBitmap(lato as i32, lato as i32, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: maschera,
            hbmColor: colore,
        };
        let h = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(colore);
        let _ = DeleteObject(maschera);
        h
    }
}

fn dati_icona(hwnd: isize, icona: isize, tip: &str) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: HWND(hwnd as *mut _),
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: WM_TRAY,
        hIcon: HICON(icona as *mut _),
        ..Default::default()
    };
    copia_wide(&mut nid.szTip, tip);
    nid
}

fn aggiungi_icona(hwnd: isize, icona: isize, tip: &str) {
    let mut nid = dati_icona(hwnd, icona, tip);
    nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    // SAFETY: nid inizializzata sopra.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
    }
}

fn tip(imp: &Impostazioni) -> String {
    i18n::tf("tray_tip", &[("tasto", &imp.area.testo())])
}

fn notifica(titolo: &str, testo: &str) {
    let Some((hwnd, icona)) = STATO.with(|s| s.borrow().as_ref().map(|s| (s.hwnd, s.icona))) else {
        return;
    };
    let mut nid = dati_icona(hwnd, icona, "");
    nid.uFlags = NIF_INFO;
    copia_wide(&mut nid.szInfoTitle, titolo);
    copia_wide(&mut nid.szInfo, testo);
    nid.dwInfoFlags = NIIF_INFO;
    // SAFETY: nid inizializzata sopra.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn errore(testo: &str) {
    notifica(&i18n::t("app_nome"), testo);
}

/// Registra le scorciatoie; avvisa se una è già occupata da un altro programma.
fn registra_scorciatoie(hwnd: isize, imp: &Impostazioni) {
    let h = HWND(hwnd as *mut _);
    for (id, sc) in [(1, &imp.area), (2, &imp.intero)] {
        // SAFETY: registrazione legata alla nostra finestra.
        unsafe {
            let _ = UnregisterHotKey(h, id);
            let Some(vk) = sc.vk() else { continue };
            if RegisterHotKey(
                h,
                id,
                HOT_KEY_MODIFIERS(sc.modificatori() | MOD_NOREPEAT),
                vk,
            )
            .is_err()
            {
                errore(&i18n::tf("err_scorciatoia", &[("tasto", &sc.testo())]));
            }
        }
    }
}

fn avvia_figlio(
    args: &[&str],
    sessione: Option<Sessione>,
    contatore: Option<&'static AtomicUsize>,
    flag: Option<&'static AtomicBool>,
) {
    let hwnd = STATO
        .with(|s| s.borrow().as_ref().map(|s| s.hwnd))
        .unwrap_or(0);
    let Ok(exe) = std::env::current_exe() else {
        errore(&i18n::t("err_avvio_figlio"));
        return;
    };
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(if sessione.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut figlio = match cmd.spawn() {
        Ok(f) => f,
        Err(_) => {
            errore(&i18n::t("err_avvio_figlio"));
            return;
        }
    };
    // SAFETY: consente solo al figlio appena creato di prendere il primo piano.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(figlio.id());
    }
    if let Some(c) = contatore {
        c.fetch_add(1, Ordering::SeqCst);
    }
    if let Some(f) = flag {
        f.store(true, Ordering::SeqCst);
    }
    std::thread::spawn(move || {
        if let (Some(s), Some(mut si)) = (sessione, figlio.stdin.take()) {
            let _ = protocollo::scrivi(&mut si, &s);
            drop(si);
            drop(s);
            sistema::riduci_memoria();
        }
        let _ = figlio.wait();
        if let Some(c) = contatore {
            c.fetch_sub(1, Ordering::SeqCst);
        }
        if let Some(f) = flag {
            f.store(false, Ordering::SeqCst);
        }
        // SAFETY: PostMessage è sicura da qualunque thread; se la finestra
        // non c'è più fallisce senza effetti.
        unsafe {
            let _ = PostMessageW(HWND(hwnd as *mut _), WM_FIGLIO_FINITO, WPARAM(0), LPARAM(0));
        }
    });
}

fn cattura(modo: Modo) {
    if FIGLI_CATTURA.load(Ordering::SeqCst) >= FIGLI_MAX {
        errore(&i18n::t("err_troppe_finestre"));
        return;
    }
    let Some(m) = sistema::monitor_sotto_cursore() else {
        errore(&i18n::t("err_cattura"));
        return;
    };
    match capture::cattura(&m) {
        Ok(immagine) => {
            let finestre = if modo == Modo::Area {
                capture::finestre_visibili(&m)
            } else {
                Vec::new()
            };
            let s = Sessione {
                modo,
                origine: (m.x, m.y),
                immagine,
                finestre,
            };
            let arg = if modo == Modo::Area { "area" } else { "intero" };
            avvia_figlio(&["--ui", arg], Some(s), Some(&FIGLI_CATTURA), None);
        }
        Err(_) => errore(&i18n::t("err_cattura")),
    }
}

/// Cattura dopo una breve pausa: il menu o il suggerimento dell'icona
/// devono sparire dallo schermo prima di fotografarlo.
fn cattura_ritardata(modo: Modo) {
    let Some(hwnd) = STATO.with(|s| {
        s.borrow_mut().as_mut().map(|s| {
            s.pendente = Some(modo);
            s.hwnd
        })
    }) else {
        return;
    };
    // SAFETY: timer legato alla nostra finestra.
    unsafe {
        SetTimer(HWND(hwnd as *mut _), TIMER_CATTURA, 250, None);
    }
}

fn apri_impostazioni() {
    if !IMPOSTAZIONI_APERTE.load(Ordering::SeqCst) {
        avvia_figlio(
            &["--ui", "impostazioni"],
            None,
            None,
            Some(&IMPOSTAZIONI_APERTE),
        );
    }
}

fn apri_info() {
    if !INFO_APERTE.load(Ordering::SeqCst) {
        avvia_figlio(&["--ui", "info"], None, None, Some(&INFO_APERTE));
    }
}

fn apri_cartella() {
    let imp = STATO
        .with(|s| s.borrow().as_ref().map(|s| s.imp.clone()))
        .unwrap_or_default();
    let dir = settings::cartella_catture(&imp, sistema::cartella_immagini());
    let _ = std::fs::create_dir_all(&dir);
    sistema::apri_cartella(&dir);
}

fn annulla_ultimo() {
    match journal::annulla_ultimo() {
        Ok(Some(_)) => notifica(&i18n::t("app_nome"), &i18n::t("annullato_ok")),
        Ok(None) => notifica(&i18n::t("app_nome"), &i18n::t("annullato_niente")),
        Err(e) => errore(&e.to_string()),
    }
}

fn mostra_menu(hwnd: HWND, x: i32, y: i32) {
    let imp = STATO
        .with(|s| s.borrow().as_ref().map(|s| s.imp.clone()))
        .unwrap_or_default();
    // SAFETY: il menu è creato, usato e distrutto qui; le stringhe vivono
    // fino a fine funzione (AppendMenuW le copia).
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let voce = |id: usize, testo: String, grigio: bool| {
            let t = wide(&testo);
            let _ = AppendMenuW(
                menu,
                if grigio {
                    MF_STRING | MF_GRAYED
                } else {
                    MF_STRING
                },
                id,
                PCWSTR(t.as_ptr()),
            );
        };
        voce(
            ID_AREA,
            format!("{}\t{}", i18n::t("menu_area"), imp.area.testo()),
            false,
        );
        voce(
            ID_INTERO,
            format!("{}\t{}", i18n::t("menu_intero"), imp.intero.testo()),
            false,
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        voce(ID_CARTELLA, i18n::t("menu_cartella"), false);
        voce(
            ID_ANNULLA,
            i18n::t("menu_annulla"),
            !journal::c_e_qualcosa_da_annullare(),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        voce(ID_IMPOSTAZIONI, i18n::t("menu_impostazioni"), false);
        voce(ID_INFO, i18n::t("menu_info"), false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        voce(ID_ESCI, i18n::t("menu_esci"), false);
        let _ = SetMenuDefaultItem(menu, ID_AREA as u32, 0);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, x, y, 0, hwnd, None);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

fn dopo_figlio(hwnd: isize) {
    // Impostazioni cambiate nel figlio: si rileggono e si ricollegano le scorciatoie.
    let nuove = settings::carica();
    let icona = STATO.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        let cambiate = st.imp != nuove;
        st.imp = nuove.clone();
        cambiate.then_some(st.icona)
    });
    if let Some(icona) = icona {
        registra_scorciatoie(hwnd, &nuove);
        let mut nid = dati_icona(hwnd, icona, &tip(&nuove));
        nid.uFlags = NIF_TIP | NIF_SHOWTIP;
        // SAFETY: nid inizializzata sopra.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
    sistema::riduci_memoria();
}

unsafe extern "system" fn finestra_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            match wp.0 {
                1 => cattura(Modo::Area),
                2 => cattura(Modo::Intero),
                _ => {}
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let evento = (lp.0 as u32) & 0xFFFF;
            match evento {
                NIN_SELECT | NIN_KEYSELECT => cattura_ritardata(Modo::Area),
                WM_CONTEXTMENU => {
                    let x = (wp.0 & 0xFFFF) as i16 as i32;
                    let y = ((wp.0 >> 16) & 0xFFFF) as i16 as i32;
                    let (mut x, mut y) = (x, y);
                    if x == 0 && y == 0 {
                        let mut p = Default::default();
                        let _ = GetCursorPos(&mut p);
                        (x, y) = (p.x, p.y);
                    }
                    mostra_menu(hwnd, x, y);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wp.0 & 0xFFFF {
                ID_AREA => cattura_ritardata(Modo::Area),
                ID_INTERO => cattura_ritardata(Modo::Intero),
                ID_CARTELLA => apri_cartella(),
                ID_ANNULLA => annulla_ultimo(),
                ID_IMPOSTAZIONI => apri_impostazioni(),
                ID_INFO => apri_info(),
                ID_ESCI => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_CATTURA => {
            let _ = KillTimer(hwnd, TIMER_CATTURA);
            let modo = STATO.with(|s| s.borrow_mut().as_mut().and_then(|s| s.pendente.take()));
            if let Some(m) = modo {
                cattura(m);
            }
            LRESULT(0)
        }
        WM_PIPE => {
            match single_instance::COMANDI.get(wp.0).copied() {
                Some("area") => cattura_ritardata(Modo::Area),
                Some("intero") => cattura_ritardata(Modo::Intero),
                Some("impostazioni") => apri_impostazioni(),
                Some("info") => apri_info(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_FIGLIO_FINITO => {
            dopo_figlio(hwnd.0 as isize);
            LRESULT(0)
        }
        WM_DESTROY => {
            let dati = STATO.with(|s| s.borrow().as_ref().map(|s| (s.icona, s.imp.clone())));
            if let Some((icona, imp)) = dati {
                let nid = dati_icona(hwnd.0 as isize, icona, &tip(&imp));
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                let _ = UnregisterHotKey(hwnd, 1);
                let _ = UnregisterHotKey(hwnd, 2);
                let _ = DestroyIcon(HICON(icona as *mut _));
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        m => {
            // Explorer riavviato: l'icona va rimessa.
            let (tb, dati) = STATO.with(|s| {
                let b = s.borrow();
                match b.as_ref() {
                    Some(s) => (s.msg_taskbar, Some((s.icona, tip(&s.imp)))),
                    None => (0, None),
                }
            });
            if tb != 0 && m == tb {
                if let Some((icona, t)) = dati {
                    aggiungi_icona(hwnd.0 as isize, icona, &t);
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}

/// Ciclo del processo residente. Restituisce il codice di uscita.
pub fn esegui(mut guardia: single_instance::Guardia) -> i32 {
    let imp = settings::carica();
    i18n::init(&imp.lingua);
    // SAFETY: registrazione classe e creazione finestra nascosta (mai
    // mostrata) per ricevere messaggi dell'icona e delle scorciatoie.
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return 1;
        };
        let classe = w!("SchermoResidente");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(finestra_proc),
            hInstance: hinst.into(),
            lpszClassName: classe,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return 1;
        }
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            classe,
            w!("Schermo"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinst,
            None,
        ) else {
            return 1;
        };
        let icona = crea_icona();
        let msg_taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
        STATO.with(|s| {
            *s.borrow_mut() = Some(Stato {
                hwnd: hwnd.0 as isize,
                imp: imp.clone(),
                icona: icona.0 as isize,
                msg_taskbar,
                pendente: None,
            });
        });
        aggiungi_icona(hwnd.0 as isize, icona.0 as isize, &tip(&imp));
        // Chi non lo sa crede che non sia partito: lo si dice a ogni avvio.
        notifica(
            &i18n::t("app_nome"),
            &i18n::tf("avvio_pronto", &[("tasto", &imp.area.testo())]),
        );
        registra_scorciatoie(hwnd.0 as isize, &imp);
        if !single_instance::avvia_server(&mut guardia, hwnd.0 as isize, WM_PIPE) {
            errore(&i18n::t("err_pipe"));
        }
        sistema::riduci_memoria();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    drop(guardia);
    0
}
