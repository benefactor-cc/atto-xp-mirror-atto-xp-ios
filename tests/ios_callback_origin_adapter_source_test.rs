//! Source-wiring regressions for the *production* iOS UIKit drain origin.
//! Rust port of `tests/ios_callback_origin_adapter_source_test.py`.
//! Host-only source-policy checks. These cannot prove concurrency safety,
//! compiled UIKit behavior, or native C callback quiescence.
use std::fs;
use std::process::ExitCode;

fn replace_first(s: &str, from: &str, to: &str) -> String {
    match s.find(from) {
        Some(i) => format!("{}{}{}", &s[..i], to, &s[i + from.len()..]),
        None => s.to_string(),
    }
}
fn require(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}
fn ordered(source: &str, tokens: &[&str]) -> bool {
    let mut offset = 0;
    for token in tokens {
        match source[offset..].find(token) {
            Some(i) => offset += i + token.len(),
            None => return false,
        }
    }
    true
}
fn between(source: &str, start: &str, end: &str) -> Result<String, String> {
    let s = source.split(start).nth(1).ok_or_else(|| format!("missing {start}"))?;
    Ok(s.split(end).next().unwrap_or(s).to_string())
}
fn check_contract(adapter: &str, fence: &str) -> Result<(), String> {
    require(ordered(adapter, &[
        "let callbackOrigin = AXPDrainFence.shared.reserveOrigin()",
        "adapter.ctx = callbackOrigin.flatMap",
        "adapter.post_drain = { originCtx, target in",
        "var status = callbackOrigin == nil ?",
        "AXPDrainFence.shared.bind(address:",
        "status = axp_app_start(created)",
    ]), "reserve a callback identity before adapter registration and guest start")?;
    require(adapter.contains("UnsafeMutableRawPointer(bitPattern: $0)"),
        "carry non-dereferenced callback identity in C adapter.ctx")?;
    let callback = between(adapter, "adapter.post_drain = { originCtx, target in", "adapter.create_node = createNode")?;
    require(callback.contains("guard let originCtx, let target"),
        "callback must require both original C context and app pointer")?;
    require(ordered(&callback, &[
        "let ticket = AXPDrainFence.shared.ticket(",
        "address: UInt(bitPattern: target)",
        "origin: UInt(bitPattern: originCtx)",
    ]), "callback must use scoped ticket minting, not pointer-only admission")?;
    require(!callback.contains("ticket(address: UInt(bitPattern: target))"),
        "pointer-only ticket minting was restored")?;
    require(ordered(adapter, &[
        "status = axp_app_start(created)", "if status != AXP_UI_OK",
        "app = nil", "AXPDrainFence.shared.revoke(address:",
        "axp_app_close(created)", "axp_app_destroy(created)",
    ]), "failed-start cleanup must revoke before native close/destroy")?;
    let terminal = adapter.split("func applicationWillTerminate(").nth(1)
        .ok_or("missing applicationWillTerminate")?;
    require(ordered(terminal, &[
        "app = nil", "AXPDrainFence.shared.revoke(address:",
        "axp_app_close(current)", "axp_app_destroy(current)",
    ]), "terminal cleanup must revoke before native close/destroy")?;
    require(ordered(fence, &[
        "func ticket(address: UInt, origin: UInt)",
        "activeAddress == address", "UInt64(origin) == activeOrigin",
    ]), "ticket must atomically authenticate C callback origin")?;
    let revoke = fence.split("func revoke(address: UInt)").nth(1)
        .ok_or("missing revoke")?;
    require(revoke.contains("activeOrigin = 0"), "revoke must retire callback origin")?;
    require(ordered(fence, &[
        "func reserveOrigin()", "Thread.isMainThread",
        "nextOrigin < UInt64(UInt.max)", "nextOrigin += 1",
    ]), "callback origins must be UI-thread allocated and nonwrapping")?;
    Ok(())
}
fn main() -> ExitCode {
    let adapter = fs::read_to_string("native/AttoXPUIKit.swift").unwrap_or_else(|e| {
        eprintln!("cannot read native/AttoXPUIKit.swift: {e}"); std::process::exit(1) });
    let fence = fs::read_to_string("native/AXPDrainFence.swift").unwrap_or_else(|e| {
        eprintln!("cannot read native/AXPDrainFence.swift: {e}"); std::process::exit(1) });
    if let Err(e) = check_contract(&adapter, &fence) {
        eprintln!("production source contract failed: {e}"); return ExitCode::from(1);
    }
    let mutations: Vec<(&str, String, String)> = vec![
        ("missing-origin-context",
         replace_first(&adapter, "adapter.ctx = callbackOrigin.flatMap", "_ = callbackOrigin.flatMap").into(), fence.clone()),
        ("pointer-instead-of-origin",
         replace_first(&adapter, "origin: UInt(bitPattern: originCtx)", "origin: UInt(bitPattern: target)").into(), fence.clone()),
        ("missing-origin-reservation",
         replace_first(&adapter, "reserveOrigin()", "ticket(address: 0)").into(), fence.clone()),
        ("revoke-after-native-destroy",
         replace_first(&adapter, "AXPDrainFence.shared.revoke(address: UInt(bitPattern: current))",
                         "AXPDrainFence.shared.ticket(address: UInt(bitPattern: current))").into(), fence.clone()),
        ("missing-fence-origin-equality", adapter.clone(),
         replace_first(&fence, "UInt64(origin) == activeOrigin", "true")),
    ];
    for (name, a, f) in &mutations {
        if (a.as_str(), f.as_str()) == (adapter.as_str(), fence.as_str()) {
            eprintln!("mutation {name} failed to change the source"); return ExitCode::from(1);
        }
        if check_contract(a, f).is_ok() {
            eprintln!("mutation {name} was not caught"); return ExitCode::from(1);
        }
        println!("AXP_IOS_ORIGIN_WIRING_MUTANT_CAUGHT name={name}");
    }
    println!("AXP_IOS_ORIGIN_PRODUCTION_WIRING_SOURCE_PASS");
    ExitCode::SUCCESS
}
