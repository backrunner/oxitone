#!/bin/bash
# Temporary signing material for the isolated macOS Actions runner.
set -euo pipefail
: "${P12_BASE64:?}" "${P12_PASSWORD:?}" "${SIGNING_IDENTITY:?}" "${OXP_TEAM_ID:?}"
: "${API_KEY_BASE64:?}" "${API_KEY_ID:?}" "${API_ISSUER:?}"
umask 077
keychain="$RUNNER_TEMP/oxp-signing.keychain-db"
password="$(uuidgen)"
cert="$RUNNER_TEMP/oxp.p12"
key="$RUNNER_TEMP/oxp-notary.p8"
trap 'rm -f "$cert"' EXIT
printf '%s' "$P12_BASE64" | base64 --decode > "$cert"
printf '%s' "$API_KEY_BASE64" | base64 --decode > "$key"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 10800 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$cert" -k "$keychain" -P "$P12_PASSWORD" -f pkcs12 -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" > /dev/null
security list-keychains -d user -s "$keychain" "$HOME/Library/Keychains/login.keychain-db"
{
  echo "OXITONE_CODESIGN_IDENTITY=$SIGNING_IDENTITY"
  echo "OXITONE_SIGNING_KEYCHAIN=$keychain"
  echo "OXITONE_NOTARY_KEY_PATH=$key"
  echo "OXITONE_NOTARY_KEY_ID=$API_KEY_ID"
  echo "OXITONE_NOTARY_ISSUER_ID=$API_ISSUER"
} >> "$GITHUB_ENV"
