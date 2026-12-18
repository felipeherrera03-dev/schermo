//! Schermo: catture dello schermo con annotazioni, residente nell'area di notifica.
#![allow(clippy::chunks_exact_to_as_chunks)] // lint nuovo: chunks_exact(4) resta valido su ogni Rust stabile recente

pub mod i18n;
pub mod journal;
pub mod logica;
pub mod settings;
pub mod testdata_gen;

#[cfg(windows)]
pub mod appunti;
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod docengine;
#[cfg(windows)]
pub mod gui;
#[cfg(windows)]
pub mod registro;
#[cfg(windows)]
pub mod single_instance;
#[cfg(windows)]
pub mod sistema;
#[cfg(windows)]
pub mod tray;
