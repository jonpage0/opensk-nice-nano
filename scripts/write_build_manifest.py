#!/usr/bin/env python3
"""Write release provenance for firmware artifacts."""

from __future__ import annotations

import hashlib
import json
import subprocess
from datetime import datetime, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DIST = REPO / "dist"


def command(*args: str, cwd: Path = REPO) -> str:
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def digest(path: Path) -> str:
    value = hashlib.sha256()
    value.update(path.read_bytes())
    return value.hexdigest()

tracked_changes = command("git", "status", "--porcelain", "--untracked-files=no")
if tracked_changes:
    raise SystemExit(
        "refusing release manifest from a dirty tracked source tree:\n"
        + tracked_changes
    )



artifacts = []
for path in sorted(DIST.glob("*.uf2")):
    artifacts.append({"file": path.name, "bytes": path.stat().st_size, "sha256": digest(path)})

bootloader = REPO / "firmware" / "update-nice_nano_bootloader-0.11.0_nosd.uf2"
bootloader_artifact = {
    "file": bootloader.name,
    "bytes": bootloader.stat().st_size,
    "sha256": digest(bootloader),
    "source": "Adafruit nRF52 Bootloader 0.11.0 official nice!nano updater",
}


manifest = {
    "schemaVersion": 1,
    "generatedAt": datetime.now(timezone.utc).isoformat(),
    "repositoryCommit": command("git", "rev-parse", "HEAD"),
    "openSKRevision": "b3b16fb3af12bd8249b9e2a6b4b5869d9036ccda",
    "wasefireRevision": "6d8f4fc9714004af9d86b4218da0ce6d52db84f4",
    "rustc": command("rustc", "+nightly-2026-06-03", "--version", "--verbose"),
    "target": "thumbv7em-none-eabi",
    "productionFeatures": ["usb-ctap", "approtect"],
    "diagnosticFeatures": ["usb-ctap", "supermini-diagnostic"],
    "sourceTreeClean": True,
    "buildCommand": "./scripts/build_firmware.sh",
    "bootloaderUpdater": bootloader_artifact,
    "artifacts": artifacts,
}
(DIST / "BUILD-MANIFEST.json").write_text(json.dumps(manifest, indent=2) + "\n")
