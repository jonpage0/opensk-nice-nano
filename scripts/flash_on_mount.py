#!/usr/bin/env python3
"""Wait for a UF2 volume, then copy one firmware image onto it."""

from __future__ import annotations

import argparse
import errno
import os
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DEFAULT_FIRMWARE = REPO / "firmware" / "opensk-supermini-nrf52840.uf2"
DEFAULT_MOUNT = Path("/Volumes/NICENANO")


def wait_and_flash(source: Path, mount: Path, timeout: float) -> None:
    source = source.resolve()
    if not source.is_file():
        raise SystemExit(f"firmware not found: {source}")
    expected = source.stat().st_size
    deadline = time.monotonic() + timeout
    info = mount / "INFO_UF2.TXT"

    while time.monotonic() < deadline:
        if not info.is_file():
            time.sleep(0.1)
            continue
        time.sleep(0.4)
        written = 0
        try:
            with source.open("rb") as src, (mount / source.name).open("wb", buffering=0) as dst:
                while chunk := src.read(16 * 1024):
                    written += dst.write(chunk)
                os.fsync(dst.fileno())
        except OSError as error:
            retriable_detach = error.errno in {errno.ENXIO, errno.EIO, errno.ENOENT}
            if retriable_detach and written == expected:
                print(f"flashed {source.name}; device rebooted")
                return
            if retriable_detach:
                print(
                    f"partial copy {written}/{expected}; "
                    "double-tap reset to retry",
                    flush=True,
                )
                time.sleep(0.5)
                continue
            raise SystemExit(
                f"flash failed after {written}/{expected} bytes: {error}"
            ) from error
        print(f"flashed {source.name} ({written} bytes)")
        return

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
