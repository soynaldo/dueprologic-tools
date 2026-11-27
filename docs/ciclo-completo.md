# Ciclo completo de programacion y recuperacion con Rust

> Informe historico: describe el ensayo y los valores de su version. La politica vigente es fast por defecto; ver [perfiles actuales](perfiles.md) y [comandos](comandos.md).
Fecha: 27 de noviembre de 2026. Proyecto de Reynaldo Veloz.

**Resultado: ciclo completado. La placa vuelve a contener el programa de LED anterior a la prueba.** Se validaron el respaldo doble rapido, la carga de una imagen distinta, su verificacion completa, la recuperacion de la imagen anterior y una verificacion independiente posterior. CONF_DONE subio despues de cada operacion.

## Imagenes

- Anterior: SW3 controla LED0 con `led_n <= not switch_in`.
- Temporal: mismos pines (entrada 91, salida 115), con `led_n <= switch_in`.
- Las imagenes difieren en siete bytes repartidos en dos sectores: 0x00000 y 0x4E000.
- La compilacion de la prueba temporal se hizo fuera de la herramienta Rust, en `~/FPGA_projects/function-generator/pruebas/04_led_invertido/`.

Hash SHA-256 anterior y recuperado: `b3d91cec48b665717ee2393da837540450f7fb6f6fa62c886a2e3f70b99fdd61`.

Hash temporal: `5392dae20498cd699bab337823e59265872264ad96a9c321cf40b4a41b4236d3`.

## Resultados

| Etapa | Tiempo registrado | Resultado |
|---|---:|---|
| Respaldo independiente, dos copias | 2.964 s | Identicas al programa anterior |
| Respaldo automatico antes de cargar | 2.972 s | Dos copias identicas |
| Escritura temporal, dos sectores | 5.379 s | Perfil conservador |
| Verificacion temporal, 512 KiB | 1.481 s | Imagen temporal exacta |
| Respaldo automatico antes de recuperar | 2.961 s | Dos copias de la imagen temporal |
| Recuperacion, dos sectores | 5.410 s | Perfil conservador |
| Verificacion de recuperacion, 512 KiB | 1.485 s | Imagen anterior exacta |
| Verificacion independiente final | 1.476 s | Imagen anterior exacta |

Los tiempos de operacion incluyen el trabajo de cada fase y sus registros; no incluyen todo el reset/recarga de la operacion. No deben confundirse con los tiempos READ aislados de los benchmarks.

## Perfiles usados

Las lecturas usan `fast`: 4096 bytes por bloque y argumento bit-bang 614400. Todas las operaciones WREN, borrado de sector, programacion y deshabilitacion de escritura usan el divisor conservador, configurado explicitamente antes del borrado. La velocidad rapida no se hereda de las lecturas.

47 pruebas automaticas correctas y Clippy sin advertencias. Las pruebas de perfil verifican la velocidad asociada a cada opcode de escritura en el modelo. El ciclo fisico comprueba el resultado completo en flash. No se ha ensayado escritura a alta velocidad ni recuperacion desde un corte de alimentacion intencional.

## Evidencias y respaldos

Directorio de copias: `~/FPGA_projects/respaldos/ciclo-rust-2026-11-27/`.

- `estado-inicial/`: dos lecturas de la configuracion anterior.
- `antes-de-cargar/`: respaldo automatico de la configuracion anterior.
- `antes-de-recuperar/`: respaldo automatico de la configuracion temporal.

Registros del ciclo en `.dpl/cycle-tests/runs/`; resumen completo en `.dpl/cycle-tests/summary.json`. Los respaldos originales de fabrica en `~/FPGA_projects/respaldos/dueprologic-original-intento2/` se comprobaron sin cambios.

La prueba visual de LED0 durante la configuracion temporal no recibio confirmacion. La configuracion recuperada coincide byte por byte con la que Reynaldo ya habia probado fisicamente. No se presenta esta verificacion de flash como una nueva observacion visual del LED.
