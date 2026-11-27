mod support;
use anyhow::Result;
use dueprologic::{
    board,
    flash::{PageMode, SIZE},
    journal::Journal,
    profile::Profile,
    programming::WriteOptions,
    storage, workflow,
};
use std::{fs, process::Command, sync::atomic::AtomicBool};
use support::Model;
fn image(temp: &std::path::Path) -> Result<std::path::PathBuf> {
    let p = temp.join("image.bin");
    let mut bytes = vec![255; SIZE];
    bytes[32] = 42;
    fs::write(&p, bytes)?;
    Ok(p)
}
#[test]
fn normal_program_is_fast_without_extra_flags() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let image = image(temp.path())?;
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .current_dir(temp.path())
        .arg("program")
        .arg(image)
        .output()?;
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout)?;
    assert!(
        text.contains("Perfil: fast")
            && text.contains("Perfil de lectura: fast")
            && text.contains("Escritura: fast")
    );
    assert!(text.contains("614400") && text.contains("burst") && text.contains("Sin acceso USB"));
    assert!(!temp.path().join(".dpl").exists());
    Ok(())
}
#[test]
fn conservative_profile_applies_before_or_after_subcommand() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let image = image(temp.path())?;
    for leading in [true, false] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_dpl"));
        cmd.current_dir(temp.path());
        if leading {
            cmd.args(["--profile", "conservative"]);
        }
        cmd.arg("program").arg(&image);
        if !leading {
            cmd.args(["--profile", "conservative"]);
        }
        let output = cmd.output()?;
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout)?;
        assert!(
            text.contains("Perfil: conservative")
                && text.contains("Perfil de lectura: conservative")
                && text.contains("Escritura: conservadora")
        );
    }
    assert!(!temp.path().join(".dpl").exists());
    Ok(())
}
#[test]
fn help_presents_fast_as_normal_and_legacy_flags_are_accepted() -> Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .args(["program", "--help"])
        .output()?;
    let help = String::from_utf8(output.stdout)?;
    assert!(help.contains("--profile") && help.contains("default: fast"));
    assert!(!help.contains("--read-profile"));
    assert!(help.contains("Ajustes avanzados"));
    let temp = tempfile::tempdir()?;
    let image = image(temp.path())?;
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .current_dir(temp.path())
        .arg("program")
        .arg(image)
        .args([
            "--read-profile",
            "conservative",
            "--write-bitbang-baud",
            "2400",
            "--write-page-mode",
            "chunked",
        ])
        .output()?;
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout)?;
    assert!(
        text.contains("Perfil de lectura: conservative")
            && text.contains("Escritura: conservadora")
    );
    Ok(())
}
#[test]
fn library_defaults_backup_and_program_fast_with_verified_restore_of_divisor() -> Result<()> {
    assert_eq!(Profile::default(), Profile::Fast);
    assert_eq!(WriteOptions::default(), WriteOptions::FAST);
    assert_eq!(WriteOptions::default().page_mode, PageMode::Burst);
    assert_eq!(WriteOptions::default().name(), "fast");
    let temp = tempfile::tempdir()?;
    let backup = temp.path().join("backup");
    workflow::reserve_backup(&backup, "test")?;
    let mut dev = Model::new();
    let previous = dev.memory.clone();
    let mut next = previous.clone();
    next[9] ^= 7;
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    let cancel = AtomicBool::new(false);
    board::with_flash(&mut dev, |f, _| {
        let current = workflow::backup(f, &backup, "test", &mut journal, &cancel, false)?;
        workflow::program(f, &current, &next, &mut journal, &cancel)
    })?;
    assert_eq!(dev.memory, next);
    assert_eq!(storage::backup(&backup)?, previous);
    assert!(
        dev.command_bauds
            .iter()
            .filter(|(op, _)| matches!(op, 3 | 6 | 2 | 0x20 | 4))
            .all(|(_, baud)| *baud == Some(614400))
    );
    assert_eq!(dev.baud_arguments.last(), Some(&2400));
    assert_eq!(journal.record["write_profile"], "fast");
    assert_eq!(journal.record["verification_read_profile"], "fast");
    Ok(())
}
#[test]
fn explicit_conservative_library_profile_keeps_original_writer() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut dev = Model::new();
    let current = dev.memory.clone();
    let mut journal = Journal::new(temp.path(), "program", "test")?;
    board::with_flash(&mut dev, |f, _| {
        workflow::program_with_profile(
            f,
            &current,
            &current,
            &mut journal,
            &AtomicBool::new(false),
            Profile::Conservative,
        )
    })?;
    assert_eq!(journal.record["write_profile"], "conservative");
    assert_eq!(journal.record["verification_read_profile"], "conservative");
    assert!(dev.baud_arguments.iter().all(|b| *b == 2400));
    Ok(())
}
