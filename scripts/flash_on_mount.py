#!/usr/bin/env python3
"""Wait for a UF2 volume, then copy one firmware image onto it.

The copy uses a single `cp` stream. Chunked partial writes through the FAT
layer can stall long enough that the UF2 bootloader abandons the transfer and
detaches mid-copy; a plain `cp` of the whole file is the mechanism verified on
hardware. The bootloader reboots the board the moment it has every block, so a
volume that detaches right after the copy is the success signature.
"""

from __future__ import annotations

import argparse
import subprocess
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DEFAULT_FIRMWARE = REPO / "firmware" / "opensk-supermini-nrf52840.uf2"
DEFAULT_MOUNT = Path("/Volumes/NICENANO")


def wait_and_flash(source: Path, mount: Path, timeout: float) -> None:
    source = source.resolve()
    if not source.is_file():
        raise SystemExit(f"firmware not found: {source}")
    deadline = time.monotonic() + timeout
    info = mount / "INFO_UF2.TXT"

    while time.monotonic() < deadline:
        if not info.is_file():
            time.sleep(0.1)
            continue
        time.sleep(0.4)
        result = subprocess.run(
            ["cp", "-X", str(source), f"{mount}/"],
            capture_output=True,
            text=True,
        )
        time.sleep(1.0)
        if not mount.exists():
            print(
                f"flashed {source.name}: volume detached after copy "
                "(bootloader reboot)",
                flush=True,
            )
            return
        if result.returncode == 0:
            print(f"flashed {source.name}: copy completed", flush=True)
            return
        print(
            f"copy failed while the volume stayed mounted: "
            f"{result.stderr.strip()}; retrying",
            flush=True,
        )
        time.sleep(0.5)

    raise SystemExit(f"{mount} did not become writable within {timeout:g} seconds")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("firmware", nargs="?", type=Path, default=DEFAULT_FIRMWARE)
    parser.add_argument("--mount", type=Path, default=DEFAULT_MOUNT)
    parser.add_argument("--timeout", type=float, default=600)
    return parser.parse_args()


if __name__ == "__main__":
    args = parse_args()
    wait_and_flash(args.firmware, args.mount, args.timeout)
