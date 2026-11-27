mod support;
use anyhow::Result;
use dueprologic::{
    board,
    flash::{Flash, PageMode},
    journal::Journal,
    profile::ReadProfile,
    programming::WriteOptions,
    transport::BitBangBaud,
    workflow,
};
use std::sync::atomic::AtomicBool;
use support::Model;

#[test]
fn complete_page_burst_matches_chunked_bytes_and_reduces_exchanges() -> Result<()> {
    let data: Vec<u8> = (0..=255).collect();
    let mut transcripts = Vec::new();
    let mut calls = Vec::new();
    for mode in [PageMode::Chunked, PageMode::Burst] {
        let mut dev = Model::new();
        board::with_flash(&mut dev, |f, _| {
            f.erase_sector(0)?;
            let before = f.transport.exchange_calls;
            f.program_page_with_mode(0, &data, mode)?;
            calls.push(f.transport.exchange_calls - before);
            assert_eq!(f.read(0, 256, |_, _| Ok(()))?, data);
            f.disable_write()
        })?;
        if mode == PageMode::Burst {
            assert_eq!(dev.max_states, 6245);
        }
        transcripts.push(dev.commands);
    }
    assert_eq!(transcripts[0], transcripts[1]);
    assert_eq!(calls[0] - calls[1], 25);
    Ok(())
}
#[test]
fn custom_write_rate_is_explicit_and_baseline_is_restored_before_verification() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let mut dev = Model::new();
    let current = dev.memory.clone();
    let mut image = current.clone();
    image[9] ^= 17;
    let options = WriteOptions {
        baud: BitBangBaud::new(38400)?,
        page_mode: PageMode::Burst,
    };
    board::with_flash(&mut dev, |f, _| {
        workflow::program_with_options(
            f,
            &current,
            &image,
            &mut journal,
            &AtomicBool::new(false),
            ReadProfile::Fast,
            options,
        )
    })?;
    assert_eq!(dev.memory, image);
    assert!(
        dev.command_bauds
            .iter()
            .filter(|(op, _)| matches!(op, 6 | 2 | 0x20 | 4))
            .all(|(_, rate)| *rate == Some(38400))
    );
    assert!(
        dev.command_bauds
            .iter()
            .filter(|(op, _)| *op == 3)
            .all(|(_, rate)| *rate == Some(614400))
    );
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    assert_eq!(journal.record["write_page_mode"], "burst");
    assert_eq!(journal.record["programmed_pages"], 16);
    assert_eq!(journal.record["programmed_data_bytes"], 4096);
    assert_eq!(journal.record["write_speed_restored_to_baseline"], true);
    Ok(())
}
#[test]
fn rejected_write_clock_never_enables_write_or_erases() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let mut dev = Model::new();
    dev.fail_baud = Some(38400);
    let current = dev.memory.clone();
    let mut image = current.clone();
    image[0] ^= 1;
    assert!(
        workflow::program_with_options(
            &mut Flash {
                transport: &mut dev
            },
            &current,
            &image,
            &mut journal,
            &AtomicBool::new(false),
            ReadProfile::Fast,
            WriteOptions {
                baud: BitBangBaud::new(38400)?,
                page_mode: PageMode::Burst
            }
        )
        .is_err()
    );
    assert!(dev.commands.is_empty());
    assert_eq!(dev.baud_arguments, [38400, 2400]);
    Ok(())
}
#[test]
fn burst_respects_page_boundaries_and_protection() -> Result<()> {
    let mut dev = Model::new();
    dev.sr = 4;
    board::with_flash(&mut dev, |f, _| {
        assert!(
            f.program_page_with_mode(255, &[1, 2], PageMode::Burst)
                .is_err()
        );
        assert!(f.program_page_with_mode(0, &[1], PageMode::Burst).is_err());
        Ok(())
    })?;
    assert!(dev.commands.iter().all(|c| !matches!(c[0], 6 | 2 | 0x20)));
    Ok(())
}
#[test]
fn write_verification_failure_is_not_success() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let mut dev = Model::new();
    dev.corrupt_second_read = true;
    let current = dev.memory.clone();
    let mut image = current.clone();
    image[0] ^= 1;
    board::with_flash(&mut dev, |f, _| {
        f.read(0, 1, |_, _| Ok(()))?;
        Ok(())
    })?;
    assert!(
        board::with_flash(&mut dev, |f, _| workflow::program_with_options(
            f,
            &current,
            &image,
            &mut journal,
            &AtomicBool::new(false),
            ReadProfile::Fast,
            WriteOptions {
                baud: BitBangBaud::new(38400)?,
                page_mode: PageMode::Burst
            }
        ))
        .is_err()
    );
    assert!(journal.record.get("image_verified").is_none());
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    Ok(())
}
