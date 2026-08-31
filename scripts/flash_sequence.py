"""Two-stage flash: bootloader 0.11.0 update, then the OpenSK diagnostic.

Stage 1: on first NICENANO mount, flash the official nice!nano 0.11.0 no-SD
bootloader updater. Stage 2: on the next mount (second double-tap), flash the
current OpenSK diagnostic. Prints progress; exits after stage 2.
"""
import pathlib
import subprocess
import time

mount = pathlib.Path("/Volumes/NICENANO")
info = mount / "INFO_UF2.TXT"
base = pathlib.Path(
    "/Users/jonpage/Code/jonpage/money/context/repos/OpenSK/third_party/"
    "wasefire/target/wasefire"
)
stages = [
    ("bootloader 0.11.0 updater", base / "update-nice_nano_bootloader-0.11.0_nosd.uf2"),
    ("OpenSK diagnostic", base / "opensk-supermini-diag.uf2"),
]

for label, source in stages:
    print(f"waiting for NICENANO to flash: {label}", flush=True)
    deadline = time.time() + 600
    flashed = False
    while time.time() < deadline:
        if info.is_file():
            try:
                current = info.read_text()
                print("  bootloader reports: "
                      + next((l for l in current.splitlines() if "Bootloader" in l), "?"),
                      flush=True)
            except OSError:
                pass
            time.sleep(0.4)
            result = subprocess.run(["cp", "-X", str(source), str(mount) + "/"])
            if result.returncode == 0:
                print(f"  flashed {label}", flush=True)
                flashed = True
                # wait for the volume to disappear before the next stage
                while mount.exists():
                    time.sleep(0.2)
                break
            print(f"  not writable yet (cp={result.returncode}); retrying", flush=True)
        time.sleep(0.1)
    if not flashed:
        raise SystemExit(f"timed out waiting to flash {label}")

print("sequence complete: bootloader updated AND diagnostic flashed", flush=True)
