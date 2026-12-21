# USBRelay8 protocol

USB and UART use the same relay command bytes and output mask, but different framing. UART is not a byte-for-byte copy of the USB HID report.

## Shared relay commands

All byte values in the tables are hexadecimal.

| Opcode | Channel        | Action              |
| ------ | -------------- | ------------------- |
| `FF`   | `01`-`08`      | Turn one relay on   |
| `FD`   | `01`-`08`      | Turn one relay off  |
| `FE`   | `00` (ignored) | Turn all relays on  |
| `FC`   | `00` (ignored) | Turn all relays off |

Mask bit 0 represents relay 1; bit 7 represents relay 8. `00` means all off and `FF` means all on. The firmware does not accept `09` as a channel for `FF` or `FD`; use the all-relay opcodes instead.

## USB HID

Use HID feature reports on interface 0. `SET_REPORT` sends the opcode in the first payload byte and, for individual relay commands, the channel in the second. For example, an eight-byte payload to turn relay 1 on is `FF 01 00 00 00 00 00 00`. There is no application-level checksum. A successful write completes with the USB control transfer, not with a UART-style reply.

`GET_REPORT` returns eight payload bytes: five identifier bytes, two zero bytes, and the relay mask. USB also supports setting the five-byte identifier via `SET_REPORT`: `FA <id0> <id1> <id2> <id3> <id4> 00 00`. UART does not expose the identifier.

## Boot mode selection

Install a 10 kΩ pull-down from PB3/MOSI to relay board GND. At boot, the firmware samples PB3 with its internal pull-up disabled. Low selects USB HID. A UART transmitter driving PB3 idle-high selects UART, even if a USB host is connected. The selection stays fixed until reset.

For ISP flashing, leave the 10 kΩ resistor in place but disconnect UART transmitter from PB3/MOSI so it cannot contend with the programmer.

## UART

Use any logic-level UART interface compatible with the relay board's signal levels. Connect its TX to PB3/MOSI (relay board RX), its RX to PB4/MISO (relay board TX), and share ground. Configure the interface for **2400 baud, 8N1** with no flow control. If using a USB-to-UART adapter, substitute the serial device assigned by your system.

- Request: `A5 opcode channel checksum`. The checksum is `A5 XOR opcode XOR channel`. Use `00 00` for opcode and channel to read status without changing any outputs.
- Reply: `5A result mask checksum`. The checksum is `5A XOR result XOR mask`. Result `00` means success; `01` means the request was rejected. The mask is the board's reported output state, not a measurement of relay contact continuity.
- Requests with a bad checksum or incomplete framing may be dropped without a reply. Wait for the reply or a timeout before sending another request.

| Exchange                              | Bytes on the wire |
| ------------------------------------- | ----------------- |
| Read status                           | `A5 00 00 A5`     |
| Successful reply with all outputs off | `5A 00 00 5A`     |
| Turn relay 1 on                       | `A5 FF 01 5B`     |
| Successful reply with only relay 1 on | `5A 00 01 5B`     |
| Turn all relays off                   | `A5 FC 00 59`     |
