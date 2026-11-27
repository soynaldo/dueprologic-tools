# Arquitectura vigente — 0.4

La herramienta comunica Linux con la tarjeta. Quartus, el HDL y la conversion de imagenes permanecen en el proyecto FPGA separado. La entrada es una imagen SPI completa de 512 KiB.

```text
CLI dpl → workflow → board / flash → Transport → libftdi1 → FT2232H A
           │             │
           profile       speed / programming
           │
           storage / journal
```

## Responsabilidades

- `main`: argumentos, planes locales, perfiles efectivos y resultados.
- `profile`: `Profile::Fast` predeterminado y alternativa `Conservative`; resuelve lectura y escritura conjuntamente. `ReadProfile` es un alias compatible.
- `workflow`: respaldo doble, escritura diferencial, verificacion completa y cancelacion.
- `programming`: opciones de escritura; `WriteOptions::default()` elige 614400 y burst.
- `speed`: cambio temporal del divisor y restauracion aun ante errores.
- `board`: reset, sesion SPI, liberacion, recarga y CONF_DONE.
- `flash`: SPI modo 0, limites de memoria/pagina, WEL/WIP y comandos permitidos.
- `transport`: carga dinamica de libftdi, contexto opaco, FFI acotada, tiempos y cierre.
- `pending_write`: buffer TX propio; termina o cancela la transferencia antes de liberarlo.
- `storage`: imagenes, manifiestos, hashes y archivos nuevos.
- `journal`: registros persistentes y bloqueo por usuario/serie.
- `benchmark`: mediciones con parametros propios y referencia conocida; no hereda el perfil normal.

## Flujo normal

Apertura e identificacion inicial con divisor de referencia; respaldo doble rapido; RDID al seleccionar velocidad de escritura; borrado de sectores diferentes y paginas completas; restauracion del divisor; verificacion rapida de toda la memoria; liberacion y comprobacion de CONF_DONE. Cada fase restaura el divisor incluso al fallar. Recuperar los bytes anteriores requiere `restore` explicito.

Los primitivos SPI no seleccionan velocidades automaticamente. La politica reside en los perfiles de los flujos publicos. El modelo de pruebas implementa el transporte de forma independiente para verificar comandos, limites y errores.

## Limites y continuidad

Cargo.lock fija dependencias; libftdi1 es dependencia nativa cargada al ejecutar. El canal B requiere definir primero su interfaz HDL. La velocidad esta validada en esta unidad y conexion USB; nuevas revisiones necesitan esquema y ensayos propios. Se debe ampliar la cobertura fisica a mas imagenes y escenarios de interrupcion: los 36 ciclos anteriores modificaron dos sectores, no toda la flash.
