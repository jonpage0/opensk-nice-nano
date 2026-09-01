# Troubleshooting

This document is for the **ICBbuy SuperMini nRF52840** physical board. It is
not for a genuine nice!nano. `NICENANO` and `nRF52840-nicenano` below are the
factory bootloader’s compatibility identity only. Board-specific control
firmware must use CircuitPython target `supermini_nrf52840` and OpenSK target
`board-supermini-direct`.

Work top to bottom: the first fault below produces every symptom of the later
ones and takes two commands to rule out.

## No application runs, but the bootloader is healthy

Symptom: `NICENANO` mounts, UF2 copies complete, `INFO_UF2.TXT` reports
`SoftDevice: S140 6.1.1` — and every application is dead. OpenSK does not
enumerate, CircuitPython does not mount `CIRCUITPY`, nothing appears in the
host's USB device list.

Cause seen on real SuperMini stock: a factory-corrupt SoftDevice region behind
a genuine info block. The bootloader only reads the info page at `0x3000`, so
it reports S140 6.1.1 even when the SoftDevice code above `0x8000` is foreign
bytes. Application start executes SoftDevice code (`SD_MBR_COMMAND_INIT_SD`),
so a corrupt region kills every application before its first instruction —
while DFU mode, which never executes that code, stays perfectly healthy.

Check (with `NICENANO` mounted):

```bash
python3 scripts/check_softdevice.py
```

Repair, if pages report `BAD`:

```bash
python3 scripts/make_sd_repair.py
cp dist/sd-repair-s140-611.uf2 /Volumes/NICENANO/
```

Then flash the application again. The repair writes only `0x1000..0x25e00`,
verified byte-for-byte against Nordic's S140 6.1.1 release; the application
region and credential store are untouched.

Two facts behind this, both verified against Adafruit_nRF52_Bootloader 0.11.0
source: the bootloader accepts application-family UF2 writes across all of
`0x1000..0xEA000`, which is what makes the repair (and the original factory
corruption) possible; and after a UF2 flash it marks the application valid
without a checksum, so it will keep jumping into a corrupt SoftDevice rather
than fall back to DFU.

## Factory residue in the credential store

Boards that shipped with ZMK or other factory firmware can carry leftover data
in the store region `0xda000..0xe0000`. OpenSK mounts the store during boot; on
a board that never held OpenSK credentials, erase the region before first use.
The store pages are visible in `CURRENT.UF2` (the readback covers
`0x1000..0xEA000` at offset `address - 0x1000`); any byte other than `0xff`
in those pages on a fresh board is residue.

Do not erase the store on a board that holds real credentials.

## Production hard-faults when the button listener starts

The [reverse-engineered physical SuperMini PCB](https://github.com/sasodoma/nrf52840-promicro)
routes its battery-divider signal to P0.24 despite published schematics and
board definitions naming P0.04. P0.24 is therefore not a portable
edge-triggered button pin on this target.

Verified failure: official CircuitPython for `supermini_nrf52840` mounted and
ran normally, then entered hard-fault safe mode immediately when
`countio.Counter` configured P0.24 for falling-edge counting with a pull-up.
The identical test on P0.22 ran for 16 seconds with zero edges and no fault.
OpenSK therefore uses a normally open switch from **P0.22 to GND** for user
presence.

Do not copy old instructions that name P0.24. A build using P0.24 may enumerate
under polling diagnostics yet fail when production enables the GPIOTE button
channel.

## Onboard blue indicator

The visible blue indicator on the tested SuperMini is not a reliable
software-controlled LED. Do not infer firmware stages or success from its
blinking. Use USB product enumeration (`Wasefire`), WebAuthn behavior, or
`CURRENT.UF2` readback instead.

## `NICENANO` does not appear

1. Use a USB data cable.
2. Double-tap reset within approximately half a second.
3. If the switch is unreliable, bridge RST to GND twice.
4. Confirm that `INFO_UF2.TXT` reports `Board-ID: nRF52840-nicenano` before using the included bootloader updater.

## UF2 copies but the application does not run

The Adafruit bootloader with S140 starts applications at `0x26000`. The direct
linker target in this repository places the vector table there. Use
`scripts/verify_uf2.py` to confirm that an image starts at `0x26000` and does
not write into the credential store — and note the write-bounds fact above: a
malformed UF2 with blocks below `0x26000` will be written, silently, over the
SoftDevice.

## Host detects attachment but gets no descriptors

The port contains these verified compatibility changes:

- explicit USBD disable and event cleanup before nrf-usbd initialization;
- Nordic's factory-configuration checks for errata 171 and 187;
- 64-byte endpoint-zero packets;
- USB supply-ready wait before pull-up connection;
- forced reconnect after platform initialization;
- HFXO stop/start when the bootloader leaves the external clock running;
- a 700 ms HFXO-to-USBD settle interval preserved from the hardware-proven build;
- P0.22 rather than the battery-divider-connected P0.24 for user presence.

After flashing either release profile, cold-boot the board: unplug USB, wait two
seconds, and reconnect normally.

## Control test

If OpenSK does not enumerate, flash the official CircuitPython build for
**`supermini_nrf52840`**, never `nice_nano`. A mounted `CIRCUITPY` volume proves
the cable, board, bootloader, voltage rail, RAM, interrupts, and application
slot can enumerate over USB. Restore OpenSK afterward; CircuitPython may write
its own filesystem in application flash. If the correct SuperMini image also
fails, return to the SoftDevice check at the top.

## Production boots but platform commands fail

The direct target is single-sided. It reports side A, returns `NotEnough` for
opposite-side and platform-update operations, and does not mount Wasefire's A/B
update storage. Use the direct target only with the build command in this
repository.
