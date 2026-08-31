# OpenSK on the $5 nice!nano clone — a real FIDO2 security key

Turn a **SuperMini nRF52840** (nice!nano-compatible keyboard controller, the $3–10
AliExpress/Amazon special) into a working **FIDO2/CTAP2 security key** running
[Google OpenSK](https://github.com/google/OpenSK), with PIN support, flashed by
drag-and-drop — no debugger, no soldering required to try it.

Verified end-to-end on macOS + Chrome: full USB enumeration as a FIDO HID
authenticator, registration and PIN-protected authentication at
[webauthn.io](https://webauthn.io).

This repo exists because getting there required diagnosing **six independent,
stacked faults** — any one of which leaves the board looking completely dead on
USB — armed with nothing but one onboard LED and a pair of tweezers. If your
nRF52840 board enumerates as nothing, hangs in `enable_ext_hfosc`, or attaches
but never answers a descriptor request, **[FAULTS.md](FAULTS.md) is for you.**
Every fault is listed by symptom with its root cause and fix.

## The 5-minute version

You need: a SuperMini/nice!nano-compatible nRF52840 board, a USB-C data cable,
and tweezers (or a soldered button later).

1. **Update the bootloader** (most clones ship an ancient 0.6.0 that leaves the
   chip at 1.8V — USB is dead at that voltage; this is fault #2):
   - Double-tap the reset button (or bridge `RST`→`GND` twice, quickly).
     A `NICENANO` USB drive appears.
   - Copy `firmware/update-nice_nano_bootloader-0.11.0_nosd.uf2` onto it.
     The board reboots and installs bootloader 0.11.0
     ([official Adafruit build](https://github.com/adafruit/Adafruit_nRF52_Bootloader/releases/tag/0.11.0), MIT).
2. **Flash the key**:
   - Double-tap reset again → `NICENANO` reappears.
   - Copy `firmware/opensk-nice-nano.uf2` onto it. Done.
3. **Use it**: go to [webauthn.io](https://webauthn.io), register a credential.
   - When the browser asks you to touch the key: **bridge the `024` pad to
     `GND`** with tweezers (or wire a momentary switch between them — that's
     the intended long-term setup; it's a two-pad solder job).
   - The browser will walk you through setting a **PIN stored on the key**
     (CTAP2 ClientPIN). Credentials and PIN survive replug and reflash of the
     firmware region.

Verify your downloads against `firmware/SHA256SUMS`.

| Signal | Meaning |
| --- | --- |
| `024` → `GND` | user presence ("touch") |
| onboard LED (P0.15) | OpenSK status |
| double-tap reset | UF2 bootloader (`NICENANO` drive) |

## What's actually in here

- **`firmware/opensk-nice-nano.uf2`** — prebuilt, working OpenSK
  (Wasefire runner, native applet, CTAP1+CTAP2, software crypto), linked for
  the Adafruit bootloader's app slot at `0x26000`. 308 KB.
- **`firmware/opensk-nice-nano-diagnostic.uf2`** — the LED-breadcrumb build
  that cracked the case: counts init stages in flashes and reports raw USB
  events. Flash it when your board misbehaves; read
  [FAULTS.md](FAULTS.md#reading-the-diagnostic) to decode the count.
- **`overlay/`** — every changed/added file against pinned upstream revisions
  (full files, not patches), including:
  - a new `nrf52840_supermini` / `supermini-direct` board target for
    Wasefire's Nordic runner (memory layout that coexists with the Adafruit
    S140 bootloader, pin mapping, UF2 packaging);
  - a **vendored [`nrf-usbd`](https://github.com/nrf-rs/nrf-usbd) with the
    erratum 171/187 workarounds gated on chip revision** — upstream applies
    them unconditionally, which kills the USB PHY receiver on rev-3
    (`QIAAD0`, ~2021+) silicon. This fix is independently useful to anyone
    using `nrf-usbd` on recent nRF52840s.
- **`scripts/`** — auto-flash watchers so you never race the UF2 mount window.
- **`setup.sh`** — reproduce the build from pinned upstream + overlay.

## Build from source

```bash
./setup.sh          # clones OpenSK @ b3b16fb3, submodules, applies overlay
cd build/OpenSK/third_party/wasefire
cargo xtask --release --native \
  applet rust ../.. --opt-level=z --features=ctap1,config-command \
  runner nordic --board=supermini-direct --single-sided --opt-level=z \
  --features=usb-ctap \
  --features=software-crypto-aes256-cbc,software-crypto-hmac-sha256,software-crypto-p256-ecdh,software-crypto-p256-ecdsa \
  flash --artifacts
# → target/wasefire/opensk-supermini-direct.uf2
```

Toolchain: Rust nightly (build used `nightly-2026-06-03`) with
`thumbv7em-none-eabi`, plus `uf2conv.py` (fetched by Wasefire's wrapper).

## The six faults, in one breath

Full detail with symptoms, evidence, and fixes in **[FAULTS.md](FAULTS.md)**.

1. **Wrong link address** — Adafruit's bootloader launches apps at `0x26000`,
   not `0x1000`; its `*_nosd` updater does *not* mean "no SoftDevice layout."
2. **Board stuck at 1.8V** — factory 0.6.0 bootloaders never program
   `UICR.REGOUT0`; the nRF52840 defaults to 1.8V and USB is dead. The 0.11.0
   bootloader fixes it on first boot. (If your GPIOs measure ~1.9V: this.)
3. **`nrf-usbd` errata pokes poison new silicon** — undocumented PHY writes
   for rev-1/2 erratum 171/187 applied unconditionally; on rev 3 the receiver
   goes deaf: pull-up visible to the host, `EVENTS_USBRESET` never fires.
4. **`enable_ext_hfosc()` hangs** if the bootloader left the crystal running —
   `HFCLKSTARTED` only fires on a start *transition*. Stop, then start.
5. **Foreign flash debris** — anything previously flashed into regions the
   firmware mounts (we had CircuitPython's remains) can wedge the store mounts.
6. **Update-storage mount hangs in single-sided layouts** — Wasefire's
   side-B region arithmetic isn't valid without a side B; OTA update and
   applet-persistence init are stubbed for this board target.

## Security honesty

This is **research firmware on hobbyist hardware** — a fantastic second
factor for your own accounts and an unbeatable way to *understand* FIDO, but
know what you're holding:

- OpenSK's `develop` branch is explicitly not FIDO-certified.
- **Debug port is open** (`APPROTECT` not enabled): anyone with physical
  possession and a $5 SWD probe can extract stored credentials. Enable
  readout protection before trusting it with accounts that matter, and
  prefer it as a *backup* key alongside a commercial one.
- Software crypto (audited RustCrypto crates) rather than the chip's
  CryptoCell — fine for correctness, weaker side-channel posture.
- The credential store is on plain internal flash.

## Credits

[Google OpenSK](https://github.com/google/OpenSK) ·
[Wasefire](https://github.com/google/wasefire) ·
[nrf-rs/nrf-usbd](https://github.com/nrf-rs/nrf-usbd) ·
[Adafruit nRF52 Bootloader](https://github.com/adafruit/Adafruit_nRF52_Bootloader) ·
CircuitPython (whose flawless enumeration was the control experiment that
exonerated the hardware).

Diagnosed and built in one long night by a human with tweezers and an AI
copilot reading register manuals. The LED did most of the talking.

## License

Repo-original content (README, FAULTS, scripts, setup) is MIT. Files under
`overlay/third_party/wasefire/` are modifications of
[Wasefire](https://github.com/google/wasefire) (Apache-2.0) and retain its
license; `overlay/third_party/wasefire/third_party/nrf-usbd/` is vendored
[nrf-usbd](https://github.com/nrf-rs/nrf-usbd) (MIT OR Apache-2.0) with its
license files intact; the bootloader updater UF2 is Adafruit's official MIT
build, redistributed with checksum.
