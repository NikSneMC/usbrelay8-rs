#![feature(impl_trait_in_assoc_type)]
#![no_std]
#![no_main]

use core::panic::PanicInfo;

use self::protocol::{
    SelectedProtocol, hid::HidProtocol, uart::UartProtocol,
};
use crate::{
    board::ProgrammerHeader,
    protocol::{Command, Protocol, Request},
    uart::SoftUart,
};

mod board;
mod protocol;
mod serial;
mod uart;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

#[embassy_executor::main]
#[unsafe(export_name = "main")]
async fn main(_spawner: embassy_executor::Spawner) {
    let mut board = board::init();

    let uart_selected =
        board.programmer_header().unwrap().mosi.is_high();

    let mut protocol: SelectedProtocol = if uart_selected {
        let ProgrammerHeader {
            mosi,
            miso,
            sck: _sck,
        } = board.take_programmer_header().unwrap();
        let timer = board.take_timer1().unwrap();

        let uart = SoftUart::new(
            mosi,
            miso.into_output_high(),
            timer,
        );

        UartProtocol::new(uart).into()
    } else {
        let usb = board.take_usb().unwrap();
        let eeprom = board.take_eeprom().unwrap();

        HidProtocol::new(usb, eeprom).into()
    };

    let mut relays = board.take_relays().unwrap();
    let mut progress = || board.feed_watchdog();

    loop {
        let request = protocol
            .read_request(|| relays.mask(), &mut progress)
            .await;

        if let Some(request) = request {
            let accepted = match request {
                Request::Status => true,
                Request::Relay(Command::SetAll {
                    on,
                }) => {
                    relays.set_all(on);
                    true
                },
                Request::Relay(Command::SetRelay {
                    channel,
                    on,
                }) => {
                    relays.set(channel, on);
                    true
                },
                Request::SetIdentifier(id) => {
                    protocol.store_identifier(id)
                },
                Request::Unsupported => false,
            };

            protocol.reply(accepted, || relays.mask());
        }
        embassy_futures::yield_now().await;
    }
}
