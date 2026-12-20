use atmega_hal::{
    clock::MHz12,
    delay::Delay,
    port::{
        Dynamic, PB0, PB1, PD2, Pin, Pins,
        mode::{Floating, Input, Output},
    },
    wdt::{Timeout, Wdt},
};
use avr_device::atmega8::{Peripherals, TC1};
use embedded_hal::delay::DelayNs;

mod eeprom;
mod programmer_header;
mod relays;
mod vusb;

pub use eeprom::Eeprom;
pub use programmer_header::ProgrammerHeader;
pub use relays::Relays;
pub use vusb::{Hid, HidRequest, HidResponse};

pub struct Board {
    relays: Option<BoardRelays>,
    eeprom: Option<Eeprom>,
    watchdog: Wdt,
    timer1: Option<TC1>,
    programmer_header: Option<ProgrammerHeader>,
    usb: Option<UsbPins>,
}

struct UsbPins {
    d_minus: Pin<Input<Floating>, PB0>,
    _d_plus: Pin<Input<Floating>, PB1>,
    _int0: Pin<Input<Floating>, PD2>,
}

impl Board {
    pub fn feed_watchdog(&mut self) {
        self.watchdog.feed();
    }

    pub fn take_timer1(&mut self) -> Option<TC1> {
        self.timer1.take()
    }

    pub fn programmer_header(
        &self,
    ) -> Option<&ProgrammerHeader> {
        self.programmer_header.as_ref()
    }

    pub fn take_programmer_header(
        &mut self,
    ) -> Option<ProgrammerHeader> {
        self.programmer_header.take()
    }

    pub fn take_usb(&mut self) -> Option<Hid> {
        let d_minus =
            self.usb.take()?.d_minus.into_output();
        let mut delay = Delay::<MHz12>::new();
        for _ in 0..256 {
            self.feed_watchdog();
            delay.delay_ms(1);
        }
        let _ = d_minus.into_floating_input();
        let hid = Hid::init();
        // SAFETY: USB state is initialized before enabling
        // its interrupt.
        unsafe { avr_device::interrupt::enable() };
        Some(hid)
    }

    pub fn take_relays(&mut self) -> Option<BoardRelays> {
        self.relays.take()
    }

    pub fn take_eeprom(&mut self) -> Option<Eeprom> {
        self.eeprom.take()
    }
}

pub type BoardRelays = Relays<Pin<Output, Dynamic>, 8>;

pub fn init() -> Board {
    let dp = Peripherals::take().unwrap();

    let mut watchdog = Wdt::new(dp.WDT, dp.CPU.mcucsr());
    watchdog.start(Timeout::Ms1000).unwrap();

    let pins = Pins::new(dp.PORTB, dp.PORTC, dp.PORTD);
    let mosi = pins.pb3.into_floating_input();

    let mut delay = Delay::<MHz12>::new();
    delay.delay_ms(2);

    let relays = [
        pins.pd1.into_output().downgrade(),
        pins.pd0.into_output().downgrade(),
        pins.pc5.into_output().downgrade(),
        pins.pc4.into_output().downgrade(),
        pins.pc3.into_output().downgrade(),
        pins.pc2.into_output().downgrade(),
        pins.pc1.into_output().downgrade(),
        pins.pc0.into_output().downgrade(),
    ];

    let eeprom = Eeprom::new(dp.EEPROM);

    Board {
        relays: Some(Relays::new(relays)),
        eeprom: Some(eeprom),
        watchdog,
        timer1: Some(dp.TC1),
        programmer_header: Some(ProgrammerHeader {
            mosi,
            miso: pins.pb4,
            sck: pins.pb5,
        }),
        usb: Some(UsbPins {
            d_minus: pins.pb0,
            _d_plus: pins.pb1,
            _int0: pins.pd2,
        }),
    }
}
