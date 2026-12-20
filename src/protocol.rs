pub const REPORT_LEN: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    SetIdentifier([u8; 5]),
    SetAll { on: bool },
    SetRelay { channel: u8, on: bool },
}

impl Command {
    pub fn decode(report: &[u8]) -> Option<Self> {
        match report {
            [0xFA, a, b, c, d, e, _, ..] => {
                Some(Self::SetIdentifier([
                    *a, *b, *c, *d, *e,
                ]))
            },
            [code @ (0xFC | 0xFE), ..] => {
                Some(Self::SetAll {
                    on: *code == 0xFE,
                })
            },
            [code @ (0xFD | 0xFF), channel, ..] => {
                Some(Self::SetRelay {
                    channel: *channel,
                    on: *code == 0xFF,
                })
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
    pub fn encode(self) -> [u8; REPORT_LEN] {
        let [a, b, c, d, e] = self.identifier;
        [a, b, c, d, e, 0, 0, self.active_relays]
    }
}
