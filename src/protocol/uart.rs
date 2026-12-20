use embedded_serial::MutBlockingTx;

use crate::{
    protocol::{Command, Protocol, Request},
    uart::SoftUart,
};

const REQUEST_MARKER: u8 = 0xA5;
const REPLY_MARKER: u8 = 0x5A;

pub struct UartProtocol(SoftUart);

impl UartProtocol {
    pub fn new(uart: SoftUart) -> Self {
        Self(uart)
    }
}

impl Protocol for UartProtocol {
    async fn read_request(
        &mut self,
        _mask: impl FnMut() -> u8,
        progress: &mut impl FnMut(),
    ) -> Option<Request> {
        let mut progress = progress;
        loop {
            progress();

            if self.0.read_start(&mut progress).await
                != Some(REQUEST_MARKER)
            {
                continue;
            }

            let Some([opcode, channel, checksum]) =
                self.0.read_exact()
            else {
                continue;
            };

            if checksum
                != (REQUEST_MARKER ^ opcode ^ channel)
            {
                continue;
            }

            let request = match (opcode, channel) {
                (0, 0) => Request::Status,
                _ => {
                    match Command::decode_relay(
                        opcode, channel,
                    ) {
                        Some(command) => {
                            Request::Relay(command)
                        },
                        None => Request::Unsupported,
                    }
                },
            };

            return Some(request);
        }
    }

    fn reply(
        &mut self,
        accepted: bool,
        mask: impl FnOnce() -> u8,
    ) {
        let mask = mask();
        let result = u8::from(!accepted);

        let _ = self.0.puts(&[
            REPLY_MARKER,
            result,
            mask,
            REPLY_MARKER ^ result ^ mask,
        ]);
    }
}
