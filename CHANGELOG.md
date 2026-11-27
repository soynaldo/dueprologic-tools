# Cambios

## 0.4.0 — 2026-11-27

- Alta velocidad como funcionamiento normal de CLI y biblioteca, tanto en lectura como en escritura.
- Selector global `--profile fast|conservative`; fast predeterminado, conservative explicito para todo el flujo.
- Compatibilidad con ajustes individuales y `--read-profile` antiguo, oculto en ayuda normal.
- Documentacion vigente unificada, guia de migracion e informes experimentales marcados como historicos.
- 58 pruebas de software; validacion del flujo normal con la prueba externa de reloj documentada en validacion.

## 0.3.0 — 2026-11-27

- Escritura configurable por velocidad y modo de pagina, con valores conservadores por defecto.
- Pagina completa en un intercambio asincrono, manteniendo paginas de 256 bytes, WEL/WIP y verificacion total.
- 36 operaciones fisicas de carga/recuperacion correctas; programa anterior recuperado.
- Fase de escritura de dos sectores: 5,410 s a 0,434 s con argumento 614400 y burst.
- Operacion completa con respaldo doble/verificacion: 10,45 s a 5,47 s.
- Restauracion de velocidad y planes revisables; 53 pruebas correctas y Clippy sin advertencias.

## 0.2.0 — 2026-11-27

- Perfiles de lectura conservative/fast para respaldo, verificacion, carga y recuperacion.
- Respaldo doble rapido y verificacion completa en hardware.
- Primer ciclo fisico completo de programacion y recuperacion mediante Rust: dos sectores modificados y restaurados, 512 KiB verificados, CONF_DONE alto.
- Escritura siempre a velocidad conservadora, fijada explicitamente antes del borrado.
- Metadatos de perfil y tiempos, compatibilidad con respaldos anteriores y plan local que muestra el perfil seleccionado.
- 47 pruebas correctas, Clippy sin advertencias y ejecutable release.
- La configuracion original de LED quedo recuperada.

## 0.1.0 — 2026-11-27

Primera implementacion independiente en Rust, creada en `~/Documents/dueprologic-tools`.

- Alcance limitado a comunicacion con la tarjeta desde Linux.
- Canal A del FT2232H mediante libftdi1; perfil DueProLogic de 4 Mbit.
- CLI doctor, probe, inspect, read, backup, program, verify, restore y reload.
- Entrada binaria SPI completa; sin compilacion HDL, Quartus o conversion de archivos.
- Respaldo doble previo a cada carga o recuperacion; soporte de cargas sucesivas.
- Escritura diferencial por sector, control de paginas, WEL/WIP y protecciones.
- Verificacion completa, comprobacion de recarga, registros, bloqueo y Ctrl-C.
- Pruebas con modelo independiente y dependencias fijadas en Cargo.lock.

Los scripts Python y los respaldos de la primera carga permanecen en `~/FPGA_projects` como referencia historica; no son dependencias de este proyecto.

## Desarrollo posterior del 2026-11-27: bloques de lectura

- `read --block-bytes 1..128`, con 10 como valor predeterminado.
- Transporte admite hasta 3072 estados; programacion y respaldos conservan sus bloques anteriores.
- `bench-read` compara lecturas de distintos tamanos contra una referencia conocida y registra tiempos por pasada.
- Pruebas de alineacion, ultimo bloque parcial, numero de intercambios, limites y rechazo de datos diferentes.

## Segunda etapa de bloques — 2026-11-27

- Lecturas configurables hasta 4096 bytes de flash (98304 estados).
- Por encima de 3072 estados: TX asincrono con RX simultaneo, usando el mismo contexto libusb y sin hilos adicionales.
- Buffer TX con propiedad y cancelacion garantizadas en las rutas normales de error antes de liberar memoria.
- Cuatro pruebas de ciclo de vida de transferencias y ampliacion de pruebas SPI y limites; 34 pruebas en total.
- Los valores predeterminados, comandos de programacion y velocidad de bit-bang permanecen como antes.

## Barrido de velocidad bit-bang — 2026-11-27

- `bench-speed` con bloque fijo, tasas crecientes, referencia conocida y RDID repetido por caso.
- `read --bitbang-baud` como ajuste experimental exclusivo de lectura.
- Semantica explicita del argumento libftdi y de su escala x4 al activar bit-bang.
- Referencia 2400 despues de SYNCBB equivalente al valor historico 9600 antes de SYNCBB.
- Restauracion del divisor historico tras exito, error o cancelacion; se conserva el error original si tambien falla la restauracion.
- Ocho pruebas nuevas; 42 pruebas totales correctas y Clippy sin advertencias.

## Integracion de perfiles — 2026-11-27

- `--read-profile conservative|fast` en backup, verify, program y restore.
- Respaldo doble y verificacion rapidos con bloque 4096 y argumento 614400.
- Antes de cada secuencia de borrado/programacion se exige configurar la velocidad conservadora.
- Metadatos de perfil y tiempos de pasadas en respaldos; tiempos separados de respaldo, escritura y verificacion en los registros.
- Compatibilidad con manifiestos anteriores conservada.
- Cinco pruebas nuevas, 47 pruebas totales correctas y Clippy sin advertencias.

## Desarrollo de escritura configurable — 2026-11-27

- `--write-bitbang-baud` y `--write-page-mode chunked|burst` en program y restore, con valores conservadores predeterminados.
- Modo burst: opcode, direccion y pagina completa como una transaccion de 6245 estados; el transporte asincrono drena RX durante TX.
- RDID repetido antes de escribir a la velocidad elegida, restauracion posterior y verificacion completa conservados.
- Contadores de paginas/bytes y tiempos separados de operaciones de borrado y pagina.
- Seis pruebas nuevas: 53 pruebas correctas, Clippy sin advertencias y build release.
