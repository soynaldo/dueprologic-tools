//! Comunicacion Linux con el perfil DueProLogic de 4 Mbit validado en hardware.
//! No compila HDL ni convierte formatos de Quartus.
pub mod benchmark;
pub mod board;
pub mod flash;
pub mod journal;
mod pending_write;
pub mod profile;
pub mod programming;
pub mod speed;
pub mod storage;
pub mod transport;
pub mod workflow;
