# Third-party notices

The prebuilt firmware combines code from these projects:

| Project | Revision or release | License |
| --- | --- | --- |
| [Google OpenSK](https://github.com/google/OpenSK) | `b3b16fb3af12bd8249b9e2a6b4b5869d9036ccda` | Apache-2.0 |
| [Google Wasefire](https://github.com/google/wasefire) | `6d8f4fc9714004af9d86b4218da0ce6d52db84f4` | Apache-2.0 |
| [nrf-rs/nrf-usbd](https://github.com/nrf-rs/nrf-usbd) | `c615907` plus the factory-configuration errata checks in this repository | MIT OR Apache-2.0 |
| [Adafruit nRF52 Bootloader](https://github.com/adafruit/Adafruit_nRF52_Bootloader) | `0.11.0`; official `update-nice_nano_bootloader-0.11.0_nosd.uf2` | MIT |

Apache-2.0 and MIT license texts are in `LICENSES/`. Modified Wasefire files in
`overlay/` carry a modification notice. The unmodified nrf-usbd license files
remain in its vendored directory.
