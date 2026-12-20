use crate::board::Eeprom;

const IDENTIFIER_CRC: crc::Crc<u8, crc::NoTable> =
    crc::Crc::<u8, crc::NoTable>::new(
        &crc::CRC_8_MAXIM_DOW,
    );

const COPIES: [u16; 3] = [0x00, 0x40, 0x80];

pub struct Serial {
    cached: Option<[u8; 5]>,
}

fn printable(id: &[u8; 5]) -> bool {
    id.iter().all(|&b| (0x20..=0x7E).contains(&b))
}

impl Serial {
    pub fn new() -> Self {
        Self {
            cached: None,
        }
    }

    pub fn load(&mut self, eeprom: &mut Eeprom) -> [u8; 5] {
        if let Some(id) = self.cached {
            return id;
        }
        let mut record = [0; 6];
        for address in COPIES {
            eeprom.read(address, &mut record);
            let [a, b, c, d, e, checksum] = record;
            let id = [a, b, c, d, e];
            if printable(&id)
                && IDENTIFIER_CRC.checksum(&id) == checksum
            {
                self.cached = Some(id);
                return id;
            }
        }
        self.cached = Some(*b"UNSET");
        *b"UNSET"
    }

    pub fn store(
        &mut self,
        eeprom: &mut Eeprom,
        id: [u8; 5],
    ) -> bool {
        if !printable(&id) {
            return false;
        }
        let [a, b, c, d, e] = id;
        let record =
            [a, b, c, d, e, IDENTIFIER_CRC.checksum(&id)];
        for address in COPIES {
            eeprom.write(address, &record);
        }
        self.cached = Some(id);
        true
    }
}
