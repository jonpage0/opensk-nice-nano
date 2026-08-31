# Roadmap

## Before sensitive use

- Verify APPROTECT with an SWD probe on older and hardened nRF52840 configurations.
- Test at least one genuine nice!nano before claiming support.
- Replace the stock Adafruit bootloader with an authenticated-update design that removes `CURRENT.UF2` application readback and enforces anti-rollback.
- Add store-version migration tests before changing OpenSK revisions.

## Hardware

- Add a normally open user-presence button between P0.24 and GND.
- Publish a case that exposes USB-C, the button, and the bootloader reset control.
- Evaluate nice!view SPI display pin assignments and power consumption.
- Evaluate LiPo power and charging on specific SuperMini board variants.

## Firmware

- Upstream the SuperMini board target where its direct single-sided platform contract fits Wasefire.
- Submit the exact Nordic MDK errata checks to nrf-usbd.
- Replace software cryptography where nRF52840 hardware support provides a measured benefit.
- Make builds bit-identical across different checkout paths.

## Management interface

A future companion application may use BLE for management operations such as firmware version, credential metadata, and device settings. BLE authentication transport and iOS support require separate feasibility and security review. They are not part of the current release.
