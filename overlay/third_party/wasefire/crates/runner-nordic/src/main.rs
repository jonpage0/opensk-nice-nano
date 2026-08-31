// Copyright 2022 Google LLC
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
#![feature(never_type)]
#![feature(ptr_metadata)]
#![feature(try_blocks)]

extern crate alloc;

mod allocator;
mod board;
mod storage;
#[cfg(feature = "debug")]
mod systick;

use core::cell::RefCell;
use core::mem::MaybeUninit;
#[cfg(feature = "board-supermini-direct")]
use core::sync::atomic::{AtomicU8, Ordering};

use cortex_m::peripheral::NVIC;
use cortex_m_rt::entry;
use critical_section::Mutex;
#[cfg(feature = "debug")]
use defmt_rtt as _;
use embedded_hal::digital::{InputPin, OutputPin};
#[cfg(feature = "aes128-ccm")]
use nrf52840_hal::ccm::{Ccm, DataRate};
use nrf52840_hal::clocks::{self, ExternalOscillator, Internal, LfOscStopped};
use nrf52840_hal::gpio::{self, Level, Output, Pin, PushPull};
use nrf52840_hal::gpiote::Gpiote;
use nrf52840_hal::pac::{Interrupt, interrupt};
use nrf52840_hal::rng::Rng;
use nrf52840_hal::usbd::{UsbPeripheral, Usbd};
#[cfg(feature = "release")]
use panic_abort as _;
#[cfg(feature = "debug")]
use panic_probe as _;
#[cfg(feature = "ble-adv")]
use rubble::link::MIN_PDU_BUF;
#[cfg(feature = "ble-adv")]
use rubble_nrf5x::radio::BleRadio;
use usb_device::class::UsbClass;
use usb_device::class_prelude::UsbBusAllocator;
use usb_device::device::{UsbDevice, UsbDeviceState};
#[cfg(feature = "usb-ctap")]
use usbd_hid::hid_class::HIDClass;
#[cfg(feature = "usb-serial")]
use usbd_serial::SerialPort;
#[cfg(feature = "usb-ctap")]
use wasefire_board_api::usb::ctap::Ctap;
#[cfg(feature = "usb-serial")]
use wasefire_board_api::usb::serial::Serial;
use wasefire_board_api::{Id, Support};
#[cfg(feature = "wasm")]
use wasefire_interpreter as _;
use wasefire_logger as log;
use wasefire_one_of::{at_most_one_of, exactly_one_of};
use wasefire_scheduler::Scheduler;

use crate::board::button::{Button, Channels};
use crate::board::clock::Clock;
#[cfg(feature = "gpio")]
use crate::board::gpio::Gpio;
use crate::board::timer::Timers;
#[cfg(feature = "uart")]
use crate::board::uart::Uarts;
use crate::board::usb::Usb;
#[cfg(feature = "ble-adv")]
use crate::board::vendor::ble_adv::Ble;
use crate::board::{Events, button, led};
use crate::storage::Storage;

exactly_one_of!["debug", "release"];
exactly_one_of!["native", "pulley", "wasm"];
exactly_one_of![
    "board-devkit",
    "board-dongle",
    "board-makerdiary",
    "board-supermini",
    "board-supermini-direct"
];
at_most_one_of!["fpc2534-sensor", "gpio"]; // they are incompatible

#[cfg(feature = "debug")]
#[defmt::panic_handler]
fn panic() -> ! {
    panic_probe::hard_fault();
}

type Clocks = clocks::Clocks<ExternalOscillator, Internal, LfOscStopped>;

struct State {
    events: Events,
    buttons: [Button; <button::Impl as Support<usize>>::SUPPORT],
    gpiote: Gpiote,
    channels: Channels,
    protocol: wasefire_protocol_usb::Rpc<'static, Usb>,
    #[cfg(feature = "usb-ctap")]
    ctap: Ctap<'static, Usb>,
    #[cfg(feature = "usb-serial")]
    serial: Serial<'static, Usb>,
    clock: Clock,
    timers: Timers,
    #[cfg(feature = "ble-adv")]
    ble: Ble,
    #[cfg(feature = "aes128-ccm")]
    ccm: Ccm,
    #[cfg(feature = "fpc2534-sensor")]
    fpc2534: board::fpc2534::State,
    #[cfg(feature = "gpio")]
    gpios: [Gpio; <board::gpio::Impl as Support<usize>>::SUPPORT],
    leds: [Pin<Output<PushPull>>; <led::Impl as Support<usize>>::SUPPORT],
    rng: Rng,
    storage: Option<Storage>,
    #[cfg(feature = "uart")]
    uarts: Uarts,
    usb_dev: UsbDevice<'static, Usb>,
}

pub enum Board {}

static STATE: Mutex<RefCell<Option<State>>> = Mutex::new(RefCell::new(None));
#[cfg(feature = "board-supermini-direct")]
static USB_DIAG_STAGE: AtomicU8 = AtomicU8::new(0);

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    critical_section::with(|cs| f(STATE.borrow_ref_mut(cs).as_mut().unwrap()))
}

#[cfg(feature = "board-supermini-direct")]
fn diag_blip(n: u32) {
    // Blocking breadcrumb: n short LED flashes, then a gap. Marks init progress
    // so a hang's location is readable from the last count seen.
    let p0 = unsafe { &*nrf52840_hal::pac::P0::ptr() };
    p0.dirset.write(|w| unsafe { w.bits(1 << 15) });
    for _ in 0..n {
        p0.outset.write(|w| unsafe { w.bits(1 << 15) });
        cortex_m::asm::delay(9_600_000);
        p0.outclr.write(|w| unsafe { w.bits(1 << 15) });
        cortex_m::asm::delay(9_600_000);
    }
    cortex_m::asm::delay(25_600_000);
}

#[entry]
fn main() -> ! {
    static mut CLOCKS: MaybeUninit<Clocks> = MaybeUninit::uninit();
    static mut USB_BUS: MaybeUninit<UsbBusAllocator<Usb>> = MaybeUninit::uninit();

    allocator::init();
    #[cfg(feature = "debug")]
    let c = nrf52840_hal::pac::CorePeripherals::take().unwrap();
    #[cfg(feature = "debug")]
    systick::init(c.SYST);
    log::debug!("Runner starts.");
    let p = nrf52840_hal::pac::Peripherals::take().unwrap();
    let port0 = gpio::p0::Parts::new(p.P0);
    // The SuperMini switches its external VCC / onboard LED rail with P0.13.
    // Keep it driven high so the diagnostic LED has a full, stable supply.
    #[cfg(feature = "board-supermini-direct")]
    let _ext_vcc = port0.p0_13.into_push_pull_output(Level::High);
    #[cfg(feature = "board-supermini-direct")]
    USB_DIAG_STAGE.store(1, Ordering::Relaxed);
    #[cfg(feature = "board-supermini-direct")]
    {
        // Early visibility: drive the onboard LED on at main entry, before any
        // blocking wait. Solid LED that never changes = hang in early init.
        let p0 = unsafe { &*nrf52840_hal::pac::P0::ptr() };
        p0.dirset.write(|w| unsafe { w.bits(1 << 15) });
        p0.outset.write(|w| unsafe { w.bits(1 << 15) });
    }
    #[cfg(feature = "_gpio_port1")]
    let port1 = gpio::p1::Parts::new(p.P1);
    // Direct-board diagnostic probes, exposed on the SuperMini edge:
    // P0.31 = runner entered main, P0.22 = USB device built/pull-up enabled,
    // P0.20 = at least one usb_dev.poll() call returned.
    #[cfg(feature = "board-supermini-direct")]
    let _probe_main = port0.p0_31.into_push_pull_output(Level::High);
    #[cfg(feature = "board-supermini-direct")]
    let mut probe_usb = port0.p0_22.into_push_pull_output(Level::Low);
    #[cfg(feature = "board-supermini-direct")]
    let mut probe_poll = port0.p0_20.into_push_pull_output(Level::Low);
    #[cfg(feature = "board-devkit")]
    let buttons = [
        Button::new(port0.p0_11.into_pullup_input().degrade()),
        Button::new(port0.p0_12.into_pullup_input().degrade()),
        Button::new(port0.p0_24.into_pullup_input().degrade()),
        Button::new(port0.p0_25.into_pullup_input().degrade()),
    ];
    #[cfg(feature = "board-dongle")]
    let buttons = [Button::new(port1.p1_06.into_pullup_input().degrade())];
    #[cfg(feature = "board-makerdiary")]
    let buttons = [Button::new(port0.p0_18.into_pullup_input().degrade())];
    // SuperMini/nice!nano-compatible boards expose P0.24 on the edge. Wire a
    // normally-open momentary switch from the P0.24 pad to GND for user presence.
    #[cfg(any(feature = "board-supermini", feature = "board-supermini-direct"))]
    let buttons = [Button::new(port0.p0_24.into_pullup_input().degrade())];
    #[cfg(feature = "board-devkit")]
    let leds = [
        port0.p0_13.into_push_pull_output(Level::High).degrade(),
        port0.p0_14.into_push_pull_output(Level::High).degrade(),
        port0.p0_15.into_push_pull_output(Level::High).degrade(),
        port0.p0_16.into_push_pull_output(Level::High).degrade(),
    ];
    #[cfg(feature = "board-dongle")]
    let leds = [
        port0.p0_06.into_push_pull_output(Level::High).degrade(),
        port0.p0_08.into_push_pull_output(Level::High).degrade(),
        port1.p1_09.into_push_pull_output(Level::High).degrade(),
        port0.p0_12.into_push_pull_output(Level::High).degrade(),
    ];
    #[cfg(feature = "board-makerdiary")]
    let leds = [
        port0.p0_23.into_push_pull_output(Level::High).degrade(),
        port0.p0_22.into_push_pull_output(Level::High).degrade(),
        port0.p0_24.into_push_pull_output(Level::High).degrade(),
    ];
    // The pictured SuperMini clone's onboard blue LED is P0.15, active high.
    #[cfg(any(feature = "board-supermini", feature = "board-supermini-direct"))]
    let leds = [port0.p0_15.into_push_pull_output(Level::Low).degrade()];
    #[cfg(feature = "gpio")]
    let gpios = [
        Gpio::new(port1.p1_01.degrade(), 1, 1),
        Gpio::new(port1.p1_02.degrade(), 1, 2),
        Gpio::new(port1.p1_03.degrade(), 1, 3),
        Gpio::new(port1.p1_04.degrade(), 1, 4),
        Gpio::new(port0.p0_02.degrade(), 0, 2),
        Gpio::new(port0.p0_27.degrade(), 0, 27),
        Gpio::new(port0.p0_30.degrade(), 0, 30),
        Gpio::new(port0.p0_31.degrade(), 0, 31),
    ];
    let clock = Clock::new(p.TIMER1);
    let timers = Timers::new(p.TIMER2, p.TIMER3, p.TIMER4);
    let gpiote = Gpiote::new(p.GPIOTE);
    #[cfg_attr(not(feature = "fpc2534-sensor"), allow(unused_mut))]
    let mut channels = Channels::default();
    #[cfg(feature = "fpc2534-sensor")]
    let fpc2534 = {
        use nrf52840_hal::spi;
        let pins = spi::Pins {
            sck: Some(port1.p1_15.into_push_pull_output(Level::Low).degrade()),
            mosi: Some(port1.p1_13.into_push_pull_output(Level::Low).degrade()),
            miso: Some(port1.p1_14.into_floating_input().degrade()),
        };
        let frequency = spi::Frequency::M1; // SPI clock freq is 10MHz
        let mode = nrf52840_hal::spim::MODE_0;
        let cs = port1.p1_12.into_push_pull_output(Level::High).degrade();
        let irq = port1.p1_03.into_floating_input().degrade();
        let _cfg1 = port1.p1_05.into_push_pull_output(Level::Low).degrade();
        let _cfg2 = port1.p1_06.into_push_pull_output(Level::Low).degrade();
        let spi = spi::Spi::new(p.SPI0, pins, frequency, mode);
        board::fpc2534::State::new(spi, cs, &gpiote, &mut channels, irq)
    };
    #[cfg(feature = "board-supermini-direct")]
    {
        // Adafruit's bootloader/factory firmware also uses USBD. Force the
        // peripheral back to a disabled, event-free state before nrf-usbd
        // performs its enable sequence; otherwise a stale READY can expose the
        // pull-up without a functioning bus-reset/EP0 state machine.
        p.USBD
            .usbpullup
            .write(|w| w.connect().disabled());
        p.USBD.enable.write(|w| w.enable().disabled());
        p.USBD.intenclr.write(|w| unsafe { w.bits(u32::MAX) });
        p.USBD.events_usbreset.reset();
        p.USBD.events_usbevent.reset();
        p.USBD.events_ep0setup.reset();
        p.USBD.events_ep0datadone.reset();
        p.USBD.events_sof.reset();
        p.USBD
            .eventcause
            .write(|w| unsafe { w.bits(u32::MAX) });
        cortex_m::asm::delay(64_000);
    }
    // We enable all USB interrupts except STARTED and EPDATA which are feedback loops.
    p.USBD.inten.write(|w| unsafe { w.bits(0x00fffffd) });
    // The 0.11.0 Adafruit bootloader can hand off with HFXO already running and
    // the HFCLKSTARTED event already consumed. nrf-hal's enable_ext_hfosc() only
    // waits for a NEW event, which never fires when the crystal is already
    // running — an infinite spin. Stop the crystal first so the start below is
    // a genuine transition that generates the event.
    #[cfg(feature = "board-supermini-direct")]
    {
        let clock = unsafe { &*nrf52840_hal::pac::CLOCK::ptr() };
        if clock.hfclkstat.read().state().is_running()
            && clock.hfclkstat.read().src().is_xtal()
        {
            clock.tasks_hfclkstop.write(|w| unsafe { w.bits(1) });
            while clock.hfclkstat.read().src().is_xtal()
                && clock.hfclkstat.read().state().is_running()
            {}
        }
        clock.events_hfclkstarted.write(|w| unsafe { w.bits(0) });
    }
    let clocks = CLOCKS.write(clocks::Clocks::new(p.CLOCK).enable_ext_hfosc());
    #[cfg(feature = "board-supermini-direct")]
    diag_blip(1); // clocks passed (HFXO wait survived)
    let usb_bus = UsbBusAllocator::new(Usbd::new(UsbPeripheral::new(p.USBD, clocks)));
    let usb_bus = USB_BUS.write(usb_bus);
    let protocol = wasefire_protocol_usb::Rpc::new(usb_bus);
    #[cfg(feature = "usb-ctap")]
    const CTAP_REPORT_DESCRIPTOR: &[u8] = &[
        0x06, 0xd0, 0xf1, 0x09, 0x01, 0xa1, 0x01, 0x09, 0x20, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75,
        0x08, 0x95, 0x40, 0x81, 0x02, 0x09, 0x21, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95,
        0x40, 0x91, 0x02, 0xc0,
    ];
    #[cfg(feature = "usb-ctap")]
    let ctap = Ctap::new(HIDClass::new(usb_bus, CTAP_REPORT_DESCRIPTOR, 5));
    #[cfg(feature = "usb-serial")]
    let serial = Serial::new(SerialPort::new(usb_bus));
    board::platform::init_serial(&p.FICR);
    #[cfg_attr(not(feature = "board-supermini-direct"), allow(unused_mut))]
    let mut usb_dev = wasefire_board_api::platform::usb_device::<_, Board>(usb_bus);
    #[cfg(feature = "board-supermini-direct")]
    diag_blip(2); // USB builder passed (READY + supply waits survived)
    #[cfg(feature = "board-supermini-direct")]
    probe_usb.set_high().unwrap();
    #[cfg(feature = "board-supermini-direct")]
    USB_DIAG_STAGE.store(2, Ordering::Relaxed);
    #[cfg(feature = "ble-adv")]
    let ble = {
        use alloc::boxed::Box;
        // TX buffer is mandatory even when we only listen.
        let ble_tx = Box::leak(Box::new([0; MIN_PDU_BUF]));
        let ble_rx = Box::leak(Box::new([0; MIN_PDU_BUF]));
        let radio = BleRadio::new(p.RADIO, &p.FICR, ble_tx, ble_rx);
        Ble::new(radio, p.TIMER0)
    };
    let rng = Rng::new(p.RNG);
    #[cfg(feature = "aes128-ccm")]
    let ccm = Ccm::init(p.CCM, p.AAR, DataRate::_1Mbit);
    storage::init(p.NVMC);
    let storage = Some(Storage::new_store());
    // The single-sided direct layout has no side B: update-storage region
    // arithmetic is not valid there and its mount hangs (verified by breadcrumb
    // bisect: story stops between blips 5 and 6). Neither platform OTA update
    // nor applet persistence is needed for the security-key use.
    #[cfg(not(feature = "board-supermini-direct"))]
    crate::board::platform::update::init(Storage::new_other());
    #[cfg(not(feature = "board-supermini-direct"))]
    crate::board::applet::init(Storage::new_applet());
    #[cfg(feature = "uart")]
    let uarts = {
        let uart_rx = port0.p0_28.into_floating_input().degrade();
        let uart_tx = port0.p0_29.into_push_pull_output(Level::High).degrade();
        Uarts::new(p.UARTE0, uart_rx, uart_tx, p.UARTE1)
    };
    let events = Events::default();
    // UsbDeviceBuilder enables the pull-up immediately, but initialization below
    // may outlive the host's first descriptor request. Reconnect only after all
    // direct-board state is ready so enumeration starts with a live poll loop.
    #[cfg(feature = "board-supermini-direct")]
    usb_dev.force_reset().unwrap();
    let state = State {
        events,
        buttons,
        gpiote,
        channels,
        protocol,
        #[cfg(feature = "usb-ctap")]
        ctap,
        #[cfg(feature = "usb-serial")]
        serial,
        clock,
        timers,
        #[cfg(feature = "ble-adv")]
        ble,
        #[cfg(feature = "aes128-ccm")]
        ccm,
        #[cfg(feature = "fpc2534-sensor")]
        fpc2534,
        #[cfg(feature = "gpio")]
        gpios,
        leds,
        rng,
        storage,
        #[cfg(feature = "uart")]
        uarts,
        usb_dev,
    };
    // We first set the board and then enable interrupts so that interrupts may assume the board is
    // always present.
    critical_section::with(|cs| STATE.replace(cs, Some(state)));
    for &interrupt in INTERRUPTS {
        unsafe { NVIC::unmask(interrupt) };
    }
    log::debug!("Runner is initialized.");
    Scheduler::<Board>::run();
}

macro_rules! interrupts {
    ($($(#[$meta:meta])* $name:ident = $func:ident($($arg:expr),*$(,)?)),*$(,)?) => {
        const INTERRUPTS: &[Interrupt] = &[$($(#[$meta])* Interrupt::$name),*];
        $(
            $(#[$meta])*
            #[interrupt]
            fn $name() {
                $func($($arg),*);
            }
        )*
    };
}

interrupts! {
    GPIOTE = gpiote(),
    #[cfg(feature = "ble-adv")]
    RADIO = radio(),
    #[cfg(feature = "ble-adv")]
    TIMER0 = radio_timer(),
    TIMER1 = clock(),
    TIMER2 = timer(0),
    TIMER3 = timer(1),
    TIMER4 = timer(2),
    #[cfg(feature = "uart")]
    UARTE0_UART0 = uarte(0),
    #[cfg(feature = "uart")]
    UARTE1 = uarte(1),
    USBD = usbd(),
}

fn gpiote() {
    with_state(|state| {
        for i in 0 .. state.channels.0.len() {
            let id = Id::new(i).unwrap();
            let channel = button::channel(&state.gpiote, id);
            let true = channel.is_event_triggered() else { continue };
            channel.reset_events();
            let Some(channel) = state.channels.0[i] else { continue };
            match channel {
                button::Channel::Button(button) => {
                    let pressed = state.buttons[*button].pin.is_low().unwrap();
                    state.events.push(wasefire_board_api::button::Event { button, pressed }.into());
                }
                #[cfg(feature = "fpc2534-sensor")]
                button::Channel::Fpc2534 => board::fpc2534::interrupt(state),
                #[cfg(feature = "gpio")]
                button::Channel::Gpio(gpio) => {
                    state.events.push(wasefire_board_api::gpio::Event { gpio }.into());
                }
            }
        }
    });
}

#[cfg(feature = "ble-adv")]
fn radio() {
    with_state(|state| state.ble.tick(|event| state.events.push(event.into())))
}

#[cfg(feature = "ble-adv")]
fn radio_timer() {
    with_state(|state| state.ble.tick_timer())
}

fn clock() {
    with_state(|state| state.clock.tick())
}

fn timer(timer: usize) {
    let timer = Id::new(timer).unwrap();
    with_state(|state| {
        state.events.push(wasefire_board_api::timer::Event { timer }.into());
        state.timers.tick(*timer);
    })
}

#[cfg(feature = "uart")]
fn uarte(uarte: usize) {
    let uart = Id::new(uarte).unwrap();
    with_state(|state| {
        state.uarts.tick(uart, |event| state.events.push(event.into()));
    })
}

fn usbd() {
    with_state(|state| {
        #[cfg(feature = "board-supermini-direct")]
        {
            // Sample raw events before nrf-usbd can clear them.
            let usbd = unsafe { &*nrf52840_hal::pac::USBD::ptr() };
            if usbd
                .events_usbreset
                .read()
                .events_usbreset()
                .bit_is_set()
            {
                USB_DIAG_STAGE.fetch_max(3, Ordering::Relaxed);
            }
            if usbd
                .events_ep0setup
                .read()
                .events_ep0setup()
                .bit_is_set()
            {
                USB_DIAG_STAGE.fetch_max(4, Ordering::Relaxed);
            }
        }
        let mut classes: [&mut dyn UsbClass<_>; _] = [
            &mut state.protocol,
            #[cfg(feature = "usb-ctap")]
            state.ctap.class(),
            #[cfg(feature = "usb-serial")]
            state.serial.port(),
        ];
        #[cfg_attr(not(feature = "usb-serial"), allow(unused_variables))]
        let polled = state.usb_dev.poll(&mut classes);
        #[cfg(feature = "board-supermini-direct")]
        if polled {
            USB_DIAG_STAGE.fetch_max(3, Ordering::Relaxed);
        }
        if state.usb_dev.state() != UsbDeviceState::Configured {
            return;
        }
        #[cfg(feature = "board-supermini-direct")]
        USB_DIAG_STAGE.store(5, Ordering::Relaxed);
        state.protocol.tick(|event| state.events.push(event.into()));
        #[cfg(feature = "usb-ctap")]
        state.ctap.tick(polled, |event| state.events.push(event.into()));
        #[cfg(feature = "usb-serial")]
        state.serial.tick(polled, |event| state.events.push(event.into()));
    });
}
