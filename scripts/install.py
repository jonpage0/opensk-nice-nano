#!/usr/bin/env python3
"""Guided OpenSK installer for the ICBbuy SuperMini nRF52840.

This installer targets the physical `supermini_nrf52840` board, not a
nice!nano. The clone's `NICENANO` volume and `nRF52840-nicenano` Board-ID name
its compatible bootloader only.

The user selects one of two profiles up front:

  1. Standard: complete FIDO2 key, SWD unchanged.
  2. Hardened: Standard is installed and verified first, then a separate
     APPROTECT image permanently blocks SWD readout.

The installer also verifies the S140 SoftDevice region and offers repair when
factory corruption is found. Hardened installation requires the word
PERMANENT after the implications are displayed.

Usage:  python3 scripts/install.py            # uses firmware/ images
        python3 scripts/install.py --dist     # uses freshly built dist/ images
"""

from __future__ import annotations

import argparse
import hashlib
import struct
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
MOUNT = Path("/Volumes/NICENANO")

sys.path.insert(0, str(REPO / "scripts"))
from make_sd_repair import (  # noqa: E402
    HEX_SHA256,
    HEX_URL,
    build as build_sd_repair,
    parse_ihex,
)

TESTED_BOOTLOADER = "0.11.0"
FLASH_BASE = 0x1000
SD_START, SD_END = 0x1000, 0x26000


def say(text: str) -> None:
    print(text, flush=True)


def ask(prompt: str) -> bool:
    try:
        return input(f"{prompt} [y/N] ").strip().lower() in ("y", "yes")
    except EOFError:
        return False


def wait_for_bootloader(why: str) -> None:
    say(f"\n--> {why}")
    say("    Double-tap the reset button (or bridge RST to GND twice, quickly).")
    say("    Waiting for the NICENANO volume ...")
    while not (MOUNT / "INFO_UF2.TXT").is_file():
        time.sleep(0.2)
    time.sleep(0.5)
    say("    NICENANO mounted.")


def check_bootloader() -> None:
    info = (MOUNT / "INFO_UF2.TXT").read_text()
    say("\nBootloader reports:")
    for line in info.strip().splitlines():
        say(f"    {line}")
    if "nRF52840" not in info:
        raise SystemExit("This does not look like an nRF52840 UF2 bootloader; stopping.")
    if TESTED_BOOTLOADER not in info:
        say(f"\n    NOTE: the tested bootloader is {TESTED_BOOTLOADER}. Yours differs.")
        say("    The updater in firmware/ can bring it to the tested version; see README.")
        if not ask("    Continue with the current bootloader anyway?"):
            raise SystemExit("Stopped at bootloader check.")


def read_sd_region() -> dict[int, bytes]:
    first = (SD_START - FLASH_BASE) // 256
    count = (SD_END - SD_START) // 256
    out: dict[int, bytes] = {}
    with (MOUNT / "CURRENT.UF2").open("rb") as fh:
        fh.seek(first * 512)
        data = fh.read(count * 512)
    for i in range(len(data) // 512):
        blk = data[i * 512:(i + 1) * 512]
        m0, m1, _f, addr, plen = struct.unpack("<5I", blk[:20])
        if m0 != 0x0A324655 or m1 != 0x9E5D5157:
            raise SystemExit("Unexpected CURRENT.UF2 layout; stopping before any write.")
        out[addr] = blk[32:32 + plen]
    return out


def softdevice_ok(genuine: dict[int, int]) -> bool:
    on_board = read_sd_region()
    bad = 0
    for addr, want in genuine.items():
        if not (SD_START <= addr < SD_END):
            continue
        payload = on_board.get(addr & ~0xFF)
        if payload is not None and payload[addr & 0xFF] != want:
            bad += 1
    return bad == 0


def flash(image: Path, label: str) -> None:
    say(f"\n    Flashing {label}: {image.name} ({image.stat().st_size} bytes)")
    command = ["cp"]
    if sys.platform == "darwin":
        command.append("-X")  # do not copy macOS extended attributes to FAT
    command.extend([str(image), f"{MOUNT}/"])
    result = subprocess.run(command, capture_output=True, text=True)
    time.sleep(1.5)
    if MOUNT.exists() and result.returncode != 0:
        raise SystemExit(f"Copy failed: {result.stderr.strip()}")
    say("    Done; the board reboots itself.")


def product_is_present(name: str) -> bool | None:
    if sys.platform == "darwin":
        output = subprocess.run(
            ["ioreg", "-rc", "IOUSBHostDevice", "-w0"], capture_output=True, text=True
        ).stdout
        return f'"{name}"' in output
    if sys.platform.startswith("linux"):
        root = Path("/sys/bus/usb/devices")
        return any(
            path.read_text(errors="ignore").strip() == name
            for path in root.glob("*/product")
        )
    return None


def wait_for_product(name: str, seconds: float) -> bool:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        present = product_is_present(name)
        if present is None:
            return ask(f"Does your operating system show USB product {name!r}?")
        if present:
            return True
        time.sleep(1.0)
    return False


def main() -> int:
    global MOUNT
    ap = argparse.ArgumentParser()
    ap.add_argument("--dist", action="store_true",
                    help="use dist/ images from a local build instead of firmware/")
    ap.add_argument("--mount", type=Path, default=MOUNT,
                    help="NICENANO mount path (default: /Volumes/NICENANO)")
    args = ap.parse_args()
    MOUNT = args.mount
    imgdir = REPO / ("dist" if args.dist else "firmware")
    production = imgdir / "opensk-supermini-nrf52840.uf2"
    approtect = imgdir / "opensk-supermini-nrf52840-approtect.uf2"
    if not production.is_file():
        raise SystemExit(f"missing {production}; build first or drop the --dist flag")

    say("OpenSK guided installer for the ICBbuy SuperMini nRF52840")
    say("=" * 56)
    say("Physical target: SuperMini `supermini_nrf52840` - not a nice!nano.")
    say("The NICENANO name below belongs to its compatible bootloader.")
    if input("Type SUPERMINI to confirm the physical board: ").strip() != "SUPERMINI":
        raise SystemExit("Stopped: this installer is not for a genuine nice!nano.")
    say("")
    say("Choose an installation profile:")
    say("  1) Standard - complete FIDO2 key; SWD access unchanged.")
    say("  2) Hardened - Standard is verified first, then APPROTECT")
    say("     permanently blocks SWD readout. Undoing it requires SWD hardware")
    say("     and erases every credential and setting.")
    while True:
        choice = input("Profile [1/2]: ").strip()
        if choice in ("1", "2"):
            break
    want_hardening = choice == "2"
    if want_hardening and not approtect.is_file():
        raise SystemExit(f"Hardened profile needs {approtect}, which is missing.")

    wait_for_bootloader("Step 1 of 5: enter the bootloader")
    check_bootloader()

    say("\nStep 2 of 5: SoftDevice health check")
    say("    Some boards ship from the factory with a corrupt SoftDevice region")
    say("    that leaves the bootloader healthy while no application can run.")
    say(f"    Downloading the reference S140 6.1.1 ...")
    with urllib.request.urlopen(HEX_URL, timeout=60) as resp:
        raw_hex = resp.read()
    actual_hash = hashlib.sha256(raw_hex).hexdigest()
    if actual_hash != HEX_SHA256:
        raise SystemExit(
            f"SoftDevice hex checksum mismatch: {actual_hash}, expected {HEX_SHA256}"
        )
    genuine = parse_ihex(raw_hex.decode())
    if softdevice_ok(genuine):
        say("    SoftDevice region is byte-identical to genuine S140 6.1.1.")
    else:
        say("    SoftDevice region is CORRUPT. This is repairable in one write.")
        if not ask("    Write genuine S140 6.1.1 over it now?"):
            raise SystemExit("Cannot continue with a corrupt SoftDevice.")
        repair = REPO / "dist" / "sd-repair-s140-611.uf2"
        repair.parent.mkdir(exist_ok=True)
        build_sd_repair(genuine, repair)
        flash(repair, "SoftDevice repair")
        wait_for_bootloader("Re-enter the bootloader to verify the repair")
        if not softdevice_ok(genuine):
            raise SystemExit("SoftDevice still corrupt after repair; stopping.")
        say("    Repair verified.")

    say("\nStep 3 of 5: flash OpenSK Standard")
    flash(production, "Standard firmware")
    say("    Cold boot required: unplug USB, wait two seconds, reconnect normally.")
    input("    Press Enter after reconnecting: ")

    say("\nStep 4 of 5: verify Standard")
    if not wait_for_product("Wasefire", 90):
        raise SystemExit("The key did not enumerate; see TROUBLESHOOTING.md.")
    say("    The key is up (USB product 'Wasefire').")
    say("    Open https://webauthn.io in Chrome, register and authenticate,")
    say("    and press the button wired P0.22->GND when asked.")
    if not ask("    Did registration and authentication both succeed?"):
        raise SystemExit("Stopped before hardening; Standard remains installed.")

    say("\nStep 5 of 5: APPROTECT hardening")
    if not want_hardening:
        say("    Standard profile selected; skipping permanent SWD lockout.")
        say("    Run the installer again later if you change your mind.")
        say("\nInstall complete.")
        return 0
    say("    The Standard key is now verified. Final confirmation:")
    say("    APPROTECT is PERMANENT without SWD hardware. The only removal -")
    say("    CTRL-AP ERASEALL over SWD - erases every credential and setting.")
    try:
        answer = input("    Type PERMANENT to harden, or press Enter to stay Standard: ").strip()
    except EOFError:
        answer = ""
    if answer == "PERMANENT":
        wait_for_bootloader("Enter the bootloader for the APPROTECT image")
        flash(approtect, "APPROTECT hardening firmware")
        say("    Cold boot required: unplug USB, wait two seconds, reconnect normally.")
        input("    Press Enter after reconnecting: ")
        if not wait_for_product("Wasefire", 90):
            raise SystemExit("Hardened key did not enumerate; see TROUBLESHOOTING.md.")
        say("    Hardened key is up. Authenticate the existing webauthn.io credential.")
        if not ask("    Did the existing credential authenticate?"):
            raise SystemExit("Hardening installed, but post-upgrade authentication was not verified.")
    else:
        say("    Stayed Standard. Run the installer again later to harden.")

    say("\nInstall complete.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
