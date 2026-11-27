use crate::{flash::*, transport::Transport};
use anyhow::{Result, anyhow, ensure};
use std::{thread, time::Duration};

fn release<T: Transport>(dev: &mut T) -> Result<()> {
    let mut errors = Vec::new();
    // Todos los pasos se intentan aun si una solicitud USB falla.
    for result in [
        dev.mode(NCONFIG | NCE),
        dev.exchange(&[0, 0]).map(|_| ()),
        dev.exchange(&[NCONFIG, NCONFIG]).map(|_| ()),
    ] {
        if let Err(e) = result {
            errors.push(format!("{e:#}"));
        }
    }
    thread::sleep(Duration::from_millis(500));
    if let Err(e) = dev.mode(0) {
        errors.push(format!("{e:#}"));
    }
    ensure!(
        errors.is_empty(),
        "No se pudo liberar/recargar la placa: {}",
        errors.join("; ")
    );
    Ok(())
}

/// Toda operacion termina con liberacion del bus; no restaura bytes de flash.
pub fn with_flash<T: Transport, R>(
    dev: &mut T,
    action: impl FnOnce(&mut Flash<'_, T>, [u8; 3]) -> Result<R>,
) -> Result<R> {
    let original = (|| {
        dev.exchange(&[HOLD | NCONFIG; 3])?;
        dev.mode(NCONFIG)?;
        dev.exchange(&[HOLD; 3])?;
        thread::sleep(Duration::from_millis(20));
        let rx = dev.exchange(&[HOLD; 3])?;
        ensure!(
            rx.last().is_some_and(|n| n & DONE == 0),
            "CONF_DONE sigue alto con nCONFIG bajo; no se envia SPI"
        );
        dev.mode(OUTPUTS)?;
        dev.exchange(&[HOLD; 3])?;
        let mut flash = Flash { transport: dev };
        let ids = [flash.identify()?, flash.identify()?, flash.identify()?];
        ensure!(
            ids.iter().all(|id| *id == JEDEC),
            "ID incompatible o inestable: {ids:02x?}"
        );
        action(&mut flash, ids[0])
    })();
    let cleanup = release(dev);
    let result = match (original, cleanup) {
        (Ok(v), Ok(())) => Ok(v),
        (Err(e), Ok(())) => Err(e),
        (Ok(_), Err(e)) => Err(e),
        (Err(e), Err(c)) => Err(anyhow!(
            "Fallo original: {e:#}; ademas fallo la limpieza: {c:#}"
        )),
    }?;
    let rx = dev.exchange(&[NCONFIG; 3])?;
    ensure!(
        rx.last().is_some_and(|n| n & DONE != 0),
        "CONF_DONE no subio despues de recargar"
    );
    Ok(result)
}
