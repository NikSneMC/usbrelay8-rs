use core::{ptr, slice};

const HID_REPORT_LEN: usize = 8;

pub enum HidRequest<'a> {
    Read(&'a mut [u8; HID_REPORT_LEN]),
    Write(&'a [u8]),
}

pub enum HidResponse {
    Ready,
    Deferred,
    Stall,
}

pub struct Hid(());

const PID_SETUP: u8 = 0x2D;
const NO_MSG: u8 = 0xFF;
const WRITE_STALL: u8 = 0xFF;
const PID_STALL: u8 = 0x1E;
const PID_DATA1: u8 = 0x4B;

unsafe extern "C" {
    fn usbInit();
    fn usbPoll();
    static mut usbMsgPtr: *mut u8;
    static mut usbRxToken: u8;
    static mut usbTxLen: u8;
    static mut usbTxBuf: [u8; 11];
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".progmem.data")]
static usbDescriptorConfiguration: [u8; 34] = [
    9, 2, 34, 0, 1, 1, 0, 0x80, 10, 9, 4, 0, 0, 1, 3, 0, 0,
    0, 9, 0x21, 1, 1, 0, 1, 0x22, 22, 0, 7, 5, 0x81, 3, 8,
    0, 100,
];

#[unsafe(no_mangle)]
#[unsafe(link_section = ".progmem.data")]
static usbDescriptorHidReport: [u8; 22] = [
    0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x15, 0x00,
    0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x08, 0x09, 0x00,
    0xB2, 0x02, 0x01, 0xC0,
];

static mut CONTEXT: *mut () = ptr::null_mut();
static mut REPLY: [u8; HID_REPORT_LEN] =
    [0; HID_REPORT_LEN];
static mut PENDING_LENGTH: u8 = 0;
static mut DEFERRED_WRITE: bool = false;
#[unsafe(no_mangle)]
static mut relay_usb_ep0_inflight: u8 = 0;

type Handler<'a> =
    dyn FnMut(HidRequest<'_>) -> HidResponse + 'a;

struct PollContext<'a>(&'a mut Handler<'a>);

impl Hid {
    pub(super) fn init() -> Self {
        // SAFETY: board::init takes the peripherals before
        // initializing USB.
        unsafe { usbInit() };
        Self(())
    }

    pub fn poll(
        &mut self,
        mut handler: impl FnMut(HidRequest<'_>) -> HidResponse,
    ) {
        let mut context = PollContext(&mut handler);
        // SAFETY: this task is the sole poller. The
        // callbacks borrow the context only during usbPoll.
        // The re-entry guard prevents a nested poll.
        unsafe {
            if !CONTEXT.is_null() {
                return;
            }
            CONTEXT = ptr::from_mut(&mut context).cast();
            usbPoll();
            CONTEXT = ptr::null_mut();
        }
    }

    pub fn complete_write(&mut self, accepted: bool) {
        // SAFETY: only the HID task accesses this state.
        // Deferred writes leave EP0 NAKing until
        // publication. The ISR reads the buffer only after
        // the TX length is published; a pending new SETUP
        // also blocks IN.
        unsafe {
            if !DEFERRED_WRITE {
                return;
            }
            DEFERRED_WRITE = false;
            let len = if accepted {
                let buffer =
                    (&raw mut usbTxBuf).cast::<u8>();
                buffer.write_volatile(PID_DATA1);
                buffer.add(1).write_volatile(0);
                buffer.add(2).write_volatile(0);
                4
            } else {
                PID_STALL
            };
            (&raw mut usbTxLen).write_volatile(len);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn relay_usb_rx_hook() {
    // SAFETY: V-USB invokes this hook from usbPoll after
    // receiving a packet.
    unsafe {
        if usbRxToken == PID_SETUP {
            PENDING_LENGTH = 0;
            DEFERRED_WRITE = false;
            (&raw mut relay_usb_ep0_inflight)
                .write_volatile(0);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn relay_usb_reset_hook(reset: u8) {
    if reset != 0 {
        // SAFETY: this hook runs inside usbPoll, not in the
        // ISR.
        unsafe {
            PENDING_LENGTH = 0;
            DEFERRED_WRITE = false;
            (&raw mut relay_usb_ep0_inflight)
                .write_volatile(0);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn usbFunctionSetup(
    data: *const [u8; 8],
) -> u8 {
    // SAFETY: V-USB supplies exactly eight setup bytes and
    // calls only from usbPoll.
    unsafe {
        PENDING_LENGTH = 0;
        let [
            kind,
            request,
            _,
            _,
            index_lo,
            index_hi,
            len_lo,
            len_hi,
        ] = *data;
        if index_lo != 0 || index_hi != 0 {
            return 0;
        }
        match (kind, request) {
            (0xA1, 1) => {
                let context =
                    &mut *CONTEXT.cast::<PollContext<'_>>();
                let reply = &raw mut REPLY;
                (context.0)(HidRequest::Read(&mut *reply));
                usbMsgPtr = reply.cast();
                HID_REPORT_LEN as u8
            },
            (0x21, 9)
                if len_hi == 0
                    && len_lo != 0
                    && len_lo <= HID_REPORT_LEN as u8 =>
            {
                PENDING_LENGTH = len_lo;
                NO_MSG
            },
            _ => 0,
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn usbFunctionWrite(
    data: *const u8,
    len: u8,
) -> u8 {
    // SAFETY: V-USB supplies len readable bytes and calls
    // only from usbPoll.
    unsafe {
        let pending = PENDING_LENGTH;
        PENDING_LENGTH = 0;
        if pending == 0 {
            return 0;
        }
        if pending != len {
            return WRITE_STALL;
        }
        let context =
            &mut *CONTEXT.cast::<PollContext<'_>>();
        let report =
            slice::from_raw_parts(data, len as usize);
        match (context.0)(HidRequest::Write(report)) {
            HidResponse::Ready => 1,
            HidResponse::Deferred => {
                DEFERRED_WRITE = true;
                0
            },
            HidResponse::Stall => WRITE_STALL,
        }
    }
}
