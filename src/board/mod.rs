use atmega_hal::{
    clock::MHz12,
    delay::Delay,
    port::{Dynamic, Pin, Pins, mode::Output},
    wdt::{Timeout, Wdt},
};
use avr_device::atmega8::Peripherals;
use embedded_hal::{
    delay::DelayNs,
    digital::{OutputPin, PinState},
};

mod eeprom;
mod vusb;

pub use eeprom::Eeprom;
pub use vusb::{Hid, HidRequest};

pub struct Board {
    relays: Option<Relays>,
    eeprom: Option<Eeprom>,
    pub watchdog: Wdt,
    hid: Option<Hid>,
}

impl Board {
    pub fn take_hid(&mut self) -> Option<Hid> {
        self.hid.take()
    }

    pub fn take_relays(&mut self) -> Option<Relays> {
        self.relays.take()
    }

    pub fn take_eeprom(&mut self) -> Option<Eeprom> {
        self.eeprom.take()
    }
}

pub struct Relays([Pin<Output, Dynamic>; 8]);

impl Relays {
    pub fn set(&mut self, channel: u8, on: bool) {
        if let Some(pin) =
            self.0.get_mut(channel.wrapping_sub(1) as usize)
        {
            let _ = pin.set_state(PinState::from(on));
        }
    }

    pub fn set_all(&mut self, on: bool) {
        for pin in &mut self.0 {
            let _ = pin.set_state(PinState::from(on));
        }
    }

    pub fn mask(&self) -> u8 {
        self.0.iter().enumerate().fold(
            0,
            |mask, (i, pin)| {
                mask | (u8::from(pin.is_set_high()) << i)
            },
        )
    }
}

pub fn init() -> Board {
    let dp = Peripherals::take().unwrap();
    let mut watchdog = Wdt::new(dp.WDT, dp.CPU.mcucsr());
    watchdog.start(Timeout::Ms1000).unwrap();

    let pins = Pins::new(dp.PORTB, dp.PORTC, dp.PORTD);
    let d_minus = pins.pb0.into_output();
    let mut delay = Delay::<MHz12>::new();
    for _ in 0..256 {
        watchdog.feed();
        delay.delay_ms(1);
    }
    let _ = d_minus.into_floating_input();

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
    let hid = Hid::init();
    // SAFETY: USB state and the INT0 handler are
    // initialized before enabling interrupts.
    unsafe { avr_device::interrupt::enable() };
    Board {
        relays: Some(Relays(relays)),
        eeprom: Some(eeprom),
        watchdog,
        hid: Some(hid),
    }
}
