#![feature(impl_trait_in_assoc_type)]
#![no_std]
#![no_main]

use core::panic::PanicInfo;

use portable_atomic::{AtomicBool, Ordering};

use crate::{
    board::{Eeprom, Hid, HidRequest, Relays},
    protocol::{Command, Status},
    serial::Serial,
};

mod board;
mod protocol;
mod serial;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

static HID_POLLED: AtomicBool = AtomicBool::new(false);

#[embassy_executor::task]
async fn hid_task(
    mut hid: Hid,
    mut relays: Relays,
    mut eeprom: Eeprom,
) {
    let mut serial = Serial::new();
    loop {
        hid.poll(|request| {
            match request {
                HidRequest::Read(reply) => {
                    *reply = Status {
                        identifier: serial
                            .load(&mut eeprom),
                        active_relays: relays.mask(),
                    }
                    .encode();
                },
                HidRequest::Write(report) => {
                    match Command::decode(report) {
                        Some(Command::SetIdentifier(
                            id,
                        )) => {
                            return serial
                                .store(&mut eeprom, id);
                        },
                        Some(Command::SetAll {
                            on,
                        }) => relays.set_all(on),
                        Some(Command::SetRelay {
                            channel,
                            on,
                        }) => relays.set(channel, on),
                        None => {},
                    }
                },
            }
            true
        });
        HID_POLLED.store(true, Ordering::Relaxed);
        embassy_futures::yield_now().await;
    }
}

#[embassy_executor::main]
#[unsafe(export_name = "main")]
async fn main(spawner: embassy_executor::Spawner) {
    let mut board = board::init();
    let hid = board.take_hid().unwrap();
    let relays = board.take_relays().unwrap();
    let eeprom = board.take_eeprom().unwrap();

    spawner.spawn(hid_task(hid, relays, eeprom).unwrap());

    loop {
        if HID_POLLED.swap(false, Ordering::Relaxed) {
            board.watchdog.feed();
        }
        embassy_futures::yield_now().await;
    }
}
