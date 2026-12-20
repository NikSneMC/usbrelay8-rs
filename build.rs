use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=VUSB_DIR");
    println!("cargo::rerun-if-env-changed=CARGO_TARGET_AVR_NONE_LINKER");
    let source = PathBuf::from(
        env::var_os("VUSB_DIR")
            .expect("Set VUSB_DIR or use nix develop"),
    );
    let out =
        PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let compiler = env::var_os("RUSTC_LINKER")
        .unwrap_or_else(|| "avr-gcc".into());
    fs::write(out.join("usbconfig.h"), USB_CONFIG)
        .expect("write V-USB configuration");
    for name in [
        "usbdrv.c",
        "usbdrvasm.S",
        "usbdrv.h",
        "oddebug.h",
        "usbportability.h",
        "asmcommon.inc",
        "usbdrvasm12.inc",
    ] {
        println!(
            "cargo::rerun-if-changed={}",
            source.join(name).display()
        );
    }
    for name in ["usbdrv.c", "usbdrvasm.S"] {
        let input = if name == "usbdrvasm.S" {
            patch_usb_assembly(&source, &out)
        } else {
            source.join(name)
        };
        let object = out.join(format!("{name}.o"));
        let status = Command::new(&compiler)
            .args([
                "-mmcu=atmega8a",
                "-DF_CPU=12000000UL",
                "-Os",
                "-ffunction-sections",
                "-fdata-sections",
            ])
            .arg("-I")
            .arg(&out)
            .arg("-I")
            .arg(&source)
            .arg("-c")
            .arg(input)
            .arg("-o")
            .arg(&object)
            .status()
            .expect("run avr-gcc to build V-USB");
        assert!(
            status.success(),
            "AVR GCC failed to compile {name}"
        );
        println!(
            "cargo::rustc-link-arg={}",
            object.display()
        );
    }
    println!("cargo::rustc-link-arg=-latmega8a");
    println!("cargo::rustc-link-arg=-lc");
}

fn replace_once(
    source: String,
    old: &str,
    new: &str,
) -> String {
    assert_eq!(
        source.matches(old).count(),
        1,
        "V-USB patch site changed: {old:?}"
    );
    source.replacen(old, new, 1)
}

fn patch_usb_assembly(
    source: &std::path::Path,
    out: &std::path::Path,
) -> PathBuf {
    let out = out.join("vusb-isr");
    fs::create_dir_all(&out)
        .expect("create V-USB ISR directory");
    for name in ["usbdrvasm.S", "usbdrvasm12.inc"] {
        let bytes = fs::read(source.join(name))
            .expect("read V-USB assembly source");
        fs::write(out.join(name), bytes)
            .expect("write V-USB assembly source");
    }
    let source =
        fs::read_to_string(source.join("asmcommon.inc"))
            .expect("read V-USB ISR source");
    let source = replace_once(
        source,
        "rjmp    ignorePacket        ;[23]",
        "rjmp    relayCheckAck        ;[23]",
    );
    let source = replace_once(
        source,
        "brne    ignorePacket        ;[32]",
        "brne    relayCheckAck        ;[32]",
    );
    let source = replace_once(
        source,
        "sts     usbTxLen, x1        ;[41]",
        "sts     relay_usb_ep0_inflight, x1 ;[41]",
    );
    let source = replace_once(
        source,
        "\nhandleData:\n",
        r#"
relayCheckAck:
    cpi     token, USBPID_ACK
    brne    ignorePacket
    cpi     cnt, 1
    brne    ignorePacket
    lds     x2, relay_usb_ep0_inflight
    tst     x2
    breq    ignorePacket
    sts     usbTxLen, x2
    clr     x2
    sts     relay_usb_ep0_inflight, x2
    rjmp    ignorePacket

handleData:
"#,
    );
    fs::write(out.join("asmcommon.inc"), source)
        .expect("write V-USB ISR source");
    out.join("usbdrvasm.S")
}

const USB_CONFIG: &str = r#"
#ifndef RELAY_USB_CONFIG_H
#define RELAY_USB_CONFIG_H

#define USB_CFG_IOPORTNAME B
#define USB_CFG_DMINUS_BIT 0
#define USB_CFG_DPLUS_BIT 1
#define USB_CFG_CLOCK_KHZ 12000
/* INT0 sees D+; use V-USB’s default rising-edge trigger. */
#define USB_CFG_CHECK_CRC 0
#define USB_CFG_HAVE_INTRIN_ENDPOINT 1
#define USB_CFG_INTR_POLL_INTERVAL 100
#define USB_CFG_IS_SELF_POWERED 0
#define USB_CFG_MAX_BUS_POWER 20
#define USB_CFG_IMPLEMENT_FN_WRITE 1
#ifndef __ASSEMBLER__
void relay_usb_rx_hook(void);
void relay_usb_reset_hook(unsigned char reset);
#endif
#define USB_RX_USER_HOOK(data, len) relay_usb_rx_hook();
#define USB_RESET_HOOK(reset) relay_usb_reset_hook(reset)
#define USB_CFG_VENDOR_ID 0xc0, 0x16
#define USB_CFG_DEVICE_ID 0xdf, 0x05
#define USB_CFG_DEVICE_VERSION 0x00, 0x01
#define USB_CFG_VENDOR_NAME 'w','w','w','.','d','c','t','t','e','c','h','.','c','o','m'
#define USB_CFG_VENDOR_NAME_LEN 15
#define USB_CFG_DEVICE_NAME 'U','S','B','R','e','l','a','y','8'
#define USB_CFG_DEVICE_NAME_LEN 9
#define USB_CFG_DEVICE_CLASS 0
#define USB_CFG_DEVICE_SUBCLASS 0
#define USB_CFG_INTERFACE_CLASS 3
#define USB_CFG_HID_REPORT_DESCRIPTOR_LENGTH 22
#define USB_CFG_DESCR_PROPS_CONFIGURATION 34

#endif
"#;
