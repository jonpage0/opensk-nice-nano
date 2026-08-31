// Modified 2026 by Jon Page: SuperMini nRF52840 support.
/// Writes `val` to `addr`. Used to apply Errata workarounds.
unsafe fn poke(addr: u32, val: u32) {
    (addr as *mut u32).write_volatile(val);
}

/// Reads 32 bits from `addr`.
unsafe fn peek(addr: u32) -> u32 {
    (addr as *mut u32).read_volatile()
}

/// Returns Nordic's factory-configuration words used by the official MDK
/// runtime errata tests (`nrf52_errata_171()` and `nrf52_errata_187()`).
fn factory_config() -> (u32, u32) {
    (unsafe { peek(0x1000_0130) }, unsafe { peek(0x1000_0134) })
}

/// Exact nRF52840 condition from Nordic MDK `nrf52_errata_171()`.
fn errata_171_applies() -> bool {
    let (config, revision) = factory_config();
    config == 0x08 && revision <= 0x03
}

/// Exact nRF52840 condition from Nordic MDK `nrf52_errata_187()`.
fn errata_187_applies() -> bool {
    let (config, revision) = factory_config();
    config == 0x08 && (0x01 ..= 0x03).contains(&revision)
}

pub fn pre_enable() {
    if errata_187_applies() {
        // Works around Erratum 187 on affected nRF52840 configurations.
        unsafe {
            poke(0x4006EC00, 0x00009375);
            poke(0x4006ED14, 0x00000003);
            poke(0x4006EC00, 0x00009375);
        }
    }

    pre_wakeup();
}

pub fn post_enable() {
    post_wakeup();

    if errata_187_applies() {
        // Works around Erratum 187 on affected nRF52840 configurations.
        unsafe {
            poke(0x4006EC00, 0x00009375);
            poke(0x4006ED14, 0x00000000);
            poke(0x4006EC00, 0x00009375);
        }
    }
}

pub fn pre_wakeup() {
    if !errata_171_applies() {
        return;
    }

    // Works around Erratum 171 on affected nRF52840 configurations.
    unsafe {
        if peek(0x4006EC00) == 0x00000000 {
            poke(0x4006EC00, 0x00009375);
        }

        poke(0x4006EC14, 0x000000C0);
        poke(0x4006EC00, 0x00009375);
    }
}

pub fn post_wakeup() {
    if !errata_171_applies() {
        return;
    }

    // Works around Erratum 171 on affected nRF52840 configurations.
    unsafe {
        if peek(0x4006EC00) == 0x00000000 {
            poke(0x4006EC00, 0x00009375);
        }

        poke(0x4006EC14, 0x00000000);
        poke(0x4006EC00, 0x00009375);
    }
}
