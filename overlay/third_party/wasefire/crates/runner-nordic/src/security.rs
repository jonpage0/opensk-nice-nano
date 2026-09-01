// Copyright 2026 Jon Page
// Modified 2026 by Jon Page: SuperMini nRF52840 support.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0

use nrf52840_hal::pac::{NVMC, UICR};

/// Enables persistent access-port protection without erasing application flash
/// or the credential store.
///
/// `UICR.APPROTECT = 0` activates legacy hardware protection after reset. On
/// nRF52840 configurations with hardened APPROTECT (Nordic erratum 249), the
/// software branch is also locked for the current boot through FORCEPROTECT.
///
/// Irreversibility, verified against the nRF52840 Product Specification: once
/// APPROTECT is latched, `NVMC.ERASEUICR` is refused from the CPU, so no UF2
/// image can undo this — recovery requires CTRL-AP ERASEALL over SWD, which
/// erases all flash, UICR, and credentials. On a board whose owner has no SWD
/// probe, enabling APPROTECT is permanent.
pub fn enable(nvmc: &NVMC, uicr: &UICR) {
    if has_hardened_approtect() {
        // Nordic system_nrf52_approtect.h: write zero once to prevent any
        // later firmware from opening the software branch during this boot.
        unsafe { (0x4000_0550 as *mut u32).write_volatile(0) };
    }
    if !uicr.approtect.read().pall().is_enabled() {
        nvmc.config.write(|w| w.wen().wen());
        wait_ready(nvmc);
        uicr.approtect.write(|w| w.pall().enabled());
        wait_ready(nvmc);
        nvmc.config.write(|w| w.wen().ren());
        wait_ready(nvmc);
        cortex_m::peripheral::SCB::sys_reset();
    }
}

fn wait_ready(nvmc: &NVMC) {
    while nvmc.ready.read().ready().is_busy() {}
}

/// Exact nRF52840 condition from Nordic MDK `nrf52_errata_249()`.
fn has_hardened_approtect() -> bool {
    let config = unsafe { (0x1000_0130 as *const u32).read_volatile() };
    let revision = unsafe { (0x1000_0134 as *const u32).read_volatile() };
    config == 0x08 && revision >= 0x04
}
