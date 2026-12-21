#!/usr/bin/env bash
set -euo pipefail

fail() { printf '%s\n' "$*" >&2; exit 1; }

set_state() {
    local port=$1 relay=$2 on=$3 opcode reply marker result mask checksum extra channel
    opcode=$((on ? 0xFF : 0xFD))

    reply=$(
        printf '%b' "$(printf '\\%03o' 0xA5 "$opcode" "$relay" "$((0xA5 ^ opcode ^ relay))")" |
            socat -t0.25 -T0.25 - "OPEN:$port,b2400,rawer,cs8,parenb=0,cstopb=0,clocal,crtscts=0,ixon=0,ixoff=0,readbytes=4" |
            od -An -v -tu1
    ) || fail "UART exchange failed on $port"
    read -r marker result mask checksum extra <<< "$reply"

    [[ -n $checksum && -z $extra ]] || fail "Expected four reply bytes: $reply"

    ((marker == 0x5A && checksum == (marker ^ result ^ mask))) || fail "Invalid UART reply: $reply"

    ((result == 0)) || fail "Relay board rejected command: $result"

    (((mask >> (relay - 1) & 1) == on)) || fail "Relay $relay did not report state $on (mask $mask)"

    for ((channel = 1; channel <= 8; channel++)); do
        printf 'RELAY_%d=%d\n' "$channel" "$((mask >> (channel - 1) & 1))"
    done
    printf '\n'
}

cycle() {
    local port=$1 relay on
    while true; do
        for ((relay = 1; relay <= 8; relay++)); do
            set_state "$port" "$relay" 1
            sleep 1
            set_state "$port" "$relay" 0
        done

        for on in 1 0; do
            for ((relay = 1; relay <= 8; relay++)); do
                set_state "$port" "$relay" "$on"
                sleep 1
            done
        done
    done
}

main() {
    local port=${1:-/dev/ttyUSB1}
    (($# <= 1)) && [[ -c $port && $port != *,* ]] || fail "Expected a serial device: $0 [SERIAL_DEVICE]"
    trap 'trap "" INT; set_state "$port" 8 0; exit' INT
    cycle "$port"
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    main "$@"
fi
