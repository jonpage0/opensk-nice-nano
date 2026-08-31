/* Modified 2026 by Jon Page: SuperMini nRF52840 support. */
/* SuperMini / nice!nano-compatible nRF52840 behind S140 6.1.1. */

MEMORY {
  /* The Adafruit bootloader starts its application at 0x26000. */
  FLASH  : ORIGIN = 0x00026000, LENGTH = 0x00007000
  RUNNER : ORIGIN = 0x0002d000, LENGTH = 0x00036000
  HEADER : ORIGIN = 0x00063000, LENGTH = 0x00000100
  RAM    : ORIGIN = 0x20000008, LENGTH = 0x0000fff8
}

SECTIONS {
  .runner : {
    FILL(0xffffffff);
    . = ORIGIN(RUNNER) + LENGTH(RUNNER);
  } > RUNNER

  /* Erase the header of the other runner so the bootloader won't try it. */
  .header : {
    FILL(0xffffffff);
    . = ORIGIN(HEADER) + LENGTH(HEADER);
  } > HEADER
}
