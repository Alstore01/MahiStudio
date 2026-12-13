#!/usr/bin/env bash
# Use the same publisher key for every stable channel. Never copy it to the site.
set -euo pipefail
[[ $# == 1 && -f "$1.json" ]]
key=${MAHISTUDIO_SIGNING_KEY:-"$HOME/.config/mahistudio-release/release.pem"}
here=$(dirname "$(realpath "$0")")
public=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
[[ "$public" == "$(cat "$here/linux/release.pub")" ]] || { echo 'Public key mismatch'; exit 1; }
openssl pkeyutl -sign -rawin -inkey "$key" -in "${1}.json" -out "${1}.sig"
openssl pkeyutl -verify -rawin -pubin -inkey <(openssl pkey -in "$key" -pubout) -in "${1}.json" -sigfile "${1}.sig"
