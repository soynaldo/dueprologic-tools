//! Opciones explicitas de escritura; los valores predeterminados siguen conservadores.
use crate::{flash::PageMode, transport::BitBangBaud};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteOptions {
    pub baud: BitBangBaud,
    pub page_mode: PageMode,
}
impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            baud: BitBangBaud::BASELINE,
            page_mode: PageMode::Chunked,
        }
    }
}
impl WriteOptions {
    pub fn name(self) -> &'static str {
        if self == Self::default() {
            "conservative"
        } else {
            "custom"
        }
    }
}
