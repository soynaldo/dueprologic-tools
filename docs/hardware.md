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

La herramienta usa bit-bang sincronico, no MPSSE convencional: MISO esta en ADBUS5 en lugar del pin habitual de entrada MPSSE. Cada bit utiliza tres estados bajo/alto/alto y se compensa una muestra de retardo en el retorno. Los bloques contienen hasta 256 estados; no se llena la FIFO completa antes de leer su retorno.

Comandos: RDID 9F, READ 03, RDSR 05, WREN 06, WRDI 04, borrado de sector 20 y programacion de pagina 02. No se implementa cambio de protecciones, EEPROM FTDI ni borrado global.

Referencias de desarrollo:

- Esquema local `~/FPGA_projects/recursos/DPL_USB_FPGA_SCHEMATIC_V7.pdf`, hojas 1 y 3.
- Medidas y ensayos en `~/FPGA_projects/docs/programacion-linux.md`.
- [MX25V4006E, revision 1.9](https://www.macronix.com/Lists/Datasheet/Attachments/8646/MX25V4006E%2C%202.5V%2C%204Mb%2C%20v1.9.pdf).
- [API libftdi1 y declaraciones de ftdi.h](https://www.intra2net.com/en/developer/libftdi/documentation/ftdi_8h.html).

El FTDI integrado no es el conector JTAG externo ni un USB-Blaster estandar. Esta herramienta usa la flash compartida con el arranque Active Serial de la FPGA.

## Limite experimental de lectura ampliado

Para el experimento de bloques, `read` y `bench-read` pueden intercambiar hasta 128 bytes de flash por bloque: 3072 estados de pines. Este limite se mantiene por debajo de los buffers de 4 KiB TX/RX por interfaz descritos en la [hoja de datos del FT2232H](https://www.ftdichip.cn/Support/Documents/DataSheets/ICs/DS_FT2232H.pdf), seccion 4.2. Sigue siendo un intercambio secuencial de envio/recepcion. La mencion anterior de 256 estados describe el limite original conservado para los comandos de programacion.

## Segunda etapa: mas alla de la FIFO

La segunda etapa acepta hasta 4096 bytes SPI por bloque, equivalentes a 98304 estados. Al superar 3072 estados, el transporte encola TX mediante `ftdi_write_data_submit`, empieza a recoger RX y consume el resultado de TX con `ftdi_transfer_data_done` solo despues de recoger todas las muestras. Asi se drena RX mientras siguen emitiendose estados. Ante un error se cancela la transferencia pendiente antes de soltar su buffer.

Se usa una sola hebra/contexto, aprovechando el procesamiento de eventos de las funciones sincronas de libusb. No se llama a `done` antes de recoger RX; esperar toda la escritura con RX sin atender reintroduciria el problema de buffers.

Referencias de implementacion:

- [libftdi: envio, finalizacion y cancelacion de transferencias](https://www.intra2net.com/en/developer/libftdi/documentation/ftdi_8c_source.html).
- [libusb: la API sincrona procesa eventos sobre su API asincrona](https://libusb.sourceforge.io/api-1.0/libusb_mtasync.html).

El limite de 4096 bytes de flash por bloque es una politica del software para acotar memoria y duracion; no representa una FIFO fisica de 98304 bytes. No cambia las paginas fisicas de 256 bytes de la memoria.
