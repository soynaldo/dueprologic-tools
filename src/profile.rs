//! Perfil unificado para lectura y escritura. Fast es el funcionamiento normal.
use crate::{
    flash::{Flash, JEDEC, ReadBlock},
    programming::WriteOptions,
    speed,
    transport::{BitBangBaud, Transport},
};
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    Conservative,
    #[default]
    Fast,
}
/// Alias compatible con clientes de las versiones anteriores.
pub type ReadProfile = Profile;
impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Conservative => "conservative",
            Self::Fast => "fast",
        }
    }
    pub fn block(self) -> ReadBlock {
        match self {
            Self::Conservative => ReadBlock::DEFAULT,
            Self::Fast => ReadBlock::FAST,
        }
    }
    pub fn baud(self) -> Option<BitBangBaud> {
        match self {
            Self::Conservative => None,
            Self::Fast => Some(BitBangBaud::FAST),
        }
    }
    pub fn write_options(self) -> WriteOptions {
        match self {
            Self::Fast => WriteOptions::FAST,
            Self::Conservative => WriteOptions::CONSERVATIVE,
        }
    }
    pub fn execute<T: Transport, R>(
        self,
        flash: &mut Flash<'_, T>,
        action: impl FnOnce(&mut Flash<'_, T>) -> Result<R>,
    ) -> Result<R> {
        match self.baud() {
            None => action(flash),
            Some(rate) => speed::with_rate(flash, rate, |flash| {
                for _ in 0..3 {
                    ensure!(
                        flash.identify()? == JEDEC,
                        "ID inestable en perfil rapido; se cancela la lectura"
                    );
                }
                action(flash)
            }),
        }
    }
}
