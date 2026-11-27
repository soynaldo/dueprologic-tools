# Bloques mayores con envio asincrono — 2026-11-27

> Informe historico: describe el ensayo y los valores de su version. La politica vigente es fast por defecto; ver [perfiles actuales](perfiles.md) y [comandos](comandos.md).
Se amplio el limite de lectura a 4096 bytes de flash por bloque, equivalentes a 98304 estados de pines. Hasta 128 bytes de flash se mantiene el camino secuencial anterior. Por encima se encola la escritura USB asincrona y se recoge RX mientras TX sigue pendiente. No se cambio baudrate, latencia, cable, hub ni puerto.

## Medicion repetida

Se leyeron 16384 bytes con siete tamanos, tres veces por tamano, intercalados. Las 21 lecturas coincidieron byte por byte con la imagen conocida y CONF_DONE subio al recargar.

| Bytes de flash/bloque | Estados/bloque | Camino | Mediana (s) | Bytes de flash/s | Intercambios |
|---:|---:|---|---:|---:|---:|
| 10 | 240 | Secuencial | 9.837 | 1666 | 1641 |
| 128 | 3072 | Secuencial | 8.453 | 1938 | 130 |
| 256 | 6144 | TX asincrono + RX simultaneo | 8.325 | 1968 | 66 |
| 512 | 12288 | TX asincrono + RX simultaneo | 8.261 | 1983 | 34 |
| 1024 | 24576 | TX asincrono + RX simultaneo | 8.229 | 1991 | 18 |
| 2048 | 49152 | TX asincrono + RX simultaneo | 8.213 | 1995 | 10 |
| 4096 | 98304 | TX asincrono + RX simultaneo | 8.205 | 1997 | 6 |

El bloque de 4096 bytes aporta 3.02 % mas velocidad que 128 bytes y 19.89 % frente a los 10 bytes originales. La mejora adicional es pequena: desde 1024 bytes las diferencias ya son de pocas centesimas de segundo por 16 KiB.

Estas mediciones respaldan dejar de aumentar bloques como principal estrategia de velocidad a la configuracion actual. El tamano no es el unico limite: sigue siendo necesario emitir 24 estados por byte. Ajustar el ritmo de bit-bang es una siguiente variable a medir por separado, no una ganancia demostrada en este ensayo.

El tiempo incluye READ, estados, USB y decodificacion. Excluye reset/recarga, auditoria, comparacion y hashes. Los intercambios son llamadas a la abstraccion de transporte; no representan paquetes USB individuales.

## Reproducir

```sh
./target/release/dpl bench-read /ruta/imagen.spi.bin \
  --length 16384 --blocks 10,128,256,512,1024,2048,4096 --repeats 3
./target/release/dpl read lectura.bin --length 65536 --block-bytes 4096
```

La referencia debe tener los mismos bytes que la flash. Se detiene el ensayo ante un error o diferencia. No se envia borrado, habilitacion de escritura ni programacion. El valor predeterminado de lectura sigue siendo 10; las operaciones del programador y los respaldos no cambian de estrategia.

## Implementacion y pruebas

`PendingWrite` conserva el buffer hasta finalizar o cancelar la transferencia. Si falla la recepcion, cancela TX antes de liberar memoria. Se comprueban los conteos exactos de escritura y lectura. El procesamiento de eventos de libusb permite drenar RX y avanzar TX con un unico contexto e hilo.

34 pruebas automaticas correctas, Clippy sin advertencias y build release. Se incluyen pruebas de buffer vivo hasta finalizar, cancelacion al fallar RX, envio rechazado, finalizacion corta/fallida sin doble liberacion, limites y alineacion con ultimo bloque parcial hasta 4096 bytes.

Evidencias: `.dpl/overlap-tests/smoke/`, `.dpl/overlap-tests/repeated/` y `.dpl/overlap-tests/summary.json`. La referencia completa tiene SHA-256 `b3d91cec48b665717ee2393da837540450f7fb6f6fa62c886a2e3f70b99fdd61`.

## Validacion continua de 64 KiB

Se leyeron 65536 bytes con bloques de 4096, todos identicos al rango de la referencia. CONF_DONE subio tras recargar. SHA-256 del fragmento: `b814810d1b5b9d5a73c8cd8a58c5a18d37f388e7890dca1ebdbd4a74d27436d6`. Registro en `.dpl/overlap-tests/long/`; archivo en `.dpl/overlap-tests/read-65536-block4096.bin`. No hubo borrado ni programacion.
