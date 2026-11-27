//! Medicion de lectura con referencia conocida. No contiene comandos de escritura.
use crate::{
    flash::{self, Flash, ReadBlock, SIZE},
    journal::Journal,
    storage,
    transport::Transport,
    workflow::check_cancel,
};
use anyhow::{Result, ensure};
use serde::Serialize;
use serde_json::json;
use std::{sync::atomic::AtomicBool, time::Instant};

pub struct Config {
    pub address: usize,
    pub length: usize,
    pub blocks: Vec<ReadBlock>,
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
            "Rango de benchmark fuera de flash"
        );
        ensure!(
            !self.blocks.is_empty() && self.blocks.len() <= 16 && (1..=10).contains(&self.repeats),
            "Benchmark: 1..16 bloques y 1..10 repeticiones"
        );
        let mut sizes: Vec<_> = self.blocks.iter().map(|b| b.bytes()).collect();
        sizes.sort_unstable();
        sizes.dedup();
        ensure!(
            sizes.len() == self.blocks.len(),
            "No repetir tamanos de bloque en la lista"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Sample {
    pub block_flash_bytes: usize,
    pub max_usb_states: usize,
    pub repetition: u8,
    pub flash_bytes: usize,
    pub exchanges: usize,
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
    ensure!(reference.len() == SIZE, "La referencia debe tener 512 KiB");
    let expected = &reference[config.address..config.address + config.length];
    journal.event("benchmark-start",json!({"benchmark_offset":config.address,"benchmark_length":config.length,"benchmark_repeats":config.repeats,"reference_range_sha256":storage::sha(expected),"timing_scope":"SPI read + encode/decode; excludes reset, journal, comparison and hashing"}))?;
    let mut samples = Vec::new();
    // Intercalar los tamanos entre repeticiones reduce sesgo por orden/temperatura.
    for repetition in 1..=config.repeats {
        for block in &config.blocks {
            check_cancel(cancel)?;
            journal.event(
                "benchmark-case",
                json!({"block_flash_bytes":block.bytes(),"repetition":repetition}),
            )?;
            let started = Instant::now();
            let actual = flash.read_with_block(config.address, config.length, *block, |_, _| {
                check_cancel(cancel)
            })?;
            let seconds = started.elapsed().as_secs_f64();
            let matches = actual == expected;
            let sample = Sample {
                block_flash_bytes: block.bytes(),
                max_usb_states: (block.bytes() * 24).max(98),
                repetition,
                flash_bytes: actual.len(),
                exchanges: config.length.div_ceil(block.bytes()) + 2,
                read_seconds: seconds,
                flash_bytes_per_second: actual.len() as f64 / seconds,
                sha256: storage::sha(&actual),
                matches_reference: matches,
            };
            println!(
                "Bloque {:3} B flash / {:4} estados, pasada {}: {:.3} s, {:.0} B/s, {}",
                sample.block_flash_bytes,
                sample.max_usb_states,
                repetition,
                seconds,
                sample.flash_bytes_per_second,
                if matches { "identico" } else { "DIFERENTE" }
            );
            samples.push(sample);
            journal.update(json!({"benchmark_samples":samples}))?;
            flash::compare(&actual, expected)?;
        }
    }
    Ok(samples)
}
