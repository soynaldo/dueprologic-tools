# Perfiles de lectura y escritura

La herramienta define dos perfiles de lectura para `backup`, `verify`, `program` y `restore`. Se seleccionan con `--read-profile`. El perfil predeterminado es `conservative`.

| Perfil | Bloque de lectura | Velocidad |
|---|---:|---|
| conservative | 10 bytes de flash | Inicializacion historica |
| fast | 4096 bytes de flash | Argumento libftdi 614400 con SYNCBB activo |

El valor de velocidad es un argumento de API, no Hz medidos. La equivalencia del divisor historico es 9600 antes de activar bit-bang o 2400 despues de activarlo.

## Separacion entre lectura y escritura

El perfil rapido solo se aplica al respaldo previo y a la verificacion. Cada lectura rapida:

1. Selecciona la velocidad.
2. Comprueba RDID tres veces.
3. Lee los datos manteniendo CS en la transaccion.
4. Restaura el divisor historico aunque falle la lectura.

Sin opciones personalizadas de escritura, antes del borrado o programacion se fija explicitamente el argumento 2400. Si ese ajuste falla, no se envia WREN ni borrado. El registro conserva `write_profile: conservative` y `write_bitbang_baud: 2400`. Las opciones explicitas de escritura permiten elegir otra velocidad y modo de pagina; ver [opciones de escritura](opciones-escritura.md).

Esto mantiene separadas las validaciones de lectura y escritura. El limite de pagina sigue siendo 256 bytes y el sector 4096 bytes.

## Archivos y registros

El manifiesto de respaldo añade campos opcionales: `read_profile`, `read_block_flash_bytes`, `read_bitbang_baud` y `read_pass_seconds`. Los manifiestos anteriores siguen siendo legibles. Solo `matching` con dos archivos completos, hashes correctos y contenido identico se admite como destino de recuperacion.

Los registros de operacion separan `backup_seconds`, `programming_seconds` y `verification_seconds`. Los tiempos de respaldo incluyen guardado de copias y metadatos; los de cada pasada incluyen el cambio/restauracion de velocidad y las comprobaciones del perfil. No son directamente la misma medida que el tiempo READ aislado de `bench-speed`.

## Comandos

```sh
./target/release/dpl backup respaldos/estado-actual --read-profile fast
./target/release/dpl verify imagen.spi.bin --read-profile fast
./target/release/dpl program imagen.spi.bin \
  --backup respaldos/antes-de-cargar --read-profile fast --execute
./target/release/dpl restore respaldos/estado-anterior \
  --backup respaldos/antes-de-recuperar --read-profile fast --execute
```

## Comprobaciones automaticas

Se añaden cinco pruebas: respaldo y verificacion rapidos con todas las escrituras en velocidad conservadora; cancelacion por dos lecturas distintas; falla al seleccionar velocidad rapida; preservacion del perfil conservador; y rechazo de escritura si no se puede restablecer la velocidad conservadora. Total: 47 pruebas correctas, con Clippy sin advertencias.
