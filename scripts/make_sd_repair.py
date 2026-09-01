#!/usr/bin/env python3
"""Build a UF2 that rewrites the SoftDevice region with genuine S140 6.1.1.

Some SuperMini/nice!nano-compatible boards ship from the factory with a corrupt
SoftDevice region behind a genuine-looking info block: the page holding the SD
info struct (0x3000) is intact, so the bootloader reports "SoftDevice: S140
6.1.1", but the SoftDevice code above it is foreign bytes. The bootloader's
application start executes SoftDevice code (`SD_MBR_COMMAND_INIT_SD`), so every
application appears dead while the bootloader itself stays healthy.

The Adafruit UF2 bootloader accepts application-family writes across the whole
user flash window starting at 0x1000, which makes the repair a plain UF2 copy:

    python3 scripts/make_sd_repair.py          # writes dist/sd-repair-s140-611.uf2
    # double-tap reset, copy the file to NICENANO, done

The script downloads Nordic's s140_nrf52_6.1.1_softdevice.hex from Adafruit's
bootloader repository (or uses --hex PATH), converts 0x1000..0x26000 to UF2
blocks, and verifies its own output byte-for-byte against the hex before
writing anything. MBR contents below 0x1000 are excluded: the bootloader
refuses that range, and the running MBR is fine on any board that boots.

Diagnosis: read CURRENT.UF2 from the mounted NICENANO volume and compare; see
TROUBLESHOOTING.md. The repair never touches the application region or the
credential store.
"""

from __future__ import annotations

import argparse
import hashlib
import struct
import sys
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]

HEX_URL = (
    "https://raw.githubusercontent.com/adafruit/Adafruit_nRF52_Bootloader/"
    "c67f0bcf0fa8e841426335b1bbde91cda6ca1f50/"
    "lib/softdevice/s140_nrf52_6.1.1/s140_nrf52_6.1.1_softdevice.hex"
)
HEX_SHA256 = "b7666763e1b909d746ad69d2b7296c677ca86fc32fba0c5291d0535cc36335f0"

SD_START, SD_END = 0x1000, 0x26000

UF2_MAGIC0, UF2_MAGIC1, UF2_MAGIC_END = 0x0A324655, 0x9E5D5157, 0x0AB16F30
UF2_FLAG_FAMILY = 0x00002000
UF2_FAMILY_NRF52840_APP = 0xADA52840


def parse_ihex(text: str) -> dict[int, int]:
    mem: dict[int, int] = {}
    base = 0
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith(":"):
            continue
        raw = bytes.fromhex(line[1:])
        count, addr, typ = raw[0], (raw[1] << 8) | raw[2], raw[3]
        payload = raw[4:4 + count]
        if (sum(raw) & 0xFF) != 0:
            raise SystemExit(f"ihex checksum error: {line}")
        if typ == 4:
            base = ((payload[0] << 8) | payload[1]) << 16
        elif typ == 0:
            for i, byte in enumerate(payload):
                mem[base + addr + i] = byte
    return mem


def build(mem: dict[int, int], out: Path) -> int:
    blocks: list[tuple[int, bytes]] = []
    for addr in range(SD_START, SD_END, 256):
        payload = bytes(mem.get(addr + i, 0xFF) for i in range(256))
        if all(b == 0xFF for b in payload):
            continue
        blocks.append((addr, payload))
    total = len(blocks)
    if total < 500:
        raise SystemExit(f"suspicious block count {total}; wrong hex?")
    with out.open("wb") as fh:
        for index, (addr, payload) in enumerate(blocks):
            header = struct.pack("<8I", UF2_MAGIC0, UF2_MAGIC1, UF2_FLAG_FAMILY,
                                 addr, 256, index, total, UF2_FAMILY_NRF52840_APP)
            fh.write(header + payload.ljust(476, b"\x00")
                     + struct.pack("<I", UF2_MAGIC_END))
    return total


def verify(mem: dict[int, int], out: Path) -> None:
    data = out.read_bytes()
    if len(data) % 512:
        raise SystemExit("output size is not a multiple of 512")
    seen = 0
    for i in range(len(data) // 512):
        block = data[i * 512:(i + 1) * 512]
        m0, m1, _flags, addr, plen, _bn, _nb, family = struct.unpack("<8I", block[:32])
        if (m0, m1, family) != (UF2_MAGIC0, UF2_MAGIC1, UF2_FAMILY_NRF52840_APP):
            raise SystemExit(f"bad block header at index {i}")
        if not (SD_START <= addr and addr + plen <= SD_END):
            raise SystemExit(f"block outside SoftDevice region: 0x{addr:x}")
        payload = block[32:32 + plen]
        for j, byte in enumerate(payload):
            if byte != mem.get(addr + j, 0xFF):
                raise SystemExit(f"payload mismatch at 0x{addr + j:x}")
        seen += plen
    print(f"verified {seen} bytes across the SoftDevice region against the hex")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--hex", type=Path, default=None,
                    help="local s140_nrf52_6.1.1_softdevice.hex instead of downloading")
    ap.add_argument("--out", type=Path, default=REPO / "dist" / "sd-repair-s140-611.uf2")
    args = ap.parse_args()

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
    mem = parse_ihex(text)
    info_magic = struct.pack("<I", 0x51B1E5DB)
    have = bytes(mem.get(0x3004 + i, 0xFF) for i in range(4))
    if have != info_magic:
        raise SystemExit("hex does not contain a SoftDevice info block at 0x3004")

    args.out.parent.mkdir(parents=True, exist_ok=True)
    total = build(mem, args.out)
    verify(mem, args.out)
    print(f"wrote {args.out} ({total} blocks, {args.out.stat().st_size} bytes)")


if __name__ == "__main__":
    sys.exit(main())
