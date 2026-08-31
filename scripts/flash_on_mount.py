import pathlib
import subprocess
import time

mount = pathlib.Path("/Volumes/NICENANO")
info = mount / "INFO_UF2.TXT"
source = pathlib.Path(
    "/Users/jonpage/Code/jonpage/money/context/repos/OpenSK/third_party/"
    "wasefire/target/wasefire/opensk-supermini-direct.uf2"
)
for _ in range(6000):
    if info.is_file():
        time.sleep(0.4)
        result = subprocess.run(["cp", "-X", str(source), str(mount) + "/"])
        if result.returncode == 0:
            print("NICENANO writable; diagnostic flashed", flush=True)
            raise SystemExit(0)
        print(f"mount seen but not writable yet (cp={result.returncode}); retrying", flush=True)
    time.sleep(0.1)
raise SystemExit("NICENANO was not writable within 10 minutes")
