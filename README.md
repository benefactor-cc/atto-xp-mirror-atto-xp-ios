# AttoXP iOS

Swift/UIKit native adapter for compiled AttoLang guest code.

**Status:** `native/AttoXPUIKit.swift` runs any `.atto` guest on real UIKit widgets in the iOS Simulator, built with `scripts/build-sim.sh`. Device signing is not implemented. `AttoXPCounterViewController` is the older hand-written counter slice.


## Scope

## Strict compiler-generated IR input

Normal development builds may use checked-in vendored LLVM IR. For a release
or compiler-backed integration run, supply **all** of:

```sh
AXP_REQUIRE_PINNED_GUEST=1 \
AXP_GUEST_LL=/absolute/path/to/counter.ll \
AXP_GUEST_LL_SHA256=<64-lowercase-hex-SHA256> \
AXP_APP_NAME=counter AXP_ACTION=smoke bash scripts/build-sim.sh
```

The platform script checks the IR bytes before and after building and will
not silently fall back to `vendor/attoxp/atto-xp-examples/guest/*.ll` in
strict mode. `bash tests/pinned_guest_ir.test.sh` exercises missing, stale,
symlink, and malformed digest denials without Xcode. A verified IR digest is
**not** proof of who compiled it: pair it with pinned compiler source,
signed builder provenance, and executed simulator receipts.


UIKit main-thread dispatch, opaque native handle mapping, scene lifecycle, OS entitlements and permissions, signed-bundle release restrictions.

## First AttoLang source

`src/ios_admission.atto` — Pure policy reference for UI-thread and capability prerequisites.

## First acceptance milestone

Implement a real Swift/UIkit adapter, run iOS Simulator and physical-device negatives, check signing and independent provenance.

## Project conventions

- Language: **AttoLang**, source extension `.atto`. Legacy `.ores` and older repository naming remain compatibility concerns outside this seed.
- Status per target, and what is not done: [STATUS.md](https://github.com/atto-xp/atto-xp-docs/blob/main/docs/STATUS.md). `.atto` files under `src/` are still pure policy references unless stated otherwise.
- Every native mutation must execute on the platform UI thread, after fresh lifecycle/ownership and relevant permission checks. Messages carry serializable values only, never native views or functions.
- Evidence classes are separate: source/host reference, ABI link, compiler-produced guest, simulator/emulator, and physical device. Zero-step CI is `NOT_EXECUTED`.

## Tracking and dependencies

See [M0 security and evidence gates](https://github.com/ores-truffle-oreslang/oreslang-platform-conformance/issues/329) and its [draft conformance contract](https://github.com/ores-truffle-oreslang/oreslang-platform-conformance/pull/330). Native and compiler work depends on existing AttoLang LLVM, Java/GraalVM, Wasm, .NET and Forge repositories; this repository does not fork a compiler. Cross-organization copying of private code is not authorized merely by linking these resources.

## Executable native view slice

`native/AttoXPCounterViewController.swift` is an actual UIKit
`UIViewController` with increment/decrement/reset buttons, a bound counter
between -1,000,000 and 1,000,000, Dynamic Type text and accessible labels.
Its UIKit dylib is compiled and linked for iOS Simulator arm64 by CI.
The distinct `AttoXPSceneGate` is not yet wired to this controller: an AttoLang
actor must not mutate the UIKit view directly. Simulator *execution* and an
actual compiled `.atto` guest remain separate follow-up tests.
