use crate::storage;
use anyhow::{Result, ensure};
use chrono::Utc;
use fs2::FileExt;
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub struct Journal {
    pub directory: PathBuf,
    pub record: Value,
}
impl Journal {
    pub fn new(root: &Path, action: &str, serial: &str) -> Result<Self> {
        fs::create_dir_all(root)?;
        let directory = root.join(format!(
            "{}-{}",
            Utc::now().format("%Y%m%d-%H%M%S-%f"),
            std::process::id()
        ));
        fs::create_dir(&directory)?;
        let this = Self {
            directory,
            record: json!({"version":1, "tool":"dpl-rust", "tool_version":env!("CARGO_PKG_VERSION"), "action":action, "serial":serial, "started_utc":Utc::now().to_rfc3339(), "status":"started"}),
        };
        this.flush()?;
        println!("Registro: {}", this.directory.display());
        Ok(this)
    }
    pub fn update(&mut self, values: Value) -> Result<()> {
        self.record
            .as_object_mut()
            .expect("objeto interno")
            .extend(values.as_object().expect("objeto interno").clone());
        self.flush()
    }
    pub fn event(&mut self, stage: &str, values: Value) -> Result<()> {
        let mut event = values;
        event["stage"] = json!(stage);
        event["utc"] = json!(Utc::now().to_rfc3339());
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.directory.join("events.jsonl"))?;
        serde_json::to_writer(&mut file, &event)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        self.update(event)
    }
    fn flush(&self) -> Result<()> {
        storage::json_atomic(&self.directory.join("run.json"), &self.record)
    }
}

pub struct DeviceLock {
    _file: File,
}
impl DeviceLock {
    pub fn acquire(serial: &str) -> Result<Self> {
        validate_serial(serial)?;
        // SAFETY: getuid no tiene precondiciones ni modifica memoria Rust.
        let uid = unsafe { libc::getuid() };
        let path = std::env::temp_dir().join(format!("dueprologic-{uid}-{serial}.lock"));
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(path)?;
        FileExt::try_lock_exclusive(&file).map_err(|e| anyhow::anyhow!("No se obtuvo acceso exclusivo a la placa (otra instancia puede estar usandola): {e}"))?;
        Ok(Self { _file: file })
    }
}

pub fn validate_serial(serial: &str) -> Result<()> {
    ensure!(
        !serial.is_empty()
            && serial.len() <= 128
            && serial
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        "Numero de serie invalido"
    );
    Ok(())
}
