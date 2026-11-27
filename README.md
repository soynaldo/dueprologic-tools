# DueProLogic Tools — Rust 0.3.0

Herramienta de Reynaldo Veloz para comunicarse desde Linux con la DueProLogic a traves de su FT2232H integrado. Esta primera version implementa el canal A: identificacion, lectura, respaldo, programacion, verificacion y recarga de la FPGA desde flash.

El proyecto se encuentra separado del generador de funciones. **Recibe bytes SPI listos para escribir.** La compilacion HDL, Quartus, SOF/POF/RPD y cualquier conversion del orden de bits pertenecen a un flujo externo. No ejecuta Python ni Quartus.

## Compilar y empezar

```sh
cd ~/Documents/dueprologic-tools
cargo build --locked --release
./target/release/dpl --help
./target/release/dpl doctor
./target/release/dpl probe
```

Se necesita Rust/Cargo para compilar y `libftdi1.so.2` instalada para acceder al hardware. La biblioteca se carga dinamicamente, por lo que no hacen falta sus cabeceras de desarrollo para construir este proyecto. libftdi usa libusb internamente. Cargo descarga las dependencias Rust declaradas en `Cargo.toml`; `Cargo.lock` fija las versiones.

El ejecutable puede usarse fuera del proyecto. Sus registros se guardan por defecto bajo `.dpl/runs` en el directorio actual. Usa `--runs RUTA` para elegir otra ubicacion.

## Perfil de tarjeta

- DueProLogic EPT-4CE6-AF con FPGA EP4CE6E22C8 y FT2232HQ.
- Serie FTDI predeterminada: `FTBMUYTF`, la placa utilizada durante el desarrollo.
- Canal A, bit-bang sincronico, flash de 524288 bytes y JEDEC `c2 20 13`.
- Mapa ADBUS0=CLK, 1=MOSI, 2=CONF_DONE, 3=nCONFIG, 5=MISO, 6=nCE y 7=CS.
- Sectores de 4096 bytes y paginas de 256 bytes.

`--serial OTRA_SERIE` selecciona otra unidad del mismo perfil. No detecta automaticamente revisiones ni adapta el cableado. El canal B queda fuera de esta version.

Ver [hardware y protocolo](docs/hardware.md). Mantener los puentes, cable, hub y alimentacion que ya funcionaron. `doctor` no abre el FTDI: muestra el dispositivo, permisos y disponibilidad de biblioteca. No instala drivers ni modifica permisos USB.

## Comandos

| Comando | Funcion |
|---|---|
| `doctor` | Diagnostico pasivo de USB y biblioteca |
| `probe` | RDID repetido, registro de estado y comprobacion de recarga |
| `inspect ARCHIVO_O_RESPALDO` | Validar binario o dos copias de respaldo local, sin USB |
| `read ARCHIVO` | Leer un rango de flash a un archivo nuevo |
| `bench-read REFERENCIA` | Medir bloques de lectura y contrastar cada pasada con bytes conocidos |
| `bench-speed REFERENCIA` | Medir velocidades bit-bang con bloque fijo y referencia |
| `backup CARPETA_NUEVA` | Dos lecturas completas, hashes y comparacion |
| `program IMAGEN` | Plan local; `--execute` inicia carga con respaldo automatico |
| `verify IMAGEN` | Comparar los 512 KiB de la flash con un binario |
| `restore RESPALDO` | Plan local; `--execute` restaura dos copias verificadas |
| `reload` | Solicitar recarga de la flash existente, sin reescribirla |

Todas las operaciones que usan SPI detienen temporalmente la FPGA. Al terminar liberan el bus, solicitan recarga y comprueban CONF_DONE. `reload` tambien identifica la memoria antes de liberar el bus. Liberar/recargar no equivale a recuperar el contenido anterior.

### Lectura y respaldo

```sh
./target/release/dpl read primeros-4096.bin --offset 0 --length 4096
./target/release/dpl read fragmento.bin --offset 0x100 --length 0x100
./target/release/dpl backup respaldos/estado-actual
./target/release/dpl backup respaldos/estado-actual-rapido --read-profile fast
./target/release/dpl inspect respaldos/estado-actual
```

Las carpetas padre del archivo `read` deben existir; el archivo debe ser nuevo. `backup` crea una carpeta nueva y nunca sobrescribe archivos. Solo declara `matching` despues de guardar dos lecturas completas e identicas de 512 KiB.

### Programacion

```sh
./target/release/dpl inspect imagen.spi.bin
./target/release/dpl program imagen.spi.bin
./target/release/dpl program imagen.spi.bin \
  --backup respaldos/antes-de-la-carga --read-profile fast --execute
./target/release/dpl verify imagen.spi.bin --read-profile fast
```

La entrada es **el contenido exacto deseado de la flash: 524288 bytes en el orden SPI MSB primero**. No se invierten bits, insertan cabeceras ni rellena una imagen corta. No entregar directamente SOF/POF ni asumir que un RPD tiene el orden apropiado. La herramienta valida longitud y rechaza contenido uniforme 00/FF; la validez funcional del firmware corresponde al flujo que lo produce.

`program` y `verify` aceptan `--expect-sha256 HASH` para comprobar ademas el hash esperado antes de abrir USB. Los hashes verifican integridad; no certifican que un diseno sea electricamente adecuado para la placa.

`program` sin `--execute` solo muestra el plan. Con `--execute`, `--backup CARPETA_NUEVA` es obligatorio. Se guardan dos copias completas del contenido actual antes de cualquier borrado. Esto permite cargas sucesivas sin depender de que la memoria siga teniendo la configuracion de fabrica.

Solo se modifican los sectores diferentes; las paginas FF se omiten despues del borrado. Cada operacion comprueba WEL/WIP y se rechaza una flash protegida, sin intentar desbloquearla. Al terminar se deshabilita escritura, se relee toda la memoria y se compara byte por byte y por SHA-256. El resultado solo es exitoso si tambien se completa la recarga y CONF_DONE sube.

### Recuperacion

```sh
./target/release/dpl restore respaldos/configuracion-original
./target/release/dpl restore respaldos/configuracion-original \
  --backup respaldos/antes-de-recuperar --read-profile fast --execute
```

El respaldo destino debe tener dos archivos completos, identicos y un manifiesto valido. Se aceptan los manifiestos de la herramienta Python anterior, incluidos los respaldos originales conservados en `~/FPGA_projects/respaldos/`.

Antes de restaurar tambien se guarda el contenido actual. Puede ser uniforme o incompleto para permitir recuperar una flash parcialmente programada. Una captura uniforme se conserva como evidencia pero no se acepta como configuracion destino. La herramienta no realiza recuperacion automatica despues de una desconexion USB.

### Interrupciones y registros

Ctrl-C solicita cancelacion. Se atiende entre bloques de lectura y operaciones de flash; una pagina o sector ya enviado espera a terminar antes de comprobar la cancelacion. Se intenta liberar el bus y recargar aun si falla la operacion principal. Una interrupcion durante una carga puede dejar una imagen incompleta; no equivale a deshacer los sectores escritos.

Cada acceso crea `.dpl/runs/FECHA-PID/` con:

- `run.json`: accion, serie, etapas, hashes, estado final y errores.
- `events.jsonl`: eventos incrementales, incluido el sector antes de borrarlo.

Los archivos JSON se reemplazan atomicamente y los datos se sincronizan al guardar. Un cierre forzado o corte de alimentacion puede dejar una etapa intermedia: solo `status: success` indica finalizacion completa. `image_verified: true` conserva el resultado de contenido aunque falle la recarga posterior.

Un bloqueo evita operaciones simultaneas de instancias de esta herramienta para el mismo usuario y serie. Comparte el nombre de bloqueo con la CLI Python unificada anterior. No coordina scripts historicos ni programas externos que ignoren ese bloqueo; cerrar esos programas al usar la placa.

## Desarrollo y pruebas

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```

La capa de transporte es sustituible mediante un trait. Las pruebas usan un modelo SPI independiente con retorno FTDI retrasado, paginas fragmentadas en varios bloques USB, protecciones, fallos, cancelacion y respaldos diferentes. No necesitan placa conectada.

Consultar [arquitectura](docs/arquitectura.md), [validacion](docs/validacion.md) y [cambios](CHANGELOG.md). Esta version mantiene los mismos parametros USB conservadores que funcionaron antes; no promete una mejora de velocidad por el cambio de lenguaje. La optimizacion del intercambio USB requiere mediciones separadas.

## Experimento: bloques de lectura mas grandes

El valor predeterminado sigue siendo 10 bytes de flash por intercambio. Para probar otros tamanos:

```sh
./target/release/dpl read lectura.bin --length 16384 --block-bytes 128
./target/release/dpl bench-read imagen.spi.bin \
  --length 16384 --blocks 10,20,40,80,128 --repeats 3
```

`--block-bytes` esta disponible solo en `read`, en el rango 1..4096. Cada byte SPI genera 24 estados; el maximo experimental es 98304 estados por intercambio. Hasta 3072 estados se conserva el envio/recepcion secuencial anterior. Para bloques mayores se encola la escritura USB de forma asincrona y se recoge RX mientras TX sigue pendiente. Esto permite superar el tamano de la FIFO sin esperar a enviar todo antes de leer.

El buffer de envio permanece vivo hasta completar o cancelar la transferencia. Si falla RX, se cancela TX antes de liberar su memoria. Se confirma el numero exacto de bytes escritos y recibidos. La API sincrona de libusb procesa tambien los callbacks de la escritura asincrona en el mismo contexto: no se crean hilos que accedan al FTDI simultaneamente.

Ejemplo para la segunda serie de bloques:

```sh
./target/release/dpl bench-read imagen.spi.bin \
  --length 16384 --blocks 10,128,256,512,1024,2048,4096 --repeats 3
./target/release/dpl read lectura.bin --length 65536 --block-bytes 4096
```

`bench-read` recibe una imagen SPI completa y conocida como referencia, mantiene la FPGA detenida durante la serie y compara cada pasada byte por byte. Se detiene ante cualquier diferencia o error. Acepta `--offset`, `--length`, `--blocks` y `--repeats`. Alterna los tamanos entre repeticiones y guarda cada muestra en `run.json` como `benchmark_samples`.

El tiempo medido incluye el comando READ, generacion de estados, intercambio USB y decodificacion. Excluye identificacion, reset/recarga, escritura de registros, comparacion y calculo del hash. La tasa reportada es de bytes de flash por segundo, no ancho de banda USB.

Los comandos de escritura mantienen los bloques originales; respaldo y verificacion usan el perfil conservador por defecto y admiten el perfil rapido descrito abajo. Cambiar el tamano de lectura no cambia el limite de pagina de 256 bytes de la memoria. Resultados y condiciones: [primera serie hasta 128 bytes](docs/bloques-lectura.md) y [segunda serie hasta 4096 con TX asincrono](docs/bloques-asincronos.md).

## Medir la velocidad de bit-bang

```sh
./target/release/dpl bench-speed imagen.spi.bin \
  --length 16384 --block-bytes 4096 \
  --rates 2400,4800,9600,19200,38400,76800,153600,307200,614400,1000000 \
  --repeats 3
```

El bloque permanece fijo durante el barrido. En cada velocidad se lee RDID tres veces, se mide READ y se compara el contenido con la referencia. El ensayo se detiene al primer error o diferencia. Al terminar, incluso si falla, se intenta restablecer el divisor de la configuracion original antes de recargar la FPGA.

**Las tasas de `--rates` son argumentos de `ftdi_set_baudrate` con SYNCBB ya activo; no son Hz medidos en los pines.** libftdi multiplica ese argumento por cuatro al calcular el divisor en bit-bang. La inicializacion historica usa 9600 antes de activar SYNCBB; el primer valor 2400 del barrido produce el mismo valor escalado 9600 y sirve como referencia comparable.

`run.json` guarda `speed_samples`, con el argumento solicitado, el valor escalado por libftdi, bloque, tiempo de lectura, tasa util, hash y comparacion. El tiempo excluye cambio de velocidad, identificacion, reset/recarga, auditoria, comparacion y hash. La frecuencia instantanea de CLK necesita osciloscopio o analizador logico; no se deduce como una medida fisica a partir del rendimiento USB.

Para leer usando una velocidad explicita:

```sh
./target/release/dpl read lectura.bin --length 65536 \
  --block-bytes 4096 --bitbang-baud 153600
```

El rango experimental es 2400..1000000. `--bitbang-baud` solo se admite en `read`. Para respaldo y verificacion se selecciona uno de los perfiles definidos abajo. Resultados: [barrido de velocidad](docs/velocidad-bitbang.md).

## Perfiles de lectura

`backup`, `verify`, `program` y `restore` aceptan `--read-profile conservative|fast`. El predeterminado es `conservative`.

| Perfil | Bytes de flash por bloque | Ajuste del reloj | Escritura de flash |
|---|---:|---|---|
| `conservative` | 10 | Inicializacion historica | Conservadora |
| `fast` | 4096 | Argumento API bit-bang 614400 | Conservadora por defecto |

En `program` y `restore`, el perfil se aplica a las dos lecturas del respaldo previo y a la verificacion final. Antes de borrar o programar se fija explicitamente la velocidad de escritura: 2400 por defecto, o el argumento elegido con `--write-bitbang-baud`. Una falla al fijarla cancela antes del borrado. No se hereda la velocidad rapida de lectura para WREN/SE/PP.

El perfil rapido comprueba RDID tres veces a la velocidad elegida y restaura el divisor historico despues de cada lectura, incluso ante error. El manifiesto de respaldo registra perfil, bloque, argumento de velocidad y tiempos por pasada, sin perder compatibilidad de lectura con los respaldos anteriores.

## Estado de la version 0.2.0

Se completo fisicamente el ciclo respaldo → carga de una imagen distinta → verificacion de 512 KiB → recuperacion del programa anterior → verificacion independiente final, usando Rust. El respaldo rapido de dos copias tardo unos 3 segundos y la verificacion completa unos 1,48 segundos. La escritura y recuperacion usaron velocidad conservadora. La placa quedo con su programa anterior.

47 pruebas correctas, Clippy sin advertencias y compilacion release. La observacion visual de la prueba temporal no fue confirmada; el resultado validado es la integridad de flash y la recarga. Detalles: [perfiles](docs/perfiles.md) y [ciclo completo](docs/ciclo-completo.md).

## Escritura con ajustes explicitos

`program` y `restore` admiten `--write-bitbang-baud` y `--write-page-mode`. Sus valores predeterminados son `2400` y `chunked`: conservan el comportamiento de escritura anterior. La seleccion de lectura `fast` sigue siendo independiente. Para la placa ensayada se recomienda `614400` con `burst`.

```sh
./target/release/dpl program imagen.spi.bin \
  --backup respaldos/antes-de-cargar --read-profile fast \
  --write-bitbang-baud 614400 --write-page-mode burst --execute
```

El modo `burst` envia el comando y una pagina de hasta 256 bytes en un intercambio, con TX asincrono y RX simultaneo. No aumenta el limite de pagina ni omite WEL/WIP o la verificacion completa. El argumento de velocidad no es una frecuencia en Hz medida en el pin. Al terminar la escritura se restaura el divisor de referencia antes de verificar.

Los ajustes personalizados se muestran tambien en el plan local sin `--execute`. Ver [opciones de escritura](docs/opciones-escritura.md) y [mediciones fisicas](docs/escritura-rapida.md). La validacion se realiza con imagenes conocidas de esta placa; no se eligen automaticamente velocidades nuevas para otras revisiones.

En la version 0.3.0 se validaron 36 operaciones de carga/recuperacion con verificacion completa y CONF_DONE alto. Para dos sectores (32 paginas, 8192 bytes reprogramados), la fase de escritura paso de 5,410 s a 0,434 s; la operacion completa, con respaldo doble y verificacion de 512 KiB, paso de 10,45 s a 5,47 s. No son tiempos de reprogramacion de toda la memoria. La placa quedo con el programa anterior y los respaldos de fabrica intactos.
