/* Modified 2026 by Jon Page: SuperMini nRF52840 support. */
/* SuperMini / nice!nano-compatible nRF52840 behind S140 6.1.1. */

/* RAM */
_rstack = 0x20000008; /* 32KiB - 8B */
_rheap  = 0x20008000; /* data and heap 224KiB */
_rlimit = 0x20040000;

/* FLASH
 *
 * The factory Adafruit bootloader is built with S140 and starts applications at
 * 0x26000. Wasefire's small A/B bootloader therefore occupies 0x26000..0x2d000,
 * and the platform starts at 0x2d000. The two 216KiB platform sides fit the
 * current native OpenSK runner (about 154KiB used) while preserving the applet
 * and store ranges below the Adafruit bootloader at the top of flash.
 */
/* Keep in sync with the bootloader and header library. */
_platform = 0x0002d000; /* A and B 216KiB each */
_applet   = 0x00099000; /* 260KiB */
_store    = 0x000da000; /* 24KiB */
_limit    = 0x000e0000;
