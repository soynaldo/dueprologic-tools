use crate::pending_write::{Functions as AsyncFunctions, PendingWrite};
use anyhow::{Context, Result, bail, ensure};
use libloading::Library;
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    ptr::NonNull,
    thread,
    time::{Duration, Instant},
};

/// Umbral del camino secuencial ya validado: 128 bytes SPI x 24 estados.
pub const MAX_SYNC_STATES: usize = 3072;
/// Bloques mayores requieren drenar RX mientras sigue pendiente la escritura TX.
pub const MAX_EXCHANGE_STATES: usize = 4096 * 24;

/// Argumento de ftdi_set_baudrate con SYNCBB ya activo; no es frecuencia de GPIO.
/// libftdi multiplica este argumento por cuatro antes de calcular el divisor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitBangBaud(u32);
impl BitBangBaud {
    /// Equivale al divisor historico: 9600 antes de activar bit-bang.
    pub const BASELINE: Self = Self(2400);
    pub const FAST: Self = Self(614400);
    pub fn new(value: u32) -> Result<Self> {
        ensure!(
            (2400..=1_000_000).contains(&value),
            "Bit-bang baud fuera de 2400..1000000"
        );
        Ok(Self(value))
    }
    pub fn argument(self) -> u32 {
        self.0
    }
    pub fn scaled_baud(self) -> u32 {
        self.0 * 4
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangeStrategy {
    Sequential,
    Overlapped,
}
pub fn strategy(states: usize) -> Result<ExchangeStrategy> {
    ensure!(
        (1..=MAX_EXCHANGE_STATES).contains(&states),
        "Bloque USB fuera de 1..{MAX_EXCHANGE_STATES} estados"
    );
    Ok(if states <= MAX_SYNC_STATES {
        ExchangeStrategy::Sequential
    } else {
        ExchangeStrategy::Overlapped
    })
}

/// Una llamada devuelve una muestra por estado enviado (SYNCBB, retraso de una muestra).
pub trait Transport {
    fn mode(&mut self, mask: u8) -> Result<()>;
    fn exchange(&mut self, data: &[u8]) -> Result<Vec<u8>>;
    fn set_bitbang_baud(&mut self, _rate: BitBangBaud) -> Result<()> {
        bail!("Este transporte no admite ajuste de velocidad bit-bang")
    }
}

type New = unsafe extern "C" fn() -> *mut c_void;
type Free = unsafe extern "C" fn(*mut c_void);
type Error = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type Int = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type Open = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
type Simple = unsafe extern "C" fn(*mut c_void) -> c_int;
type Mode = unsafe extern "C" fn(*mut c_void, u8, u8) -> c_int;
type Latency = unsafe extern "C" fn(*mut c_void, u8) -> c_int;
type Data = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;

struct Api {
    new: New,
    free: Free,
    error: Error,
    interface: Int,
    open: Open,
    close: Simple,
    mode: Mode,
    baud: Int,
    latency: Latency,
    purge: Simple,
    write: Data,
    read: Data,
    async_write: AsyncFunctions,
    // Conserva cargados los simbolos hasta despues de liberar el contexto.
    _library: Library,
}

impl Api {
    fn load() -> Result<Self> {
        // SAFETY: biblioteca de sistema libftdi1; firmas cotejadas con ftdi.h 1.5.
        // El contexto opaco nunca se desreferencia desde Rust.
        unsafe {
            let lib = Library::new("libftdi1.so.2").context("Falta libftdi1.so.2 en el sistema")?;
            Ok(Self {
                new: *lib.get(b"ftdi_new\0")?,
                free: *lib.get(b"ftdi_free\0")?,
                error: *lib.get(b"ftdi_get_error_string\0")?,
                interface: *lib.get(b"ftdi_set_interface\0")?,
                open: *lib.get(b"ftdi_usb_open_string\0")?,
                close: *lib.get(b"ftdi_usb_close\0")?,
                mode: *lib.get(b"ftdi_set_bitmode\0")?,
                baud: *lib.get(b"ftdi_set_baudrate\0")?,
                latency: *lib.get(b"ftdi_set_latency_timer\0")?,
                purge: *lib.get(b"ftdi_usb_purge_buffers\0")?,
                write: *lib.get(b"ftdi_write_data\0")?,
                read: *lib.get(b"ftdi_read_data\0")?,
                async_write: AsyncFunctions {
                    submit: *lib.get(b"ftdi_write_data_submit\0")?,
                    done: *lib.get(b"ftdi_transfer_data_done\0")?,
                    cancel: *lib.get(b"ftdi_transfer_data_cancel\0")?,
                },
                _library: lib,
            })
        }
    }
}

pub fn library_available() -> bool {
    Api::load().is_ok()
}

pub struct Ftdi {
    api: Api,
    context: NonNull<c_void>,
    opened: bool,
    outputs_attempted: bool,
    bitbang_active: bool,
}

impl Ftdi {
    pub fn open(serial: &str) -> Result<Self> {
        let selector = CString::new(format!("s:0x0403:0x6010:{serial}"))?;
        let api = Api::load()?;
        // SAFETY: puntero de funcion valido mientras api conserva la biblioteca.
        let context = NonNull::new(unsafe { (api.new)() })
            .context("libftdi no pudo crear el contexto USB")?;
        let mut dev = Self {
            api,
            context,
            opened: false,
            outputs_attempted: false,
            bitbang_active: false,
        };
        // SAFETY: contexto creado por libftdi y cadena C viva durante la llamada.
        unsafe {
            dev.check((dev.api.interface)(dev.ptr(), 1), "seleccionar interfaz A")?;
            dev.check((dev.api.open)(dev.ptr(), selector.as_ptr()), "abrir FTDI")?;
            dev.opened = true;
            dev.check((dev.api.latency)(dev.ptr(), 2), "ajustar latencia")?;
            // Mantener el divisor historico. Cambiar el orden a despues de mode()
            // activaria la escala x4 de libftdi y alteraria la velocidad por defecto.
            dev.check((dev.api.baud)(dev.ptr(), 9600), "ajustar baudrate")?;
        }
        dev.mode(0)?;
        // SAFETY: contexto abierto y valido.
        unsafe {
            dev.check((dev.api.purge)(dev.ptr()), "purgar buffers")?;
        }
        Ok(dev)
    }
    fn ptr(&self) -> *mut c_void {
        self.context.as_ptr()
    }
    fn check(&self, result: c_int, operation: &str) -> Result<c_int> {
        if result < 0 {
            // SAFETY: libftdi devuelve una cadena NUL valida o NULL ligada al contexto.
            let message = unsafe {
                let p = (self.api.error)(self.ptr());
                if p.is_null() {
                    "sin detalle".into()
                } else {
                    CStr::from_ptr(p).to_string_lossy().into_owned()
                }
            };
            bail!("{operation}: libftdi {result}: {message}");
        }
        Ok(result)
    }
    fn receive(&self, length: usize) -> Result<Vec<u8>> {
        let mut result = vec![0; length];
        let mut completed = 0;
        let deadline = Instant::now() + Duration::from_secs(5);
        while completed < length {
            let left = length - completed;
            // SAFETY: contexto vivo y segmento mutable de left bytes. La API
            // sincrona de libusb procesa tambien callbacks TX del mismo contexto.
            let n = unsafe {
                self.check(
                    (self.api.read)(self.ptr(), result[completed..].as_mut_ptr(), left as c_int),
                    "leer USB",
                )?
            } as usize;
            ensure!(n <= left, "libftdi devolvio mas bytes de los solicitados");
            completed += n;
            ensure!(
                Instant::now() < deadline,
                "Tiempo agotado leyendo el retorno USB"
            );
            if n == 0 {
                thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(result)
    }
}

impl Transport for Ftdi {
    fn mode(&mut self, mask: u8) -> Result<()> {
        self.outputs_attempted |= mask != 0;
        // SAFETY: contexto vivo y modo SYNCBB 0x04 definido por libftdi.
        unsafe {
            self.check(
                (self.api.mode)(self.ptr(), mask, 0x04),
                "configurar bit-bang",
            )?;
        }
        self.bitbang_active = true;
        Ok(())
    }
    fn set_bitbang_baud(&mut self, rate: BitBangBaud) -> Result<()> {
        ensure!(
            self.bitbang_active,
            "Activar bit-bang antes de ajustar su velocidad"
        );
        // SAFETY: contexto abierto en SYNCBB; argumento acotado para evitar
        // desbordamiento del x4 que realiza libftdi. No cambia los niveles GPIO.
        unsafe {
            self.check(
                (self.api.baud)(self.ptr(), rate.argument() as c_int),
                "ajustar velocidad bit-bang",
            )?;
        }
        Ok(())
    }
    fn exchange(&mut self, data: &[u8]) -> Result<Vec<u8>> {
        if strategy(data.len())? == ExchangeStrategy::Overlapped {
            // Encolar TX sin esperar, luego drenar RX. libusb atiende los callbacks
            // de ambas direcciones durante la lectura bloqueante. No requiere hilos
            // ni acceso concurrente al contexto FTDI desde distintos threads.
            let pending = PendingWrite::submit(&self.api.async_write, self.ptr(), data)?;
            let result = self.receive(data.len());
            match result {
                Ok(rx) => {
                    pending.finish()?;
                    return Ok(rx);
                }
                Err(error) => {
                    drop(pending);
                    return Err(error);
                }
            }
        }
        // libftdi declara write_data con puntero mutable aunque no modifica la entrada.
        // Copia local evita entregar un puntero derivado de una referencia compartida.
        let mut source = data.to_vec();
        // SAFETY: buffers validos para los tamanos indicados; no retenidos por libftdi.
        let n = unsafe {
            self.check(
                (self.api.write)(self.ptr(), source.as_mut_ptr(), source.len() as c_int),
                "escribir USB",
            )?
        };
        ensure!(
            n as usize == data.len(),
            "Escritura USB incompleta; no continuar"
        );
        self.receive(data.len())
    }
}

impl Drop for Ftdi {
    fn drop(&mut self) {
        if self.opened {
            if self.outputs_attempted {
                // Un error de limpieza no impide cerrar y liberar el contexto.
                if let Err(e) = self.mode(0) {
                    eprintln!("No se pudieron soltar los pines: {e:#}");
                }
            }
            // SAFETY: contexto abierto y no liberado; se cierra una unica vez.
            unsafe {
                (self.api.close)(self.ptr());
            }
        }
        // SAFETY: contexto creado por ftdi_new; la biblioteca sigue cargada.
        unsafe {
            (self.api.free)(self.ptr());
        }
    }
}
