# Perfil DueProLogic validado

La placa del proyecto usa una FPGA EP4CE6E22C8 y un FT2232HQ con dos interfaces. El canal A conduce el acceso a flash y las senales de configuracion; el canal B queda conectado a otras E/S de la FPGA y no se utiliza aqui.

| ADBUS | Funcion | Conexion |
|---|---|---|
| 0 | CLK | Flash 6 / FPGA DCLK 12 |
| 1 | MOSI | Flash 5 / FPGA ASDO 6 |
| 2 | CONF_DONE, entrada | FPGA 92 |
| 3 | nCONFIG | FPGA 14 |
| 4 | Sin uso | Entrada |
| 5 | MISO, entrada | Flash 2 / FPGA DATA0 13 |
| 6 | nCE | FPGA 21 |
| 7 | CS | Flash 1 / FPGA nCSO 8 |

Memoria: marcaje comunicado 25V4006E, ID repetido c2 20 13 y 512 KiB. El identificador no distingue por si solo todos los modelos compatibles; se combina con el marcaje y las conexiones verificadas. La placa se ensayo con hub USB y el cable que estabilizaron la comunicacion.

Durante el acceso se mantiene nCONFIG bajo y nCE alto. Se comprueba que CONF_DONE bajo confirme el reset antes de conducir el bus SPI. Al terminar se sueltan CLK/MOSI/CS, se lleva nCE a bajo, se eleva nCONFIG y se comprueba CONF_DONE. El modo FTDI queda con todos los pines como entradas en bit-bang; no vuelve a UART porque TXD comparte DCLK.

La herramienta usa bit-bang sincronico, no MPSSE convencional: MISO esta en ADBUS5 en lugar del pin habitual de entrada MPSSE. Cada bit utiliza tres estados bajo/alto/alto y se compensa una muestra de retardo en el retorno. Los intercambios de hasta 3072 estados usan envio/recepcion secuenciales. Los mayores usan TX asincrono y recogen RX durante el envio. El limite de software es 98304 estados: 4096 bytes de datos SPI, no el tamano de una FIFO fisica. Una pagina burst completa usa 6245 estados y conserva el limite fisico de 256 bytes.

Comandos: RDID 9F, READ 03, RDSR 05, WREN 06, WRDI 04, borrado de sector 20 y programacion de pagina 02. No se implementa cambio de protecciones, EEPROM FTDI ni borrado global.

Referencias de desarrollo:

- Esquema local `~/FPGA_projects/recursos/DPL_USB_FPGA_SCHEMATIC_V7.pdf`, hojas 1 y 3.
- Medidas y ensayos en `~/FPGA_projects/docs/programacion-linux.md`.
- [MX25V4006E, revision 1.9](https://www.macronix.com/Lists/Datasheet/Attachments/8646/MX25V4006E%2C%202.5V%2C%204Mb%2C%20v1.9.pdf).
- [API libftdi1 y declaraciones de ftdi.h](https://www.intra2net.com/en/developer/libftdi/documentation/ftdi_8h.html).

El FTDI integrado no es el conector JTAG externo ni un USB-Blaster estandar. Esta herramienta usa la flash compartida con el arranque Active Serial de la FPGA.

## Rendimiento vigente

El perfil fast predeterminado usa bloques de lectura de 4096 bytes y pagina burst, con argumento libftdi 614400. La apertura usa 9600 antes de activar SYNCBB; la restauracion usa 2400 con SYNCBB activo, equivalente por el factor cuatro de libftdi. No son frecuencias GPIO medidas.

El transporte encola TX, recoge RX mediante libftdi/libusb y finaliza TX despues de consumir las muestras. Ante error cancela la transferencia antes de soltar el buffer. Se mantiene una sola hebra/contexto. Los [informes historicos](validacion.md) conservan las etapas anteriores y sus limites, que ya no son los valores normales.
