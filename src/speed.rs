//! Barrido de velocidades con bloque fijo, referencias y restauracion del divisor.
use crate::{
    flash::{self, Flash, JEDEC, ReadBlock, SIZE},
    journal::Journal,
    storage,
    transport::{BitBangBaud, Transport},
    workflow::check_cancel,
};
use anyhow::{Result, anyhow, ensure};
use serde::Serialize;
use serde_json::json;
use std::{sync::atomic::AtomicBool, time::Instant};

/// Restablece el divisor historico aun si el ajuste o la lectura fallan.
pub fn with_rate<T: Transport, R>(
    flash: &mut Flash<'_, T>,
    rate: BitBangBaud,
    action: impl FnOnce(&mut Flash<'_, T>) -> Result<R>,
) -> Result<R> {
    let original = (|| {
        flash.transport.set_bitbang_baud(rate)?;
        action(flash)
    })();
    let restore = flash.transport.set_bitbang_baud(BitBangBaud::BASELINE);
    match (original, restore) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Err(original), Err(restore)) => Err(anyhow!(
            "Fallo original: {original:#}; ademas fallo restaurar velocidad: {restore:#}"
        )),
    }
}

pub struct Config {
    pub address: usize,
    pub length: usize,
    pub block: ReadBlock,
    pub rates: Vec<BitBangBaud>,
    pub repeats: u8,
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.length > 0
                && self
                    .address
                    .checked_add(self.length)
                    .is_some_and(|end| end <= SIZE),
            "Rango de velocidad fuera de flash"
        );
        ensure!(
            !self.rates.is_empty() && self.rates.len() <= 16 && (1..=10).contains(&self.repeats),
            "Barrido: 1..16 velocidades y 1..10 repeticiones"
        );
        ensure!(
            self.rates
                .windows(2)
                .all(|pair| pair[0].argument() < pair[1].argument()),
            "Las velocidades deben ser estrictamente crecientes"
        );
        Ok(())
    }
}
#[derive(Debug, Serialize)]
pub struct Sample {
    pub bitbang_baud_argument: u32,
    pub libftdi_scaled_baud: u32,
    pub repetition: u8,
    pub block_flash_bytes: usize,
    pub flash_bytes: usize,
    pub read_seconds: f64,
    pub flash_bytes_per_second: f64,
    pub sha256: String,
    pub matches_reference: bool,
}

pub fn run<T: Transport>(
    flash: &mut Flash<'_, T>,
    reference: &[u8],
    config: &Config,
    journal: &mut Journal,
    cancel: &AtomicBool,
) -> Result<Vec<Sample>> {
    config.validate()?;
    ensure!(
        reference.len() == SIZE,
        "La referencia debe contener 512 KiB"
    );
    let expected = &reference[config.address..config.address + config.length];
    journal.event("speed-start",json!({"speed_offset":config.address,"speed_length":config.length,"speed_block_flash_bytes":config.block.bytes(),"speed_repeats":config.repeats,"reference_range_sha256":storage::sha(expected),"rate_semantics":"libftdi argument after enabling SYNCBB; library multiplies x4; not measured pin Hz","timing_scope":"SPI read + encode/decode; excludes rate changes, RDID, reset, logs, hashing and comparison"}))?;
    let mut samples = Vec::new();
    let result = with_rate(flash, BitBangBaud::BASELINE, |flash| {
        for repetition in 1..=config.repeats {
            for rate in &config.rates {
                check_cancel(cancel)?;
                journal.event("speed-case",json!({"active_bitbang_baud_argument":rate.argument(),"active_libftdi_scaled_baud":rate.scaled_baud(),"repetition":repetition}))?;
                flash.transport.set_bitbang_baud(*rate)?;
                for _ in 0..3 {
                    ensure!(
                        flash.identify()? == JEDEC,
                        "ID inestable al cambiar la velocidad a {}",
                        rate.argument()
                    );
                }
                let started = Instant::now();
                let actual = flash.read_with_block(
                    config.address,
                    config.length,
                    config.block,
                    |_, _| check_cancel(cancel),
                )?;
                let seconds = started.elapsed().as_secs_f64();
                let matches = actual == expected;
                println!(
                    "Bit-bang API {:7}, baud escalado {:7}, pasada {}: {:.6} s, {:.0} B/s, {}",
                    rate.argument(),
                    rate.scaled_baud(),
                    repetition,
                    seconds,
                    actual.len() as f64 / seconds,
                    if matches { "identico" } else { "DIFERENTE" }
                );
                samples.push(Sample {
                    bitbang_baud_argument: rate.argument(),
                    libftdi_scaled_baud: rate.scaled_baud(),
                    repetition,
                    block_flash_bytes: config.block.bytes(),
                    flash_bytes: actual.len(),
                    read_seconds: seconds,
                    flash_bytes_per_second: actual.len() as f64 / seconds,
                    sha256: storage::sha(&actual),
                    matches_reference: matches,
                });
                journal.update(json!({"speed_samples":samples}))?;
                flash::compare(&actual, expected)?;
            }
        }
        Ok(())
    });
    // Registrar ambas comprobaciones por separado: un contenido correcto no
    // convierte una restauracion de velocidad fallida en una operacion exitosa.
    if result.is_ok() {
        journal.update(json!({"speed_restored_to_baseline":true}))?;
    }
    result?;
    Ok(samples)
}
