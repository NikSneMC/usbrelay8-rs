use atmega_hal::port::{
    PB3, PB4, Pin,
    mode::{Floating, Input, Output},
};
use avr_device::atmega8::TC1;
use embedded_serial::{
    ImmutBlockingRxWithTimeout, MutBlockingTx,
};

const BAUD: u32 = 2_400;
const TIMER_HZ: u32 = 12_000_000 / 8;
const BIT_TICKS: u16 =
    ((TIMER_HZ + BAUD / 2) / BAUD) as u16;
const BYTE_GAP_TICKS: u16 = 30_000;

pub struct SoftUart {
    rx: Pin<Input<Floating>, PB3>,
    tx: Pin<Output, PB4>,
    timer: TC1,
}

impl SoftUart {
    pub(super) fn new(
        rx: Pin<Input<Floating>, PB3>,
        tx: Pin<Output, PB4>,
        timer: TC1,
    ) -> Self {
        timer.tccr1b().write(|w| w.cs1().prescale_8());
        Self {
            rx,
            tx,
            timer,
        }
    }

    fn now(&self) -> u16 {
        self.timer.tcnt1().read().bits()
    }

    fn wait_until(&self, deadline: u16) {
        while (self.now().wrapping_sub(deadline) as i16) < 0
        {
        }
    }

    pub async fn read_start(
        &self,
        mut idle: impl FnMut(),
    ) -> Option<u8> {
        while self.rx.is_high() {
            idle();
            embassy_futures::yield_now().await;
        }
        self.read_started()
    }

    pub fn read_exact<const N: usize>(
        &self,
    ) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        let count = self
            .gets_wait(&mut bytes, &BYTE_GAP_TICKS)
            .ok()?;
        (count == N).then_some(bytes)
    }

    fn read_started(&self) -> Option<u8> {
        let mut deadline =
            self.now().wrapping_add(BIT_TICKS / 2);
        self.wait_until(deadline);
        if self.rx.is_high() {
            return None;
        }
        let mut byte = 0;
        for bit in 0..8 {
            deadline = deadline.wrapping_add(BIT_TICKS);
            self.wait_until(deadline);
            byte |= u8::from(self.rx.is_high()) << bit;
        }
        self.wait_until(deadline.wrapping_add(BIT_TICKS));
        self.rx.is_high().then_some(byte)
    }
}

#[derive(Debug)]
pub enum RxError {
    Framing,
}

impl ImmutBlockingRxWithTimeout for SoftUart {
    type Error = RxError;
    // The timeout is a start-bit wait measured in Timer1
    // ticks.
    type Timeout = u16;

    fn getc_wait(
        &self,
        timeout: &u16,
    ) -> Result<Option<u8>, RxError> {
        let start = self.now();
        while self.rx.is_high() {
            if self.now().wrapping_sub(start) >= *timeout {
                return Ok(None);
            }
        }
        self.read_started()
            .map(Some)
            .ok_or(RxError::Framing)
    }
}

impl MutBlockingTx for SoftUart {
    type Error = !;

    fn putc(&mut self, byte: u8) -> Result<(), !> {
        let mut deadline =
            self.now().wrapping_add(BIT_TICKS);
        self.tx.set_low();
        for bit in 0..8 {
            self.wait_until(deadline);
            if byte & (1 << bit) != 0 {
                self.tx.set_high();
            } else {
                self.tx.set_low();
            }
            deadline = deadline.wrapping_add(BIT_TICKS);
        }
        self.wait_until(deadline);
        self.tx.set_high();
        self.wait_until(deadline.wrapping_add(BIT_TICKS));
        Ok(())
    }
}
