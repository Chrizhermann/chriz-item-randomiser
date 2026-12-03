//! EE Fixpack's consolidated Bernard store stock (`AR0406.BCS` -> `bernard2.sto`,
//! the reference's `bernard_store.py`).
//!
//! Without EE Fixpack, Bernard's post-Hendak weapons and scrolls sit in
//! `BERNARD2.STO` and move as ordinary shop sources. EE Fixpack's "consolidate
//! bernard's store" copies `BERNARD.STO` over `BERNARD2.STO`, lets Bernard open
//! `BERNARD2` from Day 1, and moves the post-Hendak additions into one block in
//! `AR0406.BCS` (`AddStoreItem("bernard2", ..., 1, 1)` once Lehtinan dies or
//! turns friendly).

use crate::error::{Error, ErrorKind, Result};
use crate::json::{Dict, Value};
use crate::py::{find_bytes, upper};
use crate::quest_rewards::{global_action, global_guard, line};
use crate::script_text::{block_actions, block_parts, block_triggers, naming, response_spans, script_blocks, Action, Script};
use std::collections::HashMap;

pub const ADAPTER_ID: &str = "bernard-store-v1";
pub const QUEST: &str = "ar0406";
pub const RESOURCE: &str = "bcs:ar0406";
pub const STORE_RESOURCE: &str = "sto:bernard2";
pub const OPEN_GLOBAL: &str = "FLPR_BERNARD";
pub const DISPATCH_GLOBAL: &str = "FLPR_DBER";

pub struct RowSpec {
    pub id: &'static str,
    pub suffix: &'static str,
    pub item: &'static str,
    pub source_ref: &'static str,
    pub family: &'static str,
    pub tier: &'static str,
    pub token: &'static str,
    pub ident: &'static str,
}

pub const ROWS: [RowSpec; 11] = [
    RowSpec { id: "bg2:base:item:39", suffix: "B39", item: "blun19", source_ref: "lists/items/base/bg2.2da:39", family: "base", tier: "2", token: "13", ident: "x" },
    RowSpec { id: "bg2:base:item:52", suffix: "B52", item: "sw1h40", source_ref: "lists/items/base/bg2.2da:52", family: "base", tier: "3", token: "06", ident: "x" },
    RowSpec { id: "bg2:base:item:78", suffix: "B78", item: "slng07", source_ref: "lists/items/base/bg2.2da:78", family: "base", tier: "4", token: "11", ident: "x" },
    RowSpec { id: "bg2:base:item:103", suffix: "B103", item: "ax1h12", source_ref: "lists/items/base/bg2.2da:103", family: "base", tier: "5", token: "15", ident: "x" },
    RowSpec { id: "bg2:base:item:116", suffix: "B116", item: "ax1h10", source_ref: "lists/items/base/bg2.2da:116", family: "base", tier: "6", token: "11", ident: "x" },
    RowSpec { id: "bg2:mode2:item:13", suffix: "M13", item: "blun16", source_ref: "lists/items/mode2/bg2.2da:13", family: "mode2", tier: "2", token: "w02", ident: "x" },
    RowSpec { id: "bg2:mode2:item:195", suffix: "M195", item: "scrl7s", source_ref: "lists/items/mode2/bg2.2da:195", family: "mode2", tier: "s6", token: "w17", ident: "sw26" },
    RowSpec { id: "bg2:mode2:item:239", suffix: "M239", item: "scrl8l", source_ref: "lists/items/mode2/bg2.2da:239", family: "mode2", tier: "s7", token: "w12", ident: "sw16" },
    RowSpec { id: "bg2:mode2:item:243", suffix: "M243", item: "scrl8i", source_ref: "lists/items/mode2/bg2.2da:243", family: "mode2", tier: "s7", token: "w16", ident: "x" },
    RowSpec { id: "bg2:mode2:item:248", suffix: "M248", item: "scrl8d", source_ref: "lists/items/mode2/bg2.2da:248", family: "mode2", tier: "s7", token: "w21", ident: "sw1b" },
    RowSpec { id: "bg2:mode2:item:256", suffix: "M256", item: "scrl9e", source_ref: "lists/items/mode2/bg2.2da:256", family: "mode2", tier: "s8", token: "w05", ident: "x" },
];

pub const TARGET_IDS: [&str; 5] = [
    "bg2:mode2:target:5",
    "bg2:mode2:target:12",
    "bg2:mode2:target:191",
    "bg2:mode2:target:244",
    "bg2:mode2:target:249",
];

const EMPTY_OBJECT: &[u8] = b"0 0 0 0 0 0 0 0 0 0 0 0 \"\"";
const ROUTE_PREFIX: &str = "The Bernard store route in AR0406.BCS cannot be used: ";
const MODIFIED_ERROR: &str = "AR0406.BCS carries a modified Chriz Item Randomiser Bernard patch";

fn ascii_lossy_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| if b < 0x80 { char::from(b.to_ascii_lowercase()) } else { '\u{FFFD}' }).collect()
}

pub fn row_by_id(id: &str) -> Option<&'static RowSpec> {
    ROWS.iter().find(|spec| spec.id == id)
}

pub fn row_by_item(item: &str) -> Option<&'static RowSpec> {
    ROWS.iter().find(|spec| spec.item == item)
}

/// Whether `row` is one of the 11 Bernard store source rows EE Fixpack moves to `AR0406.BCS`.
pub fn is_bernard_source_row(row: &Value) -> bool {
    let Some(dict) = row.as_dict() else {
        return false;
    };
    let Some(id) = dict.get("id").and_then(Value::as_str) else {
        return false;
    };
    let Some(spec) = row_by_id(id) else {
        return false;
    };
    let eq_str = |key: &str, expected: &str| dict.get(key).and_then(Value::as_str) == Some(expected);
    eq_str("campaign", "bg2")
        && eq_str("source", "bernard2.sto")
        && eq_str("source_ref", spec.source_ref)
        && eq_str("family", spec.family)
        && eq_str("tier", spec.tier)
        && eq_str("token", spec.token)
        && eq_str("ident", spec.ident)
        && (!dict.contains_key("resref") || eq_str("resref", spec.item))
}

/// Exact Bernard store script binding for `source_id`.
pub fn source_spec(source_id: &str) -> Result<Dict> {
    let row_id = source_id.strip_prefix("original-source:").unwrap_or("");
    let Some(spec) = row_by_id(row_id) else {
        return Err(Error::profile(format!("Unsupported Bernard store source: {source_id}")));
    };
    Ok(crate::dict! {
        "quest" => QUEST,
        "resource" => RESOURCE,
        "item" => spec.item,
        "selected_global" => format!("FLPR_QBER_{}", spec.suffix),
        "consumed_global" => format!("FLPR_XBER_{}", spec.suffix),
    })
}

fn empty_objects(action: &Action) -> bool {
    action.objects.iter().all(|object| object.as_slice() == EMPTY_OBJECT)
}

fn is_bernard_markup(action: &Action) -> bool {
    action.opcode == 360 && empty_objects(action) && action.strings[0].eq_ignore_ascii_case(b"bernard2")
}

fn is_bernard_add(action: &Action) -> bool {
    action.opcode == 363 && empty_objects(action) && action.strings[0].eq_ignore_ascii_case(b"bernard2")
}

fn has_markers(data: &[u8]) -> bool {
    [&b"FLPR_BERNARD"[..], b"FLPR_DBER", b"FLPR_QBER_", b"FLPR_XBER_"]
        .into_iter()
        .any(|marker| find_bytes(data, marker, 0).is_some())
}

fn continue_action(newline: &[u8]) -> Vec<u8> {
    let object_line = [EMPTY_OBJECT, b"OB", newline].concat();
    let mut out = [b"AC", newline, b"36OB", newline].concat();
    out.extend_from_slice(&object_line);
    for _ in 0..2 {
        out.extend_from_slice(b"OB");
        out.extend_from_slice(newline);
        out.extend_from_slice(&object_line);
    }
    out.extend_from_slice(&line(b"0 0 0 0 0\"\" \"\" AC", newline));
    out
}

fn helper_block(triggers: &[u8], body: &[u8], newline: &[u8]) -> Vec<u8> {
    [
        b"CR", newline, b"CO", newline, triggers, b"CO", newline,
        b"RS", newline, b"RE", newline, b"100", body, b"RE", newline,
        b"RS", newline, b"CR", newline,
    ]
    .concat()
}

fn bernard_blocks(script: &Script) -> Result<Vec<usize>> {
    let mut indices = Vec::new();
    for (index, block) in script.blocks.iter().enumerate() {
        let (_, _, responses) = block_parts(block, script.newline)?;
        let actions = block_actions(&responses, script.newline)?;
        if actions.iter().any(|action| is_bernard_markup(action) || is_bernard_add(action)) {
            indices.push(index);
        }
    }
    Ok(indices)
}

fn patch_raw(raw: &[u8]) -> Result<Vec<u8>> {
    if has_markers(raw) {
        return Err(Error::profile(MODIFIED_ERROR));
    }
    let (script, indices, target, head, conditions, responses, spans, actions) = naming("AR0406.BCS", || {
        let script = script_blocks(raw)?;
        let nl = script.newline;
        let indices = bernard_blocks(&script)?;
        if indices.is_empty() {
            return Err(Error::profile(format!("{ROUTE_PREFIX}AR0406.BCS has no BERNARD2 store update")));
        }
        if indices.len() > 1 {
            return Err(Error::profile(format!("{ROUTE_PREFIX}AR0406.BCS updates BERNARD2 in more than one block")));
        }
        let target = indices[0];
        let (head, conditions, responses) = block_parts(&script.blocks[target], nl)?;
        let spans = response_spans(&responses, nl)?;
        if spans.len() != 1 {
            return Err(Error::profile(format!("{ROUTE_PREFIX}AR0406.BCS updates BERNARD2 in weighted responses")));
        }
        let actions = block_actions(&responses, nl)?;
        Ok((script, indices, target, head, conditions, responses, spans, actions))
    })?;
    let _ = indices;
    let nl = script.newline;
    let mut by_item: HashMap<String, usize> = HashMap::new();
    for action in &actions {
        if is_bernard_add(action) {
            *by_item.entry(ascii_lossy_lower(&action.strings[1])).or_insert(0) += 1;
        }
    }
    let mut edits: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    let mut helpers: Vec<(&'static str, Vec<u8>)> = Vec::new();
    for action in &actions {
        if !is_bernard_add(action) {
            continue;
        }
        let item = ascii_lossy_lower(&action.strings[1]);
        let Some(spec) = row_by_item(&item) else {
            continue;
        };
        if by_item.get(&item).copied().unwrap_or(0) != 1 || action.integer != 1 {
            continue;
        }
        let replacement = global_action(&format!("FLPR_DBER_{}", spec.suffix), nl)?;
        edits.push((action.start, action.end, replacement));
        helpers.push((spec.suffix, responses[action.start..action.end].to_vec()));
    }
    let re_close = b"RE".len() + nl.len();
    let tail_at = match actions.last() {
        Some(last) if last.opcode == 36 => last.start,
        _ => spans[0].1 - re_close,
    };
    edits.push((tail_at, tail_at, global_action(DISPATCH_GLOBAL, nl)?));
    edits.sort_by_key(|&(start, end, _)| (start, end));
    let mut rewritten_responses = Vec::with_capacity(responses.len() + 256);
    let mut cursor = 0usize;
    for (start, end, replacement) in edits {
        rewritten_responses.extend_from_slice(&responses[cursor..start]);
        rewritten_responses.extend_from_slice(&replacement);
        cursor = end;
    }
    rewritten_responses.extend_from_slice(&responses[cursor..]);
    let rewritten_block = [head.as_slice(), b"CO", nl, &conditions, b"CO", nl, &rewritten_responses].concat();
    let mut emitted = Vec::new();
    for (suffix, original_action) in helpers {
        let dber = format!("FLPR_DBER_{suffix}");
        let qber = format!("FLPR_QBER_{suffix}");
        let xber = format!("FLPR_XBER_{suffix}");
        let xber_action = global_action(&xber, nl)?;
        let cont = continue_action(nl);
        emitted.push(helper_block(
            &[global_guard(&dber, true, nl)?, global_guard(&qber, false, nl)?, global_guard(&xber, false, nl)?].concat(),
            &[original_action.as_slice(), &xber_action, &cont].concat(),
            nl,
        ));
        emitted.push(helper_block(
            &[global_guard(&dber, true, nl)?, global_guard(&qber, true, nl)?, global_guard(&xber, false, nl)?].concat(),
            &[xber_action.as_slice(), &cont].concat(),
            nl,
        ));
    }
    emitted.push(helper_block(
        &[global_guard(DISPATCH_GLOBAL, true, nl)?, global_guard(OPEN_GLOBAL, false, nl)?].concat(),
        &global_action(OPEN_GLOBAL, nl)?,
        nl,
    ));
    let mut out = Vec::with_capacity(raw.len() + 2048);
    out.extend_from_slice(&script.prefix);
    for block in &script.blocks[..target] {
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&rewritten_block);
    for block in emitted {
        out.extend_from_slice(&block);
    }
    for block in &script.blocks[target + 1..] {
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&script.suffix);
    Ok(out)
}

/// Restore an unpatched `AR0406.BCS` from our Bernard patch, or return `data` unchanged.
pub fn unpatched_script(data: &[u8]) -> Result<Vec<u8>> {
    if !has_markers(data) {
        return Ok(data.to_vec());
    }
    let attempt = || -> Result<Vec<u8>> {
        let script = script_blocks(data)?;
        let nl = script.newline;
        let mut originals: HashMap<String, Vec<u8>> = HashMap::new();
        struct KeptBlock<'a> {
            block: &'a [u8],
            head: Vec<u8>,
            conditions: Vec<u8>,
            responses: Vec<u8>,
            actions: Vec<Action>,
        }
        let mut parsed: Vec<KeptBlock<'_>> = Vec::with_capacity(script.blocks.len());
        for block in &script.blocks {
            let (head, conditions, responses) = block_parts(block, nl)?;
            let triggers = block_triggers(&conditions, nl)?;
            let actions = block_actions(&responses, nl)?;
            let dber_suffix = triggers.iter().find_map(|trigger| {
                if trigger.opcode == 16399
                    && trigger.value == 1
                    && !trigger.negated
                    && trigger.strings[1].is_empty()
                {
                    trigger.strings[0].strip_prefix(b"GLOBALFLPR_DBER_").map(ascii_lossy_lower)
                } else {
                    None
                }
            });
            if let Some(suffix) = dber_suffix {
                let suffix_upper = upper(&suffix);
                let expected_q = format!("GLOBALFLPR_QBER_{suffix_upper}");
                let negated_q = triggers.iter().any(|trigger| {
                    trigger.opcode == 16399
                        && trigger.value == 1
                        && trigger.negated
                        && trigger.strings[0] == expected_q.as_bytes()
                        && trigger.strings[1].is_empty()
                });
                if negated_q {
                    if actions.is_empty() || originals.contains_key(&suffix_upper) {
                        return Err(Error::profile(MODIFIED_ERROR));
                    }
                    originals.insert(suffix_upper, responses[actions[0].start..actions[0].end].to_vec());
                }
                continue;
            }
            if triggers.iter().any(|trigger| {
                trigger.opcode == 16399
                    && trigger.value == 1
                    && !trigger.negated
                    && trigger.strings[0] == b"GLOBALFLPR_DBER"
                    && trigger.strings[1].is_empty()
            }) {
                continue;
            }
            parsed.push(KeptBlock { block, head, conditions, responses, actions });
        }
        let mut kept_blocks: Vec<Vec<u8>> = Vec::with_capacity(parsed.len());
        for entry in parsed {
            let mut rewritten = Vec::new();
            let mut cursor = 0usize;
            let mut modified = false;
            for action in &entry.actions {
                if action.opcode == 30 && empty_objects(action) && action.integer == 1 && action.strings[1].is_empty() {
                    let name = &action.strings[0];
                    if name == b"GLOBALFLPR_DBER" {
                        rewritten.extend_from_slice(&entry.responses[cursor..action.start]);
                        cursor = action.end;
                        modified = true;
                    } else if let Some(rest) = name.strip_prefix(b"GLOBALFLPR_DBER_") {
                        let suffix = String::from_utf8(rest.to_vec()).map_err(|_| Error::profile(MODIFIED_ERROR))?;
                        let Some(orig) = originals.get(&suffix) else {
                            return Err(Error::profile(MODIFIED_ERROR));
                        };
                        rewritten.extend_from_slice(&entry.responses[cursor..action.start]);
                        rewritten.extend_from_slice(orig);
                        cursor = action.end;
                        modified = true;
                    }
                }
            }
            if modified {
                rewritten.extend_from_slice(&entry.responses[cursor..]);
                kept_blocks.push([entry.head.as_slice(), b"CO", nl, &entry.conditions, b"CO", nl, &rewritten].concat());
            } else {
                kept_blocks.push(entry.block.to_vec());
            }
        }
        let mut restored = Vec::with_capacity(data.len());
        restored.extend_from_slice(&script.prefix);
        for block in kept_blocks {
            restored.extend_from_slice(&block);
        }
        restored.extend_from_slice(&script.suffix);
        if patch_raw(&restored)? != data {
            return Err(Error::profile(MODIFIED_ERROR));
        }
        Ok(restored)
    };
    attempt().map_err(|error| {
        if error.kind == ErrorKind::Profile {
            Error::profile(MODIFIED_ERROR)
        } else {
            error
        }
    })
}

/// Whether `data` carries CIR's own Bernard store patch.
pub fn own_patch(data: &[u8]) -> Result<bool> {
    if !has_markers(data) {
        return Ok(false);
    }
    unpatched_script(data)?;
    Ok(true)
}

/// Return `AR0406.BCS` with CIR's Bernard store gates applied (idempotent).
pub fn patch_script(data: &[u8]) -> Result<Vec<u8>> {
    let raw = unpatched_script(data)?;
    patch_raw(&raw)
}

pub fn default_reasons() -> HashMap<String, String> {
    ROWS.iter()
        .map(|spec| (spec.item.to_string(), format!("AR0406.BCS does not add {} to BERNARD2", upper(spec.item))))
        .collect()
}

/// Inspect `AR0406.BCS` for EE Fixpack's Bernard store update.
/// Returns `(has_update_block, block_error, reasons_by_item)`.
pub fn inspect_script(data: &[u8]) -> (bool, Option<String>, HashMap<String, String>) {
    let all_with_message = |msg: &str| -> HashMap<String, String> {
        ROWS.iter().map(|spec| (spec.item.to_string(), msg.to_string())).collect()
    };
    let parsed = (|| -> Result<(Script, Vec<usize>)> {
        let raw = unpatched_script(data)?;
        naming("AR0406.BCS", || {
            let script = script_blocks(&raw)?;
            let indices = bernard_blocks(&script)?;
            Ok((script, indices))
        })
    })();
    let (script, indices) = match parsed {
        Ok(value) => value,
        Err(error) => return (true, Some(error.message.clone()), all_with_message(&error.message)),
    };
    if indices.is_empty() {
        return (false, None, default_reasons());
    }
    if indices.len() > 1 {
        let msg = "AR0406.BCS updates BERNARD2 in more than one block";
        return (true, Some(msg.to_string()), all_with_message(msg));
    }
    let actions = naming("AR0406.BCS", || {
        let (_, _, responses) = block_parts(&script.blocks[indices[0]], script.newline)?;
        let spans = response_spans(&responses, script.newline)?;
        if spans.len() != 1 {
            return Err(Error::profile("AR0406.BCS updates BERNARD2 in weighted responses"));
        }
        block_actions(&responses, script.newline)
    });
    let actions = match actions {
        Ok(actions) => actions,
        Err(error) => return (true, Some(error.message.clone()), all_with_message(&error.message)),
    };
    let mut by_item: HashMap<String, Vec<i64>> = HashMap::new();
    for action in &actions {
        if is_bernard_add(action) {
            by_item.entry(ascii_lossy_lower(&action.strings[1])).or_default().push(action.integer);
        }
    }
    let mut reasons = HashMap::new();
    for spec in &ROWS {
        let item_upper = upper(spec.item);
        match by_item.get(spec.item).map(Vec::as_slice) {
            None | Some([]) => {
                reasons.insert(spec.item.to_string(), format!("AR0406.BCS does not add {item_upper} to BERNARD2"));
            }
            Some([qty]) if *qty == 1 => {}
            Some([qty]) => {
                reasons.insert(
                    spec.item.to_string(),
                    format!("AR0406.BCS adds {qty} copies of {item_upper} to BERNARD2"),
                );
            }
            Some(_) => {
                reasons.insert(spec.item.to_string(), format!("AR0406.BCS adds {item_upper} to BERNARD2 more than once"));
            }
        }
    }
    (true, None, reasons)
}
