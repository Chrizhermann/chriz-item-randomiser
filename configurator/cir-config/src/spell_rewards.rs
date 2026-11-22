//! The Deck of Many Things Key spell's Create Item effect (the reference's
//! `spell_rewards.py`).
//!
//! Item Randomiser's own randomisation replaces opcode 122 through an EFF in
//! lib/weidu_action.tpa.
//! The native campaign instead invokes FLPRKEY at that same effect position;
//! the callback retains or suppresses the original ring and records its
//! recipient.

use crate::error::{Error, Result};
use crate::json::{Dict, Value};
use crate::py::{put_u16, u16_le, u32_le};
use crate::{dict, list};
use std::collections::BTreeSet;

pub const EFFECT_OFFSET: usize = 0x12A;

/// `SPELL`: the key spell's quest binding.
pub fn spell() -> Dict {
    dict! {
        "quest" => "key", "resource" => "spl:spin621", "item" => "ring41",
        "selected_global" => "FLPR_QKEY", "consumed_global" => "FLPR_XKEY",
        "event_global" => "FLPR_EKEY", "recipient_local" => "FLPR_RKEY",
    }
}

/// `PAYLOAD`: the ring the spell creates.
pub fn payload() -> Value {
    Value::Dict(dict! {"resref" => "ring41", "expiration" => 0, "charges" => list![1, 0, 0], "flags" => 0})
}

fn key_effect_offset(data: &[u8]) -> Result<usize> {
    let layout = || Error::profile("Unsupported Deck of Many Things Key spell layout");
    if data.len() < 0x72 || &data[..8] != b"SPL V1  " {
        return Err(layout());
    }
    let abilities_offset = u32_le(data, 0x64) as usize;
    let abilities_count = u16_le(data, 0x68) as usize;
    let effects_offset = u32_le(data, 0x6A) as usize;
    let casting_first = u16_le(data, 0x6E) as usize;
    let casting_count = u16_le(data, 0x70) as usize;
    let abilities_size = abilities_count.checked_mul(0x28).ok_or_else(layout)?;
    let abilities_end = abilities_offset.checked_add(abilities_size).ok_or_else(layout)?;
    if abilities_count > 0 && (abilities_offset < 0x72 || abilities_end > data.len()) {
        return Err(layout());
    }
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    if casting_count > 0 {
        ranges.push((casting_first, casting_count));
    }
    for index in 0..abilities_count {
        let ability = abilities_offset + index * 0x28;
        let count = u16_le(data, ability + 0x1E) as usize;
        let first = u16_le(data, ability + 0x20) as usize;
        if count > 0 {
            ranges.push((first, count));
        }
    }
    let mut total_effects = 0usize;
    for &(first, count) in &ranges {
        let end = first.checked_add(count).ok_or_else(layout)?;
        total_effects = total_effects.max(end);
    }
    let effects_size = total_effects.checked_mul(0x30).ok_or_else(layout)?;
    let effects_end = effects_offset.checked_add(effects_size).ok_or_else(layout)?;
    if total_effects > 0
        && (effects_offset < 0x72
            || effects_end > data.len()
            || (abilities_count > 0 && effects_offset < abilities_end && effects_end > abilities_offset))
    {
        return Err(layout());
    }
    let expected_len = 0x72
        .max(if abilities_count > 0 { abilities_end } else { 0x72 })
        .max(if total_effects > 0 { effects_end } else { 0x72 });
    if expected_len != data.len() {
        return Err(layout());
    }
    let mut indices = BTreeSet::new();
    for (first, count) in ranges {
        for idx in first..first + count {
            indices.insert(idx);
        }
    }
    let mut matches = Vec::new();
    for idx in indices {
        let offset = effects_offset + idx * 0x30;
        let opcode = u16_le(data, offset);
        let raw_res = &data[offset + 0x14..offset + 0x1C];
        let trimmed_end = raw_res.iter().rposition(|&b| b != 0).map_or(0, |pos| pos + 1);
        let trimmed = &raw_res[..trimmed_end];
        let is_orig = opcode == 122 && !trimmed.contains(&0) && trimmed.eq_ignore_ascii_case(b"ring41");
        let is_patched = opcode == 402 && raw_res == b"FLPRKEY\0";
        if is_orig || is_patched {
            matches.push(offset);
        }
    }
    if matches.len() != 1 {
        return Err(Error::profile("Unsupported Deck of Many Things Key item effect"));
    }
    Ok(matches[0])
}

/// Return the unpatched SPL V1 bytes or restore opcode 122/ring41 at the located effect.
pub fn original_key_spell(data: &[u8]) -> Result<Vec<u8>> {
    let offset = key_effect_offset(data)?;
    if u16_le(data, offset) == 122 {
        return Ok(data.to_vec());
    }
    let mut original = data.to_vec();
    put_u16(&mut original, offset, 122);
    original[offset + 0x14..offset + 0x1C].copy_from_slice(b"ring41\0\0");
    Ok(original)
}

/// Replace only the located item effect's opcode and resref; retain timing and targeting.
pub fn patch_key_spell(data: &[u8]) -> Result<Vec<u8>> {
    let offset = key_effect_offset(data)?;
    let mut out = data.to_vec();
    put_u16(&mut out, offset, 402);
    out[offset + 0x14..offset + 0x1C].copy_from_slice(b"FLPRKEY\0");
    Ok(out)
}
