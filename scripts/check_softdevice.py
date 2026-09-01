#!/usr/bin/env python3
"""Diagnose a corrupt SoftDevice region through the UF2 bootloader.

Symptom this detects: the bootloader is healthy (`NICENANO` mounts, INFO_UF2.TXT
reports SoftDevice S140 6.1.1) but every flashed application appears dead. The
info block the bootloader reads can be genuine while the SoftDevice *code* above
it is foreign; the application start executes that code, so a corrupt region
kills every application before its first instruction.

Usage: double-tap reset so `NICENANO` mounts, then

    python3 scripts/check_softdevice.py

Reads the SoftDevice region straight out of CURRENT.UF2 with small seeked reads
(the volume can detach during long streams) and compares it per 4 KiB page
against Nordic's s140_nrf52_6.1.1_softdevice.hex. On mismatch, build the repair
image with scripts/make_sd_repair.py and copy it to `NICENANO`.
"""

from __future__ import annotations

import argparse
import hashlib
import struct
import sys
import urllib.request
from pathlib import Path

from make_sd_repair import HEX_SHA256, HEX_URL, SD_END, SD_START, parse_ihex

MOUNT = Path("/Volumes/NICENANO")
FLASH_BASE = 0x1000  # CURRENT.UF2 block 0 is flash address 0x1000
UF2_BLOCK = 512


def read_region(source: Path) -> dict[int, bytes]:
    """Return {addr: 256B payload} for the SoftDevice region."""
    first = (SD_START - FLASH_BASE) // 256
    count = (SD_END - SD_START) // 256
    out: dict[int, bytes] = {}
    with source.open("rb") as fh:
        fh.seek(first * UF2_BLOCK)
        data = fh.read(count * UF2_BLOCK)
    for i in range(len(data) // UF2_BLOCK):
        block = data[i * UF2_BLOCK:(i + 1) * UF2_BLOCK]
        m0, m1, _f, addr, plen = struct.unpack("<5I", block[:20])
        if m0 != 0x0A324655 or m1 != 0x9E5D5157:
            raise SystemExit(f"bad UF2 block at index {first + i}; partial read?")
        out[addr] = block[32:32 + plen]
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--current", type=Path, default=MOUNT / "CURRENT.UF2",
                    help="CURRENT.UF2 on the mounted volume, or a saved copy")
    ap.add_argument("--hex", type=Path, default=None)
    args = ap.parse_args()

    if not args.current.exists():
        raise SystemExit(f"{args.current} not found - is NICENANO mounted? (double-tap reset)")
    if args.hex is not None:
        raw_hex = args.hex.read_bytes()
    else:
        print(f"downloading {HEX_URL}")
        with urllib.request.urlopen(HEX_URL, timeout=60) as resp:
            raw_hex = resp.read()
    actual_hash = hashlib.sha256(raw_hex).hexdigest()
    text = raw_hex.decode()
    if actual_hash != HEX_SHA256:
        raise SystemExit(
            f"SoftDevice hex checksum mismatch: {actual_hash}, expected {HEX_SHA256}"
        )
    genuine = parse_ihex(text)
    board = read_region(args.current)

    bad_pages = 0
    for page in range(SD_START, SD_END, 0x1000):
        total = matched = 0
        for addr in range(page, page + 0x1000):
            want = genuine.get(addr)
            if want is None:
                continue
            payload = board.get(addr & ~0xFF)
            if payload is None:
                continue
            total += 1
            if payload[addr & 0xFF] == want:
                matched += 1
        if not total:
            continue
        pct = 100.0 * matched / total
        marker = "OK " if pct == 100.0 else "BAD"
        if pct < 100.0:
            bad_pages += 1
        print(f"  {marker} 0x{page:05x}  {pct:5.1f}%")

    if bad_pages:
        print(f"\nCORRUPT: {bad_pages} SoftDevice page(s) differ from genuine S140 6.1.1.")
        print("Repair: python3 scripts/make_sd_repair.py && cp dist/sd-repair-s140-611.uf2 /Volumes/NICENANO/")
        return 1
    print("\nSoftDevice region is byte-identical to genuine S140 6.1.1.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
