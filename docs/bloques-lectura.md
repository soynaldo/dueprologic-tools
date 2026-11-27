# Medicion de bloques de lectura — 2026-11-27

> Informe historico: describe el ensayo y los valores de su version. La politica vigente es fast por defecto; ver [perfiles actuales](perfiles.md) y [comandos](comandos.md).
Se compararon cinco tamanos con el mismo binario Rust, FTDI, puerto, hub, cable, latencia y baudrate. Se realizaron tres lecturas de 16384 bytes por tamano, intercalando los tamanos entre repeticiones. Las 15 lecturas coincidieron byte por byte con la referencia; CONF_DONE subio al recargar.

| Bytes de flash por bloque | Estados por bloque de datos | Intercambios de la herramienta | Mediana (s) | Bytes de flash/s | Factor frente a 10 B |
|---:|---:|---:|---:|---:|---:|
| 10 | 240 | 1641 | 9.837 | 1666 | 1.000x |
| 20 | 480 | 822 | 9.837 | 1666 | 1.000x |
| 40 | 960 | 412 | 9.017 | 1817 | 1.091x |
| 80 | 1920 | 207 | 8.607 | 1904 | 1.143x |
| 128 | 3072 | 130 | 8.453 | 1938 | 1.164x |

El bloque de 128 bytes mejora la tasa aproximadamente 16.4 % y reduce el tiempo 14.1 %. No equivale a una mejora proporcional al tamano del bloque. El intercambio es secuencial y la velocidad de bit-bang se mantuvo sin cambios.

Los intercambios contados son llamadas a la abstraccion de transporte (incluyen cabecera y deseleccion), no paquetes fisicos USB ni todas las solicitudes internas que puede realizar libftdi. El tiempo cubre READ, generacion/decodificacion de estados y espera USB; excluye reset/recarga, auditoria, hash y comparacion. Las tasas son de datos utiles de flash.

## Reproducir

```sh
./target/release/dpl bench-read /ruta/imagen.spi.bin \
  --length 16384 --blocks 10,20,40,80,128 --repeats 3
```

La referencia debe representar la configuracion que realmente contiene la flash. El ensayo detiene temporalmente la FPGA, no envia comandos de borrado o programacion y se detiene ante la primera diferencia.

## Evidencias y alcance

- Prueba inicial: cinco lecturas de 4096 bytes, todas identicas.
- Medicion repetida: `.dpl/block-tests/repeated/`, con muestras en `run.json`.
- Datos resumidos: `.dpl/block-tests/summary.json`.
- Referencia SPI completa: SHA-256 `b3d91cec48b665717ee2393da837540450f7fb6f6fa62c886a2e3f70b99fdd61`.

El valor predeterminado sigue en 10 bytes; `read --block-bytes 128` es una opcion explicita. Respaldos, verificaciones y programacion conservan su comportamiento anterior. El maximo de 3072 estados se eligio con margen respecto a las FIFO de 4 KiB del FT2232H; no autoriza aumentar arbitrariamente el tamano con el intercambio bloqueante actual.

La medicion establece el efecto del tamano de bloque a la velocidad actual. No compara Rust con Python ni demuestra todavia el efecto de cambiar la velocidad de bit-bang o usar transferencias asincronas.

## Lectura adicional de 64 KiB

Se leyeron 65536 bytes continuos con bloques de 128 bytes. Coincidieron exactamente con el mismo rango de la imagen conocida; CONF_DONE subio tras recargar. Evidencias en `.dpl/block-tests/long/` y `.dpl/block-tests/read-65536-block128.bin`. SHA-256 del fragmento: `b814810d1b5b9d5a73c8cd8a58c5a18d37f388e7890dca1ebdbd4a74d27436d6`. No se borro ni programo la flash.
