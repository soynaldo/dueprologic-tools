mod support;
use anyhow::Result;
use dueprologic::{
    benchmark::{self, Config},
    board,
    flash::ReadBlock,
    journal::Journal,
};
use std::sync::atomic::AtomicBool;
use support::Model;

#[test]
fn benchmark_verifies_each_block_and_never_issues_flash_writes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut dev = Model::new();
    let reference = dev.memory.clone();
    let config = Config {
        address: 17,
        length: 1003,
        blocks: vec![ReadBlock::DEFAULT, ReadBlock::new(128)?, ReadBlock::new(1)?],
        repeats: 2,
    };
    let mut journal = Journal::new(temp.path(), "bench-read", "test")?;
    let samples = board::with_flash(&mut dev, |f, _| {
        benchmark::run(
            f,
            &reference,
            &config,
            &mut journal,
            &AtomicBool::new(false),
        )
    })?;
    assert_eq!(samples.len(), 6);
    assert!(
        samples
            .iter()
            .all(|s| s.matches_reference && s.flash_bytes == 1003 && s.read_seconds > 0.0)
    );
    assert_eq!(samples[0].exchanges, 103);
    assert_eq!(samples[1].exchanges, 10);
    assert_eq!(samples[2].max_usb_states, 98); // La cabecera supera el bloque de datos de 24 estados.
    assert!(dev.commands.iter().all(|c| matches!(c[0], 0x9f | 3)));
    Ok(())
}

#[test]
fn benchmark_stops_at_first_reference_mismatch() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut dev = Model::new();
    let mut reference = dev.memory.clone();
    reference[20] ^= 1;
    let config = Config {
        address: 0,
        length: 1031,
        blocks: vec![ReadBlock::DEFAULT, ReadBlock::new(128)?],
        repeats: 3,
    };
    let mut journal = Journal::new(temp.path(), "bench-read", "test")?;
    assert!(
        board::with_flash(&mut dev, |f, _| benchmark::run(
            f,
            &reference,
            &config,
            &mut journal,
            &AtomicBool::new(false)
        ))
        .is_err()
    );
    assert_eq!(
        journal.record["benchmark_samples"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        journal.record["benchmark_samples"][0]["matches_reference"],
        false
    );
    Ok(())
}

#[test]
fn benchmark_configuration_rejects_invalid_ranges_and_duplicates() -> Result<()> {
    let mut config = Config {
        address: 0,
        length: 1,
        blocks: vec![ReadBlock::DEFAULT],
        repeats: 1,
    };
    config.validate()?;
    config.blocks.push(ReadBlock::DEFAULT);
    assert!(config.validate().is_err());
    config.blocks.pop();
    config.address = usize::MAX;
    assert!(config.validate().is_err());
    Ok(())
}
