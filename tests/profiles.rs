mod support;
use anyhow::Result;
use dueprologic::{
    board,
    flash::{Flash, JEDEC},
    journal::Journal,
    profile::ReadProfile,
    programming::WriteOptions,
    storage::{self, BackupManifest},
    workflow,
};
use std::{fs, sync::atomic::AtomicBool};
use support::Model;

#[test]
fn fast_backup_and_verification_never_accelerate_flash_writes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("backup");
    workflow::reserve_backup(&folder, "test")?;
    let mut dev = Model::new();
    let previous = dev.memory.clone();
    let mut target = previous.clone();
    target[7] ^= 1;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let cancel = AtomicBool::new(false);
    board::with_flash(&mut dev, |f, _| {
        let current = workflow::backup_with_profile(
            f,
            &folder,
            "test",
            &mut journal,
            &cancel,
            false,
            ReadProfile::Fast,
        )?;
        assert_eq!(current, previous);
        workflow::program_with_options(
            f,
            &current,
            &target,
            &mut journal,
            &cancel,
            ReadProfile::Fast,
            WriteOptions::CONSERVATIVE,
        )
    })?;
    assert_eq!(dev.memory, target);
    assert_eq!(storage::backup(&folder)?, previous);
    let manifest: BackupManifest =
        serde_json::from_slice(&fs::read(folder.join("manifest.json"))?)?;
    assert_eq!(manifest.read_profile.as_deref(), Some("fast"));
    assert_eq!(manifest.read_bitbang_baud, Some(614400));
    assert_eq!(manifest.read_block_flash_bytes, Some(4096));
    assert_eq!(manifest.read_pass_seconds.len(), 2);
    assert!(
        dev.command_bauds
            .iter()
            .filter(|(op, _)| matches!(op, 6 | 2 | 0x20 | 4))
            .all(|(_, baud)| *baud == Some(2400))
    );
    assert!(
        dev.command_bauds
            .iter()
            .filter(|(op, _)| *op == 3)
            .all(|(_, baud)| *baud == Some(614400))
    );
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    assert_eq!(journal.record["verification_read_profile"], "fast");
    assert_eq!(journal.record["write_profile"], "conservative");
    Ok(())
}
#[test]
fn fast_backup_mismatch_cancels_before_write_enable_and_restores_clock() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("backup");
    workflow::reserve_backup(&folder, "test")?;
    let mut dev = Model::new();
    dev.corrupt_second_read = true;
    let mut journal = Journal::new(temp.path(), "backup", "test")?;
    assert!(
        board::with_flash(&mut dev, |f, _| workflow::backup_with_profile(
            f,
            &folder,
            "test",
            &mut journal,
            &AtomicBool::new(false),
            false,
            ReadProfile::Fast
        ))
        .is_err()
    );
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    assert!(dev.commands.iter().all(|c| !matches!(c[0], 6 | 2 | 0x20)));
    assert!(storage::backup(&folder).is_err());
    Ok(())
}
#[test]
fn unsupported_fast_clock_blocks_backup_and_preserves_incomplete_manifest() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("backup");
    workflow::reserve_backup(&folder, "test")?;
    let mut dev = Model::new();
    dev.fail_baud = Some(614400);
    let mut journal = Journal::new(temp.path(), "backup", "test")?;
    assert!(
        board::with_flash(&mut dev, |f, _| workflow::backup_with_profile(
            f,
            &folder,
            "test",
            &mut journal,
            &AtomicBool::new(false),
            false,
            ReadProfile::Fast
        ))
        .is_err()
    );
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    assert!(!folder.join("flash_read_1.bin").exists());
    let manifest: BackupManifest =
        serde_json::from_slice(&fs::read(folder.join("manifest.json"))?)?;
    assert_eq!(manifest.status, "incomplete");
    Ok(())
}
#[test]
fn conservative_profile_does_not_change_clock_or_block_size() -> Result<()> {
    let mut dev = Model::new();
    board::with_flash(&mut dev, |f, _| {
        ReadProfile::Conservative.execute(f, |f| {
            assert_eq!(f.identify()?, JEDEC);
            Ok(())
        })
    })?;
    assert!(dev.baud_arguments.is_empty());
    assert_eq!(ReadProfile::Conservative.block().bytes(), 10);
    Ok(())
}
#[test]
fn programming_refuses_to_erase_if_conservative_clock_cannot_be_set() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let mut dev = Model::new();
    dev.fail_baud = Some(2400);
    let current = dev.memory.clone();
    let mut target = current.clone();
    target[0] ^= 1;
    let mut flash = Flash {
        transport: &mut dev,
    };
    assert!(
        workflow::program_with_profile(
            &mut flash,
            &current,
            &target,
            &mut journal,
            &AtomicBool::new(false),
            ReadProfile::Conservative
        )
        .is_err()
    );
    assert!(dev.commands.is_empty());
    Ok(())
}
