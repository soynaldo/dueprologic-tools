# Arquitectura y alcance

La herramienta se ocupa de comunicarse con la tarjeta. El generador de funciones es un cliente futuro del hardware, y el flujo de compilacion HDL permanece separado.

```text
CLI dpl
  │
  ├─ storage / journal: archivos, respaldos, hashes y auditoria
  ├─ workflow: respaldo previo, escritura diferencial y verificacion
  ├─ board: reset, identificacion, liberacion y recarga
  ├─ flash: operaciones SPI y limites de memoria
  └─ Transport
       ├─ Ftdi: libftdi1 → USB → FT2232H canal A
       └─ Model: simulacion independiente para pruebas
```

## Modulos

- `src/main.rs`: argumentos, planes locales, seleccion del dispositivo y resultado global.
- `src/transport.rs`: carga de libftdi, contexto, buffers, tiempos de espera y cierre. Los bloques `unsafe` estan explicados y limitados a la FFI; no se desreferencia la estructura opaca FTDI.
- `src/pending_write.rs`: propiedad del buffer de escritura asincrona; finalizacion o cancelacion antes de liberar memoria.
- `src/flash.rs`: codificacion SPI modo 0, RDID, estado, lectura, sectores y paginas. No expone envio de opcodes arbitrarios en la CLI.
- `src/board.rs`: secuencia de nCONFIG/nCE, comprobacion de reset y limpieza aun ante errores.
- `src/storage.rs`: contrato de imagen cruda, manifiestos, SHA-256 y archivos nuevos.
- `src/journal.rs`: registros persistentes y bloqueo de acceso por placa.
- `src/workflow.rs`: respaldo doble antes de escribir, diferencia por sector, verificacion y cancelacion.
- `src/speed.rs`: barrido del argumento de velocidad con bloque fijo, comparacion y restauracion del divisor original.
- `src/profile.rs`: perfiles de lectura conservador/rapido y separacion de la velocidad de escritura.
- `src/programming.rs`: opciones explicitas de velocidad de escritura y modo de pagina; valores predeterminados conservadores.

## Decisiones

1. Rust es el lenguaje de la aplicacion. libftdi1 es una dependencia nativa del sistema, cargada en tiempo de ejecucion.
2. Entrada de programacion: binario SPI completo. No hay codigo de Quartus, conversion RPD ni dependencia de Python.
3. Primer backend: canal A y mapa probado de la DueProLogic. El canal B se reserva para una futura interfaz de datos con el diseno de FPGA.
4. Se conserva la velocidad del ensayo original y el bloque predeterminado de 10 bytes. Las lecturas experimentales admiten bloques mayores y usan TX asincrono con RX simultaneo al superar 3072 estados. Los resultados se miden contra una imagen conocida.
5. La escritura siempre tiene respaldo doble previo y verificacion total posterior. La recuperacion es explicita.
6. La integridad de los bytes y el arranque de la FPGA son resultados distintos.
7. Se mantiene `Cargo.lock` para reproducir el conjunto de dependencias. No se configura publicacion ni repositorio remoto.

## Trabajo posterior

- Medir tiempo USB, CPU y flash por separado antes de ajustar velocidad o tamanos de bloque.
- Ampliar la validacion de escritura rapida a imagenes y cargas de trabajo diferentes. La version 0.3.0 ya valida velocidad y pagina burst sobre dos sectores, con 36 operaciones fisicas y recuperacion del programa anterior.
- Agregar soporte de canal B solo cuando definamos la interfaz correspondiente en VHDL.
- Ampliar perfiles de placa exclusivamente con esquema y pruebas de hardware de cada revision.
