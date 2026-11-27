# DueProLogic Tools 0.4.0

Herramienta para comunicarse desde Linux con la DueProLogic mediante su FT2232H integrado. Implementa lectura, respaldo doble, programacion, verificacion y recuperacion de la flash por el canal A.

**La operacion normal es de alta velocidad.** `fast` es el perfil predeterminado para lectura y escritura. No requiere activar opciones adicionales. `conservative` es una alternativa explicita para diagnostico y recuperacion.

## Empezar

```sh
cargo build --locked --release
./target/release/dpl doctor
./target/release/dpl probe
./target/release/dpl backup respaldos/estado-actual
```

Requisitos: Linux, Rust/Cargo para compilar, `libftdi1.so.2` para operar y acceso de lectura/escritura al nodo USB. La carga dinamica de libftdi permite compilar sin sus cabeceras de desarrollo. Cargo.lock fija las dependencias Rust. No se necesita Python para ejecutar la herramienta.

## Flujo habitual

```sh
# Inspeccionar el binario y revisar el plan, sin USB.
./target/release/dpl inspect imagen.spi.bin
./target/release/dpl program imagen.spi.bin

# Respaldar el estado actual, cargar y verificar toda la flash.
./target/release/dpl program imagen.spi.bin \
  --backup respaldos/antes-de-cargar --execute

# Verificar por separado.
./target/release/dpl verify imagen.spi.bin

# Recuperar un respaldo, conservando tambien el estado que se reemplaza.
./target/release/dpl restore respaldos/antes-de-cargar \
  --backup respaldos/antes-de-recuperar --execute
```

`program` y `restore` muestran un plan local sin abrir USB mientras no se incluya `--execute`. Para escribir es obligatoria una carpeta de respaldo nueva. Cada operacion guarda dos lecturas completas e identicas antes del primer borrado, modifica solo sectores diferentes, verifica los 524288 bytes y comprueba CONF_DONE al recargar. No sobrescribe respaldos ni cambia protecciones.

La entrada es el **contenido exacto deseado de la flash: 524288 bytes SPI**. La herramienta no compila HDL, no ejecuta Quartus ni convierte SOF/POF/RPD o el orden de bits. Ese flujo permanece fuera de este proyecto. Los binarios uniformes 00/FF se rechazan como configuracion destino.

## Un perfil para toda la operacion

| Perfil | Lectura | Escritura de pagina | Uso |
|---|---|---|---|
| `fast` — predeterminado | Bloques de 4096 bytes, argumento API 614400 | Pagina completa, argumento API 614400 | Funcionamiento habitual validado en esta placa |
| `conservative` | Bloques de 10 bytes, divisor historico | Bloques originales, argumento API 2400 | Diagnostico o alternativa explicita |

```sh
./target/release/dpl --profile conservative backup respaldos/diagnostico
./target/release/dpl program imagen.spi.bin \
  --profile conservative --backup respaldos/antes-de-cargar --execute
```

`--profile` es global y puede ir antes o despues del subcomando. Gobierna lectura, respaldo, escritura y verificacion de las operaciones normales. Identificacion inicial y recarga usan el divisor de referencia; las operaciones a velocidad elegida comprueban RDID y restauran ese divisor al terminar. No hay reintentos ni cambio automatico de perfil despues de un error.

Los argumentos de baud son parametros de libftdi con bit-bang activo, **no Hz medidos en GPIO**. Los ajustes individuales y los benchmarks siguen disponibles en [la guia avanzada](docs/avanzado.md); no forman parte de la receta normal.

## Comandos

| Comando | Funcion |
|---|---|
| `doctor` | Inventario USB, permisos y biblioteca; no abre el FTDI |
| `probe` | Identificacion y estado de flash, con recarga comprobada |
| `inspect ARCHIVO_O_RESPALDO` | Integridad de un binario o respaldo local, sin USB |
| `read ARCHIVO` | Lectura completa o por rango a un archivo nuevo |
| `backup CARPETA_NUEVA` | Dos lecturas completas, comparacion y manifiesto |
| `program IMAGEN` | Plan local o carga con respaldo y verificacion |
| `verify IMAGEN` | Comparacion completa de la flash |
| `restore RESPALDO` | Plan local o recuperacion de dos copias validadas |
| `reload` | Liberacion y recarga; no restaura bytes anteriores |
| `bench-read`, `bench-speed` | Mediciones explicitas contra una referencia conocida |

Consulta `dpl COMANDO --help` y la [referencia de comandos](docs/comandos.md).

## Tarjeta y limites

Perfil probado: DueProLogic EPT-4CE6-AF, EP4CE6E22C8, FT2232HQ, flash de 512 KiB con JEDEC c2 20 13. Serie predeterminada: FTBMUYTF. `--serial` selecciona otra unidad del mismo mapa; no adapta automaticamente otras revisiones. Se mantiene el hub y cable que dieron estabilidad durante los ensayos. [Mapa y protocolo](docs/hardware.md).

El canal B no se implementa en esta version. Todas las operaciones SPI detienen temporalmente la FPGA; al terminar intentan liberarla y recargarla. Si se interrumpe la escritura, la flash puede quedar parcialmente programada. Los respaldos se conservan; la recuperacion de contenido es explicita. Ctrl-C se atiende entre bloques/operaciones y no deshace sectores escritos.

Cada acceso USB crea un directorio bajo `.dpl/runs`, configurable con `--runs`. `run.json` conserva etapas, perfiles efectivos, tiempos, hashes y resultado; `events.jsonl` registra eventos incrementales. Solo `status: success` indica finalizacion. `image_verified` y CONF_DONE son comprobaciones distintas. Un bloqueo evita acceso simultaneo de instancias que lo respeten.

## Estado y documentacion

La velocidad de lectura y la escritura con paginas completas se comprobaron en hardware antes de adoptarlas como funcionamiento normal. La escritura previa incluyo 36 cargas/recuperaciones sobre dos sectores con verificacion total y CONF_DONE alto. Esos tiempos no equivalen a reprogramar toda la memoria. El alcance actualizado y la prueba de reloj estan en [validacion](docs/validacion.md).

- [Perfiles vigentes](docs/perfiles.md)
- [Referencia de comandos](docs/comandos.md)
- [Ajustes y benchmarks](docs/avanzado.md)
- [Arquitectura](docs/arquitectura.md)
- [Validacion actual e informes historicos](docs/validacion.md)
- [Migracion desde 0.3](docs/migracion-0.4.md)
- [Historial de cambios](CHANGELOG.md)

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```
