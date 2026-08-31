# The fault catalog

Six independent faults, each sufficient to make an nRF52840 SuperMini/nice!nano
clone look dead on USB while running perfectly otherwise. They stacked, so
fixing any one changed nothing — which is why this took a night. Listed by
**symptom first**, because that's how you'll arrive here.

Hardware context: SuperMini nRF52840 ("black gold" and standard variants),
nice!nano-compatible, chip marking `N52840 QIAAD0` (rev 3 silicon, 2023+ date
codes), Adafruit UF2 bootloader, macOS host. Firmware: Google OpenSK on
Wasefire's Nordic runner with `nrf-usbd`/`usb-device`.

---

## 1. Firmware flashes fine, never runs at all

**Symptom:** UF2 copy succeeds, board reboots, zero signs of life — not even a
GPIO you set in the first line of `main`.

**Cause:** image linked at `0x1000`. The Adafruit nRF52840 bootloader is built
`SOFTDEVICE_PRESENT` with S140 and launches applications at **`0x26000`** —
*always*. The `_nosd` suffix on bootloader updaters means the updater package
carries no SoftDevice payload, **not** that apps start at `0x1000`. Blocks a
UF2 writes below `USER_FLASH_START` are silently skipped as successful
(`src/usb/uf2/ghostfat.c`), so the flash "works" and nothing changed.

**Fix:** link the app (vector table) at `0x26000`. The S140 region below is
preserved and irrelevant to a bare-metal app; the MBR at `0x0` forwards
exceptions.

## 2. USB completely dead; GPIOs read ~1.9V; LEDs dim

**Symptom:** firmware runs (LED logic works), USB never attaches, a multimeter
shows GPIO "high" at ~1.8–2.0V instead of 3.3V.

**Cause:** `UICR.REGOUT0` unprogrammed. nice!nano-family boards feed VBUS into
the nRF52840's high-voltage regulator (VDDH); with UICR erased, REGOUT0
defaults to **1.8V** for the whole VDD rail. USB signaling is out of spec and
the peripheral is effectively deaf. Factory **0.6.0** bootloaders on clones
never program it; Adafruit ≥0.11.0 writes 3.3V on first boot when UICR is
default (`boards.c`).

**Fix:** update the bootloader to 0.11.0 (UF2 in `firmware/`), or program
REGOUT0 yourself. If your board's driven-high GPIO measures ≈1.9V, this is
your fault #1 to fix — nothing in software will make USB work at 1.8V.

## 3. Host sees the pull-up, device never sees ANY bus traffic

**Symptom:** macOS/Linux registers an electrical attach (device node appears,
no descriptors, "device not responding"); on-chip, `EVENTS_USBRESET` never
fires — polled raw, forever. The same board enumerates perfectly under
TinyUSB-based firmware (bootloader DFU mode, CircuitPython, ZMK).

**Cause:** `nrf-usbd` applies the erratum **171/187** workarounds —
magic writes to undocumented PHY registers `0x4006EC00`/`0x4006ED14`/
`0x4006EC14` — **unconditionally on every chip**. Those workarounds are for
rev-1/2 silicon. On rev 3 (`QIAAD0`, roughly 2021-onward production, which is
what current clones ship), the pokes leave the USB PHY receiver
non-functional. TinyUSB/nrfx apply the same workarounds **gated on
`nrf52_errata_171()/187()` runtime revision checks** and skip them on rev 3 —
which is exactly why the bootloader's USB works while yours doesn't.

**Fix:** gate the pokes on `FICR.INFO.VARIANT` (third byte < `'D'` = affected).
Vendored fix in `overlay/third_party/wasefire/third_party/nrf-usbd/src/errata.rs`.
Upstream issue-worthy for `nrf-rs/nrf-usbd`.

## 4. Boot hangs before your first line of USB code

**Symptom:** firmware that ran yesterday now hangs before any LED you drive in
early `main`, after changing bootloader (or any boot-chain component).

**Cause:** `nrf-hal`'s `Clocks::enable_ext_hfosc()` triggers `HFCLKSTART` and
then spins on `EVENTS_HFCLKSTARTED`. That event fires on a start
**transition** only. Newer bootloaders hand off with the crystal *already
running* (and the event consumed) — so the wait never returns.

**Fix:** if `HFCLKSTAT` reports running-on-XTAL, trigger `HFCLKSTOP`, wait for
it to stop, clear the event, *then* call `enable_ext_hfosc()`. See the block
in `overlay/.../runner-nordic/src/main.rs` ahead of the clocks init.

## 5. Storage/store mount hangs — but only on some boards

**Symptom:** breadcrumb-established hang inside flash-store mounting; the same
image works on a sibling board.

**Cause:** whatever the *previous* firmware left in the flash regions your
firmware mounts. In our case a CircuitPython control experiment had written a
1 MB image and FAT filesystem straight through the runner's update/applet/store
regions; a 33 KB replacement image overwrites almost none of that, and the
region parsers wedge on the debris.

**Fix:** erase the mounted regions once (NVMC page erase) after foreign
firmware has lived on the board. The diagnostic build does this automatically.

## 6. Update-storage init hangs on factory-blank flash

**Symptom:** with everything erased, mount of the *platform update* storage
still hangs (breadcrumbs: store mounts fine, `update::init` never returns).

**Cause:** Wasefire's A/B platform layout assumes a side B; in a
`--single-sided` board target the "other side" region arithmetic isn't valid,
and mounting it never completes.

**Fix:** for a security key you need neither OTA platform update nor applet
persistence — both inits are compiled out for the `supermini-direct` target.
A proper upstream fix would make `Storage::new_other()` layout-aware.

---

## Reading the diagnostic

`firmware/opensk-nice-nano-diagnostic.uf2` narrates boot on the onboard LED
(P0.15 — red or blue depending on clone batch):

**Breadcrumbs (one-shot, in order):** entry blip → **1** clocks passed →
**2** USB device built (READY + supply waits passed) → **3** RNG →
*(~11 s pause: region erase)* → **4** erase done → **5** credential store
mounted → **6** remaining init passed.

**Then a repeating count, every ~3 s:** **2** = USBD enabled + pull-up, no
bus events (faults 2/3 territory) · **3** = raw `EVENTS_USBRESET` seen ·
**4** = raw `EVENTS_EP0SETUP` seen — host is talking to you; a non-diagnostic
build should enumerate.

Wherever the story stops is your fault's address. That technique — blocking
LED breadcrumbs bisecting init, plus raw event-register sampling that no
driver can clear first — found all six of these without a debug probe.

## The control experiment that mattered

When nothing makes sense, flash **official CircuitPython for nice!nano** onto
the same board. If `CIRCUITPY` mounts, your hardware, cable, bootloader,
voltage, and app slot are all fine — and your bug is in your stack with
certainty. That single test cut this hunt in half.
