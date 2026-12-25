#!/usr/bin/env bash
# Builds a real .app for the iOS Simulator; AXP_ACTION=smoke also installs it and
# drives the real widgets. Needs full Xcode. `axp` sets these; the defaults build
# a vendored example.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd -P)"
vendor="$root/vendor/attoxp"
app="${AXP_APP_NAME:-counter}"
guest="${AXP_GUEST_LL:-$vendor/atto-xp-examples/guest/$app.ll}"
smoke_c="${AXP_SMOKE_C:-$vendor/atto-xp-examples/apps/$app/smoke.c}"
action="${AXP_ACTION:-build}"
# Strict consumer mode refuses implicit vendored IR and verifies exact bytes.
bash "$root/scripts/verify-pinned-guest.sh"
out="${AXP_OUT:-$root/.build/ios-sim/$app}"
mkdir -p "$out"

sdk="$(xcrun --sdk iphonesimulator --show-sdk-path)"
target="$(uname -m)-apple-ios16.0-simulator"
clang_cmd=(xcrun --sdk iphonesimulator clang -target "$target" -isysroot "$sdk" -O2 -g)
inc=("-I$vendor/atto-xp-abi/include" "-I$vendor/atto-xp-runtime/include")
objects=()
for source in \
  "$vendor/atto-xp-abi/native/attoxp_wire.c" \
  "$vendor/atto-xp-abi/native/attoxp_guest_glue.c" \
  "$vendor/atto-xp-runtime/native/attoxp_app.c" \
  "$vendor/atto-xp-runtime/native/attoxp_handle_table.c" \
  "$vendor/atto-xp-runtime/native/attoxp_smoke.c" \
  "$smoke_c"; do
  object="$out/$(basename "$source").o"
  "${clang_cmd[@]}" -std=c11 -Wall -Wextra -Werror "${inc[@]}" -c "$source" -o "$object"
  objects+=("$object")
done
"${clang_cmd[@]}" -Wno-override-module -x ir "$guest" -c -o "$out/guest.o"
objects+=("$out/guest.o")

bundle="$out/$app.app"
mkdir -p "$bundle"
xcrun --sdk iphonesimulator swiftc -parse-as-library -O -swift-version 5 \
  -target "$target" -sdk "$sdk" -import-objc-header "$root/native/AttoXPBridge.h" \
  -Xcc "-I$vendor/atto-xp-abi/include" -Xcc "-I$vendor/atto-xp-runtime/include" \
  "$root/native/AXPDrainFence.swift" "$root/native/AttoXPUIKit.swift" \
  "${objects[@]}" -o "$bundle/$app"
sed "s/__APP__/$app/g" "$root/app/Info.plist" > "$bundle/Info.plist"
codesign --force --sign - "$bundle"
# Recheck the exact compiler guest bytes after the platform build.
bash "$root/scripts/verify-pinned-guest.sh"
echo "built $bundle"

if [ "$action" = build ]; then exit 0; fi
device="${AXP_SIM_UDID:-$(xcrun simctl list devices available | grep -m1 -E 'iPhone' | grep -oE '[0-9A-F-]{36}')}"
xcrun simctl boot "$device" 2>/dev/null || true
xcrun simctl bootstatus "$device" -b >/dev/null
xcrun simctl install "$device" "$bundle"
case "$action" in
  run) xcrun simctl launch "$device" "org.attoxp.$app" ;;
  smoke)
    log="$out/smoke.log"
    SIMCTL_CHILD_AXP_SMOKE=1 xcrun simctl launch --terminate-running-process --console-pty "$device" "org.attoxp.$app" > "$log" 2>&1 &
    launch=$!
    # A first launch on a cold simulator can take minutes. Giving up early would capture
    # the home screen, and could fail a healthy run once the result arrived too late.
    seen=""
    for _ in $(seq 1 1500); do
      if grep -q 'AXP_SMOKE' "$log"; then seen=1; break; fi
      sleep 0.2
    done
    if [ -z "$seen" ]; then
      echo "no smoke result after 5 minutes" >&2
      cat "$log" >&2
      kill "$launch" 2>/dev/null || true
      exit 1
    fi
    sleep 2
    xcrun simctl io "$device" screenshot "$out/smoke.png" >/dev/null 2>&1 || true
    kill "$launch" 2>/dev/null || true
    cat "$log"
    grep -q 'AXP_SMOKE PASS' "$log"
    ;;
  *) echo "unknown AXP_ACTION: $action" >&2; exit 64 ;;
esac
