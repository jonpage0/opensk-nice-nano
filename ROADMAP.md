# Roadmap

Where this goes from "working key" to "open-source Ledger-class authenticator."
Rough order of attack; issues and PRs welcome on any of it.

## 1. Proper user-presence button *(next, trivial)*
Momentary switch soldered P0.24 → GND. Tweezers were charming exactly once.

## 2. nice!view display support
The nice!view is a 160×68 SPI memory LCD made to pair with this exact board
family — ultra low power, daylight-readable. Plan: drive it from the runner
with `embedded-graphics`; show key state, credential slots, PIN-attempt
warnings, and a big **TOUCH** prompt during user-presence waits. Displaying
the relying party before approval is the real prize: a key that *shows you
what you're signing into* is phishing resistance Ledger charges real money
for. (Pin mapping vs. our diagnostic probes needs an audit — the probe pins
were temporary.)

## 3. 3D-printed case
Plenty of nice!nano + nice!view keyboard-oriented enclosures exist to remix
into a fob-shaped shell: USB-C exposed, button accessible, display window,
lanyard hole. STLs will live in `case/`.

## 4. Battery + charging
The board family already has LiPo charging onboard (B+/B− pads, charge LED —
the "mystery fast-blinking blue LED" from the fault hunt). Electrically this
is nearly free. Honest note: USB stays the *authentication* transport (see
below), so the battery's job is powering the display and the management
radio, not untethered logins.

## 5. Companion app over BLE — management, deliberately not authentication
A Ledger-Live-style iOS app: view slots, rename credentials, PIN management,
firmware version, maybe signed update staging. Custom GATT service; the
nRF52840 was built for this.

Two eyes-open facts before anyone starts:
- **iOS will not let a third-party BLE device act as a FIDO transport.**
  Platform WebAuthn on iOS talks to external keys via NFC/USB (and hybrid/
  caBLE, which is phone-as-authenticator — different thing). So BLE here is
  for *management*, exactly like Ledger Live — not for logging in. That's
  still worth building; it's just not a wireless YubiKey.
- **Our current firmware runs bare-metal with the SoftDevice disabled.**
  Real BLE means bringing up a BLE stack alongside OpenSK (nrf-softdevice /
  embassy ecosystem, or SoftDevice integration into the Wasefire runner).
  This is the largest single work item on this page — a proper project, not
  a weekend.

## Hardening track (parallel, before trusting it with real accounts)
- Enable APPROTECT / debug readout protection (open SWD port = extractable
  secrets with physical access).
- Erase-once guard + store integrity check at boot.
- Upstream the `nrf-usbd` rev-3 errata gate (helps everyone on 2021+ silicon).
- Report the single-sided update-storage hang to Wasefire.
- Consider tracking OpenSK's certified branch once the port stabilizes.
