//! Propiedad del buffer de una escritura libftdi asincrona.
//! El buffer vive hasta `done` o hasta que `cancel` confirma la cancelacion.
use anyhow::{Result, ensure};
use std::{
    ffi::{c_int, c_void},
    ptr::NonNull,
};

pub(crate) type Submit = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> *mut c_void;
pub(crate) type Done = unsafe extern "C" fn(*mut c_void) -> c_int;
pub(crate) type Cancel = unsafe extern "C" fn(*mut c_void, *mut libc::timeval);
#[derive(Clone, Copy)]
pub(crate) struct Functions {
    pub submit: Submit,
    pub done: Done,
    pub cancel: Cancel,
}

pub(crate) struct PendingWrite<'a> {
    functions: &'a Functions,
    control: Option<NonNull<c_void>>,
    source: Vec<u8>,
}
impl<'a> PendingWrite<'a> {
    pub fn submit(functions: &'a Functions, context: *mut c_void, data: &[u8]) -> Result<Self> {
        ensure!(
            !data.is_empty() && data.len() <= c_int::MAX as usize,
            "Tamano asincrono invalido"
        );
        let mut source = data.to_vec();
        // SAFETY: contexto libftdi vivo; source no cambia de capacidad y se conserva
        // hasta consumir/cancelar el control. La funcion no retiene referencias Rust.
        let control = NonNull::new(unsafe {
            (functions.submit)(context, source.as_mut_ptr(), source.len() as c_int)
        })
        .ok_or_else(|| anyhow::anyhow!("No se pudo enviar la escritura USB asincrona"))?;
        Ok(Self {
            functions,
            control: Some(control),
            source,
        })
    }
    pub fn finish(mut self) -> Result<()> {
        let control = self.control.take().expect("transferencia pendiente");
        // SAFETY: control valido y no consumido. libftdi libera el control tanto
        // al completar como al devolver un error; no se debe cancelar despues.
        let n = unsafe { (self.functions.done)(control.as_ptr()) };
        ensure!(n >= 0, "Escritura USB asincrona fallida: {n}");
        ensure!(
            n as usize == self.source.len(),
            "Escritura USB asincrona incompleta: {n}/{}",
            self.source.len()
        );
        Ok(())
    }
}
impl Drop for PendingWrite<'_> {
    fn drop(&mut self) {
        if let Some(control) = self.control.take() {
            // SAFETY: libftdi cancela, procesa la finalizacion y libera el control
            // antes de devolver. El buffer source y la biblioteca siguen vivos.
            unsafe {
                (self.functions.cancel)(control.as_ptr(), std::ptr::null_mut());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Mock {
        submitted: usize,
        finished: usize,
        cancelled: usize,
        observed: Vec<u8>,
        reject: bool,
        result: Option<c_int>,
    }
    struct Ticket {
        context: *mut Mock,
        data: *mut u8,
        length: usize,
    }
    unsafe extern "C" fn submit(context: *mut c_void, data: *mut u8, size: c_int) -> *mut c_void {
        // SAFETY: los tests pasan un Mock vivo y un buffer de size bytes.
        let mock = unsafe { &mut *context.cast::<Mock>() };
        mock.submitted += 1;
        if mock.reject {
            return std::ptr::null_mut();
        }
        Box::into_raw(Box::new(Ticket {
            context: context.cast(),
            data,
            length: size as usize,
        }))
        .cast()
    }
    unsafe extern "C" fn done(control: *mut c_void) -> c_int {
        // SAFETY: Ticket fue creado con Box::into_raw y se consume una sola vez.
        let ticket = unsafe { Box::from_raw(control.cast::<Ticket>()) };
        let mock = unsafe { &mut *ticket.context };
        mock.finished += 1;
        mock.observed = unsafe { std::slice::from_raw_parts(ticket.data, ticket.length) }.to_vec();
        mock.result.unwrap_or(ticket.length as c_int)
    }
    unsafe extern "C" fn cancel(control: *mut c_void, _: *mut libc::timeval) {
        // SAFETY: mismo contrato que done; demuestra que el buffer sigue vivo
        // incluso al salir del flujo por un error anterior a finish.
        let ticket = unsafe { Box::from_raw(control.cast::<Ticket>()) };
        let mock = unsafe { &mut *ticket.context };
        mock.cancelled += 1;
        mock.observed = unsafe { std::slice::from_raw_parts(ticket.data, ticket.length) }.to_vec();
    }
    fn functions() -> Functions {
        Functions {
            submit,
            done,
            cancel,
        }
    }
    #[test]
    fn buffer_survives_until_completion_and_control_is_consumed_once() -> Result<()> {
        let mut mock = Mock::default();
        let functions = functions();
        let source = vec![7; 8192];
        let pending = PendingWrite::submit(&functions, (&mut mock as *mut Mock).cast(), &source)?;
        drop(source);
        pending.finish()?;
        assert_eq!((mock.submitted, mock.finished, mock.cancelled), (1, 1, 0));
        assert_eq!(mock.observed, vec![7; 8192]);
        Ok(())
    }
    #[test]
    fn receive_failure_cancels_before_releasing_source() -> Result<()> {
        let mut mock = Mock::default();
        let functions = functions();
        let pending =
            PendingWrite::submit(&functions, (&mut mock as *mut Mock).cast(), &[1, 2, 3])?;
        drop(pending);
        assert_eq!((mock.finished, mock.cancelled), (0, 1));
        assert_eq!(mock.observed, [1, 2, 3]);
        Ok(())
    }
    #[test]
    fn submission_failure_has_no_control_to_cancel() {
        let mut mock = Mock {
            reject: true,
            ..Default::default()
        };
        let functions = functions();
        assert!(PendingWrite::submit(&functions, (&mut mock as *mut Mock).cast(), &[1]).is_err());
        assert_eq!((mock.finished, mock.cancelled), (0, 0));
    }
    #[test]
    fn completion_error_or_short_write_does_not_double_free() -> Result<()> {
        for result in [-1, 2] {
            let mut mock = Mock {
                result: Some(result),
                ..Default::default()
            };
            let functions = functions();
            let pending =
                PendingWrite::submit(&functions, (&mut mock as *mut Mock).cast(), &[1, 2, 3])?;
            assert!(pending.finish().is_err());
            assert_eq!((mock.finished, mock.cancelled), (1, 0));
        }
        Ok(())
    }
}
