# Medicion de escritura — 2026-11-27

> Informe historico: describe el ensayo y los valores de su version. La politica vigente es fast por defecto; ver [perfiles actuales](perfiles.md) y [comandos](comandos.md).
Se midio la fase de borrado/programacion con dos imagenes conocidas. La prueba alterna carga temporal y recuperacion del programa anterior. Cada operacion guarda primero dos copias completas e identicas y verifica despues los 512 KiB. La placa termino con su programa original del LED.

## Carga de trabajo y metodologia

- Dos sectores diferentes: 0x00000 y 0x4E000.
- 32 paginas de 256 bytes: 8192 bytes fisicamente reprogramados por operacion.
- Las imagenes difieren logicamente en siete bytes; no se escribe una imagen completa de 512 KiB en estos tiempos.
- Mismos comandos WREN/SE/PP/WRDI, comprobaciones WEL/WIP, latencia USB, cable, hub y puerto.
- Respaldo y verificacion usan el perfil de lectura fast (bloque 4096, argumento 614400).
- Primera etapa: aumentar velocidad conservando paginas fragmentadas en bloques de diez bytes SPI.
- Segunda etapa: pagina completa en un intercambio (burst), manteniendo el limite fisico de 256 bytes.
- Confirmacion: dos pares adicionales de carga/recuperacion para 614400 y 1000000, seis mediciones por ajuste final.

Los valores de velocidad son argumentos de libftdi con bit-bang activo; no son frecuencias SCLK medidas en Hz. La biblioteca aplica su escala x4 antes de calcular el divisor.

## Resultados

| Modo de pagina | Argumento API | Mediciones | Mediana escritura (s) | Mediana operacion completa (s) |
|---|---:|---:|---:|---:|
| burst | 9600 | 2 | 1.468954 | 6.541 |
| burst | 38400 | 2 | 0.691492 | 5.765 |
| burst | 153600 | 2 | 0.495464 | 5.532 |
| burst | 614400 | 6 | 0.433981 | 5.466 |
| burst | 1000000 | 6 | 0.432494 | 5.472 |
| chunked | 2400 | 2 | 5.410321 | 10.450 |
| chunked | 4800 | 2 | 3.710274 | 8.739 |
| chunked | 9600 | 2 | 2.037357 | 7.071 |
| chunked | 19200 | 2 | 2.033393 | 7.053 |
| chunked | 38400 | 2 | 2.031422 | 7.053 |
| chunked | 76800 | 2 | 2.030409 | 7.064 |
| chunked | 153600 | 2 | 2.031900 | 7.059 |
| chunked | 307200 | 2 | 2.035375 | 7.068 |
| chunked | 614400 | 2 | 2.028820 | 7.094 |

La fase de escritura pasa de 5.410 s a 0.434 s con 614400 y burst: aproximadamente 12.47 veces la velocidad para la misma carga. La operacion completa, incluyendo respaldo doble, verificacion y recarga, pasa de unos 10.45 s a 5.47 s.

Solo aumentar el reloj se estanca cerca de 2,03 s, debido al costo de numerosos intercambios pequenos. Al enviar la pagina completa, 614400 y 1000000 quedan muy cerca (diferencias comparables con la variacion entre muestras). Se recomienda 614400 para esta placa, que alcanza practicamente el mismo rendimiento con un ajuste menor. No se demuestra un maximo fisico ni compatibilidad con otras revisiones.

Los tiempos de escritura incluyen comandos, comprobaciones, espera WIP y auditoria durante la fase. Excluyen la seleccion de velocidad, el RDID previo, respaldo y verificacion. Los tiempos de operacion completa proceden de inicio/fin del registro e incluyen esas fases. Las medianas iniciales usan carga y recuperacion (dos mediciones); las dos configuraciones finales incluyen seis mediciones. Las dos direcciones tienen los mismos sectores y paginas, pero contenido ligeramente distinto.

## Integridad y resultado final

Se completaron 36 operaciones de carga/recuperacion, todas con verificacion completa y CONF_DONE alto, mas una verificacion independiente final. No hubo diferencias, errores USB ni fallos de restauracion de velocidad. Cada operacion dejo dos copias previas completas. Los respaldos originales de fabrica se comprobaron intactos.

Hash del programa anterior y recuperado: `b3d91cec48b665717ee2393da837540450f7fb6f6fa62c886a2e3f70b99fdd61`.

Hash de la imagen temporal: `5392dae20498cd699bab337823e59265872264ad96a9c321cf40b4a41b4236d3`.

Los registros identifican la compilacion de desarrollo como 0.2.0. Los cambios se empaquetan como 0.3.0 despues de la validacion. La observacion visual temporal no se utiliza como evidencia: el resultado validado es memoria exacta y recarga completada. No se simulo corte de alimentacion ni se reprogramaron todos los sectores de la memoria a alta velocidad.

## Uso recomendado para esta placa

```sh
./target/release/dpl program imagen.spi.bin \
  --backup respaldos/antes-de-cargar --read-profile fast \
  --write-bitbang-baud 614400 --write-page-mode burst --execute
./target/release/dpl restore respaldos/estado-anterior \
  --backup respaldos/antes-de-recuperar --read-profile fast \
  --write-bitbang-baud 614400 --write-page-mode burst --execute
```

Los valores predeterminados siguen siendo escritura conservadora 2400 y pagina chunked. El perfil rapido de lectura no cambia esas opciones por si solo. Al terminar o fallar la escritura se intenta restaurar el divisor de referencia antes de la verificacion y recarga.

## Evidencias

- `.dpl/write-tests/clock-*/`: nueve velocidades con paginas fragmentadas.
- `.dpl/write-tests/burst-*/`: cinco velocidades con pagina completa.
- `.dpl/write-tests/confirm-*/`: repeticiones de las dos configuraciones finales.
- `.dpl/write-tests/final-verify/`: comprobacion independiente del programa recuperado.
- `.dpl/write-tests/summary.json`: registros y estadisticas.
- `~/FPGA_projects/respaldos/escritura-rapida-2026-11-27/`: todos los respaldos previos, sin sobrescritura.

53 pruebas automaticas correctas y Clippy sin advertencias, incluidas equivalencia de transacciones, limites de pagina, protecciones, velocidad explicita, restauracion, rechazo de errores y planes locales sin USB.
