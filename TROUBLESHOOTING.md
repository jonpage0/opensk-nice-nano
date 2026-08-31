# Troubleshooting

The diagnostic firmware reports initialization progress through the onboard P0.15 LED. It does not erase credential storage.

Flash `firmware/opensk-supermini-nrf52840-diagnostic.uf2`, then power-cycle the board.

## Diagnostic codes

The diagnostic emits three one-time groups, then repeats the highest USB event seen.

| LED count | Meaning |
| ---: | --- |
| 1 | External high-frequency clock initialized |
| 2 | USB device constructed and pull-up connected |
| 3 | Credential store mounted; diagnostic loop running |
| 4 | Raw nRF52840 `EVENTS_USBRESET` observed |
| 5 | Raw nRF52840 `EVENTS_EP0SETUP` observed |

The diagnostic does not answer USB setup requests, so it is not expected to enumerate as a FIDO device. A repeating count of 5 proves that the host reached endpoint-zero setup.

## `NICENANO` does not appear

1. Use a USB data cable.
2. Double-tap reset within approximately half a second.
3. If the switch is unreliable, bridge RST to GND twice.
4. Confirm that `INFO_UF2.TXT` reports `Board-ID: nRF52840-nicenano` before using the included bootloader updater.

## UF2 copies but the application does not run

The Adafruit bootloader with S140 starts applications at `0x26000`. The direct linker target in this repository places the vector table there. UF2 application blocks below the bootloader's `USER_FLASH_START` are ignored.

Use `scripts/verify_uf2.py` to confirm that the image starts at `0x26000` and does not write into the credential store.

## Host detects attachment but gets no descriptors

The port contains these compatibility changes:

- explicit USBD disable and event cleanup before nrf-usbd initialization;
- Nordic's factory-configuration checks for errata 171 and 187;
- 64-byte endpoint-zero packets;
- USB supply-ready wait before pull-up connection;
- forced reconnect after platform initialization;
- HFXO stop/start when the bootloader leaves the external clock running.

The overnight debugging session did not isolate every change independently. Do not describe any one item as the sole root cause without a separate removal test.

## Control test

If the diagnostic does not reach count 4 or 5, flash the official CircuitPython build for nice!nano. A mounted `CIRCUITPY` volume proves the cable, board, bootloader, voltage rail, and application slot can enumerate over USB. Restore OpenSK afterward; do not use CircuitPython's flash contents as OpenSK credential storage.

## Production boots but platform commands fail

The direct target is single-sided. It reports side A, returns `NotEnough` for opposite-side and platform-update operations, and does not mount Wasefire's A/B update storage. Use the direct target only with the build command in this repository.
