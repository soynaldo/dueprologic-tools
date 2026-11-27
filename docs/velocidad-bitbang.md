# Barrido de velocidad bit-bang — 2026-11-27

> Informe historico: describe el ensayo y los valores de su version. La politica vigente es fast por defecto; ver [perfiles actuales](perfiles.md) y [comandos](comandos.md).
Se midio rendimiento de lectura con bloque fijo de 4096 bytes, el mismo equipo, hub, cable, puerto, latencia y referencia. No se escribio la flash. Se ensayaron diez argumentos de velocidad con tres lecturas de 16 KiB por argumento y luego dos argumentos altos con tres lecturas completas de 512 KiB por argumento. Las 36 lecturas coincidieron byte por byte y la FPGA recargo con CONF_DONE alto.

## Unidades y referencia

Los argumentos de esta tabla se pasan a `ftdi_set_baudrate` despues de activar SYNCBB; **no son una medida de frecuencia GPIO o SCLK en Hz**. libftdi multiplica por cuatro el argumento antes de calcular el divisor. La inicializacion anterior configuraba 9600 antes de activar bit-bang. La referencia comparable del barrido es por tanto 2400 despues de activar bit-bang, con valor escalado 9600.

La biblioteca puede redondear el divisor. El baud escalado de la tabla es el solicitado al calculo, no una lectura del divisor efectivo ni una medida con osciloscopio. Para determinar la frecuencia instantanea de los pines hace falta osciloscopio o analizador logico.

Fuente del comportamiento de la API: [libftdi, ftdi_set_baudrate](https://www.intra2net.com/en/developer/libftdi/documentation/ftdi_8c_source.html), lineas de codigo 1456–1461.

## Lectura de 16 KiB, tres repeticiones

| Argumento API en bit-bang | Baud escalado por libftdi | Mediana (s) | Bytes utiles/s | Factor frente a referencia |
|---:|---:|---:|---:|---:|
| 2400 | 9600 | 8.205446 | 1997 | 1.00x |
| 4800 | 19200 | 4.107677 | 3989 | 2.00x |
| 9600 | 38400 | 2.059869 | 7954 | 3.98x |
| 19200 | 76800 | 1.033857 | 15847 | 7.94x |
| 38400 | 153600 | 0.519990 | 31508 | 15.78x |
| 76800 | 307200 | 0.267833 | 61172 | 30.64x |
| 153600 | 614400 | 0.139981 | 117044 | 58.62x |
| 307200 | 1228800 | 0.076027 | 215502 | 107.93x |
| 614400 | 2457600 | 0.048004 | 341308 | 170.93x |
| 1000000 | 4000000 | 0.051040 | 321002 | 160.76x |

## Flash completa de 512 KiB, tres repeticiones

| Argumento API | Mediana (s) | Bytes utiles/s | Integridad |
|---:|---:|---:|---|
| 614400 | 1.412046 | 371297 | Tres copias identicas a la referencia |
| 1000000 | 1.487873 | 352374 | Tres copias identicas a la referencia |

El mejor de los ajustes ensayados fue 614400. Aumentar a 1000000 funciono sin errores en estas lecturas, pero no mejoro el rendimiento. Esto no demuestra un limite electrico del FTDI ni identifica por si solo si la saturacion viene del USB, del controlador o del procesamiento.

Los tiempos incluyen READ, generacion de estados, transporte USB y decodificacion. Excluyen cambio de velocidad, RDID de comprobacion, reset/recarga, auditoria, hash y comparacion. Las tasas corresponden a datos utiles de flash.

## Reproducir

```sh
./target/release/dpl bench-speed /ruta/imagen.spi.bin \
  --length 16384 --block-bytes 4096 \
  --rates 2400,4800,9600,19200,38400,76800,153600,307200,614400,1000000 \
  --repeats 3
./target/release/dpl bench-speed /ruta/imagen.spi.bin \
  --length 524288 --block-bytes 4096 --rates 614400,1000000 --repeats 3
./target/release/dpl read lectura-completa.bin \
  --block-bytes 4096 --bitbang-baud 614400
```

Antes de cada lectura se comprueba RDID tres veces a la velocidad seleccionada. Ante un error o diferencia se detiene el ensayo y se intenta restaurar el divisor de referencia antes de liberar el bus y recargar la FPGA. Los valores predeterminados y las operaciones de programacion permanecen sin cambios. Esta validacion de lectura no valida escritura ni borrado a velocidades altas.

## Evidencias

- Pruebas iniciales: `.dpl/speed-tests/smoke/` y `high-smoke/`.
- Barrido repetido: `.dpl/speed-tests/repeated/`.
- Lecturas completas repetidas: `.dpl/speed-tests/full/`.
- Resumen y muestras: `.dpl/speed-tests/summary.json`.
- Hash de la referencia completa y de las seis lecturas completas: `b3d91cec48b665717ee2393da837540450f7fb6f6fa62c886a2e3f70b99fdd61`.

42 pruebas automaticas correctas, Clippy sin advertencias y build release. Se incluyen limites y escala de la tasa, restauracion tras error/cancelacion, preservacion del error original, rechazo de parametros fuera de rango antes de abrir USB y ausencia de ajuste rapido en el comando de programacion.

## Validacion del comando read

Se ejecuto tambien `read` de los 524288 bytes a un archivo nuevo con `--block-bytes 4096 --bitbang-baud 614400`. El archivo fue identico a la imagen conocida y su SHA-256 fue `b3d91cec48b665717ee2393da837540450f7fb6f6fa62c886a2e3f70b99fdd61`. El registro confirma restauracion de la velocidad, CONF_DONE alto y estado final success. Evidencias en `.dpl/speed-tests/read/` y `.dpl/speed-tests/full-read-614400.bin`.
