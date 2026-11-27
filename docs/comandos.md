# Referencia de comandos — 0.4

Todas las rutas son relativas al directorio actual salvo que se indiquen absolutas. El ejecutable no requiere estar en el directorio del proyecto.

## Opciones generales

- `--profile fast|conservative`: rendimiento de operaciones normales; predeterminado fast.
- `--serial SERIE`: FTDI de destino, predeterminado FTBMUYTF.
- `--runs DIRECTORIO`: registros de operaciones USB, predeterminado `.dpl/runs`.
- `--help`, `--version`.

## Diagnostico y archivos

```sh
dpl doctor
dpl probe
dpl inspect imagen.spi.bin
dpl inspect respaldos/estado-anterior
```

`doctor` inspecciona sysfs, acceso al nodo y disponibilidad de libftdi sin abrir USB. `inspect` valida tamano/hash de un binario o las dos copias y manifiesto de un respaldo. `probe` detiene temporalmente la FPGA, identifica la memoria y comprueba recarga.

## Lectura

```sh
dpl read contenido.bin
dpl read fragmento.bin --offset 0x100 --length 4096
dpl backup respaldos/estado-actual
dpl verify imagen.spi.bin
```

`read` exige archivo nuevo y carpeta padre existente. `backup` crea una carpeta nueva y dos archivos completos de 524288 bytes. Las copias uniformes se rechazan como configuracion destino; la recuperacion puede conservar un estado actual uniforme como evidencia de una flash incompleta.

## Programacion y recuperacion

```sh
dpl program imagen.spi.bin
dpl program imagen.spi.bin --backup respaldos/antes --execute
dpl restore respaldos/estado-anterior
dpl restore respaldos/estado-anterior --backup respaldos/antes-de-recuperar --execute
dpl reload
```

Los primeros comandos sin `--execute` son planes locales sin USB. Toda escritura exige dos copias verificadas del estado que reemplaza. Se modifican solo sectores distintos, se verifica la memoria completa y se comprueba CONF_DONE. `program` y `verify` aceptan `--expect-sha256 HASH` para validar el archivo antes de abrir USB.

`reload` libera y solicita arranque desde el contenido existente, sin restaurar bytes anteriores. Los manifiestos completos de las versiones anteriores siguen siendo validos.

## Errores y cancelacion

Estado final `success` significa que la operacion y la recarga terminaron. Un error conserva respaldos y registros y no inicia reescritura automatica. Ctrl-C termina con codigo 130 tras intentar limpiar; errores ordinarios terminan con codigo 1. Una operacion parcialmente escrita necesita recuperacion explicita, por ejemplo:

```sh
dpl restore respaldos/estado-anterior --profile conservative \
  --backup respaldos/antes-de-recuperar --execute
```

Los comandos de escritura pueden tardar segun cuantos sectores cambien. Los tiempos de informes historicos corresponden a sus cargas concretas; no son garantias para cualquier imagen.
