export CARGO_TARGET_DIR := env("CARGO_TARGET_DIR", "target")
export AVRDUDE := env("AVRDUDE", "avrdude")
export ISP_PORT := env("ISP_PORT", "/dev/ttyUSB0")
export ISP_BACKUPS := env("ISP_BACKUPS", "backups")

build: (_build "--locked")

_build lock:
    #!/bin/sh
    set -eu
    set -- --target-dir "$CARGO_TARGET_DIR" --release
    if [ -n {{ quote(lock) }} ]; then set -- {{ quote(lock) }} "$@"; fi
    cargo build "$@"
    dir=$(mktemp -d "$CARGO_TARGET_DIR/.firmware.XXXXXX")
    trap 'rm -rf "$dir"' EXIT
    cp "$CARGO_TARGET_DIR/avr-none/release/usbrelay8-rust.elf" "$dir/rust.elf"
    mv "$dir/rust.elf" "$dir/rust.bin" "$dir/rust.hex" "$CARGO_TARGET_DIR/"

resolve: (_build "")

flash: build
    just _flash

_flash:
    #!/bin/sh
    set -eu
    mkdir -p "$ISP_BACKUPS"
    backup=$(mktemp -d "$ISP_BACKUPS/pre-flash.XXXXXX")
    printf 'Saving flash and EEPROM to %s\n' "$backup"
    set -- -c stk500v1 -P "$ISP_PORT" -b 19200 -p m8
    "$AVRDUDE" "$@" -U "flash:r:$backup/flash.hex:i" -U "eeprom:r:$backup/eeprom.hex:i"
    if ! test -s "$backup/flash.hex" || ! test -s "$backup/eeprom.hex"; then
        printf '%s\n' 'Backup is incomplete; refusing to write' >&2
        exit 1
    fi
    "$AVRDUDE" "$@" -U "flash:w:$CARGO_TARGET_DIR/rust.hex:i" -U "eeprom:w:$backup/eeprom.hex:i"

alias flush := flash

clean:
    cargo clean --target-dir "$CARGO_TARGET_DIR"
