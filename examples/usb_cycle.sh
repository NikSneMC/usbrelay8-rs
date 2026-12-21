#!/usr/bin/env bash
set -euo pipefail

set_state() {
    usbrelay "UNSET_${1}=$2"
    printf '\n'
}

cycle() {
    local relay on
    while true; do
        for ((relay = 1; relay <= 8; relay++)); do
            set_state "$relay" 1
            sleep 1
            set_state "$relay" 0
        done

        for on in 1 0; do
            for ((relay = 1; relay <= 8; relay++)); do
                set_state "$relay" "$on"
                sleep 1
            done
        done
    done
}

main() {
    trap 'trap "" INT; set_state 8 0; exit' INT
    cycle
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    main
fi
