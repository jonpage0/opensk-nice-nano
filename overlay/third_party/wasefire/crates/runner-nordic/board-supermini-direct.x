/* Modified 2026 by Jon Page: SuperMini nRF52840 support. */
/* Direct SuperMini diagnostic: native runner starts at Adafruit USER_FLASH_START. */

/* RAM: preserve Nordic MBR forwarding word at 0x20000000. */
_rstack = 0x20000008;
_rheap  = 0x20008000;
_rlimit = 0x20040000;

/* FLASH
 *
 * The runner linker always reserves a 0x100-byte platform header before its
 * vector table. Put that skipped header immediately below USER_FLASH_START so
 * the actual vector table lands at 0x26000, where Adafruit jumps. A single
 * platform side then owns the remaining runner range. The native OpenSK applet
 * is linked into the runner, so the nominal applet range may be one header page.
 */
_platform = 0x00025f00;
_applet   = 0x000d9f00;
_store    = 0x000da000;
_limit    = 0x000e0000;
