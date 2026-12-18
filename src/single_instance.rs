//! Istanza singola: mutex di sessione + named pipe che inoltra comandi
//! alla prima istanza.
//!
//! La pipe porta solo parole fisse ("area", "intero", "impostazioni",
//! "info"), mai percorsi: meno superficie d'attacco. Nome con il SID
//! dell'utente, prima istanza esclusiva (chi la occupa prima fa fallire
//! l'avvio dell'IPC, non lo ruba), client remoti rifiutati, messaggi ≤ 64 byte.

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, GENERIC_WRITE, HANDLE,
    HLOCAL, HWND, LPARAM, WPARAM,
};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_FIRST_PIPE_INSTANCE,
    FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_INBOUND, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const COMANDI: [&str; 4] = ["area", "intero", "impostazioni", "info"];
const MAX_MSG: usize = 64;

pub struct Guardia {
    mutex: HANDLE,
    pipe: Option<HANDLE>,
}

impl Drop for Guardia {
    fn drop(&mut self) {
        // SAFETY: handle creati da noi, chiusi una volta sola.
        unsafe {
            let _ = CloseHandle(self.mutex);
            if let Some(p) = self.pipe {
                let _ = CloseHandle(p);
            }
        }
    }
}

pub enum Istanza {
    Primaria(Guardia),
    Secondaria,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn sid_utente() -> String {
    // SAFETY: due chiamate a GetTokenInformation (dimensione, poi dati) con
    // buffer allineato a 8 byte; la stringa SID restituita è liberata con LocalFree.
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return "utente".into();
        }
        let mut n = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut n);
        let mut buf = vec![0u64; (n as usize).div_ceil(8).max(1)];
        let mut s = "utente".to_string();
        if GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut _),
            n,
            &mut n,
        )
        .is_ok()
        {
            let tu = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut p = PWSTR::null();
            if ConvertSidToStringSidW(tu.User.Sid, &mut p).is_ok() {
                s = p.to_string().unwrap_or_else(|_| "utente".into());
                let _ = LocalFree(HLOCAL(p.0 as *mut _));
            }
        }
        let _ = CloseHandle(token);
        s
    }
}

fn nome_pipe() -> Vec<u16> {
    wide(&format!(r"\\.\pipe\Schermo-{}", sid_utente()))
}

/// Diventa la prima istanza oppure capisce che esiste già.
pub fn acquisisci() -> Istanza {
    // SAFETY: mutex con nome nello spazio "Local" (una sessione utente).
    unsafe {
        let nome = wide("Local\\SchermoIstanzaUnica");
        match CreateMutexW(None, false, PCWSTR(nome.as_ptr())) {
            Ok(m) => {
                if windows::Win32::Foundation::GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(m);
                    Istanza::Secondaria
                } else {
                    Istanza::Primaria(Guardia {
                        mutex: m,
                        pipe: None,
                    })
                }
            }
            // Non si può garantire l'unicità: si procede come primaria.
            Err(_) => Istanza::Primaria(Guardia {
                mutex: HANDLE::default(),
                pipe: None,
            }),
        }
    }
}

/// Invia un comando fisso alla prima istanza. `true` se consegnato.
pub fn invia(comando: &str) -> bool {
    if !COMANDI.contains(&comando) {
        return false;
    }
    let nome = nome_pipe();
    // SAFETY: handle chiuso in ogni caso; SQOS impedisce al server di
    // impersonarci.
    unsafe {
        let _ = WaitNamedPipeW(PCWSTR(nome.as_ptr()), 2000);
        let Ok(h) = CreateFileW(
            PCWSTR(nome.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(SECURITY_SQOS_PRESENT.0 | SECURITY_IDENTIFICATION.0),
            None,
        ) else {
            return false;
        };
        let mut scritti = 0u32;
        let ok = WriteFile(h, Some(comando.as_bytes()), Some(&mut scritti), None).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

/// Parte il server: un thread bloccato in attesa (nessuna CPU). Ogni
/// comando riconosciuto arriva alla finestra `hwnd` come messaggio `msg`
/// con l'indice in `COMANDI` come WPARAM.
pub fn avvia_server(g: &mut Guardia, hwnd: isize, msg: u32) -> bool {
    let nome = nome_pipe();
    // SAFETY: la pipe è creata una sola volta e riusata (Disconnect +
    // Connect), così non c'è un istante in cui un estraneo possa crearne
    // una con lo stesso nome.
    let pipe = unsafe {
        CreateNamedPipeW(
            PCWSTR(nome.as_ptr()),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            MAX_MSG as u32,
            0,
            None,
        )
    };
    if pipe.is_invalid() {
        return false;
    }
    g.pipe = Some(pipe);
    let p = pipe.0 as isize;
    std::thread::spawn(move || {
        let pipe = HANDLE(p as *mut _);
        loop {
            // SAFETY: `pipe` resta valido finché vive la Guardia (vita del processo).
            unsafe {
                let c = ConnectNamedPipe(pipe, None);
                if let Err(e) = c {
                    if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        let _ = DisconnectNamedPipe(pipe);
                        continue;
                    }
                }
                let mut buf = [0u8; MAX_MSG];
                let mut letti = 0u32;
                let _ = ReadFile(pipe, Some(&mut buf), Some(&mut letti), None);
                let testo = &buf[..(letti as usize).min(MAX_MSG)];
                if let Some(i) = COMANDI.iter().position(|c| c.as_bytes() == testo) {
                    let _ = PostMessageW(HWND(hwnd as *mut _), msg, WPARAM(i), LPARAM(0));
                }
                let _ = DisconnectNamedPipe(pipe);
            }
        }
    });
    true
}
