> Informe historico de las versiones 0.1–0.3. La referencia actual es [validacion](validacion.md); fast es el perfil normal desde 0.4.

# Validacion — 2026-11-27

Proyecto: DueProLogic Tools, implementacion Rust 0.1.0. Autor del proyecto: Reynaldo Veloz.

## Comprobaciones de software

- `cargo fmt`: codigo formateado.
- `cargo test --locked`: 23 pruebas de integracion correctas, sin fallos (5 CLI/archivos, 10 protocolo, 8 flujos de operacion).
- `cargo clippy --locked --all-targets -- -D warnings`: correcto, sin advertencias.
- `cargo build --locked --release`: correcto; ejecutable `target/release/dpl`.
- Entorno utilizado: Linux, rustc/cargo 1.98.1; versiones de dependencias fijadas en Cargo.lock.

Los ensayos modelados cubren: retorno FTDI desplazado una muestra, tres lecturas de ID, lectura desde direccion no nula, paginas fragmentadas manteniendo CS, limites de memoria y pagina, protecciones, WIP, fallos originales mas fallos de limpieza, cancelacion durante lectura, manifiestos alterados, archivos existentes, bloqueo entre instancias, respaldo doble, carga sucesiva y recuperacion desde memoria uniforme.

El plan de programacion se ensaya con una serie inexistente y termina correctamente sin abrir USB ni crear registros. La falta de respaldo obligatorio se detecta antes de abrir USB.

## Comprobaciones con la placa real

Se ejecutaron exclusivamente operaciones de lectura/configuracion de interfaz, sin borrar ni programar la flash:

1. `dpl doctor`: FT2232H FTBMUYTF, velocidad USB reportada 480, acceso de lectura/escritura al nodo y libftdi1 disponible. No abre el FTDI.
2. `dpl inspect` sobre los respaldos originales: manifiesto Python compatible, dos copias completas e identicas y SHA-256 original esperado.
3. `dpl probe`: ID c2 20 13 repetido tres veces, registro de estado 00 y CONF_DONE alto despues de recargar.
4. `dpl read` de los primeros 4096 bytes: lectura completa y CONF_DONE alto despues de recargar.
5. `cmp -n 4096` contra la imagen SPI previamente programada y verificada: coincidencia exacta.

SHA-256 del fragmento de 4096 bytes leido:

```text
ca5540fa0a58b0ed4c2873c86cc60f95d61e71a32a5eef4057a884d58d611217
```

SHA-256 de las dos copias originales, comprobadas por inspect:

```text
da7bdfb901ecdeac5a45aed22ca2136c5319c568ae55234c1fda863218c4653b
```

Las evidencias locales de esta validacion estan en `.dpl/validation/`: `doctor.json`, `read-4096.bin`, `read.log` y los registros de ambas operaciones bajo `runs/`. Esa carpeta no forma parte del codigo fuente versionable.

## Alcance demostrado

La implementacion Rust ya tiene compilacion, pruebas, deteccion fisica y lectura parcial comparada contra bytes conocidos. El programador original en Python habia completado una escritura, verificacion de 512 KiB y prueba funcional SW3 → LED0; su protocolo sirvio como referencia.

El ciclo de respaldo completo, escritura y recuperacion del nuevo ejecutable Rust esta comprobado con modelos, pero aun no se ha ejecutado fisicamente. No se debe presentar la validacion parcial de lectura como una nueva carga completa de firmware. Tampoco se ha medido una mejora de velocidad respecto a Python.

## Experimento posterior de bloques ampliados

Se añadieron seis pruebas, para un total actual de 29: alineacion con bloques de 1, 10, 20, 40, 80 y 128 bytes; ultimo bloque parcial; numero real de intercambios; limites antes de USB; benchmark con referencia y detencion ante diferencias. `cargo test --locked` y Clippy sin advertencias terminaron correctamente.

Las pruebas fisicas y sus resultados se detallan en `docs/bloques-lectura.md`. Los valores iniciales de 23 pruebas de este documento corresponden a la primera implementacion Rust, antes del experimento.

## Segunda etapa: envio asincrono y bloques hasta 4096 bytes

El transporte ahora admite hasta 98304 estados. Hasta 3072 conserva el camino secuencial; por encima encola TX asincrono y recoge RX mientras la escritura sigue pendiente. Se conserva el buffer hasta completar o cancelar TX. La velocidad de bit-bang no se modifica.

Se validaron 34 pruebas: cuatro nuevas sobre propiedad/cancelacion/finalizacion del buffer y una sobre seleccion del camino secuencial o solapado, ademas de ampliar los tamanos y limites de las pruebas de protocolo. Clippy con `-D warnings` y el build release finalizaron correctamente.

La primera prueba fisica incluyo 128, 160, 256, 512, 1024, 2048 y 4096 bytes por bloque, leyendo 4096 bytes con cada uno. Todas las lecturas coincidieron con la referencia y la FPGA recargo con CONF_DONE alto. Resultados repetidos y lectura continua en `docs/bloques-asincronos.md`.

## Barrido de velocidad bit-bang

Se incorporaron `bench-speed` y `read --bitbang-baud`, exclusivos de lectura y con restauracion del divisor historico al terminar. Se distingue el argumento a libftdi de su escala x4 y de la frecuencia fisica del pin, que no se ha medido con instrumentos.

42 pruebas correctas, Clippy sin advertencias y build release. En hardware se verificaron 30 lecturas de 16 KiB (diez argumentos, tres repeticiones), seis lecturas completas de 512 KiB (dos argumentos, tres repeticiones) y una lectura completa a archivo mediante `read`. Todas coincidieron con la referencia; se restauro la velocidad y CONF_DONE subio. Medianas de flash completa: 1,412 s con argumento 614400 y 1,488 s con 1000000. No se escribio la flash ni se cambiaron los valores predeterminados del programador. Metodologia y resultados en `docs/velocidad-bitbang.md`.

## Version 0.2.0: ciclo de flash validado en hardware

Se integraron los perfiles `conservative` y `fast`, con 47 pruebas correctas, Clippy sin advertencias y compilacion release. El ciclo fisico guardo dos copias rapidas del programa anterior, cargo una prueba de LED invertido, verifico los 512 KiB, recupero el programa anterior y lo verifico otra vez mediante una operacion independiente. En cada etapa CONF_DONE subio.

Dos sectores de 4 KiB se modificaron en cada sentido; los siete bytes diferentes quedaron verificados exactamente. Escritura y recuperacion conservaron la velocidad lenta. El respaldo doble tardo unos 2,96–2,97 s y la verificacion unos 1,48 s. El programa de LED anterior esta de nuevo en flash y los respaldos de fabrica permanecen intactos.

Los registros del ciclo identifican la compilacion de desarrollo como 0.1.0; despues de validar el nucleo se empaqueto como 0.2.0. La observacion visual de la prueba temporal no fue confirmada. No se ensayaron escritura rapida ni cortes de alimentacion. Evidencia detallada: `docs/ciclo-completo.md` y `.dpl/cycle-tests/summary.json`.

## Version 0.3.0: escritura configurable y pagina completa

Se midieron nueve velocidades con paginas fragmentadas, cinco con pagina completa y repeticiones adicionales de los dos ajustes finales. Se completaron 36 operaciones de carga/recuperacion, cada una con respaldo doble, verificacion de 512 KiB y CONF_DONE alto. No hubo errores de integridad ni USB. El programa anterior del LED se recupero y paso una verificacion independiente final; los respaldos de fabrica siguen intactos.

La carga de trabajo de cada operacion fue dos sectores, 32 paginas y 8192 bytes fisicamente reprogramados. Mediana conservadora: 5,410 s; con argumento 614400 y modo burst: 0,434 s, unas 12,47 veces la tasa en esa fase. La operacion completa paso de unos 10,45 s a 5,47 s. 1000000 ofrecio un resultado practicamente equivalente; se recomienda el ajuste menor para esta placa.

53 pruebas correctas, Clippy sin advertencias y build release. Los valores predeterminados siguen siendo escritura conservadora, con opciones personalizadas explicitas. No se prueba un limite fisico de reloj, no se ensayo corte de alimentacion y no se reprogramo toda la memoria a alta velocidad. Los registros de desarrollo identifican la compilacion como 0.2.0; despues de validar se empaqueto como 0.3.0. Resultados en `docs/escritura-rapida.md` y `.dpl/write-tests/summary.json`.
