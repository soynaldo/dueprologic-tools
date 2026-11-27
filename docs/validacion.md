# Validacion vigente — 0.4.0, 2026-11-27

## Software

58 pruebas correctas; formato y Clippy con advertencias tratadas como errores. Se verifican protocolo SPI, retardo de muestras, limites, protecciones, cancelacion, limpieza, hashes, manifiestos, respaldo doble, bloqueo, planes sin USB y configuraciones invalidas. Las pruebas nuevas comprueban que fast sea el valor normal de CLI y biblioteca, que conservative cambie lectura y escritura, y que la compatibilidad antigua siga disponible.

## Evidencia fisica previa

Unidad FTBMUYTF, JEDEC c2 20 13, hub/cable estables. Lecturas completas comparadas con referencias conocidas y dos copias identicas antes de cada carga. La lectura rapida de 512 KiB alcanzo una mediana de 1,412 s. Las 36 operaciones de carga/recuperacion comprobaron toda la flash y CONF_DONE.

La escritura de dos sectores (8192 bytes de paginas programadas) paso de una mediana de 5,410 s a 0,434 s con 614400 y burst; el flujo completo paso de 10,45 s a 5,47 s. Estos valores no describen una reprogramacion de 512 KiB. Se adopta 614400 porque aumentar a 1000000 no produjo una mejora significativa.

Evidencia local: `.dpl/write-tests/summary.json`, `.dpl/cycle-tests/summary.json` y los registros individuales. Respaldos en `~/FPGA_projects/respaldos/`. El respaldo de fabrica conserva SHA-256 `da7bdfb901ecdeac5a45aed22ca2136c5319c568ae55234c1fda863218c4653b`.

## Prueba de reloj con el flujo normal

Proyecto externo: `~/FPGA_projects/function-generator/pruebas/05_reloj`. Divide la entrada nominal de 100 MHz del pin 88 para parpadear LED0 a 1 Hz, pin 115 activo bajo. Simulacion Questa correcta con dos divisores y estado inicial; compilacion Quartus correcta y temporizacion a 100 MHz satisfecha. Carga completada con 0.4.0 sin opciones de velocidad: respaldo doble, 12 sectores, 190 paginas (48640 bytes), verificacion completa y CONF_DONE alto. Tiempo total 7,587 s; escritura 2,532 s. Reynaldo confirmo el parpadeo regular: reloj y contador validados funcionalmente. Evidencia en `validation.json`, `program.log` y README de esa prueba. CONF_DONE y verificacion de bytes no sustituyen observar el parpadeo; el parpadeo tampoco calibra la frecuencia exacta del oscilador.

## Informes historicos

Estos documentos conservan mediciones y decisiones de versiones anteriores; sus valores predeterminados no son la referencia actual:

- [Cronologia completa 0.1–0.3](historico-validacion-0.3.md)
- [Bloques iniciales](bloques-lectura.md)
- [Transferencias asincronas](bloques-asincronos.md)
- [Velocidad bit-bang](velocidad-bitbang.md)
- [Ciclo completo](ciclo-completo.md)
- [Escritura rapida](escritura-rapida.md)

La configuracion actual esta en [perfiles](perfiles.md) y [comandos](comandos.md). Sigue pendiente ampliar ensayos a mas placas/imagenes y cortes de alimentacion; no se declara equivalencia universal por compartir identificador USB.
