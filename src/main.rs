use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use dueprologic::{
    benchmark, board,
    flash::{Flash, PageMode, ReadBlock, SIZE},
    journal::{DeviceLock, Journal, validate_serial},
    profile::ReadProfile,
    programming::WriteOptions,
    speed, storage,
    transport::{self, BitBangBaud, Ftdi},
    workflow,
};
use serde_json::{Value, json};
use std::{
    ffi::CString,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Parser)]
#[command(
    name = "dpl",
    version,
    about = "Comunicacion Linux con DueProLogic por FT2232H. Entrada de programacion: binario SPI listo para escribir."
)]
struct Cli {
    #[arg(
        long,
        global = true,
        default_value = "FTBMUYTF",
        help = "Serie FTDI de una placa con el perfil validado"
    )]
    serial: String,
    #[arg(
        long,
        global = true,
        default_value = ".dpl/runs",
        help = "Directorio de registros"
    )]
    runs: PathBuf,
    #[arg(
        long,
        global = true,
        value_enum,
        default_value = "fast",
        help = "Perfil de rendimiento para lectura y escritura"
    )]
    profile: ReadProfileArg,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Diagnostico pasivo de USB, permisos y biblioteca; no abre el FTDI.
    Doctor,
    /// Identificar flash, leer estado y comprobar recarga.
    Probe,
    /// Validar un binario SPI o un respaldo local, sin USB.
    Inspect { source: PathBuf },
    /// Leer un rango de flash a un archivo NUEVO, sin escribir memoria.
    Read {
        output: PathBuf,
        #[arg(long, default_value="0", value_parser=parse_number)]
        offset: usize,
        #[arg(long, default_value="524288", value_parser=parse_number)]
        length: usize,
        #[arg(long, value_parser=clap::value_parser!(u16).range(1..=4096), help_heading="Ajustes avanzados", help="Sobrescribir bloque de lectura del perfil")]
        block_bytes: Option<u16>,
        #[arg(long, value_parser=clap::value_parser!(u32).range(2400..=1000000), help_heading="Ajustes avanzados", help="Sobrescribir argumento libftdi del perfil; no es frecuencia GPIO en Hz")]
        bitbang_baud: Option<u32>,
    },
    /// Medir bloques de lectura y comparar cada pasada con una imagen SPI conocida.
    BenchRead {
        reference: PathBuf,
        #[arg(long, default_value="0", value_parser=parse_number)]
        offset: usize,
        #[arg(long, default_value="16384", value_parser=parse_number)]
        length: usize,
        #[arg(long, value_delimiter=',', default_value="10,20,40,80,128", value_parser=clap::value_parser!(u16).range(1..=4096))]
        blocks: Vec<u16>,
        #[arg(long, default_value="3", value_parser=clap::value_parser!(u8).range(1..=10))]
        repeats: u8,
    },
    /// Barrer velocidades de bit-bang con bloque fijo y referencia conocida.
    BenchSpeed {
        reference: PathBuf,
        #[arg(long, default_value="0", value_parser=parse_number)]
        offset: usize,
        #[arg(long, default_value="16384", value_parser=parse_number)]
        length: usize,
        #[arg(long, default_value="4096",value_parser=clap::value_parser!(u16).range(1..=4096))]
        block_bytes: u16,
        #[arg(long,value_delimiter=',',default_value="2400,4800,9600,19200,38400,76800,153600",value_parser=clap::value_parser!(u32).range(2400..=1000000))]
        rates: Vec<u32>,
        #[arg(long,default_value="3",value_parser=clap::value_parser!(u8).range(1..=10))]
        repeats: u8,
    },
    /// Crear dos lecturas completas e identicas en una carpeta NUEVA.
    Backup {
        destination: PathBuf,
        #[arg(long, value_enum, hide = true)]
        read_profile: Option<ReadProfileArg>,
    },
    /// Programar binario SPI de 512 KiB. Sin --execute solo muestra el plan.
    Program {
        image: PathBuf,
        #[arg(
            long,
            help = "Carpeta NUEVA para dos respaldos previos del estado actual"
        )]
        backup: Option<PathBuf>,
        #[arg(long)]
        execute: bool,
        #[arg(long)]
        expect_sha256: Option<String>,
        #[arg(long, value_enum, hide = true)]
        read_profile: Option<ReadProfileArg>,
        #[arg(long,value_parser=clap::value_parser!(u32).range(2400..=1000000),help_heading="Ajustes avanzados",help="Sobrescribir argumento de escritura del perfil")]
        write_bitbang_baud: Option<u32>,
        #[arg(
            long,
            value_enum,
            help_heading = "Ajustes avanzados",
            help = "Sobrescribir modo de pagina del perfil"
        )]
        write_page_mode: Option<PageModeArg>,
    },
    /// Comparar la flash completa con el binario SPI indicado.
    Verify {
        image: PathBuf,
        #[arg(long)]
        expect_sha256: Option<String>,
        #[arg(long, value_enum, hide = true)]
        read_profile: Option<ReadProfileArg>,
    },
    /// Recuperar dos copias validadas. Sin --execute solo muestra el plan.
    Restore {
        source: PathBuf,
        #[arg(long, help = "Carpeta NUEVA donde conservar el contenido actual")]
        backup: Option<PathBuf>,
        #[arg(long)]
        execute: bool,
        #[arg(long, value_enum, hide = true)]
        read_profile: Option<ReadProfileArg>,
        #[arg(long,value_parser=clap::value_parser!(u32).range(2400..=1000000),help_heading="Ajustes avanzados")]
        write_bitbang_baud: Option<u32>,
        #[arg(long, value_enum, help_heading = "Ajustes avanzados")]
        write_page_mode: Option<PageModeArg>,
    },
    /// Liberar el bus y solicitar recarga; no restaura bytes anteriores.
    Reload,
}

#[derive(Clone, Copy, ValueEnum)]
enum ReadProfileArg {
    Conservative,
    Fast,
}
#[derive(Clone, Copy, ValueEnum)]
enum PageModeArg {
    Chunked,
    Burst,
}
impl From<PageModeArg> for PageMode {
    fn from(value: PageModeArg) -> Self {
        match value {
            PageModeArg::Chunked => Self::Chunked,
            PageModeArg::Burst => Self::Burst,
        }
    }
}
impl From<ReadProfileArg> for ReadProfile {
    fn from(value: ReadProfileArg) -> Self {
        match value {
            ReadProfileArg::Conservative => Self::Conservative,
            ReadProfileArg::Fast => Self::Fast,
        }
    }
}

fn parse_number(s: &str) -> std::result::Result<usize, String> {
    if let Some(hex) = s.strip_prefix("0x") {
        usize::from_str_radix(hex, 16)
    } else {
        s.parse()
    }
    .map_err(|e| e.to_string())
}
fn read_field(root: &Path, name: &str) -> Option<String> {
    fs::read_to_string(root.join(name))
        .ok()
        .map(|s| s.trim().into())
}
fn doctor(serial: &str) -> Result<Value> {
    let mut devices = Vec::new();
    for entry in fs::read_dir("/sys/bus/usb/devices")? {
        let path = entry?.path();
        if read_field(&path, "idVendor").as_deref() != Some("0403")
            || read_field(&path, "idProduct").as_deref() != Some("6010")
        {
            continue;
        }
        let bus: u16 = read_field(&path, "busnum")
            .context("Bus USB ausente")?
            .parse()?;
        let dev: u16 = read_field(&path, "devnum")
            .context("Numero USB ausente")?
            .parse()?;
        let node = format!("/dev/bus/usb/{bus:03}/{dev:03}");
        let cnode = CString::new(node.as_str())?;
        // SAFETY: cadena C NUL valida durante access; no se abre ni modifica el dispositivo.
        let access = unsafe { libc::access(cnode.as_ptr(), libc::R_OK | libc::W_OK) } == 0;
        devices.push(json!({"sysfs":path,"node":node,"serial":read_field(&path,"serial"),"product":read_field(&path,"product"),"speed":read_field(&path,"speed"),"read_write_access":access}));
    }
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"implementation":"Rust","profile":storage::PROFILE,"expected_serial":serial,"libftdi1_available":transport::library_available(),"devices":devices,"usb_opened":false,"channel":"A","flash_size_bytes":SIZE,"jedec":"c2 20 13"}),
    )
}

fn run(cli: Cli, cancel: &AtomicBool) -> Result<()> {
    validate_serial(&cli.serial)?;
    let profile = ReadProfile::from(cli.profile);
    if matches!(cli.command, Command::Doctor) {
        println!("{}", serde_json::to_string_pretty(&doctor(&cli.serial)?)?);
        return Ok(());
    }
    if let Command::Inspect { source } = &cli.command {
        let data = if source.is_dir() {
            storage::backup(source)?
        } else {
            storage::image(source, None)?
        };
        println!(
            "{}",
            json!({"valid":true,"size_bytes":data.len(),"sha256":storage::sha(&data),"source":source})
        );
        return Ok(());
    }
    let image = match &cli.command {
        Command::Program {
            image,
            expect_sha256,
            ..
        }
        | Command::Verify {
            image,
            expect_sha256,
            ..
        } => Some(storage::image(image, expect_sha256.as_deref())?),
        Command::Restore { source, .. } => Some(storage::backup(source)?),
        Command::BenchRead { reference, .. } | Command::BenchSpeed { reference, .. } => {
            Some(storage::image(reference, None)?)
        }
        _ => None,
    };
    let backup = match &cli.command {
        Command::Backup { destination, .. } => Some(destination),
        Command::Program { backup, .. } | Command::Restore { backup, .. } => backup.as_ref(),
        _ => None,
    };
    if let Some(data) = &image {
        println!(
            "Imagen SPI: {} bytes; SHA-256 {}",
            data.len(),
            storage::sha(data)
        );
    }
    let selected_read_profile = match &cli.command {
        Command::Backup { read_profile, .. }
        | Command::Verify { read_profile, .. }
        | Command::Program { read_profile, .. }
        | Command::Restore { read_profile, .. } => {
            Some(read_profile.map(ReadProfile::from).unwrap_or(profile))
        }
        _ => None,
    };
    let selected_write_options = match &cli.command {
        Command::Program {
            write_bitbang_baud,
            write_page_mode,
            ..
        }
        | Command::Restore {
            write_bitbang_baud,
            write_page_mode,
            ..
        } => Some(WriteOptions {
            baud: write_bitbang_baud
                .map(BitBangBaud::new)
                .transpose()?
                .unwrap_or(profile.write_options().baud),
            page_mode: write_page_mode
                .map(PageMode::from)
                .unwrap_or(profile.write_options().page_mode),
        }),
        _ => None,
    };
    let is_benchmark = matches!(
        cli.command,
        Command::BenchRead { .. } | Command::BenchSpeed { .. }
    );
    if is_benchmark {
        println!("Medicion: parametros propios del ensayo");
    } else {
        println!("Perfil: {}", profile.name());
    }
    if let Some(profile) = selected_read_profile {
        println!("Perfil de lectura: {}", profile.name());
        if matches!(
            cli.command,
            Command::Program { .. } | Command::Restore { .. }
        ) {
            let options = selected_write_options.expect("opciones de escritura");
            if options == WriteOptions::CONSERVATIVE {
                println!("Escritura: conservadora");
            } else if options == WriteOptions::FAST {
                println!("Escritura: fast (argumento API 614400, pagina burst)");
            } else {
                println!(
                    "Escritura personalizada: argumento API {}, pagina {}",
                    options.baud.argument(),
                    options.page_mode.name()
                );
            }
        }
    }
    if matches!(
        cli.command,
        Command::Program { execute: false, .. } | Command::Restore { execute: false, .. }
    ) {
        println!(
            "Plan: identificar, guardar dos lecturas del estado actual, modificar sectores diferentes, verificar 512 KiB y comprobar CONF_DONE."
        );
        println!("Sin acceso USB. Para escribir: --execute --backup CARPETA_NUEVA");
        return Ok(());
    }
    if matches!(
        cli.command,
        Command::Program { .. } | Command::Restore { .. }
    ) && backup.is_none()
    {
        bail!("Para escribir se requiere --backup CARPETA_NUEVA");
    }
    if let Some(path) = backup {
        ensure!(!path.exists(), "La carpeta de respaldo ya existe");
    }
    if let Command::Read {
        output,
        offset,
        length,
        ..
    } = &cli.command
    {
        ensure!(!output.exists(), "El archivo de salida ya existe");
        ensure!(
            *length > 0 && offset.checked_add(*length).is_some_and(|end| end <= SIZE),
            "Lectura fuera de flash"
        );
        if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
            ensure!(parent.is_dir(), "La carpeta de salida no existe");
        }
    }
    let benchmark_config = if let Command::BenchRead {
        offset,
        length,
        blocks,
        repeats,
        ..
    } = &cli.command
    {
        let config = benchmark::Config {
            address: *offset,
            length: *length,
            blocks: blocks
                .iter()
                .map(|b| ReadBlock::new(*b as usize))
                .collect::<Result<Vec<_>>>()?,
            repeats: *repeats,
        };
        config.validate()?;
        Some(config)
    } else {
        None
    };
    let speed_config = if let Command::BenchSpeed {
        offset,
        length,
        block_bytes,
        rates,
        repeats,
        ..
    } = &cli.command
    {
        let config = speed::Config {
            address: *offset,
            length: *length,
            block: ReadBlock::new(*block_bytes as usize)?,
            rates: rates
                .iter()
                .map(|v| BitBangBaud::new(*v))
                .collect::<Result<Vec<_>>>()?,
            repeats: *repeats,
        };
        config.validate()?;
        Some(config)
    } else {
        None
    };
    let action = match cli.command {
        Command::Probe => "probe",
        Command::Read { .. } => "read",
        Command::Backup { .. } => "backup",
        Command::Program { .. } => "program",
        Command::Verify { .. } => "verify",
        Command::Restore { .. } => "restore",
        Command::Reload => "reload",
        Command::BenchRead { .. } => "bench-read",
        Command::BenchSpeed { .. } => "bench-speed",
        _ => unreachable!(),
    };
    let mut journal = Journal::new(&cli.runs, action, &cli.serial)?;
    journal.update(
        json!({"performance_profile":if is_benchmark {"benchmark"} else {profile.name()}}),
    )?;
    if let Some(profile) = selected_read_profile {
        journal.update(json!({"selected_read_profile":profile.name()}))?;
    }
    if let Some(options) = selected_write_options {
        journal.update(json!({"selected_write_bitbang_baud":options.baud.argument(),"selected_write_page_mode":options.page_mode.name()}))?;
    }
    let result: Result<()> = (|| {
        workflow::check_cancel(cancel)?;
        let _lock = DeviceLock::acquire(&cli.serial)?;
        if let Some(path) = backup {
            workflow::reserve_backup(path, &cli.serial)?;
        }
        let mut dev = Ftdi::open(&cli.serial)?;
        board::with_flash(&mut dev, |flash: &mut Flash<'_, Ftdi>, ident| {
            workflow::check_cancel(cancel)?;
            let sr = flash.status()?;
            ensure!(sr & 1 == 0, "La memoria esta ocupada");
            journal.event("identified",json!({"jedec_id":format!("{:02x} {:02x} {:02x}",ident[0],ident[1],ident[2]),"status_register_before":sr}))?;
            println!(
                "ID: {:02x} {:02x} {:02x}; registro de estado: {sr:02x}",
                ident[0], ident[1], ident[2]
            );
            match &cli.command {
                Command::Probe | Command::Reload => {}
                Command::Read {
                    output,
                    offset,
                    length,
                    block_bytes,
                    bitbang_baud,
                } => {
                    let rate = bitbang_baud
                        .map(BitBangBaud::new)
                        .transpose()?
                        .or(profile.baud());
                    let block = block_bytes
                        .map(|b| ReadBlock::new(b as usize))
                        .transpose()?
                        .unwrap_or(profile.block());
                    if let Some(rate) = rate {
                        journal.update(json!({"requested_bitbang_baud":rate.argument(),"libftdi_scaled_baud":rate.scaled_baud(),"baud_configured_after_bitbang":true}))?;
                    }
                    let mut operation = |flash: &mut Flash<'_, Ftdi>| {
                        workflow::read_to_file(
                            flash,
                            *offset,
                            *length,
                            output,
                            &mut journal,
                            cancel,
                            block,
                        )
                    };
                    if let Some(rate) = rate {
                        speed::with_rate(flash, rate, operation)?;
                        journal.update(json!({"speed_restored_to_baseline":true}))?;
                    } else {
                        operation(flash)?;
                    }
                }
                Command::BenchSpeed { .. } => {
                    speed::run(
                        flash,
                        image.as_deref().expect("referencia validada"),
                        speed_config.as_ref().expect("configuracion validada"),
                        &mut journal,
                        cancel,
                    )?;
                }
                Command::BenchRead { .. } => {
                    benchmark::run(
                        flash,
                        image.as_deref().expect("referencia validada"),
                        benchmark_config.as_ref().expect("configuracion validada"),
                        &mut journal,
                        cancel,
                    )?;
                }
                Command::Backup {
                    destination,
                    read_profile,
                } => {
                    workflow::backup_with_profile(
                        flash,
                        destination,
                        &cli.serial,
                        &mut journal,
                        cancel,
                        false,
                        read_profile.map(ReadProfile::from).unwrap_or(profile),
                    )?;
                }
                Command::Verify { read_profile, .. } => workflow::verify_with_profile(
                    flash,
                    image.as_deref().expect("imagen validada"),
                    &mut journal,
                    cancel,
                    read_profile.map(ReadProfile::from).unwrap_or(profile),
                )?,
                Command::Program { read_profile, .. } | Command::Restore { read_profile, .. } => {
                    ensure!(
                        sr & 0x1c == 0,
                        "Flash protegida; no se modifican protecciones"
                    );
                    let current = workflow::backup_with_profile(
                        flash,
                        backup.expect("respaldo requerido"),
                        &cli.serial,
                        &mut journal,
                        cancel,
                        matches!(cli.command, Command::Restore { .. }),
                        read_profile.map(ReadProfile::from).unwrap_or(profile),
                    )?;
                    workflow::program_with_options(
                        flash,
                        &current,
                        image.as_deref().expect("imagen validada"),
                        &mut journal,
                        cancel,
                        read_profile.map(ReadProfile::from).unwrap_or(profile),
                        selected_write_options.expect("opciones validadas"),
                    )?;
                }
                _ => unreachable!(),
            }
            Ok(())
        })?;
        journal.update(json!({"conf_done_after_reload":true}))?;
        println!("CONF_DONE alto tras recarga.");
        Ok(())
    })();
    let ended = chrono::Utc::now().to_rfc3339();
    match result {
        Ok(()) => journal.update(json!({"status":"success","ended_utc":ended})),
        Err(e) => {
            let status = if cancel.load(Ordering::Relaxed) {
                "interrupted"
            } else {
                "failed"
            };
            if let Err(log) =
                journal.update(json!({"status":status,"error":format!("{e:#}"),"ended_utc":ended}))
            {
                eprintln!("Ademas fallo guardar el registro: {log:#}");
            }
            Err(e)
        }
    }
}
fn main() {
    let cli = Cli::parse();
    let cancel = Arc::new(AtomicBool::new(false));
    let signal = cancel.clone();
    if let Err(e) = ctrlc::set_handler(move || {
        signal.store(true, Ordering::Relaxed);
    }) {
        eprintln!("No se pudo instalar el manejador Ctrl-C: {e}");
        std::process::exit(1);
    }
    if let Err(e) = run(cli, &cancel) {
        eprintln!("ERROR: {e:#}");
        std::process::exit(if cancel.load(Ordering::Relaxed) {
            130
        } else {
            1
        });
    }
}
