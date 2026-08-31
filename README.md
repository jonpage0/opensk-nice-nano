# OpenSK for SuperMini nRF52840 boards

This repository provides an OpenSK/Wasefire port for SuperMini nRF52840 boards that use the nice!nano-compatible pinout and Adafruit UF2 bootloader.

Tested hardware: SuperMini nRF52840 Black Gold. The initial firmware enumerated as a FIDO HID device on macOS and completed WebAuthn registration, PIN setup, and authentication in Chrome.

> **Security status:** This is research firmware, not a FIDO-certified product. The production build enables nRF52840 APPROTECT on first boot, but the stock Adafruit bootloader still accepts unsigned firmware and exposes application readback. APPROTECT is SWD defense in depth, not a physical-security boundary. Do not use this key as the only authentication method for an account.

## Features

- CTAP2/FIDO2 and CTAP1/U2F
- Client PIN and user verification
- Persistent credential storage in internal flash
- Physical user-presence input on P0.24
- Adafruit UF2 drag-and-drop updates
- Production and non-destructive diagnostic builds

## Hardware

You need:

- a SuperMini nRF52840 board with the nice!nano-compatible pinout;
- a USB-C data cable;
- a normally open momentary switch between P0.24 and GND, or tweezers for initial testing.

The tested board uses P0.15 for its status LED. Clone variants may use a different LED color.

## Install

### 1. Check the bootloader

Double-tap reset. The `NICENANO` volume should appear. Open `INFO_UF2.TXT`.

The tested configuration is:

```text
UF2 Bootloader 0.11.0
Board-ID: nRF52840-nicenano
SoftDevice: S140 6.1.1
```

If the bootloader is older, copy `firmware/update-nice_nano_bootloader-0.11.0_nosd.uf2` to `NICENANO`. This is Adafruit's unmodified 0.11.0 updater for the nice!nano board ID.

### 2. Flash OpenSK

Double-tap reset again, then copy:

```text
firmware/opensk-supermini-nrf52840.uf2
```

The board reboots when the copy completes. The first boot may reset once after programming `UICR.APPROTECT`.

### 3. Test

Open [webauthn.io](https://webauthn.io) in Chrome or another WebAuthn browser.

1. Register a credential.
2. When the browser requests user presence, press the P0.24-to-GND button.
3. Set the authenticator PIN when prompted.
4. Authenticate with the saved credential.

## Upgrade without losing credentials

Production UF2 images write only the application region. Credential storage remains at `0xda000..0xe0000`.

To upgrade an existing production key:

1. Double-tap reset.
2. Copy the new production UF2 to `NICENANO`.
3. Power-cycle the board.
4. Authenticate with an existing credential before deleting the old firmware copy.

Do not flash the diagnostic image onto a key unless its release notes state that the diagnostic is non-destructive. Do not use CTRL-AP `ERASEALL` to recover debug access unless you intend to erase every credential and the UICR configuration.

## Build from source

Prerequisites:

- Git
- Rustup
- Python 3
- `rsync`
- Linux packages required by `libusb` when building on Linux

Build:

```bash
./setup.sh
./scripts/build_firmware.sh
```

Output:

```text
dist/opensk-supermini-nrf52840.uf2
dist/opensk-supermini-nrf52840-diagnostic.uf2
dist/SHA256SUMS
```

The setup script pins:

- OpenSK: `b3b16fb3af12bd8249b9e2a6b4b5869d9036ccda`
- Wasefire: `6d8f4fc9714004af9d86b4218da0ce6d52db84f4`
- Rust: `nightly-2026-06-03` through OpenSK's toolchain file

## Repository contents

| Path | Purpose |
| --- | --- |
| `firmware/` | Prebuilt UF2 images, checksums, and build manifest |
| `overlay/` | Source files applied over pinned OpenSK and Wasefire revisions |
| `scripts/build_firmware.sh` | Builds production and diagnostic UF2 images |
| `scripts/flash_on_mount.py` | Waits for `NICENANO` and flashes one UF2 |
| `scripts/flash_sequence.py` | Updates the tested bootloader, then flashes production firmware |
| `scripts/verify_uf2.py` | Checks UF2 family, address bounds, and store separation |
| `TROUBLESHOOTING.md` | Observed symptoms and diagnostic procedure |
| `SECURITY.md` | Security properties and recovery behavior |
| `RELEASES.md` | Release provenance, reproducibility status, and upgrade gates |
| `THIRD_PARTY_NOTICES.md` | Upstream revisions and license notices |

## Security properties and limits

The production build programs `UICR.APPROTECT` and locks the hardened software branch on nRF52840 configurations covered by Nordic erratum 249. APPROTECT blocks debugger access; it does not encrypt internal flash or add side-channel resistance.

Recovery through CTRL-AP `ERASEALL` erases application flash, the credential store, and UICR. UF2 application upgrades remain available through the Adafruit bootloader and do not require SWD.

The stock bootloader permits physical firmware replacement. See [SECURITY.md](SECURITY.md) before enrolling any sensitive account.


## License

Repository-original files are MIT licensed. Modified OpenSK and Wasefire files remain Apache-2.0. The vendored nrf-usbd source remains MIT OR Apache-2.0. Full license texts and notices are in `LICENSES/` and `THIRD_PARTY_NOTICES.md`.
