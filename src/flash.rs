use crate::transport::Transport;
use anyhow::{Result, bail, ensure};
use std::{
    thread,
    time::{Duration, Instant},
};

pub const SIZE: usize = 524_288;
pub const SECTOR: usize = 4096;
pub const PAGE: usize = 256;
pub const JEDEC: [u8; 3] = [0xc2, 0x20, 0x13];
pub const CLK: u8 = 1;
pub const MOSI: u8 = 2;
pub const DONE: u8 = 4;
pub const NCONFIG: u8 = 8;
pub const MISO: u8 = 32;
pub const NCE: u8 = 64;
pub const CS: u8 = 128;
pub const HOLD: u8 = NCE | CS;
pub const OUTPUTS: u8 = CLK | MOSI | NCONFIG | NCE | CS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageMode {
    #[default]
    Chunked,
    Burst,
}
impl PageMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Chunked => "chunked",
            Self::Burst => "burst",
        }
    }
}

/// Cantidad de bytes de flash por intercambio. No son bytes del paquete USB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadBlock(usize);
impl ReadBlock {
    pub const DEFAULT: Self = Self(10);
    pub const FAST: Self = Self(4096);
    pub fn new(bytes: usize) -> Result<Self> {
        ensure!(
            (1..=4096).contains(&bytes),
            "Bloque de lectura fuera de 1..4096 bytes de flash"
        );
        Ok(Self(bytes))
    }
    pub fn bytes(self) -> usize {
        self.0
    }
}

pub struct Flash<'a, T: Transport> {
    pub transport: &'a mut T,
}

impl<T: Transport> Flash<'_, T> {
    /// Transaccion SPI modo 0; mantiene CS entre bloques USB de hasta 10 bytes.
    /// Cada bit usa bajo/alto/alto para compensar el retorno SYNCBB retrasado.
    fn transfer(&mut self, command: &[u8], count: usize) -> Result<Vec<u8>> {
        self.transfer_blocked(command, count, 10)
    }
    fn transfer_blocked(
        &mut self,
        command: &[u8],
        count: usize,
        block_bytes: usize,
    ) -> Result<Vec<u8>> {
        ensure!(!command.is_empty(), "Comando SPI vacio");
        let total = command
            .len()
            .checked_add(count)
            .ok_or_else(|| anyhow::anyhow!("Transaccion demasiado grande"))?;
        let mut result = Vec::with_capacity(count);
        let mut offset = 0;
        while offset < total {
            let end = (offset + block_bytes).min(total);
            let mut states = Vec::with_capacity((end - offset) * 24 + 5);
            let mut samples = Vec::with_capacity((end - offset) * 8);
            if offset == 0 {
                states.extend([HOLD, HOLD & !CS]);
            }
            for i in offset..end {
                let value = command.get(i).copied().unwrap_or(0);
                for shift in (0..8).rev() {
                    let low = (HOLD & !CS) | if value & (1 << shift) != 0 { MOSI } else { 0 };
                    states.extend([low, low | CLK, low | CLK]);
                    if i >= command.len() {
                        samples.push(states.len() - 1);
                    }
                }
            }
            if end == total {
                states.extend([HOLD & !CS, HOLD, HOLD]);
            }
            let rx = self.transport.exchange(&states)?;
            ensure!(rx.len() == states.len(), "Retorno USB incompleto");
            for byte in samples.as_chunks::<8>().0 {
                result.push(
                    byte.iter()
                        .fold(0u8, |n, &p| (n << 1) | u8::from(rx[p] & MISO != 0)),
                );
            }
            offset = end;
        }
        Ok(result)
    }
    pub fn identify(&mut self) -> Result<[u8; 3]> {
        let bytes = self.transfer(&[0x9f], 3)?;
        Ok(bytes.try_into().expect("tres bytes pedidos"))
    }
    pub fn status(&mut self) -> Result<u8> {
        Ok(self.transfer(&[0x05], 1)?[0])
    }
    pub fn wait_ready(&mut self, timeout: Duration) -> Result<u8> {
        let deadline = Instant::now() + timeout;
        loop {
            let sr = self.status()?;
            if sr & 1 == 0 {
                return Ok(sr);
            }
            ensure!(
                Instant::now() < deadline,
                "WIP no se libero dentro del tiempo permitido"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn enable_write(&mut self) -> Result<()> {
        let sr = self.wait_ready(Duration::from_secs(5))?;
        ensure!(
            sr & 0x1c == 0,
            "Flash protegida (SR={sr:02x}); no se modifican protecciones"
        );
        self.transfer(&[0x06], 0)?;
        ensure!(self.status()? & 3 == 2, "La flash no confirma WEL=1/WIP=0");
        Ok(())
    }
    pub fn disable_write(&mut self) -> Result<()> {
        self.transfer(&[0x04], 0)?;
        ensure!(self.status()? & 3 == 0, "WEL/WIP activo al terminar");
        Ok(())
    }
    pub fn erase_sector(&mut self, address: usize) -> Result<()> {
        ensure!(
            address < SIZE && address.is_multiple_of(SECTOR),
            "Sector fuera de limites o desalineado"
        );
        self.enable_write()?;
        self.transfer(
            &[
                0x20,
                (address >> 16) as u8,
                (address >> 8) as u8,
                address as u8,
            ],
            0,
        )?;
        self.wait_ready(Duration::from_secs(5))?;
        Ok(())
    }
    pub fn program_page(&mut self, address: usize, data: &[u8]) -> Result<()> {
        self.program_page_with_mode(address, data, PageMode::Chunked)
    }
    pub fn program_page_with_mode(
        &mut self,
        address: usize,
        data: &[u8],
        mode: PageMode,
    ) -> Result<()> {
        let end = address
            .checked_add(data.len())
            .ok_or_else(|| anyhow::anyhow!("Direccion desbordada"))?;
        ensure!(
            !data.is_empty()
                && data.len() <= PAGE
                && end <= SIZE
                && address / PAGE == (end - 1) / PAGE,
            "Escritura fuera de pagina o flash"
        );
        self.enable_write()?;
        let mut command = vec![
            0x02,
            (address >> 16) as u8,
            (address >> 8) as u8,
            address as u8,
        ];
        command.extend_from_slice(data);
        let block = match mode {
            PageMode::Chunked => 10,
            PageMode::Burst => command.len(),
        };
        self.transfer_blocked(&command, 0, block)?;
        self.wait_ready(Duration::from_secs(5))?;
        Ok(())
    }
    pub fn read(
        &mut self,
        address: usize,
        length: usize,
        progress: impl FnMut(usize, usize) -> Result<()>,
    ) -> Result<Vec<u8>> {
        self.read_with_block(address, length, ReadBlock::DEFAULT, progress)
    }
    pub fn read_with_block(
        &mut self,
        address: usize,
        length: usize,
        block: ReadBlock,
        mut progress: impl FnMut(usize, usize) -> Result<()>,
    ) -> Result<Vec<u8>> {
        let end = address
            .checked_add(length)
            .ok_or_else(|| anyhow::anyhow!("Direccion desbordada"))?;
        ensure!(length > 0 && end <= SIZE, "Lectura fuera de flash");
        progress(0, length)?;
        // READ continua con CS bajo entre todas las transferencias; no reenvia cabecera.
        let header = [
            0x03,
            (address >> 16) as u8,
            (address >> 8) as u8,
            address as u8,
        ];
        let mut states = vec![HOLD, HOLD & !CS];
        for value in header {
            for shift in (0..8).rev() {
                let low = (HOLD & !CS) | if value & (1 << shift) != 0 { MOSI } else { 0 };
                states.extend([low, low | CLK, low | CLK]);
            }
        }
        self.transport.exchange(&states)?;
        let mut data = Vec::with_capacity(length);
        while data.len() < length {
            let count = (length - data.len()).min(block.bytes());
            let mut states = Vec::with_capacity(count * 24);
            for _ in 0..count * 8 {
                states.extend([HOLD & !CS, (HOLD & !CS) | CLK, (HOLD & !CS) | CLK]);
            }
            let rx = self.transport.exchange(&states)?;
            ensure!(rx.len() == states.len(), "Retorno USB incompleto");
            for chunk in rx.as_chunks::<24>().0 {
                data.push((0..8).fold(0u8, |n, i| {
                    (n << 1) | u8::from(chunk[i * 3 + 2] & MISO != 0)
                }));
            }
            progress(data.len(), length)?;
        }
        self.transport.exchange(&[HOLD & !CS, HOLD, HOLD])?;
        Ok(data)
    }
}

pub fn changed_sectors(current: &[u8], image: &[u8]) -> Result<Vec<usize>> {
    ensure!(
        current.len() == SIZE && image.len() == SIZE,
        "Se requieren imagenes completas de 512 KiB"
    );
    Ok((0..SIZE)
        .step_by(SECTOR)
        .filter(|&a| current[a..a + SECTOR] != image[a..a + SECTOR])
        .collect())
}

pub fn compare(actual: &[u8], expected: &[u8]) -> Result<()> {
    if actual != expected {
        let address = actual
            .iter()
            .zip(expected)
            .position(|(a, b)| a != b)
            .unwrap_or(actual.len().min(expected.len()));
        bail!("Verificacion diferente en direccion 0x{address:05x}");
    }
    Ok(())
}
