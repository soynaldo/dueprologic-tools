use anyhow::{Result, bail, ensure};
use dueprologic::{flash::*, transport::Transport};

/// Modelo independiente que muestrea MOSI en flanco ascendente y produce MISO
/// en el descendente. Retorno FTDI retrasado un estado, como el hardware.
pub struct Model {
    pub baud_arguments: Vec<u32>,
    pub command_bauds: Vec<(u8, Option<u32>)>,
    pub fail_baud: Option<u32>,
    pub max_states: usize,
    pub exchange_calls: usize,
    pub memory: Vec<u8>,
    pub commands: Vec<Vec<u8>>,
    pub modes: Vec<u8>,
    pub sr: u8,
    pub stuck_done: bool,
    pub fail_spi: bool,
    pub fail_cleanup: bool,
    pub corrupt_second_read: bool,
    pub reads: usize,
    mask: u8,
    level: u8,
    miso: bool,
    bits: usize,
    incoming: u8,
    command: Vec<u8>,
    op: u8,
    address: usize,
}
impl Model {
    pub fn new() -> Self {
        Self {
            baud_arguments: Vec::new(),
            command_bauds: Vec::new(),
            fail_baud: None,
            max_states: 0,
            exchange_calls: 0,
            memory: (0..SIZE)
                .map(|n| (n as u8).wrapping_mul(37).wrapping_add(11))
                .collect(),
            commands: Vec::new(),
            modes: Vec::new(),
            sr: 0,
            stuck_done: false,
            fail_spi: false,
            fail_cleanup: false,
            corrupt_second_read: false,
            reads: 0,
            mask: 0,
            level: HOLD | NCONFIG,
            miso: false,
            bits: 0,
            incoming: 0,
            command: Vec::new(),
            op: 0,
            address: 0,
        }
    }
    fn finish(&mut self) -> Result<()> {
        let c = self.command.clone();
        ensure!(!c.is_empty(), "Transaccion SPI incompleta");
        self.commands.push(c.clone());
        self.command_bauds
            .push((self.op, self.baud_arguments.last().copied()));
        match self.op {
            6 => self.sr |= 2,
            4 => self.sr &= !2,
            0x20 => {
                ensure!(
                    self.sr & 2 != 0 && self.address.is_multiple_of(SECTOR),
                    "Borrado invalido en modelo"
                );
                self.memory[self.address..self.address + SECTOR].fill(255);
                self.sr &= !2;
            }
            2 => {
                ensure!(
                    self.sr & 2 != 0
                        && c.len() > 4
                        && self.address / PAGE == (self.address + c.len() - 5) / PAGE,
                    "Pagina invalida en modelo"
                );
                for (i, b) in c[4..].iter().enumerate() {
                    self.memory[self.address + i] &= b;
                }
                self.sr &= !2;
            }
            3 | 5 | 0x9f => {}
            _ => bail!("Comando inesperado en modelo: {:02x}", self.op),
        }
        Ok(())
    }
}
impl Transport for Model {
    fn set_bitbang_baud(&mut self, rate: dueprologic::transport::BitBangBaud) -> Result<()> {
        self.baud_arguments.push(rate.argument());
        ensure!(
            self.fail_baud != Some(rate.argument()),
            "ajuste de velocidad simulado fallido"
        );
        Ok(())
    }
    fn mode(&mut self, mask: u8) -> Result<()> {
        if self.fail_cleanup && self.mask == OUTPUTS && mask == NCONFIG | NCE {
            bail!("limpieza simulada fallida");
        }
        self.mask = mask;
        self.modes.push(mask);
        Ok(())
    }
    fn exchange(&mut self, states: &[u8]) -> Result<Vec<u8>> {
        self.max_states = self.max_states.max(states.len());
        self.exchange_calls += 1;
        ensure!(
            states.len() <= dueprologic::transport::MAX_EXCHANGE_STATES,
            "FIFO excedida"
        );
        if self.fail_spi && self.mask == OUTPUTS && states.len() > 10 {
            bail!("USB simulado perdido");
        }
        let mut answer = Vec::new();
        for &value in states {
            let mut pins = self.level & !(MISO | DONE);
            if self.miso {
                pins |= MISO;
            }
            if self.stuck_done || self.level & NCONFIG != 0 {
                pins |= DONE;
            }
            answer.push(pins);
            let old = self.level;
            self.level = value;
            if self.mask != OUTPUTS {
                continue;
            }
            if old & CS != 0 && value & CS == 0 {
                self.bits = 0;
                self.incoming = 0;
                self.command.clear();
                self.op = 0;
                self.address = 0;
            }
            if value & CS == 0 && old & CLK == 0 && value & CLK != 0 {
                self.incoming = (self.incoming << 1) | u8::from(value & MOSI != 0);
                self.bits += 1;
                if self.bits.is_multiple_of(8) {
                    self.command.push(self.incoming);
                    self.incoming = 0;
                    if self.command.len() == 1 {
                        self.op = self.command[0];
                        if self.op == 3 {
                            self.reads += 1;
                            if self.corrupt_second_read && self.reads == 2 {
                                self.memory[200] ^= 1;
                            }
                        }
                    }
                    if self.command.len() == 4 && matches!(self.op, 3 | 2 | 0x20) {
                        self.address = ((self.command[1] as usize) << 16)
                            | ((self.command[2] as usize) << 8)
                            | self.command[3] as usize;
                    }
                }
            }
            if value & CS == 0 && old & CLK != 0 && value & CLK == 0 {
                let start = if self.op == 3 { 32 } else { 8 };
                if self.bits >= start {
                    let bit = self.bits - start;
                    let byte = match self.op {
                        0x9f => JEDEC.get(bit / 8).copied().unwrap_or(0),
                        5 => self.sr,
                        3 => self
                            .memory
                            .get(self.address + bit / 8)
                            .copied()
                            .unwrap_or(0),
                        _ => 0,
                    };
                    self.miso = byte & (1 << (7 - bit % 8)) != 0;
                }
            }
            if old & CS == 0 && value & CS != 0 {
                self.finish()?;
            }
        }
        Ok(answer)
    }
}
