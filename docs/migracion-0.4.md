# Migracion de 0.3 a 0.4

Cambio principal: **fast es ahora el perfil normal de lectura y escritura**. Este cambio es deliberado y se aplica a CLI y funciones normales de biblioteca. Los controles de respaldo, WEL/WIP, verificacion y recarga permanecen.

| Antes | Ahora |
|---|---|
| `backup carpeta --read-profile fast` | `backup carpeta` |
| `verify imagen --read-profile fast` | `verify imagen` |
| `program imagen --read-profile fast --write-bitbang-baud 614400 --write-page-mode burst ...` | `program imagen ...` |
| Receta sin opciones para funcionamiento lento | Anadir `--profile conservative` |

`--profile` configura todo el flujo y funciona antes o despues del subcomando. `--read-profile` sigue aceptado como compatibilidad de lectura solamente, oculto de la ayuda normal; no se elimina un script existente por usarlo. Los ajustes individuales de bloque, baud o pagina siguen disponibles bajo Ajustes avanzados y reemplazan solo el valor indicado.

Los respaldos anteriores son compatibles y nunca se sobrescriben. El formato de imagen sigue siendo un binario SPI de 512 KiB listo para escribir. La compilacion y conversion siguen fuera de la herramienta. La version no anade Quartus ni Python como dependencias de ejecucion.

Biblioteca: `Profile` es el nombre principal del selector; `ReadProfile` es un alias compatible. Los metodos `backup`, `verify` y `program` ahora son rapidos; `program_with_profile(..., Conservative)` selecciona ambos lados conservadores. Para una mezcla intencional de parametros se usa `program_with_options`.

Los informes fechados de las versiones 0.1–0.3 conservan sus valores predeterminados y mediciones de aquel momento. Su cabecera los identifica como historicos. La referencia vigente es README, comandos, perfiles y avanzado.
