# Security

## Release status

This repository contains research firmware. It is not FIDO certified and has not received an independent security audit.

Use a commercial security key as the primary or recovery method for important accounts. Do not make this firmware the only authentication method for an account.

## Access-port protection

The production build enables nRF52840 APPROTECT:

1. On first boot it programs `UICR.APPROTECT = 0` through NVMC.
2. It resets so hardware protection takes effect.
3. On nRF52840 configurations covered by Nordic erratum 249, it writes `APPROTECT.FORCEPROTECT = 0` to lock the software branch for the current boot.

The Adafruit 0.11.0 bootloader used by this port predates Nordic's firmware-driven APPROTECT-disable support and does not write `APPROTECT.DISABLE` during startup.

**Verification status:** the firmware builds with APPROTECT enabled. A hardware test that confirms SWD memory reads fail is still required before the first protected release is promoted for sensitive use.

## Recovery

UF2 application updates run on the CPU through the Adafruit bootloader and remain available while APPROTECT blocks SWD.

CTRL-AP `ERASEALL` removes APPROTECT but also erases:

- application firmware;
- the credential store;
- PIN state;
- UICR configuration.

Treat `ERASEALL` as factory reset, not as an upgrade operation.

## Credential storage and upgrades

The credential store occupies `0xda000..0xe0000`. Production UF2 images must not write that range. Firmware upgrades preserve credentials only when:

- the UF2 stays below `0xda000`;
- the OpenSK store schema remains compatible;
- the user does not flash an erase or factory-reset image;
- recovery through `ERASEALL` is not used.

Each release must include a post-upgrade authentication test against a credential created by the prior release.

## Remaining limitations

- Credentials are stored in internal flash without a separate secure element.
- Cryptography uses software implementations rather than nRF52840 CryptoCell.
- Physical side-channel and fault-injection resistance have not been evaluated.
- Clone hardware provenance and component substitutions are not controlled.
- The prebuilt firmware's exact tested board population is limited.

## Reporting a vulnerability

Open a private GitHub security advisory for the repository. Do not include credential material, recovery codes, PINs, or private relying-party data in a public issue.
