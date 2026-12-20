use self::{
    hid::{HidProtocol, Identifier},
    uart::UartProtocol,
};

pub mod hid;
pub mod uart;

pub const REPORT_LEN: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    SetAll { on: bool },
    SetRelay { channel: u8, on: bool },
}

impl Command {
    pub fn decode_relay(
        opcode: u8,
        channel: u8,
    ) -> Option<Self> {
        match opcode {
            0xFC | 0xFE => Some(Self::SetAll {
                on: opcode == 0xFE,
            }),
            0xFD | 0xFF if (1..=8).contains(&channel) => {
                Some(Self::SetRelay {
                    channel,
                    on: opcode == 0xFF,
                })
            },
            _ => None,
        }
    }

    pub fn decode_hid_relay(report: &[u8]) -> Option<Self> {
        match report {
            [opcode @ (0xFC | 0xFE), ..] => {
                Self::decode_relay(*opcode, 0)
            },
            [opcode @ (0xFD | 0xFF), channel, ..] => {
                Self::decode_relay(*opcode, *channel)
            },
            _ => None,
        }
    }
}

pub struct Status {
    pub identifier: [u8; 5],
    pub active_relays: u8,
}

impl Status {
    pub fn encode(&self) -> [u8; REPORT_LEN] {
        let [a, b, c, d, e] = self.identifier;
        [a, b, c, d, e, 0, 0, self.active_relays]
    }
}

pub enum Request {
    Status,
    Relay(Command),
    SetIdentifier([u8; 5]),
    Unsupported,
}

pub trait Protocol {
    async fn read_request(
        &mut self,
        mask: impl FnMut() -> u8,
        progress: &mut impl FnMut(),
    ) -> Option<Request>;

    fn reply(
        &mut self,
        accepted: bool,
        mask: impl FnOnce() -> u8,
    );
}

pub enum SelectedProtocol {
    Hid(HidProtocol),
    Uart(UartProtocol),
}

impl From<HidProtocol> for SelectedProtocol {
    fn from(protocol: HidProtocol) -> Self {
        Self::Hid(protocol)
    }
}

impl From<UartProtocol> for SelectedProtocol {
    fn from(protocol: UartProtocol) -> Self {
        Self::Uart(protocol)
    }
}

impl Protocol for SelectedProtocol {
    async fn read_request(
        &mut self,
        mask: impl FnMut() -> u8,
        progress: &mut impl FnMut(),
    ) -> Option<Request> {
        match self {
            SelectedProtocol::Hid(hid) => {
                hid.read_request(mask, progress).await
            },
            SelectedProtocol::Uart(uart) => {
                uart.read_request(mask, progress).await
            },
        }
    }

    fn reply(
        &mut self,
        accepted: bool,
        mask: impl FnOnce() -> u8,
    ) {
        match self {
            SelectedProtocol::Hid(hid) => {
                hid.reply(accepted, mask)
            },
            SelectedProtocol::Uart(uart) => {
                uart.reply(accepted, mask)
            },
        }
    }
}

impl SelectedProtocol {
    pub fn store_identifier(
        &mut self,
        id: Identifier,
    ) -> bool {
        match self {
            SelectedProtocol::Hid(hid) => {
                hid.store_identifier(id)
            },
            SelectedProtocol::Uart(_) => false,
        }
    }
}
