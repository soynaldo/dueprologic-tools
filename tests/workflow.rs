mod support;
use anyhow::Result;
use dueprologic::{
    board,
    journal::{DeviceLock, Journal},
    storage::{self, BackupManifest},
    workflow,
};
use serde_json::Value;
use std::{
    fs,
    sync::atomic::{AtomicBool, Ordering},
};
use support::Model;

#[test]
fn backup_and_successive_program_preserve_previous_bytes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut dev = Model::new();
    let original = dev.memory.clone();
    let mut target = original.clone();
    target[1] ^= 7;
    let backup = temp.path().join("backup");
    workflow::reserve_backup(&backup, "test")?;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let cancel = AtomicBool::new(false);
    board::with_flash(&mut dev, |f, _| {
        let current = workflow::backup(f, &backup, "test", &mut journal, &cancel, false)?;
        // Hasta terminar ambos respaldos no hubo ningun comando de escritura.
        assert_eq!(current, original);
        workflow::program(f, &current, &target, &mut journal, &cancel)
    })?;
    assert_eq!(dev.memory, target);
    assert_eq!(storage::backup(&backup)?, original);
    let position = dev.commands.iter().position(|c| c[0] == 6).unwrap();
    assert_eq!(
        dev.commands[..position]
            .iter()
            .filter(|c| c[0] == 3)
            .count(),
        2
    );
    assert_eq!(journal.record["image_verified"], true);
    assert_eq!(journal.record["readback_sha256"], storage::sha(&target));
    Ok(())
}
#[test]
fn mismatched_backup_does_not_enable_writes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("backup");
    let mut dev = Model::new();
    dev.corrupt_second_read = true;
    workflow::reserve_backup(&dir, "test")?;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let cancel = AtomicBool::new(false);
    assert!(
        board::with_flash(&mut dev, |f, _| workflow::backup(
            f,
            &dir,
            "test",
            &mut journal,
            &cancel,
            false
        ))
        .is_err()
    );
    assert!(dev.commands.iter().all(|c| !matches!(c[0], 6 | 2 | 0x20)));
    let manifest: BackupManifest = serde_json::from_slice(&fs::read(dir.join("manifest.json"))?)?;
    assert_eq!(manifest.status, "mismatch");
    assert!(storage::backup(&dir).is_err());
    Ok(())
}
#[test]
fn cancellation_leaves_incomplete_backup_and_releases_pins() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("backup");
    workflow::reserve_backup(&dir, "test")?;
    let mut dev = Model::new();
    let mut journal = Journal::new(temp.path(), "backup", "test")?;
    let cancel = AtomicBool::new(true);
    assert!(
        board::with_flash(&mut dev, |f, _| workflow::backup(
            f,
            &dir,
            "test",
            &mut journal,
            &cancel,
            false
        ))
        .is_err()
    );
    assert_eq!(dev.modes.last(), Some(&0));
    let manifest: BackupManifest = serde_json::from_slice(&fs::read(dir.join("manifest.json"))?)?;
    assert_eq!(manifest.status, "incomplete");
    assert!(!dir.join("flash_read_1.bin").exists());
    cancel.store(false, Ordering::Relaxed);
    Ok(())
}
#[test]
fn blank_current_can_be_saved_for_recovery_but_not_restored_as_configuration() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("blank");
    workflow::reserve_backup(&dir, "test")?;
    let mut dev = Model::new();
    dev.memory.fill(255);
    let mut journal = Journal::new(temp.path(), "restore", "test")?;
    let cancel = AtomicBool::new(false);
    board::with_flash(&mut dev, |f, _| {
        workflow::backup(f, &dir, "test", &mut journal, &cancel, true)
    })?;
    assert!(storage::backup(&dir).is_err());
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join("manifest.json"))?)?;
    assert_eq!(manifest["uniform"], true);
    Ok(())
}
#[test]
fn existing_backups_and_concurrent_instances_are_rejected() -> Result<()> {
    let temp = tempfile::tempdir()?;
    assert!(workflow::reserve_backup(temp.path(), "test").is_err());
    let serial = format!("rust-test-{}", std::process::id());
    let lock = DeviceLock::acquire(&serial)?;
    assert!(DeviceLock::acquire(&serial).is_err());
    drop(lock);
    assert!(DeviceLock::acquire(&serial).is_ok());
    Ok(())
}
#[test]
fn verify_failure_is_not_recorded_as_success() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut dev = Model::new();
    let mut expected = dev.memory.clone();
    expected[7] ^= 1;
    let mut journal = Journal::new(temp.path(), "verify", "test")?;
    assert!(
        board::with_flash(&mut dev, |f, _| workflow::verify(
            f,
            &expected,
            &mut journal,
            &AtomicBool::new(false)
        ))
        .is_err()
    );
    assert!(journal.record.get("image_verified").is_none());
    Ok(())
}

#[test]
fn recovers_configuration_from_blank_flash_after_saving_current_state() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("before-recovery");
    workflow::reserve_backup(&dir, "test")?;
    let mut dev = Model::new();
    dev.memory.fill(255);
    let mut target = dev.memory.clone();
    target[100..108].copy_from_slice(b"firmware");
    let cancel = AtomicBool::new(false);
    let mut journal = Journal::new(temp.path(), "restore", "test")?;
    board::with_flash(&mut dev, |f, _| {
        let current = workflow::backup(f, &dir, "test", &mut journal, &cancel, true)?;
        workflow::program(f, &current, &target, &mut journal, &cancel)
    })?;
    assert_eq!(dev.memory, target);
    assert_eq!(journal.record["image_verified"], true);
    Ok(())
}

#[test]
fn manifest_failure_does_not_hide_original_cancellation() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("backup");
    workflow::reserve_backup(&dir, "test")?;
    fs::create_dir(dir.join("manifest.json.tmp"))?;
    let mut dev = Model::new();
    let mut journal = Journal::new(temp.path(), "backup", "test")?;
    let error = board::with_flash(&mut dev, |f, _| {
        workflow::backup(f, &dir, "test", &mut journal, &AtomicBool::new(true), false)
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("interrumpida"), "{error}");
    assert!(error.contains("manifiesto"), "{error}");
    Ok(())
}
