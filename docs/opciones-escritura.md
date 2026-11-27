# Escritura — referencia vigente 0.4

La operacion habitual usa `fast`: argumento API 614400 y paginas `burst`. Se selecciona automaticamente en `program` y `restore`, incluyendo respaldo y verificacion rapidos.

```sh
dpl program imagen.spi.bin --backup respaldos/antes --execute
# Alternativa para toda la operacion:
dpl --profile conservative program imagen.spi.bin --backup respaldos/antes-lento --execute
```

Cada carpeta debe ser nueva. Sin `--execute` solo se muestra el plan local.

## Ajustes avanzados

`--write-bitbang-baud` reemplaza solo el argumento API de escritura (2400 a 1000000). No expresa Hz GPIO medidos. `--write-page-mode chunked|burst` reemplaza su organizacion USB. Para la operacion normal no se necesitan estos indicadores. Los valores efectivos aparecen en plan y registros; una mezcla se identifica como personalizada.

`chunked` fragmenta el comando en diez bytes SPI por intercambio, con CS continuo. `burst` envia opcode, direccion y hasta 256 bytes de pagina en una onda: 6245 estados para una pagina completa. TX asincrono y RX concurrente evitan llenar buffers antes de leer. Ambos modos respetan la misma pagina fisica de 256 bytes y generan el mismo protocolo SPI.

## Integridad y registros

Antes del primer borrado se guardan dos lecturas completas e identicas. Se comprueban RDID, WEL y WIP, se modifican solo sectores diferentes, se deshabilita escritura y se restaura el divisor de referencia. Luego se verifican los 524288 bytes y CONF_DONE tras recargar. Un error no provoca cambio automatico de perfil ni recuperacion automatica de contenido.

Los registros conservan opciones efectivas, paginas/bytes programados, `erase_operations_seconds`, `page_operations_seconds` y `programming_seconds`. Los tiempos incluyen comandos, intercambios y esperas de su fase, no aislan el tiempo interno del chip. La fase de escritura excluye respaldo y verificacion. Consultar [perfiles](perfiles.md), [ajustes avanzados](avanzado.md) y el [informe historico de medicion](escritura-rapida.md).
