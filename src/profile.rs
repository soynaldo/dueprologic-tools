//! Perfiles de lectura; la velocidad de escritura se fija por separado.
use crate::{
    flash::{Flash, JEDEC, ReadBlock},
    speed,
    transport::{BitBangBaud, Transport},
};
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadProfile {
    #[default]
    Conservative,
    Fast,
}
impl ReadProfile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Conservative => "conservative",
            Self::Fast => "fast",
        }
    }
    pub fn block(self) -> ReadBlock {
        match self {
            Self::Conservative => ReadBlock::DEFAULT,
            Self::Fast => ReadBlock::new(4096).expect("constante validada"),
        }
    }
    pub fn baud(self) -> Option<BitBangBaud> {
        match self {
            Self::Conservative => None,
            Self::Fast => Some(BitBangBaud::new(614400).expect("constante validada")),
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
