# Ajustes avanzados y mediciones

La operacion habitual ya usa fast. Estas opciones permiten diagnosticar o medir cambios deliberados, no activar el rendimiento normal.

## Reemplazar parametros de un perfil

`read`: `--block-bytes 1..4096`, `--bitbang-baud 2400..1000000`.

`program` y `restore`: `--write-bitbang-baud 2400..1000000`, `--write-page-mode chunked|burst`.

Cada opcion reemplaza solo su parametro; los demas siguen el perfil global. Para reproducir completamente el comportamiento lento se usa `--profile conservative`.

```sh
dpl read muestra.bin --length 16384 --block-bytes 128
dpl program imagen.spi.bin --profile conservative \
  --write-bitbang-baud 38400 --write-page-mode burst
```

El segundo ejemplo es un plan local. El valor de baud es argumento API, no frecuencia medida en Hz. No se prueban automaticamente ajustes alternativos cuando ocurre un fallo.

## Mediciones reproducibles

```sh
dpl bench-read imagen.spi.bin --length 16384 \
  --blocks 10,128,256,512,1024,2048,4096 --repeats 3
dpl bench-speed imagen.spi.bin --length 16384 --block-bytes 4096 \
  --rates 2400,4800,9600,19200,38400,76800,153600,307200,614400,1000000 --repeats 3
```

Los benchmarks usan parametros propios: `bench-read` conserva el divisor base para comparar bloques; `bench-speed` fija el bloque y cambia el argumento API con SYNCBB activo. El perfil global no sustituye esos parametros. Cada lectura se compara con la referencia conocida y se detiene ante diferencias. La placa queda detenida durante la serie y se solicita recarga al finalizar.

Los tiempos incluyen READ, generacion/decodificacion y transporte; excluyen cambios de tasa, RDID, registros, hashes, comparacion y recarga. La tasa publicada representa datos utiles de flash, no ancho de banda USB ni frecuencia instantanea de SCLK.

## Transporte

Un byte SPI genera 24 estados de GPIO. Hasta 3072 estados se utiliza el camino secuencial; por encima se encola TX asincrono y se recoge RX mientras sigue pendiente. El limite actual es 98304 estados, equivalente al bloque maximo de lectura. La pagina burst de escritura usa 6245 estados para opcode, direccion, 256 bytes y CS.

Los buffers siguen vivos hasta finalizar o cancelar las transferencias. El controlador emplea un solo contexto/hilo y espera los conteos exactos de retorno. `src/pending_write.rs` contiene las pruebas de propiedad y cancelacion.

## Registros

`run.json` registra perfil global, ajustes efectivos, contadores, hashes, tiempos, errores y resultado de recarga. `events.jsonl` registra sectores antes de borrarlos. Los manifiestos de respaldo registran perfil de lectura y tiempos de ambas pasadas. Nunca se debe interpretar una etapa intermedia como exito.
