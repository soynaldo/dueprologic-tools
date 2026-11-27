//! Escritura rapida por defecto, con alternativa conservadora y ajustes explicitos.
use crate::{flash::PageMode, transport::BitBangBaud};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteOptions {
    pub baud: BitBangBaud,
    pub page_mode: PageMode,
}
impl Default for WriteOptions {
    fn default() -> Self {
        Self::FAST
    }
}
impl WriteOptions {
    pub const FAST: Self = Self {
        baud: BitBangBaud::FAST,
        page_mode: PageMode::Burst,
    };
    pub const CONSERVATIVE: Self = Self {
        baud: BitBangBaud::BASELINE,
        page_mode: PageMode::Chunked,
    };
    pub fn name(self) -> &'static str {
        if self == Self::CONSERVATIVE {
            "conservative"
        } else if self == Self::FAST {
            "fast"
        } else {
            "custom"
        }
    }
}
