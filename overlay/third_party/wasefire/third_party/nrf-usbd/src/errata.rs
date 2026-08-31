/// Writes `val` to `addr`. Used to apply Errata workarounds.
unsafe fn poke(addr: u32, val: u32) {
    (addr as *mut u32).write_volatile(val);
}

/// Reads 32 bits from `addr`.
unsafe fn peek(addr: u32) -> u32 {
    (addr as *mut u32).read_volatile()
}

/// Whether USBD errata 171/187 apply to this chip.
///
/// FICR.INFO.VARIANT (0x10000104) holds four ASCII bytes, e.g. 0x41414430 =
/// "AAD0". The USBD errata 171/187 affect revisions 1 and 2 only ("AAAA"
/// through "AAC0"); they are fixed from revision 3 ("AAD0") onward. Nordic's
/// nrfx driver and TinyUSB apply these workarounds conditionally on the same
/// check. Applying them on fixed silicon writes undocumented PHY test
/// registers and can leave the receiver non-functional: the pull-up attaches
/// but no bus traffic (not even USB RESET) is ever detected.
fn errata_applies() -> bool {
    let variant = unsafe { peek(0x1000_0104) };
    // Third ASCII byte: 'A'/'B'/'C' (< 'D' = 0x44) means revision 1 or 2.
    ((variant >> 8) & 0xff) < 0x44
}

pub fn pre_enable() {
    if !errata_applies() {
        return;
    }

    // Works around Erratum 187 on chip revisions 1 and 2.
    unsafe {
        poke(0x4006EC00, 0x00009375);
        poke(0x4006ED14, 0x00000003);
        poke(0x4006EC00, 0x00009375);
    }

    pre_wakeup();
}

pub fn post_enable() {
    if !errata_applies() {
        return;
    }

    post_wakeup();

    // Works around Erratum 187 on chip revisions 1 and 2.
    unsafe {
        poke(0x4006EC00, 0x00009375);
        poke(0x4006ED14, 0x00000000);
        poke(0x4006EC00, 0x00009375);
    }
}

pub fn pre_wakeup() {
    if !errata_applies() {
        return;
    }

    // Works around Erratum 171 on chip revisions 1 and 2.
    unsafe {
        if peek(0x4006EC00) == 0x00000000 {
            poke(0x4006EC00, 0x00009375);
        }

        poke(0x4006EC14, 0x000000C0);
        poke(0x4006EC00, 0x00009375);
    }
}

pub fn post_wakeup() {
    if !errata_applies() {
        return;
    }

    // Works around Erratum 171 on chip revisions 1 and 2.
    unsafe {
        if peek(0x4006EC00) == 0x00000000 {
            poke(0x4006EC00, 0x00009375);
        }

        poke(0x4006EC14, 0x00000000);
        poke(0x4006EC00, 0x00009375);
    }
}
