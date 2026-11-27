use anyhow::Result;
use dueprologic::{flash::SIZE, storage};
use std::{fs, process::Command};

#[test]
fn help_contains_only_board_communication_commands() -> Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .arg("--help")
        .output()?;
    let help = String::from_utf8(output.stdout)?;
    assert!(output.status.success());
    assert!(help.contains("program") && help.contains("backup") && help.contains("reload"));
    assert!(!help.contains("prepare") && !help.contains("build") && !help.contains("Quartus"));
    Ok(())
}
#[test]
fn plan_and_missing_backup_never_open_usb() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let image = temp.path().join("image.bin");
    let mut bytes = vec![255; SIZE];
    bytes[100] = 17;
    fs::write(&image, &bytes)?;
    // Serie inexistente: un acceso accidental al FTDI haria fallar el plan.
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .current_dir(temp.path())
        .args(["--serial", "NO-SUCH-DEVICE", "program"])
        .arg(&image)
        .args(["--read-profile", "fast"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout)?;
    assert!(text.contains("Sin acceso USB"));
    assert!(text.contains("Perfil de lectura: fast"));
    assert!(text.contains("Escritura: conservadora"));
    assert!(!temp.path().join(".dpl").exists());
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .current_dir(temp.path())
        .args(["program"])
        .arg(&image)
        .arg("--execute")
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)?.contains("--backup"));
    assert!(!temp.path().join(".dpl").exists());
    Ok(())
}
#[test]
fn malformed_images_and_wrong_hash_are_rejected() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let image = temp.path().join("image.bin");
    fs::write(&image, [1, 2, 3])?;
    assert!(storage::image(&image, None).is_err());
    let mut bytes = vec![255; SIZE];
    bytes[100] = 17;
    fs::write(&image, &bytes)?;
    assert!(storage::image(&image, Some("not-the-hash")).is_err());
    assert_eq!(storage::image(&image, Some(&storage::sha(&bytes)))?, bytes);
    Ok(())
}
#[test]
fn malformed_manifests_are_errors_not_panics() -> Result<()> {
    let temp = tempfile::tempdir()?;
    fs::write(temp.path().join("manifest.json"), "[]")?;
    assert!(storage::backup(temp.path()).is_err());
    Ok(())
}

#[test]
fn backup_file_tampering_and_path_traversal_are_rejected() -> Result<()> {
    use dueprologic::storage::{BackupFile, BackupManifest};
    let temp = tempfile::tempdir()?;
    let mut data = vec![255; SIZE];
    data[10] = 42;
    fs::write(temp.path().join("one.bin"), &data)?;
    fs::write(temp.path().join("two.bin"), &data)?;
    let mut manifest = BackupManifest::new("test");
    manifest.status = "matching".into();
    manifest.files = ["one.bin", "two.bin"]
        .iter()
        .map(|name| BackupFile {
            name: (*name).into(),
            sha256: storage::sha(&data),
            size_bytes: SIZE,
        })
        .collect();
    storage::json_atomic(&temp.path().join("manifest.json"), &manifest)?;
    assert_eq!(storage::backup(temp.path())?, data);
    manifest.files[0].name = "../one.bin".into();
    storage::json_atomic(&temp.path().join("manifest.json"), &manifest)?;
    assert!(storage::backup(temp.path()).is_err());
    manifest.files[0].name = "one.bin".into();
    storage::json_atomic(&temp.path().join("manifest.json"), &manifest)?;
    data[10] ^= 1;
    fs::write(temp.path().join("two.bin"), &data)?;
    assert!(storage::backup(temp.path()).is_err());
    Ok(())
}

#[test]
fn invalid_experimental_block_is_rejected_before_usb() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .current_dir(temp.path())
        .args([
            "--serial",
            "NO-DEVICE",
            "read",
            "new.bin",
            "--block-bytes",
            "4097",
        ])
        .output()?;
    assert!(!output.status.success());
    assert!(!temp.path().join(".dpl").exists());
    Ok(())
}

#[test]
fn speed_parameters_are_bounded_and_unavailable_for_programming() -> Result<()> {
    let temp = tempfile::tempdir()?;
    for args in [
        vec!["read", "new.bin", "--bitbang-baud", "1000001"],
        vec!["program", "new.bin", "--bitbang-baud", "9600"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
            .current_dir(temp.path())
            .args(args)
            .output()?;
        assert!(!output.status.success());
        assert!(!temp.path().join(".dpl").exists());
    }
    Ok(())
}

#[test]
fn custom_write_options_are_reviewable_in_a_plan_without_usb() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let image = temp.path().join("image.bin");
    let mut data = vec![255; SIZE];
    data[100] = 42;
    fs::write(&image, data)?;
    let output = Command::new(env!("CARGO_BIN_EXE_dpl"))
        .current_dir(temp.path())
        .args(["--serial", "NO-DEVICE", "program"])
        .arg(image)
        .args([
            "--read-profile",
            "fast",
            "--write-bitbang-baud",
            "38400",
            "--write-page-mode",
            "burst",
        ])
        .output()?;
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout)?;
    assert!(text.contains("38400") && text.contains("burst") && text.contains("Sin acceso USB"));
    assert!(!temp.path().join(".dpl").exists());
    Ok(())
}
