mod support;
use anyhow::Result;
use dueprologic::{
    board,
    flash::{Flash, ReadBlock},
    journal::Journal,
    speed::{self, Config},
    transport::BitBangBaud,
};
use std::sync::atomic::AtomicBool;
use support::Model;

#[test]
fn rate_bounds_and_explicit_library_scaling() -> Result<()> {
    assert_eq!(BitBangBaud::BASELINE.argument(), 2400);
    assert_eq!(BitBangBaud::BASELINE.scaled_baud(), 9600);
    assert_eq!(BitBangBaud::new(1_000_000)?.scaled_baud(), 4_000_000);
    assert!(BitBangBaud::new(0).is_err());
    assert!(BitBangBaud::new(2399).is_err());
    assert!(BitBangBaud::new(1_000_001).is_err());
    Ok(())
}
fn config() -> Result<Config> {
    Ok(Config {
        address: 17,
        length: 1003,
        block: ReadBlock::new(512)?,
        rates: vec![BitBangBaud::BASELINE, BitBangBaud::new(9600)?],
        repeats: 2,
    })
}
#[test]
fn fixed_block_sweep_verifies_reference_and_restores_historical_rate() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "bench-speed", "test")?;
    let mut dev = Model::new();
    let reference = dev.memory.clone();
    let samples = board::with_flash(&mut dev, |f, _| {
        speed::run(
            f,
            &reference,
            &config()?,
            &mut journal,
            &AtomicBool::new(false),
        )
    })?;
    assert_eq!(samples.len(), 4);
    assert!(
        samples
            .iter()
            .all(|s| s.matches_reference && s.block_flash_bytes == 512 && s.flash_bytes == 1003)
    );
    assert_eq!(samples[0].bitbang_baud_argument, 2400);
    assert_eq!(samples[1].libftdi_scaled_baud, 38400);
    assert_eq!(dev.baud_arguments, [2400, 2400, 9600, 2400, 9600, 2400]);
    assert!(dev.commands.iter().all(|c| matches!(c[0], 0x9f | 3)));
    assert_eq!(journal.record["speed_restored_to_baseline"], true);
    Ok(())
}
#[test]
fn mismatch_stops_sweep_and_restores_clock() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "bench-speed", "test")?;
    let mut dev = Model::new();
    let mut reference = dev.memory.clone();
    reference[20] ^= 1;
    assert!(
        board::with_flash(&mut dev, |f, _| speed::run(
            f,
            &reference,
            &config()?,
            &mut journal,
            &AtomicBool::new(false)
        ))
        .is_err()
    );
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    assert_eq!(journal.record["speed_samples"].as_array().unwrap().len(), 1);
    assert_eq!(
        journal.record["speed_samples"][0]["matches_reference"],
        false
    );
    Ok(())
}
#[test]
fn failed_clock_configuration_still_attempts_baseline_restore() -> Result<()> {
    let mut dev = Model::new();
    dev.fail_baud = Some(9600);
    let mut flash = Flash {
        transport: &mut dev,
    };
    let error = speed::with_rate(&mut flash, BitBangBaud::new(9600)?, |_| Ok(()))
        .unwrap_err()
        .to_string();
    assert!(error.contains("velocidad"));
    assert_eq!(dev.baud_arguments, [9600, 2400]);
    Ok(())
}
#[test]
fn cleanup_error_preserves_original_operation_failure() -> Result<()> {
    let mut dev = Model::new();
    dev.fail_baud = Some(2400);
    let mut flash = Flash {
        transport: &mut dev,
    };
    let error = speed::with_rate(&mut flash, BitBangBaud::new(9600)?, |_| -> Result<()> {
        anyhow::bail!("lectura original fallida")
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("lectura original fallida"));
    assert!(error.contains("restaurar velocidad"));
    Ok(())
}
#[test]
fn invalid_speed_sweep_rejected_before_rate_changes() -> Result<()> {
    let mut c = config()?;
    c.rates.reverse();
    assert!(c.validate().is_err());
    c.rates = vec![BitBangBaud::BASELINE; 2];
    assert!(c.validate().is_err());
    c.rates = vec![BitBangBaud::BASELINE];
    c.length = 0;
    assert!(c.validate().is_err());
    Ok(())
}
#[test]
fn cancellation_restores_baseline_without_reading_flash() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "bench-speed", "test")?;
    let mut dev = Model::new();
    let reference = dev.memory.clone();
    assert!(
        board::with_flash(&mut dev, |f, _| speed::run(
            f,
            &reference,
            &config()?,
            &mut journal,
            &AtomicBool::new(true)
        ))
        .is_err()
    );
    assert_eq!(dev.baud_arguments, [2400, 2400]);
    assert!(dev.commands.iter().all(|c| c[0] == 0x9f));
    Ok(())
}
