// Copyright 2023 Google LLC
// Modified 2026 by Jon Page: add a single-sided direct SuperMini platform.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0

use alloc::borrow::Cow;
#[cfg(not(feature = "board-supermini-direct"))]
use alloc::string::String;

#[cfg(not(feature = "board-supermini-direct"))]
use header::Header;
use nrf52840_hal::pac::FICR;
use wasefire_board_api::Error;
use wasefire_board_api::platform::Api;
#[cfg(not(feature = "board-supermini-direct"))]
use wasefire_common::addr_of_symbol;
use wasefire_common::platform::Side;
use wasefire_error::Code;
#[cfg(not(feature = "board-supermini-direct"))]
use wasefire_logger as log;
use wasefire_protocol::common::{Hexa, Name};
use wasefire_protocol::platform::SideInfo0;
use wasefire_sync::Once;

pub mod update;

pub enum Impl {}

impl Api for Impl {
    type Protocol = crate::board::usb::ProtocolImpl;

    type Update = update::Impl;

    fn serial() -> Cow<'static, [u8]> {
        serial().into()
    }

    fn running_side() -> Side {
        #[cfg(feature = "board-supermini-direct")]
        return Side::A;
        #[cfg(not(feature = "board-supermini-direct"))]
        return header::running_side().unwrap();
    }

    fn running_info() -> SideInfo0<'static> {
        #[cfg(feature = "board-supermini-direct")]
        return SideInfo0 {
            name: Name::new(Cow::Borrowed("opensk-supermini")).unwrap(),
            version: Hexa(Cow::Borrowed(&[0, 1, 0, 0])),
        };
        #[cfg(not(feature = "board-supermini-direct"))]
        {
            let side = Self::running_side();
            let header = Header::new(side);
            let name = build_name(header.name());
            let version = Hexa(header.version().to_be_bytes().to_vec().into());
            SideInfo0 { name, version }
        }
    }

    fn opposite_info() -> Result<SideInfo0<'static>, Error> {
        #[cfg(feature = "board-supermini-direct")]
        return Err(Error::world(Code::NotEnough));
        #[cfg(not(feature = "board-supermini-direct"))]
        {
            if addr_of_symbol!(__sother) == addr_of_symbol!(__eother) {
                return Err(Error::world(Code::NotEnough));
            }
            let side = Self::running_side().opposite();
            let header = Header::new(side);
            if !header.has_firmware() {
                return Err(Error::world(Code::NotFound));
            }
            let name = build_name(header.name());
            let version = Hexa(header.version().to_be_bytes().to_vec().into());
            Ok(SideInfo0 { name, version })
        }
    }

    fn reboot() -> Result<!, Error> {
        reboot()
    }
}

#[cfg(not(feature = "board-supermini-direct"))]
fn build_name(input: [u8; 24]) -> Name<'static> {
    let output: Option<_> = try {
        let len = input.iter().position(|&x| x == 0).unwrap_or(input.len());
        input[len ..].iter().all(|&x| x == 0).then_some(())?;
        Name::new(String::from_utf8(input[.. len].to_vec()).ok()?.into()).ok()?
    };
    output.unwrap_or_else(|| {
        log::error!("Invalid name: {=[u8]:02x}", input);
        Name::default()
    })
}

fn reboot() -> ! {
    wasefire_logger::flush();
    nrf52840_hal::pac::SCB::sys_reset()
}

pub fn init_serial(ficr: &FICR) {
    let low = ficr.deviceid[0].read().deviceid().bits();
    let high = ficr.deviceid[1].read().deviceid().bits();
    let mut serial = [0; 8];
    serial[.. 4].copy_from_slice(&high.to_be_bytes());
    serial[4 ..].copy_from_slice(&low.to_be_bytes());
    SERIAL.call_once(|| serial);
}

fn serial() -> &'static [u8; 8] {
    SERIAL.get().unwrap()
}

static SERIAL: Once<[u8; 8]> = Once::new();
