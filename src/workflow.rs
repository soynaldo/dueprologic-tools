use crate::{
    flash::{self, Flash, PAGE, ReadBlock, SECTOR, SIZE},
    journal::Journal,
    profile::ReadProfile,
    programming::WriteOptions,
    speed,
    storage::{self, BackupFile, BackupManifest},
    transport::Transport,
};
use anyhow::{Result, bail, ensure};
use serde_json::json;
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

pub fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    ensure!(
        !cancel.load(Ordering::Relaxed),
        "Operacion interrumpida por el usuario"
    );
    Ok(())
}

fn read<T: Transport>(
    flash: &mut Flash<'_, T>,
    address: usize,
    length: usize,
    label: &str,
    journal: &mut Journal,
    cancel: &AtomicBool,
    block: ReadBlock,
) -> Result<Vec<u8>> {
    let mut last = None;
    flash.read_with_block(address, length, block, |done, total| {
        check_cancel(cancel)?;
        let percent = done * 100 / total;
        if last != Some(percent / 5) {
            println!("{label}: {percent}% ({done}/{total})");
            journal.event(label, json!({"bytes_completed":done,"total_bytes":total}))?;
            last = Some(percent / 5);
        }
        Ok(())
    })
}

pub fn reserve_backup(directory: &Path, serial: &str) -> Result<()> {
    ensure!(
        !directory.exists(),
        "La carpeta de respaldo ya existe; no se sobrescribe"
    );
    if let Some(parent) = directory.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir(directory)?;
    storage::json_atomic(
        &directory.join("manifest.json"),
        &BackupManifest::new(serial),
    )
}

pub fn backup<T: Transport>(
    flash: &mut Flash<'_, T>,
    directory: &Path,
    serial: &str,
    journal: &mut Journal,
    cancel: &AtomicBool,
    allow_uniform: bool,
) -> Result<Vec<u8>> {
    backup_with_profile(
        flash,
        directory,
        serial,
        journal,
        cancel,
        allow_uniform,
        ReadProfile::default(),
    )
}

pub fn backup_with_profile<T: Transport>(
    flash: &mut Flash<'_, T>,
    directory: &Path,
    serial: &str,
    journal: &mut Journal,
    cancel: &AtomicBool,
    allow_uniform: bool,
    profile: ReadProfile,
) -> Result<Vec<u8>> {
    let started = Instant::now();
    let mut manifest = BackupManifest::new(serial);
    manifest.read_profile = Some(profile.name().into());
    manifest.read_block_flash_bytes = Some(profile.block().bytes());
    manifest.read_bitbang_baud = profile.baud().map(|r| r.argument());
    journal.update(json!({"backup_read_profile":profile.name()}))?;
    let result = (|| {
        let mut first = None;
        for n in 1..=2 {
            let pass = Instant::now();
            let data = profile.execute(flash, |flash| {
                read(
                    flash,
                    0,
                    SIZE,
                    &format!("respaldo-{n}"),
                    journal,
                    cancel,
                    profile.block(),
                )
            })?;
            manifest
                .read_pass_seconds
                .push(pass.elapsed().as_secs_f64());
            let name = format!("flash_read_{n}.bin");
            storage::save_new(&directory.join(&name), &data)?;
            manifest.files.push(BackupFile {
                name,
                sha256: storage::sha(&data),
                size_bytes: data.len(),
            });
            storage::json_atomic(&directory.join("manifest.json"), &manifest)?;
            if !allow_uniform {
                storage::validate_image(&data)?;
            }
            if let Some(previous) = &first {
                if previous != &data {
                    manifest.status = "mismatch".into();
                    bail!("Las dos lecturas del respaldo difieren; no se escribe flash");
                }
            } else {
                first = Some(data);
            }
        }
        let data = first.expect("dos lecturas completas");
        manifest.status = "matching".into();
        manifest.uniform = storage::uniform(&data);
        journal.event(
            "backup-verified",
            json!({"backup_directory":directory, "backup_sha256":storage::sha(&data),"backup_seconds":started.elapsed().as_secs_f64(),"backup_read_pass_seconds":manifest.read_pass_seconds}),
        )?;
        Ok(data)
    })();
    if let Err(e) = &result {
        manifest.error = Some(format!("{e:#}"));
    }
    // Una copia no se declara utilizable si no se completo la persistencia del manifiesto.
    let persistence = storage::json_atomic(&directory.join("manifest.json"), &manifest);
    match (result, persistence) {
        (Ok(data), Ok(())) => Ok(data),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Err(original), Err(persistence)) => Err(anyhow::anyhow!(
            "Fallo original: {original:#}; ademas fallo guardar el manifiesto: {persistence:#}"
        )),
    }
}

pub fn verify<T: Transport>(
    flash: &mut Flash<'_, T>,
    image: &[u8],
    journal: &mut Journal,
    cancel: &AtomicBool,
) -> Result<()> {
    verify_with_profile(flash, image, journal, cancel, ReadProfile::default())
}

pub fn verify_with_profile<T: Transport>(
    flash: &mut Flash<'_, T>,
    image: &[u8],
    journal: &mut Journal,
    cancel: &AtomicBool,
    profile: ReadProfile,
) -> Result<()> {
    let started = Instant::now();
    journal.update(json!({"verification_read_profile":profile.name()}))?;
    let actual = profile.execute(flash, |flash| {
        read(
            flash,
            0,
            SIZE,
            "verificacion",
            journal,
            cancel,
            profile.block(),
        )
    })?;
    journal.update(json!({"readback_sha256":storage::sha(&actual)}))?;
    flash::compare(&actual, image)?;
    journal.event(
        "image-verified",
        json!({"image_verified":true,"verification_seconds":started.elapsed().as_secs_f64()}),
    )
}

pub fn program<T: Transport>(
    flash: &mut Flash<'_, T>,
    current: &[u8],
    image: &[u8],
    journal: &mut Journal,
    cancel: &AtomicBool,
) -> Result<()> {
    program_with_profile(
        flash,
        current,
        image,
        journal,
        cancel,
        ReadProfile::default(),
    )
}

pub fn program_with_profile<T: Transport>(
    flash: &mut Flash<'_, T>,
    current: &[u8],
    image: &[u8],
    journal: &mut Journal,
    cancel: &AtomicBool,
    verification_profile: ReadProfile,
) -> Result<()> {
    program_with_options(
        flash,
        current,
        image,
        journal,
        cancel,
        verification_profile,
        verification_profile.write_options(),
    )
}

pub fn program_with_options<T: Transport>(
    flash: &mut Flash<'_, T>,
    current: &[u8],
    image: &[u8],
    journal: &mut Journal,
    cancel: &AtomicBool,
    verification_profile: ReadProfile,
    options: WriteOptions,
) -> Result<()> {
    storage::validate_image(image)?;
    let sectors = flash::changed_sectors(current, image)?;
    // Elegir explicitamente la velocidad; nunca heredar el perfil de lectura.
    speed::with_rate(flash, options.baud, |flash| {
        for _ in 0..3 {
            ensure!(
                flash.identify()? == flash::JEDEC,
                "ID inestable a la velocidad de escritura; no se borra"
            );
        }
        let writing = Instant::now();
        let mut erase_seconds = 0.0;
        let mut page_seconds = 0.0;
        let mut pages = 0usize;
        let mut data_bytes = 0usize;
        journal.event(
        "programming",
        json!({"sectors":sectors,"image_sha256":storage::sha(image),"write_bitbang_baud":options.baud.argument(),"write_libftdi_scaled_baud":options.baud.scaled_baud(),"write_profile":options.name(),"write_page_mode":options.page_mode.name()}),
    )?;
        println!("Sectores diferentes: {}/128", sectors.len());
        for (n, &address) in sectors.iter().enumerate() {
            check_cancel(cancel)?;
            journal.event("erase-sector", json!({"active_sector":address}))?;
            let erase = Instant::now();
            flash.erase_sector(address)?;
            erase_seconds += erase.elapsed().as_secs_f64();
            for page in (address..address + SECTOR).step_by(PAGE) {
                check_cancel(cancel)?;
                let content = &image[page..page + PAGE];
                if content.iter().any(|b| *b != 255) {
                    let timer = Instant::now();
                    flash.program_page_with_mode(page, content, options.page_mode)?;
                    page_seconds += timer.elapsed().as_secs_f64();
                    pages += 1;
                    data_bytes += content.len();
                }
            }
            journal.event(
                "sector-complete",
                json!({"last_completed_sector":address,"sectors_completed":n+1}),
            )?;
            println!(
                "Programacion: sector {}/{} (0x{address:05x})",
                n + 1,
                sectors.len()
            );
        }
        flash.disable_write()?;
        journal.update(json!({"programming_seconds":writing.elapsed().as_secs_f64(),"erase_operations_seconds":erase_seconds,"page_operations_seconds":page_seconds,"programmed_pages":pages,"programmed_data_bytes":data_bytes}))?;
        Ok(())
    })?;
    journal.update(json!({"write_speed_restored_to_baseline":true}))?;
    verify_with_profile(flash, image, journal, cancel, verification_profile)
}

pub fn read_to_file<T: Transport>(
    flash: &mut Flash<'_, T>,
    address: usize,
    length: usize,
    file: &Path,
    journal: &mut Journal,
    cancel: &AtomicBool,
    block: ReadBlock,
) -> Result<()> {
    journal.update(
        json!({"read_block_flash_bytes":block.bytes(), "read_max_usb_states":(block.bytes()*24).max(98)}),
    )?;
    let data = read(flash, address, length, "lectura", journal, cancel, block)?;
    storage::save_new(file, &data)?;
    journal.update(json!({"read_sha256":storage::sha(&data),"read_bytes":data.len(),"output":file}))
}
