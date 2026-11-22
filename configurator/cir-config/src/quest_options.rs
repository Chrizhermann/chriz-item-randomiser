//! Campaign-gated original Kangaxx quest alterations (the reference's
//! `quest_options.py`).
//!
//! The option changes the quest's conversation (HLSKULL.DLG) and crypt
//! entrance scripts (CRYPT526/CRYPT202.BCS) of whatever game it finds: the
//! patch finds the places it changes by their meaning (the conversation's
//! states 5, 6 and 10, the crypt block that tests the area's UsedCrypt
//! variable for 0) and keeps what other mods added. Old dialogue transitions
//! remain under the inverse campaign flag; new routes follow Item
//! Randomiser's d/hlskull.d. Its own earlier patch is recognised and
//! replaced: by a recovery trailer that gives the dialogue's original bytes,
//! and by its meaning, the replies and blocks that test the campaign flag,
//! where another mod rewrote the files since. All functions operate on bytes
//! supplied by the caller. CIR makes the Flail of Ages change itself when it
//! is installed (lib/campaign_patches.tpa).

use crate::error::{Error, ErrorKind, Result};
use crate::game_text::{string, table, GameText};
use crate::py::{ascii_bytes, is_line_start, put_u32, replace_bytes, rfind_bytes, u32_le};
use crate::quest_rewards::global_guard;
use crate::script_text::{
    block_actions, block_parts, block_triggers, calls, integer_argument, naming, script_blocks, string_argument, Call,
    Trigger,
};
use crate::translations::Line;
use std::collections::{BTreeMap, HashMap};

pub const KANGAXX_GLOBAL: &str = "FLPR_KANGAXX";
/// Patched or generated files by lowercase filename, in the reference's order.
pub type Patches = Vec<(String, Vec<u8>)>;

/// Kangaxx's conversation and ward stone texts, in the order they are added to
/// the game text.
pub fn kangaxx_lines() -> Vec<Line> {
    let dialogue = (0..22).map(|key| ("hlskull.tra".to_string(), key));
    dialogue.chain((1500..1505).map(|key| ("in-game.tra".to_string(), key))).collect()
}
/// The quest's files the Kangaxx option changes.
pub const KANGAXX_RESOURCES: [&str; 3] = ["dlg:hlskull", "bcs:crypt526", "bcs:crypt202"];
/// The conversation's states the option branches: 5 and 6 lead to the item
/// quest, 10 ends the conversation with the quest's journal entry.
pub const KANGAXX_STATES: [usize; 3] = [5, 6, 10];
const TRAILER: &[u8] = b"FLPROPT1";

/// `KANGAXX_RESOURCES`' file names in a sentence: "A", "A and B", "A, B and C".
fn filenames(resources: &[&str]) -> String {
    let names: Vec<String> = resources
        .iter()
        .map(|resource| {
            let (kind, name) = resource.split_once(':').expect("kind:name");
            format!("{}.{}", name.to_ascii_uppercase(), kind.to_ascii_uppercase())
        })
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Why a game cannot have the Kangaxx option, or `None`.
///
/// `hash(identity)` is a game resource's SHA-256, if the game has it; only
/// which files exist matters. `read(identities)` returns the bytes of the
/// quest's files, which the option must be able to change: it is called once,
/// unless a file is missing. Whatever another mod changed in them, the option
/// is written over it.
pub fn kangaxx_problem(
    hash: impl Fn(&str) -> Option<String>,
    read: impl FnOnce(&[&str]) -> Result<HashMap<String, Vec<u8>>>,
) -> Result<Option<String>> {
    let missing: Vec<&str> = KANGAXX_RESOURCES.into_iter().filter(|resource| hash(resource).is_none()).collect();
    if !missing.is_empty() {
        return Ok(Some(format!("Kangaxx items need {}, which this game does not have", filenames(&missing))));
    }
    let found = read(&KANGAXX_RESOURCES)?;
    let mut problems: Vec<(&str, String)> = Vec::new();
    for resource in KANGAXX_RESOURCES {
        let data = found.get(resource).ok_or_else(|| Error::key(resource))?;
        let (kind, name) = resource.split_once(':').expect("kind:name");
        let patched = if kind == "dlg" {
            patch_hlskull(data, &(0..22).map(|key| (key, 1)).collect())
        } else {
            patch_crypt(&format!("{name}.{kind}"), data, &BTreeMap::from([(1500, 1), (1501, 1)]))
        };
        match patched {
            Ok(_) => {}
            Err(error) if error.kind == ErrorKind::Profile => problems.push((resource, error.message)),
            Err(error) => return Err(error),
        }
    }
    if problems.is_empty() {
        return Ok(None);
    }
    let names: Vec<&str> = problems.iter().map(|(resource, _)| *resource).collect();
    let reasons: Vec<&str> = problems.iter().map(|(_, reason)| reason.as_str()).collect();
    Ok(Some(format!("Kangaxx items cannot change {}: {}", filenames(&names), reasons.join("; "))))
}

/// The numbered texts of a mod TRA file (`_texts`), read as UTF-8 like the
/// reference reads them (see [`tra_texts`]).
pub fn texts(path: &str) -> HashMap<i64, String> {
    let source = crate::data::text(path).unwrap_or_else(|| panic!("embedded mod text {path}"));
    tra_texts(source).unwrap_or_else(|error| panic!("embedded mod text {path}: {error}")).into_iter().collect()
}

/// A TRA entry's number, text and female wording, as the reference's
/// `_TRA_ENTRY` matches it: `@number = ~text~ [sound]`, optionally followed
/// by its female wording `~text~ [sound]`, which WeiDU writes to dialogf.tlk.
struct TraEntry<'a> {
    /// `int()` of the digits; `None` beyond the i64 range.
    number: Option<i64>,
    text: &'a str,
    female: Option<&'a str>,
}

/// Every TRA entry of `source`: hand-coded
/// `re.finditer(r'(?m)^@(\d+)\s*=\s*([~"])(.*?)\2(?:\s*\[[^\]]*\])?(?:\s*([~"])(.*?)\4)?', source, re.DOTALL)`.
///
/// `\d` is a Unicode decimal digit and `\s` Python's Unicode whitespace.
/// Neither optional group can make the engine backtrack into the text: each
/// is taken where it matches, so a sound without its `]` or a female wording
/// without its closing delimiter is left out of the match. A number with more
/// digits than `int()` converts raises its ValueError, as in the reference.
fn tra_entries(source: &str) -> Result<Vec<TraEntry<'_>>> {
    let bytes = source.as_bytes();
    let skip_space = |mut at: usize| {
        while let Some(c) = source[at..].chars().next().filter(|&c| crate::py::is_space(c)) {
            at += c.len_utf8();
        }
        at
    };
    // The delimited text from `at` (a delimiter): its span and the end of the match.
    let delimited = |at: usize| -> Option<(usize, usize)> {
        let delimiter = *bytes.get(at).filter(|&&byte| byte == b'~' || byte == b'"')?;
        let end = at + 1 + bytes[at + 1..].iter().position(|&byte| byte == delimiter)?;
        Some((at + 1, end))
    };
    let mut entries = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        if !(is_line_start(bytes, position) && bytes[position] == b'@') {
            position += 1;
            continue;
        }
        let digits_start = position + 1;
        let digits_end = digits_start
            + source[digits_start..].chars().take_while(|&c| crate::py::is_decimal(c)).map(char::len_utf8).sum::<usize>();
        let matched = (|| {
            if digits_end == digits_start {
                return None;
            }
            let at = skip_space(digits_end);
            if bytes.get(at) != Some(&b'=') {
                return None;
            }
            let (text_start, text_end) = delimited(skip_space(at + 1))?;
            let mut end = text_end + 1;
            let sound = skip_space(end);
            if bytes.get(sound) == Some(&b'[') {
                if let Some(close) = bytes[sound + 1..].iter().position(|&byte| byte == b']') {
                    end = sound + 1 + close + 1;
                }
            }
            let female = delimited(skip_space(end));
            if let Some((_, female_end)) = female {
                end = female_end + 1;
            }
            Some((text_start, text_end, female, end))
        })();
        let Some((text_start, text_end, female, end)) = matched else {
            position += 1;
            continue;
        };
        let number = match crate::py::int_value(&source[digits_start..digits_end]).map_err(Error::value)? {
            crate::json::Value::Int(value) => Some(value),
            _ => None,
        };
        entries.push(TraEntry {
            number,
            text: &source[text_start..text_end],
            female: female.map(|(start, end)| &source[start..end]),
        });
        position = end;
    }
    Ok(entries)
}

/// The texts of a TRA file's source, by number (`tra_texts`).
///
/// Matches original delimiters, including multiline text and duplicate @1502
/// (WeiDU uses the last definition), and retains authored CRLFs. A number
/// beyond the i64 range is left out: no text CIR reads has one.
pub fn tra_texts(source: &str) -> Result<BTreeMap<i64, String>> {
    Ok(tra_variants(source)?.into_iter().map(|(number, (text, _))| (number, text)).collect())
}

/// (text, female wording) of a TRA file's source, by number, as
/// [`tra_texts`] reads them (`tra_variants`). An entry without a female
/// wording has its text as both.
pub fn tra_variants(source: &str) -> Result<BTreeMap<i64, (String, String)>> {
    let mut result = BTreeMap::new();
    for entry in tra_entries(source)? {
        if let Some(number) = entry.number {
            result.insert(number, (entry.text.to_string(), entry.female.unwrap_or(entry.text).to_string()));
        }
    }
    Ok(result)
}

fn refs_valid(refs: &BTreeMap<i64, i64>, required: impl IntoIterator<Item = i64>) -> Result<()> {
    for key in required {
        if !refs.get(&key).is_some_and(|value| (0..0xFFFF_FFFF).contains(value)) {
            return Err(Error::profile("Original quest option requires allocated TLK text"));
        }
    }
    Ok(())
}

fn pack_u32(value: i64) -> Result<[u8; 4]> {
    u32::try_from(value).map(u32::to_le_bytes).map_err(|_| Error::value("argument out of range"))
}

fn seal(data: &[u8], original: &[u8], refs: &BTreeMap<i64, i64>) -> Result<Vec<u8>> {
    let mut trailer = Vec::new();
    trailer.extend_from_slice(&(original.len() as u32).to_le_bytes());
    trailer.extend_from_slice(&pad(&original[..0x34.min(original.len())], 52));
    trailer.extend_from_slice(&(refs.len() as u32).to_le_bytes());
    for (&key, &value) in refs {
        trailer.extend_from_slice(&pack_u32(key)?);
        trailer.extend_from_slice(&pack_u32(value)?);
    }
    let mut out = data.to_vec();
    out.extend_from_slice(&trailer);
    out.extend_from_slice(TRAILER);
    out.extend_from_slice(&(trailer.len() as u32).to_le_bytes());
    Ok(out)
}

/// `struct.pack("<Ns", value)`: truncated or NUL-padded to `size` bytes.
pub fn pad(value: &[u8], size: usize) -> Vec<u8> {
    let mut out = value[..value.len().min(size)].to_vec();
    out.resize(size, 0);
    out
}

/// The dialogue under this option's own patch, or `None` when `data` is no
/// such patch (`_recover_dialogue`).
///
/// The patch keeps the original bytes after the header and seals the
/// original header, size and text references in a trailer; it counts as its
/// own only when patching the recovered original with them gives `data`
/// again.
fn recover_dialogue(data: &[u8]) -> Result<Option<Vec<u8>>> {
    if data.len() < 12 || &data[data.len() - 12..data.len() - 4] != TRAILER {
        return Ok(None);
    }
    let length = u32_le(data, data.len() - 4) as usize;
    if length < 60 || length > data.len() - 12 {
        return Ok(None);
    }
    let trailer = &data[data.len() - 12 - length..data.len() - 12];
    let size = u32_le(trailer, 0) as usize;
    let header = &trailer[4..56];
    let count = u32_le(trailer, 56) as usize;
    if size < 0x34 || size > data.len() - length - 12 || length != 60 + count * 8 {
        return Ok(None);
    }
    let mut refs = BTreeMap::new();
    for index in 0..count {
        refs.insert(u32_le(trailer, 60 + index * 8) as i64, u32_le(trailer, 64 + index * 8) as i64);
    }
    if refs.len() != count {
        return Ok(None);
    }
    let original = [header, &data[0x34..size]].concat();
    match patch_hlskull_dialogue(&original, &refs) {
        Ok(patched) if patched == data => Ok(Some(original)),
        Ok(_) => Ok(None),
        Err(error) if error.kind == ErrorKind::Profile => Ok(None),
        Err(error) => Err(error),
    }
}

/// The calls of a reply's trigger text that test the campaign flag; `None`
/// if it cannot be read (`_flag_tests`).
fn flag_tests(text: &[u8]) -> Option<Vec<Call>> {
    let found = calls(text)?;
    let flag = KANGAXX_GLOBAL.as_bytes();
    let upper = |value: Option<&[u8]>| value.unwrap_or(b"").to_ascii_uppercase();
    Some(
        found
            .into_iter()
            .filter(|call| {
                let name = call.name.to_ascii_lowercase();
                (name == b"global" || name == b"!global")
                    && call.args.len() == 3
                    && upper(string_argument(text, call, 0)) == flag
                    && upper(string_argument(text, call, 1)) == b"GLOBAL"
                    && integer_argument(text, call, 2, None) == Some(1)
            })
            .collect(),
    )
}

/// The state of this dialogue a reply leads to, or `None` (`_internal_target`).
fn internal_target(dlg: &Dialogue, row: &[u8]) -> Option<u32> {
    let name = &row[20..28];
    let end = name.iter().rposition(|&byte| byte != 0).map_or(0, |at| at + 1);
    if u32_le(row, 0) & 8 != 0 || name[..end].to_ascii_uppercase() != dlg.name {
        return None;
    }
    Some(u32_le(row, 28))
}

/// The dialogue under this option's own patch, found by its meaning; `None`
/// when no reply tests the flag (`_strip_dialogue`).
///
/// Another mod that rewrites the patched dialogue keeps its replies but not
/// the recovery trailer. A reply that tests the campaign flag set is this
/// option's and goes; one that tests it clear is the original reply and
/// loses that test. The key states the removed replies led to go as well
/// where they end the dialogue and no other reply leads there; else they
/// stay, unreachable.
fn strip_dialogue(data: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut dlg = match Dialogue::new(data, "HLSKULL") {
        Ok(dlg) => dlg,
        Err(error) if matches!(error.kind, ErrorKind::Profile | ErrorKind::GameText) => return Ok(None),
        Err(error) => return Err(error),
    };
    let (mut found, mut keys, mut rows) = (false, std::collections::BTreeSet::new(), Vec::new());
    for index in 0..dlg.states.len() {
        let (first, count) = (u32_le(&dlg.states[index], 4) as usize, u32_le(&dlg.states[index], 8) as usize);
        if first + count > dlg.transitions.len() {
            return Ok(None);
        }
        let mut kept = Vec::new();
        for transition in dlg.transitions[first..first + count].to_vec() {
            let flags = u32_le(&transition, 0);
            let trigger = u32_le(&transition, 12) as usize;
            let text = if flags & 2 != 0 && trigger < dlg.triggers.len() { dlg.triggers[trigger].clone() } else { Vec::new() };
            let tests = if text.is_empty() { None } else { flag_tests(&text) };
            let Some(tests) = tests.filter(|tests| !tests.is_empty()) else {
                kept.push(transition);
                continue;
            };
            found = true;
            if tests.iter().any(|call| call.name.eq_ignore_ascii_case(b"global")) {
                if let Some(target) = internal_target(&dlg, &transition) {
                    keys.insert(target);
                }
                continue;
            }
            let (mut rest, mut at) = (Vec::new(), 0);
            for call in &tests {
                rest.extend_from_slice(&text[at..call.start]);
                at = call.end;
                while at < text.len() && matches!(text[at], b' ' | b'\t') {
                    at += 1;
                }
                if text[at..].starts_with(b"\r\n") {
                    at += 2;
                } else if text[at..].starts_with(b"\n") {
                    at += 1;
                }
            }
            rest.extend_from_slice(&text[at..]);
            let mut row = transition;
            if rest.iter().any(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n')) {
                dlg.triggers.push(rest);
                put_u32(&mut row, 12, dlg.triggers.len() as u32 - 1);
            } else {
                put_u32(&mut row, 0, flags & !2);
                put_u32(&mut row, 12, 0);
            }
            kept.push(row);
        }
        rows.push(kept);
    }
    if !found {
        return Ok(None);
    }
    for &key in keys.iter().rev() {
        let key = key as usize;
        let leads_there = rows[..key.min(rows.len())]
            .iter()
            .flatten()
            .any(|row| internal_target(&dlg, row).unwrap_or(0) as usize >= key);
        if key + 7 == rows.len() && !leads_there {
            rows.truncate(key);
            dlg.states.truncate(key);
        }
    }
    dlg.transitions = Vec::new();
    for (state, kept) in dlg.states.iter_mut().zip(rows) {
        put_u32(state, 4, dlg.transitions.len() as u32);
        put_u32(state, 8, kept.len() as u32);
        dlg.transitions.extend(kept);
    }
    Ok(Some(dlg.render()))
}

/// The dialogue without this option's own earlier patch; any other bytes are
/// the original.
///
/// The recovery trailer gives the original bytes; where another mod rewrote
/// the patched dialogue since, the patch is found by its meaning.
pub fn original_dialogue(name: &str, data: &[u8]) -> Result<Vec<u8>> {
    if name != "hlskull.dlg" {
        return Err(Error::profile("Unsupported original-option dialogue"));
    }
    let original = recover_dialogue(data)?.unwrap_or_else(|| data.to_vec());
    Ok(strip_dialogue(&original)?.unwrap_or(original))
}

/// An editable DLG V1.0 (the reference's `_Dialogue`): new rows and strings
/// are appended, and rendering keeps every original byte in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialogue {
    pub data: Vec<u8>,
    pub name: Vec<u8>,
    pub states: Vec<Vec<u8>>,
    pub transitions: Vec<Vec<u8>>,
    pub state_triggers: Vec<Vec<u8>>,
    pub triggers: Vec<Vec<u8>>,
    pub actions: Vec<Vec<u8>>,
}

impl Dialogue {
    pub fn new(data: &[u8], name: &str) -> Result<Dialogue> {
        if data.len() < 0x34 || &data[..8] != b"DLG V1.0" {
            return Err(Error::profile("Invalid original-option DLG header"));
        }
        let name = ascii_bytes(name)?;
        let field = |index: usize| u32_le(data, 8 + index * 4) as u64;
        let (ns, so, nt, to, sto, nst, tto, ntt, ao, na) =
            (field(0), field(1), field(2), field(3), field(4), field(5), field(6), field(7), field(8), field(9));
        let states = table(data, so, ns, 16)?.into_iter().map(<[u8]>::to_vec).collect();
        let transitions = table(data, to, nt, 32)?.into_iter().map(<[u8]>::to_vec).collect();
        let strings = |offset, count| -> Result<Vec<Vec<u8>>> {
            table(data, offset, count, 8)?.into_iter().map(|row| string(data, row).map(<[u8]>::to_vec)).collect()
        };
        let state_triggers = strings(sto, nst)?;
        let triggers = strings(tto, ntt)?;
        let actions = strings(ao, na)?;
        Ok(Dialogue { data: data.to_vec(), name, states, transitions, state_triggers, triggers, actions })
    }

    /// A new transition row; non-empty trigger and action text is appended.
    pub fn transition(
        &mut self,
        target: Option<u32>,
        reply: Option<u32>,
        trigger: &str,
        action: &str,
        journal: Option<u32>,
    ) -> Result<Vec<u8>> {
        let mut flags = (reply.is_some() as u32) | if trigger.is_empty() { 0 } else { 2 } | if action.is_empty() { 0 } else { 4 };
        flags |= if target.is_none() { 8 } else { 0 };
        flags |= if journal.is_some() { 0x50 } else { 0 };
        let (mut trigger_id, mut action_id) = (0u32, 0u32);
        if !trigger.is_empty() {
            trigger_id = self.triggers.len() as u32;
            self.triggers.push(ascii_bytes(&format!("{trigger}\r\n"))?);
        }
        if !action.is_empty() {
            action_id = self.actions.len() as u32;
            self.actions.push(ascii_bytes(&format!("{action}\r\n"))?);
        }
        let mut row = Vec::with_capacity(32);
        for value in [flags, reply.unwrap_or(0xFFFF_FFFF), journal.unwrap_or(0), trigger_id, action_id] {
            row.extend_from_slice(&value.to_le_bytes());
        }
        row.extend(pad(if target.is_some() { &self.name } else { b"" }, 8));
        row.extend_from_slice(&target.unwrap_or(0).to_le_bytes());
        Ok(row)
    }

    /// Append a state with `transitions`; returns its index.
    pub fn state(&mut self, text: u32, transitions: Vec<Vec<u8>>) -> usize {
        let index = self.states.len();
        let mut row = Vec::with_capacity(16);
        for value in [text, self.transitions.len() as u32, transitions.len() as u32, 0xFFFF_FFFF] {
            row.extend_from_slice(&value.to_le_bytes());
        }
        self.states.push(row);
        self.transitions.extend(transitions);
        index
    }

    /// Split one transition into an excluded and a selected copy under `flag`.
    pub fn branch(&mut self, state: usize, ordinal: u32, flag: &str, target: Option<u32>, journal: Option<u32>) -> Result<()> {
        let row = self.states.get(state).ok_or_else(|| Error::value("list index out of range"))?.clone();
        let (first, count) = (u32_le(&row, 4) as usize, u32_le(&row, 8) as usize);
        let unreadable = format!("{}.DLG has a reply that cannot be read", String::from_utf8_lossy(&self.name));
        if ordinal as usize >= count || first + count > self.transitions.len() {
            return Err(Error::profile(unreadable));
        }
        let original = self.transitions[first + ordinal as usize].clone();
        let flags = u32_le(&original, 0);
        let trigger_id = u32_le(&original, 12) as usize;
        if flags & 2 != 0 && trigger_id >= self.triggers.len() {
            return Err(Error::profile(unreadable));
        }
        let prior = if flags & 2 != 0 { self.triggers[trigger_id].clone() } else { Vec::new() };
        let mut replacement = Vec::new();
        for selected in [false, true] {
            let mut branch = original.clone();
            let guard = ascii_bytes(&format!("{}Global(\"{flag}\",\"GLOBAL\",1)\r\n", if selected { "" } else { "!" }))?;
            self.triggers.push([prior.as_slice(), &guard].concat());
            put_u32(&mut branch, 0, flags | 2);
            put_u32(&mut branch, 12, self.triggers.len() as u32 - 1);
            if selected {
                if let Some(target) = target {
                    branch[20..28].copy_from_slice(&pad(&self.name, 8));
                    put_u32(&mut branch, 28, target);
                }
                if let Some(journal) = journal {
                    // The selected copy adds `journal` as an unsolved quest
                    // entry, whatever kind of entry (if any) the original added.
                    put_u32(&mut branch, 0, (flags | 2) & !0x180 | 0x50);
                    put_u32(&mut branch, 8, journal);
                }
            }
            replacement.push(branch);
        }
        let ordinal = ordinal as usize;
        let mut new_rows: Vec<Vec<u8>> = self.transitions[first..first + ordinal].to_vec();
        new_rows.extend(replacement);
        new_rows.extend_from_slice(&self.transitions[first + ordinal + 1..first + count]);
        let row = &mut self.states[state];
        put_u32(row, 4, self.transitions.len() as u32);
        put_u32(row, 8, new_rows.len() as u32);
        self.transitions.extend(new_rows);
        Ok(())
    }

    /// The original bytes followed by the new strings and 4-aligned tables.
    pub fn render(&self) -> Vec<u8> {
        let mut out = self.data.clone();
        let strings = |values: &[Vec<u8>], out: &mut Vec<u8>| -> Vec<Vec<u8>> {
            values
                .iter()
                .map(|value| {
                    let pair = [(out.len() as u32).to_le_bytes(), (value.len() as u32).to_le_bytes()].concat();
                    out.extend_from_slice(value);
                    pair
                })
                .collect()
        };
        let st = strings(&self.state_triggers, &mut out);
        let tt = strings(&self.triggers, &mut out);
        let actions = strings(&self.actions, &mut out);
        let table = |rows: &[Vec<u8>], out: &mut Vec<u8>| -> u32 {
            out.resize(out.len() + (4 - out.len() % 4) % 4, 0);
            let position = out.len() as u32;
            for row in rows {
                out.extend_from_slice(row);
            }
            position
        };
        let so = table(&self.states, &mut out);
        let to = table(&self.transitions, &mut out);
        let sto = table(&st, &mut out);
        let tto = table(&tt, &mut out);
        let ao = table(&actions, &mut out);
        let header = [
            self.states.len() as u32,
            so,
            self.transitions.len() as u32,
            to,
            sto,
            st.len() as u32,
            tto,
            tt.len() as u32,
            ao,
            actions.len() as u32,
        ];
        for (index, value) in header.into_iter().enumerate() {
            put_u32(&mut out, 8 + index * 4, value);
        }
        out
    }
}

fn reference(refs: &BTreeMap<i64, i64>, key: i64) -> u32 {
    refs[&key] as u32
}

/// Branch states 5, 6 and 10 of this HLSKULL.DLG and append the key states
/// after its own (`_patch_hlskull`).
fn patch_hlskull_dialogue(data: &[u8], refs: &BTreeMap<i64, i64>) -> Result<Vec<u8>> {
    refs_valid(refs, 0..22)?;
    let mut dlg = match Dialogue::new(data, "HLSKULL") {
        Ok(dlg) => dlg,
        Err(error) if matches!(error.kind, ErrorKind::Profile | ErrorKind::GameText) => {
            return Err(Error::profile("HLSKULL.DLG cannot be read as a dialogue"));
        }
        Err(error) => return Err(error),
    };
    for state in KANGAXX_STATES {
        let Some(row) = dlg.states.get(state).filter(|row| u32_le(row, 8) != 0) else {
            return Err(Error::profile(format!("HLSKULL.DLG has no reply in state {state} to change")));
        };
        if u32_le(row, 4) as usize + u32_le(row, 8) as usize > dlg.transitions.len() {
            return Err(Error::profile("HLSKULL.DLG has a reply that cannot be read"));
        }
    }
    let base = dlg.states.len() as u32;
    let (branch, keys, keys2, onekey, nokey, body, altexit) =
        (base, base + 1, base + 2, base + 3, base + 4, base + 5, base + 6);
    let r = |key| reference(refs, key);
    let rows = vec![
        dlg.transition(Some(keys), Some(r(1)), "", "", None)?,
        dlg.transition(Some(body), Some(r(2)), "", "", None)?,
        dlg.transition(Some(6), Some(56194), "", "", None)?,
    ];
    dlg.state(r(0), rows);
    let rows = vec![dlg.transition(Some(keys2), None, "", "", None)?];
    dlg.state(r(3), rows);
    let rows = vec![
        dlg.transition(Some(10), Some(r(5)), "", "", None)?,
        dlg.transition(Some(body), Some(r(6)), "", "", None)?,
        dlg.transition(Some(onekey), Some(r(7)), "PartyHasItem(\"flrward1\")", "", None)?,
        dlg.transition(Some(nokey), Some(r(7)), "!PartyHasItem(\"flrward1\")", "", None)?,
        dlg.transition(Some(6), Some(r(8)), "", "", None)?,
    ];
    dlg.state(r(4), rows);
    let rows = vec![dlg.transition(Some(10), Some(r(10)), "", "", None)?, dlg.transition(Some(6), Some(r(11)), "", "", None)?];
    dlg.state(r(9), rows);
    let rows = vec![
        dlg.transition(Some(altexit), Some(r(13)), "", "", None)?,
        dlg.transition(Some(body), Some(r(14)), "", "", None)?,
        dlg.transition(Some(6), Some(r(15)), "", "", None)?,
    ];
    dlg.state(r(12), rows);
    let rows = vec![
        dlg.transition(Some(10), Some(r(17)), "", "", None)?,
        dlg.transition(Some(keys), Some(r(21)), "", "", None)?,
        dlg.transition(Some(6), Some(r(18)), "", "", None)?,
    ];
    dlg.state(r(16), rows);
    let rows = vec![dlg.transition(None, None, "", "SetGlobal(\"KangaxxQuest\",\"GLOBAL\",1)", Some(r(20)))?];
    dlg.state(r(19), rows);
    for state in [5, 6] {
        dlg.branch(state, 0, KANGAXX_GLOBAL, Some(branch), None)?;
    }
    dlg.branch(10, 0, KANGAXX_GLOBAL, None, Some(r(20)))?;
    seal(&dlg.render(), data, refs)
}

/// Patch HLSKULL.DLG, or the dialogue under this option's own earlier patch,
/// with `refs[0..22]`.
pub fn patch_hlskull(data: &[u8], refs: &BTreeMap<i64, i64>) -> Result<Vec<u8>> {
    patch_hlskull_dialogue(&original_dialogue("hlskull.dlg", data)?, refs)
}

/// One `re.finditer` match of the createEntry pattern: (start, end,
/// indentation, title, newline).
struct Entry<'a> {
    start: usize,
    end: usize,
    indent: &'a [u8],
    title: &'a [u8],
    newline: &'a [u8],
}

fn skip_blank(data: &[u8], mut at: usize) -> usize {
    while at < data.len() && (data[at] == b' ' || data[at] == b'\t') {
        at += 1;
    }
    at
}

fn literal(data: &[u8], at: usize, text: &[u8]) -> Option<usize> {
    data[at..].starts_with(text).then_some(at + text.len())
}

/// `re.finditer(rb"(?m)^([ \t]*)createEntry[ \t]*\([ \t]*(\d+),[ \t]*-1,[ \t]*"
/// + ref + rb",[ \t]*\{\},[ \t]*nil[ \t]*\)[ \t]*(\r?\n)", lua)`. Every element
/// is followed by a character its repetition cannot match, so the greedy
/// scan below is the regex's only match at each line start.
fn entries(lua: &[u8], reference: u32) -> Vec<Entry<'_>> {
    let reference = reference.to_string();
    let mut result = Vec::new();
    let mut start = 0;
    while start <= lua.len() {
        if !is_line_start(lua, start) {
            start += 1;
            continue;
        }
        let matched = (|| {
            let indent_end = skip_blank(lua, start);
            let at = literal(lua, indent_end, b"createEntry")?;
            let at = literal(lua, skip_blank(lua, at), b"(")?;
            let title_start = skip_blank(lua, at);
            let mut at = title_start;
            while at < lua.len() && lua[at].is_ascii_digit() {
                at += 1;
            }
            if at == title_start {
                return None;
            }
            let title_end = at;
            let at = literal(lua, at, b",")?;
            let at = literal(lua, skip_blank(lua, at), b"-1,")?;
            let at = literal(lua, skip_blank(lua, at), reference.as_bytes())?;
            let at = literal(lua, at, b",")?;
            let at = literal(lua, skip_blank(lua, at), b"{},")?;
            let at = literal(lua, skip_blank(lua, at), b"nil")?;
            let at = literal(lua, skip_blank(lua, at), b")")?;
            let newline_start = skip_blank(lua, at);
            let end = literal(lua, newline_start, b"\r\n").or_else(|| literal(lua, newline_start, b"\n"))?;
            Some(Entry {
                start,
                end,
                indent: &lua[start..indent_end],
                title: &lua[title_start..title_end],
                newline: &lua[newline_start..end],
            })
        })();
        match matched {
            Some(entry) => {
                start = entry.end.max(start + 1);
                result.push(entry);
            }
            None => start += 1,
        }
    }
    result
}

/// `len(re.findall(rb"(?m)^[ \t]*createQuest[ \t]*\([ \t]*" + title +
/// rb"[ \t]*\)", data))`.
fn quest_count(data: &[u8], title: &[u8]) -> usize {
    let mut count = 0;
    let mut start = 0;
    while start <= data.len() {
        if !is_line_start(data, start) {
            start += 1;
            continue;
        }
        let matched = (|| {
            let at = literal(data, skip_blank(data, start), b"createQuest")?;
            let at = literal(data, skip_blank(data, at), b"(")?;
            let at = literal(data, skip_blank(data, at), title)?;
            literal(data, skip_blank(data, at), b")")
        })();
        match matched {
            Some(end) => {
                count += 1;
                start = end.max(start + 1);
            }
            None => start += 1,
        }
    }
    count
}

/// Register the appended journal under the installed Kangaxx quest title.
///
/// The title is the quest of the original state 10 journal entry. Where the
/// journal table has no such quest, or already lists the new entry, it stays
/// as it is: the entry then shows without that title.
pub fn patch_kangaxx_journal(lua: &[u8], patched_dialogue: &[u8]) -> Result<Vec<u8>> {
    let original = original_dialogue("hlskull.dlg", patched_dialogue)?;
    if original == patched_dialogue {
        return Ok(lua.to_vec());
    }
    let old = Dialogue::new(&original, "HLSKULL")?;
    let new = Dialogue::new(patched_dialogue, "HLSKULL")?;
    let index_error = || Error::value("list index out of range");
    let old_first = u32_le(old.states.get(10).ok_or_else(index_error)?, 4) as usize;
    let new_first = u32_le(new.states.get(10).ok_or_else(index_error)?, 4) as usize;
    let old_ref = u32_le(old.transitions.get(old_first).ok_or_else(index_error)?, 8);
    let new_ref = u32_le(new.transitions.get(new_first + 1).ok_or_else(index_error)?, 8);
    if !entries(lua, new_ref).is_empty() {
        return Ok(lua.to_vec());
    }
    for anchor in entries(lua, old_ref) {
        if quest_count(&lua[..anchor.start], anchor.title) > 0 {
            let entry = [
                anchor.indent,
                b"createEntry    ( ",
                anchor.title,
                b", -1, ",
                new_ref.to_string().as_bytes(),
                b", {}, nil )",
                anchor.newline,
            ]
            .concat();
            return Ok([&lua[..anchor.end], &entry, &lua[anchor.end..]].concat());
        }
    }
    Ok(lua.to_vec())
}

const CRYPTS: [(&str, &str); 2] = [("crypt526.bcs", "AR0526"), ("crypt202.bcs", "AR0202")];
/// Global(), trigger.ids 0x400F.
const GLOBAL: i64 = 16399;
/// SetGlobal(), action.ids.
const SET_GLOBAL: i64 = 30;
/// DisplayStringHead(), action.ids.
const DISPLAY_STRING_HEAD: i64 = 269;

fn crypt_area(name: &str) -> Result<&'static str> {
    CRYPTS
        .iter()
        .find(|(crypt, _)| *crypt == name)
        .map(|(_, area)| *area)
        .ok_or_else(|| Error::profile("Unsupported original crypt script"))
}

fn nobody(nl: &[u8]) -> Vec<u8> {
    [b"0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB" as &[u8], nl].concat()
}

fn trigger(value: &[u8], nl: &[u8]) -> Vec<u8> {
    [b"TR" as &[u8], nl, value, nl, &nobody(nl), b"TR", nl].concat()
}

/// DisplayStringHead(Myself,`reference`) as the compiler writes it.
fn display(reference: i64, nl: &[u8]) -> Vec<u8> {
    [
        b"AC" as &[u8],
        nl,
        b"269OB",
        nl,
        &nobody(nl),
        b"OB",
        nl,
        b"0 0 0 0 0 0 0 1 0 0 0 0 \"\"OB",
        nl,
        b"OB",
        nl,
        &nobody(nl),
        reference.to_string().as_bytes(),
        b" 0 0 0 0\"\" \"\" AC",
        nl,
    ]
    .concat()
}

/// Whether a block tests Global("FLPR_KANGAXX","GLOBAL",1) (or its negation,
/// for not `selected`).
fn guarded(triggers: &[Trigger], selected: bool) -> bool {
    let name = [b"GLOBAL" as &[u8], KANGAXX_GLOBAL.as_bytes()].concat();
    triggers.iter().any(|trigger| {
        trigger.opcode == GLOBAL
            && trigger.value == 1
            && trigger.negated != selected
            && trigger.strings[0].to_ascii_uppercase() == name
    })
}

/// Put the ward stone's two blocks before the crypt block that opens it on
/// the first click (`_crypt_patch`).
///
/// That block tests the area's UsedCrypt variable for 0; it is found by its
/// meaning, wherever other mods moved it. It stays for other campaigns.
fn crypt_patch(data: &[u8], area: &str, refs: &BTreeMap<i64, i64>) -> Result<Vec<u8>> {
    refs_valid(refs, [1500, 1501])?;
    let label = format!("CRYPT{}.BCS", &area[3..]);
    let variable = format!("{area}UsedCrypt").to_ascii_uppercase().into_bytes();
    let (script, found) = naming(&label, || {
        let script = script_blocks(data)?;
        let nl = script.newline;
        let mut found = None;
        for (index, block) in script.blocks.iter().enumerate() {
            let (head, conditions, response) = block_parts(block, nl)?;
            if block_triggers(&conditions, nl)?.iter().any(|trigger| {
                trigger.opcode == GLOBAL
                    && trigger.value == 0
                    && !trigger.negated
                    && trigger.strings[0].to_ascii_uppercase() == variable
            }) {
                let actions = block_actions(&response, nl)?;
                found = Some((index, head, conditions, response, actions));
                break;
            }
        }
        Ok((script, found))
    })?;
    let Some((index, head, conditions, response, actions)) = found else {
        return Err(Error::profile(format!("{label} has no block that opens the crypt on the first click")));
    };
    if actions.is_empty() {
        return Err(Error::profile(format!("{label} has no action in the block that opens the crypt")));
    }
    let nl = script.newline;
    let boundary = [b"CO" as &[u8], nl].concat();
    // PartyHasItem, trigger.ids 0x4042.
    let ward = trigger(b"16450 0 0 0 0 \"flrward1\" \"\" OB", nl);
    let quest = trigger(b"16399 1 0 0 0 \"GLOBALKangaxxQuest\" \"\" OB", nl);
    let guard = global_guard(KANGAXX_GLOBAL, true, nl)?;
    let excluded_guard = global_guard(KANGAXX_GLOBAL, false, nl)?;
    // TakePartyItem("flrward1").
    let mut take = [b"AC" as &[u8], nl, b"116OB", nl, &nobody(nl)].concat();
    for _ in 0..2 {
        take.extend([b"OB" as &[u8], nl, &nobody(nl)].concat());
    }
    take.extend([b"0 0 0 0 0\"flrward1\" \"\" AC" as &[u8], nl].concat());
    // The stone is taken right after the block marks the crypt used, or
    // first; the block's first DisplayStringHead shows the opened text, or it
    // is added.
    let advance = actions.iter().find(|action| {
        action.opcode == SET_GLOBAL && action.integer == 1 && action.strings[0].to_ascii_uppercase() == variable
    });
    let shown = actions.iter().find(|action| action.opcode == DISPLAY_STRING_HEAD);
    let at = advance.map_or(actions[0].start, |action| action.end);
    let mut edits: Vec<(usize, usize, Vec<u8>)> = vec![(at, at, take)];
    match shown {
        None => {
            let end = actions[actions.len() - 1].end;
            edits.push((end, end, display(refs[&1501], nl)));
        }
        Some(action) => {
            // The action's parameter line, whose first number is the text.
            let line = rfind_bytes(&response, nl, action.start, action.end - nl.len())
                .ok_or_else(|| Error::value("subsection not found"))?
                + nl.len();
            let mut end = line + usize::from(response.get(line) == Some(&b'-'));
            while response.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            edits.push((line, end, refs[&1501].to_string().into_bytes()));
        }
    }
    edits.sort();
    let mut selected_response = response.clone();
    for (start, end, value) in edits.into_iter().rev() {
        selected_response = [&selected_response[..start], &value, &selected_response[end..]].concat();
    }
    let selected =
        [head.as_slice(), &boundary, &conditions, &guard, &ward, &quest, &boundary, &selected_response].concat();
    let excluded = [head.as_slice(), &boundary, &conditions, &excluded_guard, &boundary, &response].concat();
    // The first action follows RESPONSE's weight directly (100AC).
    let blocked_response =
        [b"RS" as &[u8], nl, b"RE", nl, b"100", &display(refs[&1500], nl), b"RE", nl, b"RS", nl, b"CR", nl].concat();
    // OR, trigger.ids 0x4089.
    let mut either_missing = trigger(b"16521 2 0 0 0 \"\" \"\" OB", nl);
    either_missing.extend(replace_bytes(&ward, b"16450 0 0 ", b"16450 0 1 ", Some(1)));
    either_missing.extend(replace_bytes(&quest, b"16399 1 0 ", b"16399 1 1 ", Some(1)));
    let blocked = [head.as_slice(), &boundary, &conditions, &guard, &either_missing, &boundary, &blocked_response].concat();
    let mut out = script.prefix.clone();
    for block in &script.blocks[..index] {
        out.extend_from_slice(block);
    }
    out.extend([blocked, selected, excluded].concat());
    for block in &script.blocks[index + 1..] {
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&script.suffix);
    Ok(out)
}

/// The script under this option's own patch, found by its meaning; `None`
/// when no block tests the flag (`_recover_crypt`).
///
/// The patch puts the sealed and the opened crypt under the campaign flag
/// and the original block under its negation. Blocks that test the flag set
/// go, a block that tests it clear loses that test, wherever other mods moved
/// or changed them.
fn recover_crypt(data: &[u8]) -> Result<Option<Vec<u8>>> {
    let recovered = (|| -> Result<Option<Vec<u8>>> {
        let script = script_blocks(data)?;
        let nl = script.newline;
        let (mut found, mut kept) = (false, Vec::new());
        for block in &script.blocks {
            let (head, mut conditions, response) = block_parts(block, nl)?;
            let triggers = block_triggers(&conditions, nl)?;
            if guarded(&triggers, true) {
                found = true;
            } else if guarded(&triggers, false) {
                found = true;
                for trigger in triggers.iter().rev() {
                    if guarded(std::slice::from_ref(trigger), false) {
                        conditions.drain(trigger.start..trigger.end);
                    }
                }
                kept.push([head.as_slice(), b"CO", nl, &conditions, b"CO", nl, &response].concat());
            } else {
                kept.push(block.clone());
            }
        }
        if !found {
            return Ok(None);
        }
        Ok(Some([script.prefix.clone(), kept.concat(), script.suffix.clone()].concat()))
    })();
    match recovered {
        Err(error) if error.kind == ErrorKind::Profile => Ok(None),
        other => other,
    }
}

/// The crypt script without this option's own earlier patch; any other bytes
/// are the original.
pub fn original_crypt(name: &str, data: &[u8]) -> Result<Vec<u8>> {
    crypt_area(name)?;
    Ok(recover_crypt(data)?.unwrap_or_else(|| data.to_vec()))
}

/// Patch a crypt script, or the script under this option's own earlier
/// patch, with refs 1500 and 1501.
pub fn patch_crypt(name: &str, data: &[u8], refs: &BTreeMap<i64, i64>) -> Result<Vec<u8>> {
    crypt_patch(&original_crypt(name, data)?, crypt_area(name)?, refs)
}

/// Whether `data`, the game's file of one of `KANGAXX_RESOURCES`, carries
/// this option's own patch (`kangaxx_own_patch`).
///
/// `patch_hlskull` and `patch_crypt` recognise it in the file as it is,
/// whatever other mods changed there since, and patch that file again; the
/// export takes such a file as its own, whatever the scan read before Apply
/// wrote it.
pub fn kangaxx_own_patch(resource: &str, data: &[u8]) -> Result<bool> {
    let original = match resource {
        "dlg:hlskull" => original_dialogue("hlskull.dlg", data)?,
        "bcs:crypt526" => original_crypt("crypt526.bcs", data)?,
        "bcs:crypt202" => original_crypt("crypt202.bcs", data)?,
        _ => return Err(Error::profile("Unsupported original-option resource")),
    };
    Ok(original != data)
}

/// Original copy/ward.itm with component-520 name, descriptions and icon.
pub fn ward_item(refs: &BTreeMap<i64, i64>) -> Result<Vec<u8>> {
    refs_valid(refs, [1502, 1503, 1504])?;
    let mut item = crate::data::file("copy/ward.itm").expect("embedded copy/ward.itm").to_vec();
    for (offset, key) in [(8, 1503), (12, 1503), (0x50, 1504), (0x54, 1502)] {
        put_u32(&mut item, offset, refs[&key] as u32);
    }
    item[0x3A..0x42].copy_from_slice(b"flrward1");
    Ok(item)
}

/// Return selected patched resources and the game text, leaving file writes
/// to caller.
///
/// Input resource keys are lowercase filenames. Kangaxx needs HLSKULL.DLG and
/// CRYPT526/CRYPT202.BCS. Generated ward ITM/BAM are included in Kangaxx
/// output, in the reference's order. Kangaxx's texts are in the game's
/// `language` where CIR has all of them, otherwise in English, with their
/// female wordings in dialogf.tlk. The caller sets the campaign flag
/// explicitly.
pub fn prepare_quest_options(
    resources: &BTreeMap<String, Vec<u8>>,
    text: &GameText,
    kangaxx: bool,
    language: &str,
) -> Result<(Patches, GameText)> {
    let mut output = Vec::new();
    let mut text = text.clone();
    let resource = |name: &str| -> Result<&Vec<u8>> {
        resources.get(name).ok_or_else(|| Error::profile(format!("Original quest option requires {name}")))
    };
    if kangaxx {
        let wanted = kangaxx_lines();
        let found = crate::translations::option_lines(language, &wanted)?;
        let values: Vec<(String, String)> = wanted.iter().map(|line| found[line].clone()).collect();
        let (updated, refs) = text.append(&values)?;
        text = updated;
        let (mut dialogue_refs, mut item_refs) = (BTreeMap::new(), BTreeMap::new());
        for ((file, key), number) in wanted.iter().zip(refs) {
            let refs = if file == "hlskull.tra" { &mut dialogue_refs } else { &mut item_refs };
            refs.insert(*key, i64::from(number));
        }
        output.push(("hlskull.dlg".to_string(), patch_hlskull(resource("hlskull.dlg")?, &dialogue_refs)?));
        for name in ["crypt526.bcs", "crypt202.bcs"] {
            output.push((name.to_string(), patch_crypt(name, resource(name)?, &item_refs)?));
        }
        output.push(("flrward1.itm".to_string(), ward_item(&item_refs)?));
        output.push((
            "flrward1.bam".to_string(),
            crate::data::file("copy/flrward1.bam").expect("embedded copy/flrward1.bam").to_vec(),
        ));
    }
    Ok((output, text))
}
