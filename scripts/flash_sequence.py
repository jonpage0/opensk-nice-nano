#!/usr/bin/env python3
"""Install the tested bootloader, then the production OpenSK firmware."""

from __future__ import annotations

import argparse
import time
from pathlib import Path

from flash_on_mount import REPO, wait_and_flash

BOOTLOADER = REPO / "firmware" / "update-nice_nano_bootloader-0.11.0_nosd.uf2"
FIRMWARE = REPO / "firmware" / "opensk-supermini-nrf52840.uf2"
DEFAULT_MOUNT = Path("/Volumes/NICENANO")


def wait_for_info(mount: Path, timeout: float) -> str:
    deadline = time.monotonic() + timeout
    info = mount / "INFO_UF2.TXT"
    while time.monotonic() < deadline:
        try:
            if info.is_file():
                return info.read_text()
        except OSError:
            pass
        time.sleep(0.1)
    raise SystemExit(f"{mount} did not appear within {timeout:g} seconds")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mount", type=Path, default=DEFAULT_MOUNT)
    parser.add_argument("--timeout", type=float, default=600)
    args = parser.parse_args()

    print("double-tap reset to mount NICENANO")
    info = wait_for_info(args.mount, args.timeout)
    if "Board-ID: nRF52840-nicenano" not in info:
        raise SystemExit("refusing bootloader update: unexpected Board-ID")

    if "UF2 Bootloader 0.11.0" not in info:
        wait_and_flash(BOOTLOADER, args.mount, args.timeout)
        print("bootloader updated; double-tap reset again")
    else:
        print("bootloader 0.11.0 already installed")

    wait_and_flash(FIRMWARE, args.mount, args.timeout)


if __name__ == "__main__":
    main()
