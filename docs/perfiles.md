# Perfiles de rendimiento — referencia vigente 0.4

Un perfil configura conjuntamente lectura y escritura. La CLI y las funciones normales de la biblioteca usan **fast por defecto**.

| Parametro | fast | conservative |
|---|---:|---:|
| Bloque de lectura, bytes utiles | 4096 | 10 |
| Argumento libftdi de lectura con SYNCBB activo | 614400 | Divisor historico |
| Argumento libftdi de escritura con SYNCBB activo | 614400 | 2400 |
| Pagina de escritura | burst | chunked |
| Pagina fisica de flash | 256 bytes | 256 bytes |
| Sector fisico de flash | 4096 bytes | 4096 bytes |
| Respaldo previo | Dos lecturas identicas | Dos lecturas identicas |
| Verificacion posterior | Los 512 KiB completos | Los 512 KiB completos |

`dpl program imagen --backup carpeta-nueva --execute` ya selecciona fast para todo el flujo. No necesita `--read-profile`, `--write-bitbang-baud` ni `--write-page-mode`.

`--profile conservative` cambia conjuntamente lectura y escritura a la alternativa anterior. El perfil se acepta en cualquier posicion de la CLI. Los parametros de medicion de los benchmarks son propios de cada ensayo y no cambian con este selector.

## Protocolo comun

La apertura, identificacion inicial y recarga usan el divisor de referencia. Cada cambio de velocidad comprueba RDID antes de escribir o de leer con el perfil rapido. La escritura espera WIP, confirma WEL, respeta limites de pagina, deshabilita escritura al terminar y restaura el divisor de referencia. No se cambian protecciones de flash ni EEPROM FTDI.

Los valores de baud son argumentos API, no frecuencias de pin medidas. libftdi multiplica por cuatro el argumento si SYNCBB ya esta activo. El divisor historico corresponde a 9600 antes de activar bit-bang o 2400 despues de activarlo.

## Ajustes y precedencia

1. El perfil global resuelve todos los valores normales.
2. Un ajuste avanzado explicito reemplaza solo su parametro.
3. El plan y los registros muestran los valores efectivos. Una combinacion distinta de ambos perfiles se identifica como personalizada.

Los indicadores antiguos `--read-profile` se aceptan para compatibilidad, como reemplazo de lectura solamente, pero estan ocultos en la ayuda normal. No se recomiendan para recetas nuevas; consultar [migracion](migracion-0.4.md).

## Biblioteca Rust

`profile::Profile::default()` es `Profile::Fast`. `ReadProfile` se conserva como alias compatible. `WriteOptions::default()` es el escritor fast. `workflow::backup`, `verify` y `program` usan el perfil normal. `program_with_profile(..., Profile::Conservative)` selecciona lectura y escritura conservadoras; para mezclas deliberadas existe `program_with_options`.

Los primitivos SPI de bajo nivel no eligen velocidades por si solos: deben ejecutarse dentro de una sesion de placa y de un perfil. El divisor de limpieza conserva su valor seguro aun cuando el perfil normal sea rapido.
