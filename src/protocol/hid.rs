use crate::{
    board::{Eeprom, Hid, HidRequest, HidResponse},
    protocol::{Command, Protocol, Request, Status},
    serial::Serial,
};

pub type Identifier = [u8; 5];

enum WriteRequest {
    Identifier(Identifier),
    Relay(Command),
}

impl WriteRequest {
    fn decode(report: &[u8]) -> Option<Self> {
        match report {
            [0xFA, a, b, c, d, e, _, ..] => {
                Some(Self::Identifier([*a, *b, *c, *d, *e]))
            },
            _ => Command::decode_hid_relay(report)
                .map(Self::Relay),
        }
    }
}

pub struct HidProtocol {
    hid: Hid,
    eeprom: Eeprom,
    serial: Serial,
    identifier: Identifier,
}

impl HidProtocol {
    pub fn new(hid: Hid, mut eeprom: Eeprom) -> Self {
        let mut serial = Serial::new();
        let identifier = serial.load(&mut eeprom);
        Self {
            hid,
            eeprom,
            serial,
            identifier,
        }
    }

    #[must_use]
    fn poll(
        &mut self,
        mut status: impl FnMut() -> Status,
    ) -> Option<WriteRequest> {
        let mut pending = None;
        self.hid.poll(|request| match request {
            HidRequest::Read(reply) => {
                *reply = status().encode();
                HidResponse::Ready
            },
            HidRequest::Write(report) => {
                match WriteRequest::decode(report) {
                    None => HidResponse::Ready,
                    Some(_) if pending.is_some() => {
                        HidResponse::Stall
                    },
                    Some(write) => {
                        pending = Some(write);
                        HidResponse::Deferred
                    },
                }
            },
        });
        pending
    }
}

impl HidProtocol {
    pub fn store_identifier(
        &mut self,
        id: Identifier,
    ) -> bool {
        let accepted =
            self.serial.store(&mut self.eeprom, id);
        if accepted {
            self.identifier = id;
        }
        accepted
    }
}

impl Protocol for HidProtocol {
    async fn read_request(
        &mut self,
        mut mask: impl FnMut() -> u8,
        progress: &mut impl FnMut(),
    ) -> Option<Request> {
        let identifier = self.identifier;
        let pending = self.poll(|| Status {
            identifier,
            active_relays: mask(),
        });
        progress();
        pending.map(|write| match write {
            WriteRequest::Identifier(id) => {
                Request::SetIdentifier(id)
            },
            WriteRequest::Relay(command) => {
                Request::Relay(command)
            },
        })
    }

    fn reply(
        &mut self,
        accepted: bool,
        _mask: impl FnOnce() -> u8,
    ) {
        self.hid.complete_write(accepted);
    }
}
