#!/usr/bin/env python3
"""Validate nRF52840 UF2 structure and the credential-store boundary."""

from __future__ import annotations

import argparse
import struct
from pathlib import Path

UF2_MAGIC_START0 = 0x0A324655
UF2_MAGIC_START1 = 0x9E5D5157
UF2_MAGIC_END = 0x0AB16F30
NRF52840_FAMILY = 0xADA52840
APP_START = 0x0002_6000
FIRMWARE_LIMIT = 0x000D_9F00
STORE_START = 0x000D_A000
RAM_START = 0x2000_0008
RAM_LIMIT = 0x2004_0000


def verify(path: Path) -> None:
    data = path.read_bytes()
    if len(data) % 512:
        raise SystemExit(f"{path}: size is not a multiple of 512")

    addresses: set[int] = set()
    payloads: dict[int, bytes] = {}
    ranges: list[tuple[int, int]] = []
    expected_blocks: int | None = None
    for index in range(len(data) // 512):
        block = data[index * 512 : (index + 1) * 512]
        start0, start1, flags, address, size, number, total, family = struct.unpack_from(
            "<IIIIIIII", block, 0
        )
        end_magic = struct.unpack_from("<I", block, 508)[0]
        if (start0, start1, end_magic) != (
            UF2_MAGIC_START0,
            UF2_MAGIC_START1,
            UF2_MAGIC_END,
        ):
            raise SystemExit(f"{path}: invalid UF2 magic in block {index}")
        if family != NRF52840_FAMILY:
            raise SystemExit(f"{path}: unexpected family 0x{family:08x}")
        if size != 256:
            raise SystemExit(f"{path}: payload size {size}, expected 256")
        if address % 256:
            raise SystemExit(f"{path}: unaligned target 0x{address:08x}")
        if number != index:
            raise SystemExit(f"{path}: block number {number} != {index}")
        expected_blocks = total if expected_blocks is None else expected_blocks
        if total != expected_blocks:
            raise SystemExit(f"{path}: inconsistent block count")
        if address in addresses:
            raise SystemExit(f"{path}: duplicate address 0x{address:08x}")
        addresses.add(address)
        payloads[address] = block[32 : 32 + size]
        ranges.append((address, address + size))

    if expected_blocks != len(ranges):
        raise SystemExit(f"{path}: header says {expected_blocks} blocks, found {len(ranges)}")
    start = min(begin for begin, _ in ranges)
    end = max(limit for _, limit in ranges)
    if start != APP_START:
        raise SystemExit(f"{path}: starts at 0x{start:08x}, expected 0x{APP_START:08x}")
    if end > FIRMWARE_LIMIT:
        raise SystemExit(
            f"{path}: writes through 0x{end:08x}; firmware limit is 0x{FIRMWARE_LIMIT:08x}"
        )
    stack, reset = struct.unpack_from("<II", payloads[APP_START])
    if not RAM_START <= stack <= RAM_LIMIT:
        raise SystemExit(f"{path}: invalid initial stack 0x{stack:08x}")
    if reset & 1 == 0 or not APP_START <= (reset & ~1) < FIRMWARE_LIMIT:
        raise SystemExit(f"{path}: invalid reset vector 0x{reset:08x}")

    print(
        f"{path}: {len(ranges)} blocks, 0x{start:08x}..0x{end:08x}, "
        f"vectors valid, store at 0x{STORE_START:08x} preserved"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("firmware", nargs="+", type=Path)
    args = parser.parse_args()
    for firmware in args.firmware:
        verify(firmware)
