use crate::flash::{SIZE, compare};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path},
};

pub const PROFILE: &str = "dueprologic-ft2232h-mx25v4006e";

pub fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn uniform(data: &[u8]) -> bool {
    data.iter().all(|n| *n == 0) || data.iter().all(|n| *n == 255)
}
pub fn validate_image(data: &[u8]) -> Result<()> {
    ensure!(
        data.len() == SIZE,
        "La imagen debe contener exactamente {SIZE} bytes SPI"
    );
    ensure!(
        !uniform(data),
        "Se rechaza una imagen uniforme 00/FF como configuracion FPGA"
    );
    Ok(())
}
pub fn image(path: &Path, expected: Option<&str>) -> Result<Vec<u8>> {
    let data = fs::read(path).with_context(|| format!("Leer imagen {}", path.display()))?;
    validate_image(&data)?;
    if let Some(expected) = expected {
        ensure!(
            sha(&data).eq_ignore_ascii_case(expected),
            "El SHA-256 no coincide con el esperado"
        );
    }
    Ok(data)
}

pub fn save_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub fn json_atomic(path: &Path, data: &impl Serialize) -> Result<()> {
    let temporary = path.with_extension("json.tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temporary)?;
    serde_json::to_writer_pretty(&mut file, data)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupFile {
    pub name: String,
    pub sha256: String,
    pub size_bytes: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupManifest {
    #[serde(default)]
    pub version: u32,
    pub utc: String,
    pub jedec_id: String,
    pub size_bytes: usize,
    pub status: String,
    pub files: Vec<BackupFile>,
    pub profile: Option<String>,
    pub serial: Option<String>,
    #[serde(default)]
    pub uniform: bool,
    pub error: Option<String>,
    pub read_profile: Option<String>,
    pub read_block_flash_bytes: Option<usize>,
    pub read_bitbang_baud: Option<u32>,
    #[serde(default)]
    pub read_pass_seconds: Vec<f64>,
}
impl BackupManifest {
    pub fn new(serial: &str) -> Self {
        Self {
            version: 1,
            utc: chrono::Utc::now().to_rfc3339(),
            jedec_id: "c2 20 13".into(),
            size_bytes: SIZE,
            status: "incomplete".into(),
            files: Vec::new(),
            profile: Some(PROFILE.into()),
            serial: Some(serial.into()),
            uniform: false,
            error: None,
            read_profile: None,
            read_block_flash_bytes: None,
            read_bitbang_baud: None,
            read_pass_seconds: Vec::new(),
        }
    }
}

pub fn backup(directory: &Path) -> Result<Vec<u8>> {
    let manifest: BackupManifest =
        serde_json::from_slice(&fs::read(directory.join("manifest.json"))?)
            .context("Manifiesto de respaldo invalido")?;
    ensure!(
        manifest.status == "matching"
            && manifest.jedec_id == "c2 20 13"
            && manifest.size_bytes == SIZE,
        "Respaldo incompleto o perfil incompatible"
    );
    ensure!(
        manifest.profile.as_deref().is_none_or(|p| p == PROFILE),
        "Perfil del respaldo incompatible"
    );
    ensure!(
        manifest.files.len() == 2 && manifest.files[0].name != manifest.files[1].name,
        "Se requieren dos lecturas independientes"
    );
    let mut copies = Vec::new();
    for item in &manifest.files {
        let mut parts = Path::new(&item.name).components();
        ensure!(
            matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none(),
            "Ruta de archivo invalida en respaldo"
        );
        let file = directory.join(&item.name);
        ensure!(
            !fs::symlink_metadata(&file)?.file_type().is_symlink(),
            "No se permiten archivos enlazados en respaldo"
        );
        let bytes = fs::read(file)?;
        ensure!(
            bytes.len() == SIZE && item.size_bytes == SIZE && sha(&bytes) == item.sha256,
            "Tamano/hash de respaldo incorrecto"
        );
        copies.push(bytes);
    }
    compare(&copies[0], &copies[1])?;
    validate_image(&copies[0])?;
    Ok(copies.remove(0))
}
