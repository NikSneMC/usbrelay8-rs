use atmega_hal::port::{
    PB3, PB4, PB5, Pin,
    mode::{Floating, Input},
};

pub struct ProgrammerHeader {
    pub mosi: Pin<Input<Floating>, PB3>,
    pub miso: Pin<Input<Floating>, PB4>,
    pub sck: Pin<Input<Floating>, PB5>,
}
