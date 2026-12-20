use avr_device::atmega8::EEPROM;

unsafe extern "C" {
    fn eeprom_read_block(
        dst: *mut u8,
        src: *const u8,
        len: usize,
    );
    fn eeprom_write_block(
        src: *const u8,
        dst: *mut u8,
        len: usize,
    );
}

pub struct Eeprom(EEPROM);

impl Eeprom {
    pub fn new(regs: EEPROM) -> Self {
        Self(regs)
    }

    pub fn read(
        &mut self,
        address: u16,
        record: &mut [u8],
    ) {
        assert!(
            address <= 512
                && record.len() <= 512 - address as usize
        );
        if record.is_empty() {
            return;
        }
        avr_device::asm::wdr();
        // SAFETY: the slice is writable, the
        // EEPROM range is valid, and this object
        // exclusively owns the EEPROM registers.
        unsafe {
            eeprom_read_block(
                record.as_mut_ptr(),
                address as *const u8,
                record.len(),
            )
        };
    }

    pub fn write(&mut self, address: u16, record: &[u8]) {
        assert!(
            address <= 512
                && record.len() <= 512 - address as usize
        );
        if record.is_empty() {
            return;
        }
        avr_device::asm::wdr();
        // SAFETY: the slice is readable, the
        // EEPROM range is valid, and this object
        // exclusively owns the EEPROM registers.
        unsafe {
            eeprom_write_block(
                record.as_ptr(),
                address as *mut u8,
                record.len(),
            )
        };
        while self.0.eecr().read().eewe().bit_is_set() {
            avr_device::asm::wdr();
        }
    }
}
