// Copyright 2023 Google LLC
// Modified 2026 by Jon Page: SuperMini nRF52840 support.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

#![no_std]
#![no_main]

use cortex_m::asm;
use cortex_m_rt::entry;
use embedded_storage::nor_flash::NorFlash;
use header::Header;
use nrf52840_hal::nvmc::Nvmc;
use nrf52840_hal::pac::{NVMC, Peripherals};
use panic_abort as _;
use wasefire_common::platform::Side;
use wasefire_one_of::exactly_one_of;

exactly_one_of!["board-devkit", "board-dongle", "board-supermini"];

#[entry]
fn main() -> ! {
    let mut new = Header::new(Side::A);
    if cfg!(feature = "single-sided") {
        bootload(new);
    }
    let mut old = Header::new(Side::B);
    if new.version() < old.version() {
        core::mem::swap(&mut new, &mut old);
    }
    // We always try to mark the newest side (or side A in case of equality). The user can make sure
    // the new firmware works before updating the other side. If it doesn't, it suffices to reboot
    // the device a few times to boot in the previous version. Eventually and after a successful
    // update, both sides have the same timestamp and side B is running, because side A has consumed
    // all its attempts.
    let cur = if mark(new) { new } else { old };
    bootload(cur);
}

fn bootload(header: Header) -> ! {
    let firmware = header.firmware();
    // Adafruit's S140 bootloader forwards interrupts to USER_FLASH_START
    // (0x26000), where this Wasefire bootloader runs. Advance the MBR forwarding
    // address to the selected runner before the nested handoff. Adafruit uses
    // this SRAM word as its own fallback when the MBR command is unavailable.
    #[cfg(feature = "board-supermini")]
    unsafe {
        (0x20000000 as *mut u32).write_volatile(firmware);
    }
    unsafe { asm::bootload(firmware as *const u32) }
}

const PAGE_SIZE: usize = <Nvmc<NVMC> as NorFlash>::ERASE_SIZE;

fn mark(header: Header) -> bool {
    let nvmc = Peripherals::take().unwrap().NVMC;
    if !header.has_firmware() {
        // We erase the storage on the very first run for the dongle, since we can't erase the
        // device from DFU.
        #[cfg(any(feature = "board-dongle", feature = "board-supermini"))]
        if header.attempt(0).free() {
            let ptr = header::STORE_RANGE.start as *mut u8;
            let len = header::STORE_RANGE.len();
            let storage = unsafe { core::slice::from_raw_parts_mut(ptr, len) };
            let mut nvmc = Nvmc::new(nvmc, storage);
            nvmc.erase(0, len as u32).unwrap();
            let attempt = header.attempt(0).addr();
            mark_word(header, nvmc.free().0, attempt);
        }
        return false;
    }
    let attempt = match (0 .. 3).map(|i| header.attempt(i)).find(|x| x.free()) {
        Some(x) => x.addr(),
        None => return false,
    };
    mark_word(header, nvmc, attempt);
    true
}

fn mark_word(header: Header, nvmc: NVMC, attempt: u32) {
    let header = header.addr();
    assert_eq!(header % PAGE_SIZE as u32, 0);
    let storage = unsafe { core::slice::from_raw_parts_mut(header as *mut u8, PAGE_SIZE) };
    let mut nvmc = Nvmc::new(nvmc, storage);
    nvmc.write(attempt - header, &[0; 4]).unwrap();
}
