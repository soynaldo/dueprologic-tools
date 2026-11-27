# Opciones explicitas de escritura

`program` y `restore` admiten dos ajustes independientes:

- `--write-bitbang-baud`: argumento de libftdi con SYNCBB activo, entre 2400 y 1000000. No es una frecuencia GPIO medida en Hz.
- `--write-page-mode chunked|burst`: organizacion de los intercambios USB del comando de programacion de pagina.

Los valores predeterminados siguen siendo `2400` y `chunked`, equivalentes a la escritura conservadora validada en la version 0.2.0. El perfil de lectura sigue separado; `--read-profile fast` no elige ni modifica la velocidad de escritura.

## Modos de pagina

`chunked` conserva la fragmentacion original: hasta diez bytes SPI por intercambio USB y CS continuo durante todo el comando.

`burst` envia opcode, direccion y hasta 256 bytes de pagina como una sola onda de estados GPIO. Para una pagina completa son 260 bytes SPI y 6245 estados de pines, incluyendo seleccion/deseleccion. El transporte usa TX asincrono y recoge RX mientras el envio esta pendiente, como en las lecturas grandes. No equivale a escribir paginas mayores de 256 bytes.

Ambos modos emiten exactamente la misma secuencia SPI y respetan el limite de pagina. El cambio esta en el numero de intercambios del host; WREN, comprobacion WEL, espera WIP y verificacion se mantienen.

## Secuencia de operacion

1. Validar la imagen local y mostrar las opciones en el plan.
2. Guardar dos lecturas completas e identicas del contenido actual.
3. Seleccionar explicitamente la velocidad de escritura y comprobar RDID tres veces.
4. Borrar solo sectores diferentes y programar sus paginas no uniformes FF.
5. Esperar WIP, deshabilitar escritura y comprobar WEL/WIP.
6. Restaurar el divisor de referencia, tambien si falla la secuencia de escritura.
7. Verificar toda la flash con el perfil de lectura elegido.
8. Liberar y recargar la FPGA, comprobando CONF_DONE.

Si falla la seleccion de velocidad o RDID, no se envia WREN ni borrado. Si falla una verificacion, no se declara exito. Restaurar la velocidad no restaura automaticamente los bytes de una programacion incompleta; esa recuperacion requiere el respaldo y una operacion explicita.

## Uso

```sh
./target/release/dpl program imagen.spi.bin \
  --read-profile fast --write-bitbang-baud 38400 --write-page-mode burst
./target/release/dpl program imagen.spi.bin \
  --backup respaldos/antes-de-cargar --read-profile fast \
  --write-bitbang-baud 38400 --write-page-mode burst --execute
```

El primer comando muestra un plan local sin USB. Los valores del ejemplo son explicitos; consultar las mediciones fisicas antes de elegir el ajuste para una placa.

## Registros y tiempos

El registro conserva velocidad y modo seleccionados, `programmed_pages`, `programmed_data_bytes`, `erase_operations_seconds`, `page_operations_seconds` y `programming_seconds`. Los tiempos de borrado/pagina abarcan las funciones completas (comandos, transferencias, comprobaciones y espera), no una medicion aislada del tiempo interno del chip. El tiempo total de programacion excluye seleccion de velocidad, RDID previo, respaldo y verificacion; incluye comandos, esperas y auditoria de la fase de escritura.

Referencia de protocolo: [MX25V4006E, revision 1.9](https://www.macronix.com/Lists/Datasheet/Attachments/8646/MX25V4006E%2C%202.5V%2C%204Mb%2C%20v1.9.pdf), secciones RDSR, Sector Erase y Page Program. La memoria exige WREN antes de modificar datos, conserva paginas de 256 bytes y senala la ocupacion mediante WIP.

Las nuevas pruebas comparan las transacciones de ambos modos, los limites de pagina, las protecciones, la velocidad de los opcodes, la restauracion al terminar y el rechazo de configuraciones invalidas. Total actual: 53 pruebas correctas y Clippy sin advertencias.
