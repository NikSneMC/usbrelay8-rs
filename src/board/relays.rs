use embedded_hal::digital::{PinState, StatefulOutputPin};

pub struct Relays<P, const N: usize>([P; N]);

impl<P, const N: usize> Relays<P, N> {
    pub fn new(pins: [P; N]) -> Self {
        Self(pins)
    }

    pub fn relay_mut(
        &mut self,
        channel: u8,
    ) -> Option<&mut P> {
        self.0.get_mut(channel.wrapping_sub(1) as usize)
    }
}

impl<P: StatefulOutputPin<Error = !>, const N: usize>
    Relays<P, N>
{
    pub fn set(&mut self, channel: u8, on: bool) {
        if let Some(pin) = self.relay_mut(channel) {
            let _ = pin.set_state(PinState::from(on));
        }
    }

    pub fn set_all(&mut self, on: bool) {
        for pin in &mut self.0 {
            let _ = pin.set_state(PinState::from(on));
        }
    }
}

impl<P: StatefulOutputPin<Error = !>> Relays<P, 8> {
    pub fn mask(&mut self) -> u8 {
        self.0.iter_mut().enumerate().fold(
            0,
            |mask, (i, pin)| {
                mask | (u8::from(
                    pin.is_set_high().unwrap(),
                ) << i)
            },
        )
    }
}
