# Release process

Each tagged release includes:

- Standard and APPROTECT UF2 images;
- `SHA256SUMS`;
- `BUILD-MANIFEST.json` with repository, OpenSK, Wasefire, Rust, target, feature, size, and hash provenance;
- CI verification of UF2 family, block size, alignment, vector table, firmware bounds, and credential-store separation;
- an upgrade test using a credential created by the previous release.

## Reproducibility status

Two builds from the same checkout path are byte-identical. Builds from different absolute checkout paths are not yet byte-identical despite rustc path remapping. The published checksum identifies the release binary; it is not a claim that an arbitrary local checkout reproduces the same bytes.

The build manifest records the exact source revisions and toolchain used for each release. Cross-path reproducibility remains open work.

## Upgrade rule

A release is blocked unless every Standard and APPROTECT UF2 payload byte
remains inside `0x26000..0xd9f00`, Standard completes registration and
authentication on the target board, and an existing Standard credential
authenticates after the APPROTECT upgrade.
