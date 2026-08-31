// Copyright 2022 Google LLC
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

use embedded_hal::digital::{OutputPin, StatefulOutputPin};
use wasefire_board_api::led::Api;
use wasefire_board_api::{Error, Id, Support};

use crate::with_state;

pub enum Impl {}

impl Support<usize> for Impl {
    #[cfg(any(feature = "board-devkit", feature = "board-dongle"))]
    const SUPPORT: usize = 4;
    #[cfg(feature = "board-makerdiary")]
    const SUPPORT: usize = 3;
    #[cfg(any(feature = "board-supermini", feature = "board-supermini-direct"))]
    const SUPPORT: usize = 1;
}

impl Api for Impl {
    fn get(id: Id<Self>) -> Result<bool, Error> {
        with_state(|state| {
            let led = &mut state.leds[*id];
            #[cfg(any(feature = "board-supermini", feature = "board-supermini-direct"))]
            let result = led.is_set_high();
            #[cfg(not(any(feature = "board-supermini", feature = "board-supermini-direct")))]
            let result = led.is_set_low();
            result.map_err(|_| Error::world(0))
        })
    }

    fn set(id: Id<Self>, on: bool) -> Result<(), Error> {
        with_state(|state| {
            let led = &mut state.leds[*id];
            #[cfg(any(feature = "board-supermini", feature = "board-supermini-direct"))]
            let result = match on {
                false => led.set_low(),
                true => led.set_high(),
            };
            #[cfg(not(any(feature = "board-supermini", feature = "board-supermini-direct")))]
            let result = match on {
                false => led.set_high(),
                true => led.set_low(),
            };
            result.map_err(|_| Error::world(0))
        })
    }
}
