//! Python-recorded parity cases for the `quest_options` scenario (which also
//! holds the `quest_rewards` helper cases; see
//! `configurator/parity/patchers/generate.py`), and the reference's
//! `tests/test_quest_options.py` on the same synthetic resources.

mod common;

use cir_config::game_text::GameText;
use cir_config::json::Value;
use cir_config::quest_options::prepare_quest_options;
use cir_config::quest_rewards::quests;
use common::builders::{make_tlk, u32s};
use std::collections::BTreeMap;

const SCENARIO: &str = "quest_options";

#[test]
fn matches_the_reference() {
    common::run(SCENARIO);
}

/// `dialogue_fixture(name)`.
pub fn dialogue_fixture(name: &str) -> Vec<u8> {
    dialogue_fixture_with(name, b"SetGlobal(\"KangaxxQuest\",\"GLOBAL\",1)\r\n")
}

/// `dialogue_fixture(name, action)`.
pub fn dialogue_fixture_with(name: &str, action: &[u8]) -> Vec<u8> {
    let kangaxx = name == "hlskull.dlg";
    let count = if kangaxx { 16 } else { 10 };
    let mut resource = name.split('.').next().unwrap().to_ascii_uppercase().into_bytes();
    resource.resize(8, 0);
    let (mut states, mut transitions): (Vec<u8>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
    for index in 0..count {
        let first = transitions.len() as u32;
        let n = if kangaxx { 2 } else if index == 0 { 3 } else { 1 };
        for ordinal in 0..n {
            let target = if kangaxx && (index == 5 || index == 6) {
                8
            } else if !kangaxx && index == 5 {
                6
            } else {
                0
            };
            let mut row;
            if kangaxx && index == 10 && ordinal == 0 {
                row = u32s(&[92, 0xFFFF_FFFF, 54293, 0, 0]);
                row.extend([0; 8]);
                row.extend(u32s(&[0]));
            } else {
                row = u32s(&[0, 0xFFFF_FFFF, 0, 0, 0]);
                row.extend(&resource);
                row.extend(u32s(&[target]));
            }
            transitions.push(row);
        }
        states.extend(u32s(&[500 + index, first, n, 0xFFFF_FFFF]));
    }
    let mut data = b"DLG V1.0".to_vec();
    data.resize(0x34, 0);
    let so = data.len() as u32;
    data.extend(&states);
    let to = data.len() as u32;
    data.extend(transitions.concat());
    let text = data.len() as u32;
    data.extend(action);
    let ao = data.len() as u32;
    data.extend(u32s(&[text, action.len() as u32]));
    let header = u32s(&[(states.len() / 16) as u32, so, transitions.len() as u32, to, ao, 0, ao, 0, ao, 1]);
    data[8..48].copy_from_slice(&header);
    data
}

/// `crypt_fixture(area)`: one ward block followed by five later blocks.
pub fn crypt_fixture(area: &str) -> Vec<u8> {
    let empty = "0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB\n";
    let trigger = |value: &str| format!("TR\n{value}\n{empty}TR\n");
    let action = |opcode: u32, args: &str, myself: bool| {
        let object = if myself { "0 0 0 0 0 0 0 1 0 0 0 0 \"\"OB\n" } else { empty };
        format!("AC\n{opcode}OB\n{empty}OB\n{object}OB\n{empty}{args} AC\n")
    };
    let first = format!(
        "CR\nCO\n{}{}{}CO\nRS\nRE\n100{}{}RE\nRS\nCR\n",
        trigger("112 0 0 0 0 \"\" \"\" OB"),
        trigger("16408 12 0 0 0 \"\" \"\" OB"),
        trigger(&format!("16399 0 0 0 0 \"{area}UsedCrypt\" \"\" OB")),
        action(30, &format!("1 0 0 0 0\"{area}UsedCrypt\" \"\""), false),
        action(269, "35858 0 0 0 0\"\" \"\"", true),
    );
    let later = format!(
        "CR\nCO\n{}CO\nRS\nRE\n100{}RE\nRS\nCR\n",
        trigger(&format!("16399 3 0 0 0 \"{area}UsedCrypt\" \"\" OB")),
        action(269, "123 0 0 0 0\"\" \"\"", true),
    );
    format!("SC\n{first}{}SC\n", later.repeat(5)).into_bytes()
}

fn resources() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("hlskull.dlg".to_string(), dialogue_fixture("hlskull.dlg")),
        ("crypt526.bcs".to_string(), crypt_fixture("AR0526")),
        ("crypt202.bcs".to_string(), crypt_fixture("AR0202")),
    ])
}

#[test]
fn no_selected_options_changes_nothing() {
    let original = GameText { male: make_tlk(&["old"]), female: Some(make_tlk(&["old"])) };
    assert_eq!(prepare_quest_options(&BTreeMap::new(), &original, false, "en_us").unwrap(), (Vec::new(), original.clone()));
    assert_eq!(prepare_quest_options(&BTreeMap::new(), &original, false, "de_de").unwrap(), (Vec::new(), original.clone()));
}

/// The data the reference's Lua guard test (test_postinstall_quest_rewards)
/// feeds `FLPRScript.lua` from QUESTS; the Lua runtime part stays with the
/// reference.
#[test]
fn quest_rewards_expose_independent_selected_and_consumed_globals() {
    let expected = [
        ("blpool", "pool", "bcs:blpool", "FLPR_QPOOL", "FLPR_XPOOL", "bcs:blpool/grant/pool-reward"),
        ("troalt", "altar", "bcs:troalt", "FLPR_QALTAR", "FLPR_XALTAR", "original-source:bg2:base:item:9"),
        ("ppbook", "book", "bcs:ppbook", "FLPR_QBOOK", "FLPR_XBOOK", "original-source:bg2:base:item:109"),
    ];
    for (name, quest, resource, selected, consumed, source) in expected {
        let spec = quests().get(name).unwrap();
        let text = |key: &str| spec.get(key).and_then(Value::as_str).unwrap();
        assert_eq!((text("quest"), text("resource"), text("selected_global"), text("consumed_global")),
                   (quest, resource, selected, consumed));
        assert_ne!(text("selected_global"), text("consumed_global"));
        assert_eq!(spec.get("source_ids").and_then(Value::as_list).unwrap()[0].as_str(), Some(source));
        let bound = cir_config::quest_rewards::quest_spec(source).unwrap();
        assert!(Value::Dict(bound).py_eq(spec));
    }
}

mod synthetic_resources {
    use super::*;
    use cir_config::py::put_u32;
    use cir_config::quest_options::{
        kangaxx_own_patch, kangaxx_problem, original_crypt, original_dialogue, patch_crypt, patch_hlskull,
        patch_kangaxx_journal, Dialogue,
    };
    use cir_config::quest_rewards::blocks;
    use cir_config::resources::Tlk;
    use cir_config::translations::{self, Texts};
    use common::builders::{contains, count, index, parse_dialogue, replace, tlk_text, u32_at, ParsedDialogue};
    use std::collections::HashMap;

    fn refs() -> BTreeMap<i64, i64> {
        (0..22).map(|index| (index, 1000 + index)).collect()
    }

    fn setup() -> BTreeMap<String, Vec<u8>> {
        common::setup(SCENARIO);
        resources()
    }

    fn trigger_of(dialogue: &ParsedDialogue, index: u32) -> &[u8] {
        &dialogue.transition_triggers[index as usize]
    }

    #[test]
    fn kangaxx_original_dialogue_choices_and_actions_remain_for_excluded_campaign() {
        let resources = setup();
        let refs = refs();
        let original = &resources["hlskull.dlg"];
        let old = parse_dialogue(original);
        let data = patch_hlskull(original, &refs).unwrap();
        let new = parse_dialogue(&data);
        assert_eq!(new.transitions[..32], old.transitions[..]);
        assert_eq!(new.actions[..old.actions.len()], old.actions[..]);
        for state in [5, 6, 10] {
            let original_row = &old.outgoing(state)[0];
            let (excluded, selected) = (&new.outgoing(state)[0], &new.outgoing(state)[1]);
            assert_eq!(
                (excluded.flags, excluded.reply, excluded.journal),
                (original_row.flags | 2, original_row.reply, original_row.journal)
            );
            assert_eq!(
                (excluded.action, &excluded.next_dialogue, excluded.next_state),
                (original_row.action, &original_row.next_dialogue, original_row.next_state)
            );
            assert_eq!(trigger_of(&new, excluded.trigger), b"!Global(\"FLPR_KANGAXX\",\"GLOBAL\",1)\r\n");
            assert_eq!(trigger_of(&new, selected.trigger), b"Global(\"FLPR_KANGAXX\",\"GLOBAL\",1)\r\n");
            if state == 5 || state == 6 {
                assert_eq!(selected.next_state, 16);
            } else {
                assert_eq!(selected.journal as i64, refs[&20]);
            }
        }
        assert_eq!(&original_dialogue("hlskull.dlg", &data).unwrap(), original);
        assert_eq!(patch_hlskull(&data, &refs).unwrap(), data);
    }

    #[test]
    fn kangaxx_new_key_dialogue_has_exact_choices_and_journal_exit() {
        let resources = setup();
        let refs = refs();
        let new = parse_dialogue(&patch_hlskull(&resources["hlskull.dlg"], &refs).unwrap());
        assert_eq!(new.states.len(), 23);
        let replies: Vec<i64> = new.outgoing(16).iter().map(|row| row.reply as i64).collect();
        assert_eq!(replies, [refs[&1], refs[&2], 56194]);
        let keys = new.outgoing(18);
        assert_eq!(keys.iter().map(|row| row.next_state).collect::<Vec<_>>(), [10, 21, 19, 20, 6]);
        assert_eq!(trigger_of(&new, keys[2].trigger), b"PartyHasItem(\"flrward1\")\r\n");
        assert_eq!(trigger_of(&new, keys[3].trigger), b"!PartyHasItem(\"flrward1\")\r\n");
        let last = &new.outgoing(22)[0];
        assert_eq!(last.flags, 92);
        assert_eq!(last.journal as i64, refs[&20]);
        assert_eq!(new.actions[last.action as usize], b"SetGlobal(\"KangaxxQuest\",\"GLOBAL\",1)\r\n");
    }

    /// BG2:EE's own HLSKULL.DLG has EET's states and transitions; only the
    /// texts of its triggers and actions differ, which the patch copies.
    #[test]
    fn kangaxx_takes_bg2ees_own_dialogue_too() {
        let resources = setup();
        let refs = refs();
        let game = dialogue_fixture_with("hlskull.dlg", b"SetGlobal(\"KangaxxQuest\",\"GLOBAL\",1)");
        let eet = parse_dialogue(&patch_hlskull(&resources["hlskull.dlg"], &refs).unwrap());
        let data = patch_hlskull(&game, &refs).unwrap();
        let new = parse_dialogue(&data);
        assert_eq!(
            (&new.states, &new.transitions, &new.transition_triggers),
            (&eet.states, &eet.transitions, &eet.transition_triggers)
        );
        assert_eq!(new.actions[0], b"SetGlobal(\"KangaxxQuest\",\"GLOBAL\",1)");
        assert_eq!(new.actions[1..], eet.actions[1..]);
        assert_eq!(original_dialogue("hlskull.dlg", &data).unwrap(), game);
        assert_eq!(patch_hlskull(&data, &refs).unwrap(), data);
        let journal: &[u8] =
            b"function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n";
        assert!(contains(&patch_kangaxx_journal(journal, &data).unwrap(), b"createEntry    ( 74458, -1, 1020, {}, nil )"));
        let mut input = resources.clone();
        input.insert("hlskull.dlg".to_string(), game.clone());
        let (output, _) = prepare_quest_options(&input, &GameText::new(make_tlk(&["old"])), true, "en_us").unwrap();
        let dialogue = &output.iter().find(|(name, _)| name == "hlskull.dlg").unwrap().1;
        assert_eq!(original_dialogue("hlskull.dlg", dialogue).unwrap(), game);
    }

    #[test]
    fn crypt_enforces_one_ward_and_quest_only_for_selected_campaign() {
        let resources = setup();
        let refs = BTreeMap::from([(1500, 100), (1501, 101)]);
        for name in ["crypt526.bcs", "crypt202.bcs"] {
            let original = &resources[name];
            let data = patch_crypt(name, original, &refs).unwrap();
            let (new, _prefix, _suffix) = blocks(&data, 8, b"\n").unwrap();
            assert!(contains(&new[0], b"16399 1 0 0 0 \"GLOBALFLPR_KANGAXX\""));
            assert!(contains(&new[0], b"16521 2 0 0 0 \"\" \"\" OB"));
            assert!(contains(&new[0], b"16450 0 1 0 0 \"flrward1\""));
            assert!(contains(&new[0], b"16399 1 1 0 0 \"GLOBALKangaxxQuest\""));
            assert!(!contains(&new[0], b"116OB"));
            assert!(contains(&new[1], b"16450 0 0 0 0 \"flrward1\""));
            assert!(contains(&new[1], b"16399 1 0 0 0 \"GLOBALKangaxxQuest\""));
            assert_eq!(count(&new[1], b"116OB"), 1);
            assert!(contains(&new[2], b"16399 1 1 0 0 \"GLOBALFLPR_KANGAXX\""));
            assert!(!contains(&new[2], b"flrward1"));
            let (old, _, _) = blocks(original, 6, b"\n").unwrap();
            assert_eq!(new[3..], old[1..]);
            assert_eq!(&original_crypt(name, &data).unwrap(), original);
            assert_eq!(patch_crypt(name, &data, &refs).unwrap(), data);
        }
    }

    #[test]
    fn complete_prepare_uses_authored_last_ward_text_and_is_idempotent() {
        let resources = setup();
        let (output, text) = prepare_quest_options(&resources, &GameText::new(make_tlk(&["old"])), true, "en_us").unwrap();
        let mut names: Vec<&str> = output.iter().map(|(name, _)| name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["crypt202.bcs", "crypt526.bcs", "flrward1.bam", "flrward1.itm", "hlskull.dlg"]);
        assert_eq!(text.female, None);
        let ward = &output.iter().find(|(name, _)| name == "flrward1.itm").unwrap().1;
        assert_eq!(&ward[0x3A..0x42], b"flrward1");
        assert_eq!(tlk_text(&text.male, u32_at(ward, 8)).as_deref(), Some("Ward Stone"));
        let description = tlk_text(&text.male, u32_at(ward, 0x54)).unwrap();
        assert!(description.starts_with("The cardinal points"), "{description}");
        let again_input: BTreeMap<String, Vec<u8>> = output.iter().cloned().collect();
        assert_eq!(prepare_quest_options(&again_input, &text, true, "en_us").unwrap(), (output, text));
    }

    /// German and Polish games get their own texts, a female protagonist her
    /// wording in dialogf.tlk; any other language gets the English ones.
    #[test]
    fn kangaxx_texts_are_the_games_language_or_english() {
        let resources = setup();
        let prepared = |language: &str| {
            let start = GameText { male: make_tlk(&["old"]), female: Some(make_tlk(&["old (f)"])) };
            let (output, text) = prepare_quest_options(&resources, &start, true, language).unwrap();
            let female = text.female.clone().unwrap();
            let count = Tlk::new(text.male.clone()).unwrap().count;
            assert_eq!(Tlk::new(female.clone()).unwrap().count, count);
            let appended: Vec<(String, String)> = (1..count)
                .map(|number| (tlk_text(&text.male, number).unwrap(), tlk_text(&female, number).unwrap()))
                .collect();
            let ward = &output.iter().find(|(name, _)| name == "flrward1.itm").unwrap().1;
            (tlk_text(&text.male, u32_at(ward, 8)).unwrap(), appended)
        };
        let lines = |language: &str| -> (Texts, Texts) {
            (translations::texts(language, "hlskull.tra").unwrap(), translations::texts(language, "in-game.tra").unwrap())
        };
        for (language, name, own) in [
            ("de_DE", Some("Bannstein"), "de_DE"),
            ("pl_PL", None, "pl_PL"),
            ("es_ES", Some("Ward Stone"), "en_US"),
            ("default", Some("Ward Stone"), "en_US"),
        ] {
            let (ward, appended) = prepared(language);
            let (dialogue, items) = lines(own);
            // Each text once (two of the conversation's replies read the same).
            let mut expected: Vec<(String, String)> = Vec::new();
            for text in (0..22).map(|key| &dialogue[&key]).chain((1500..1505).map(|key| &items[&key])) {
                if !expected.contains(text) {
                    expected.push(text.clone());
                }
            }
            assert_eq!(appended, expected, "{language}");
            assert_eq!(ward, items[&1503].0, "{language}");
            if let Some(name) = name {
                assert_eq!(ward, name);
            }
        }
        // Polish addresses a female protagonist differently in four lines.
        let polish: Vec<i64> =
            lines("pl_PL").0.iter().filter(|(_, (male, female))| male != female).map(|(key, _)| *key).collect();
        assert_eq!(polish, [4, 7, 16, 20]);
        assert!(prepared("pl_PL").1.contains(&lines("pl_PL").0[&4]));
    }

    #[test]
    fn new_kangaxx_journal_joins_existing_quest() {
        let resources = setup();
        let dialogue = patch_hlskull(&resources["hlskull.dlg"], &refs()).unwrap();
        let original: &[u8] =
            b"function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n";
        let patched = patch_kangaxx_journal(original, &dialogue).unwrap();
        assert!(contains(&patched, b"createEntry    ( 74458, -1, 1020, {}, nil )"));
        assert_eq!(patch_kangaxx_journal(&patched, &dialogue).unwrap(), patched);
        assert_eq!(replace(&patched, b"\tcreateEntry    ( 74458, -1, 1020, {}, nil )\r\n", b"", None), original);
    }

    /// The new entry then shows without the quest's title; nothing stops.
    #[test]
    fn journal_table_without_the_quest_or_with_the_entry_stays_as_it_is() {
        let resources = setup();
        let dialogue = patch_hlskull(&resources["hlskull.dlg"], &refs()).unwrap();
        let quest: &[u8] = b"function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n";
        for lua in [
            // No entry of the original journal text.
            [quest, b"end\r\n"].concat(),
            // No quest title.
            b"\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\n".to_vec(),
            [quest, b"\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\ncreateEntry ( 9, -1, 1020, {}, nil )\r\n"].concat(),
        ] {
            assert_eq!(patch_kangaxx_journal(&lua, &dialogue).unwrap(), lua, "{}", String::from_utf8_lossy(&lua));
        }
        // Two entries of the original text: the first one with a quest title.
        let twice =
            [b"\tcreateEntry ( 1, -1, 54293, {}, nil )\r\n" as &[u8], quest, b"\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n"]
                .concat();
        assert!(contains(
            &patch_kangaxx_journal(&twice, &dialogue).unwrap(),
            b"\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\n\tcreateEntry    ( 74458, -1, 1020, {}, nil )\r\n"
        ));
    }

    fn problem(changed: &[(&str, Vec<u8>)]) -> Option<String> {
        let resources = resources();
        let mut found: HashMap<String, Vec<u8>> = HashMap::from([
            ("dlg:hlskull".to_string(), resources["hlskull.dlg"].clone()),
            ("bcs:crypt526".to_string(), resources["crypt526.bcs"].clone()),
            ("bcs:crypt202".to_string(), resources["crypt202.bcs"].clone()),
        ]);
        for (resource, data) in changed {
            found.insert(resource.to_string(), data.clone());
        }
        let present = found.clone();
        kangaxx_problem(|resource| present.contains_key(resource).then(String::new), |_| Ok(found)).unwrap()
    }

    /// We overwrite: a dialogue other mods changed (more states, an
    /// interjection, other texts) gets the option's branches and key states
    /// after its own, and its additions stay.
    #[test]
    fn another_mods_dialogue_gets_the_same_decided_branches() {
        setup();
        let refs = refs();
        let mut dlg =
            Dialogue::new(&dialogue_fixture_with("hlskull.dlg", b"SetGlobal(\"KangaxxQuest\",\"GLOBAL\",2)"), "HLSKULL").unwrap();
        let rows = vec![dlg.transition(None, None, "", "SetGlobal(\"ModVar\",\"GLOBAL\",1)", None).unwrap()];
        let interjection = dlg.state(9999, rows) as u32;
        let (first, count) = (u32_at(&dlg.states[4], 4) as usize, u32_at(&dlg.states[4], 8) as usize);
        let mut rows = dlg.transitions[first..first + count].to_vec();
        rows.push(dlg.transition(Some(interjection), Some(777), "Global(\"X\",\"GLOBAL\",0)", "", None).unwrap());
        let (at, length) = (dlg.transitions.len() as u32, rows.len() as u32);
        put_u32(&mut dlg.states[4], 4, at);
        put_u32(&mut dlg.states[4], 8, length);
        dlg.transitions.extend(rows);
        // The journal transition carries no journal entry in this version.
        let journal = u32_at(&dlg.states[10], 4) as usize;
        put_u32(&mut dlg.transitions[journal], 0, 0x0C);
        put_u32(&mut dlg.transitions[journal], 4, 0);
        let modded = dlg.render();
        let old = parse_dialogue(&modded);
        let data = patch_hlskull(&modded, &refs).unwrap();
        let new = parse_dialogue(&data);
        let base = old.states.len();
        assert_eq!(new.states.len(), base + 7);
        assert_eq!(new.states[4], old.states[4]);
        assert_eq!(new.outgoing(4), old.outgoing(4));
        for state in [5, 6, 10] {
            let original = &old.outgoing(state)[0];
            let (excluded, selected) = (&new.outgoing(state)[0], &new.outgoing(state)[1]);
            assert_eq!(
                (excluded.action, &excluded.next_dialogue, excluded.next_state),
                (original.action, &original.next_dialogue, original.next_state)
            );
            assert_eq!(&new.transition_triggers[selected.trigger as usize], b"Global(\"FLPR_KANGAXX\",\"GLOBAL\",1)\r\n");
            if state == 5 || state == 6 {
                assert_eq!(selected.next_state as usize, base);
            } else {
                assert_eq!((selected.flags & 0x1D0, selected.journal as i64), (0x50, refs[&20]));
                assert_eq!(
                    (excluded.flags, excluded.reply, excluded.journal),
                    (original.flags | 2, original.reply, original.journal)
                );
            }
        }
        let keys: Vec<usize> = new.outgoing(base + 2).iter().map(|row| row.next_state as usize).collect();
        assert_eq!(keys, [10, base + 5, base + 3, base + 4, 6]);
        assert_eq!(original_dialogue("hlskull.dlg", &data).unwrap(), modded);
        assert_eq!(patch_hlskull(&data, &refs).unwrap(), data);
        assert_eq!(problem(&[("dlg:hlskull", modded)]), None);
    }

    /// Bytes changed in the option's own earlier patch: the dialogue is
    /// patched as it is now, and the result is the decided one again.
    #[test]
    fn changed_own_patch_bytes_still_give_the_decided_result() {
        let resources = setup();
        let original = &resources["hlskull.dlg"];
        let dlg = patch_hlskull(original, &refs()).unwrap();
        for offset in [0x34, original.len() + 3, dlg.len() - 1] {
            let mut changed = dlg.clone();
            changed[offset] ^= 1;
            let data = patch_hlskull(&changed, &refs()).unwrap();
            let new = parse_dialogue(&data);
            for state in [5, 6, 10] {
                let guards: Vec<&[u8]> = new
                    .outgoing(state)
                    .iter()
                    .filter(|row| row.flags & 2 != 0)
                    .map(|row| new.transition_triggers[row.trigger as usize].as_slice())
                    .collect();
                assert_eq!(
                    guards,
                    [b"!Global(\"FLPR_KANGAXX\",\"GLOBAL\",1)\r\n".as_slice(), b"Global(\"FLPR_KANGAXX\",\"GLOBAL\",1)\r\n"],
                    "{offset} {state}"
                );
            }
            assert_eq!(new.states.len(), 23, "{offset}");
            assert_eq!(patch_hlskull(&data, &refs()).unwrap(), data, "{offset}");
        }
    }

    /// `mod_rewrite(data, interjection)`: `data` as another mod writes it back
    /// after its own changes, as WeiDU's EXTEND_BOTTOM, ADD_TRANS_TRIGGER and
    /// ADD_TRANS_ACTION do: the same replies in new tables, without the
    /// recovery trailer.
    fn mod_rewrite(data: &[u8], interjection: bool) -> Vec<u8> {
        let mut dlg = Dialogue::new(data, "HLSKULL").unwrap();
        let rows = |dlg: &Dialogue, state: usize| {
            let first = u32_at(&dlg.states[state], 4) as usize;
            first..first + u32_at(&dlg.states[state], 8) as usize
        };
        if interjection {
            let exit = vec![dlg.transition(None, None, "", "SetGlobal(\"ModVar\",\"GLOBAL\",1)", None).unwrap()];
            let added = dlg.state(9999, exit) as u32;
            let mut new = dlg.transitions[rows(&dlg, 5)].to_vec();
            new.push(dlg.transition(Some(added), Some(777), "False()", "", None).unwrap());
            let (at, length) = (dlg.transitions.len() as u32, new.len() as u32);
            put_u32(&mut dlg.states[5], 4, at);
            put_u32(&mut dlg.states[5], 8, length);
            dlg.transitions.extend(new);
        }
        for index in rows(&dlg, 6) {
            let (flags, trigger) = (u32_at(&dlg.transitions[index], 0), u32_at(&dlg.transitions[index], 12) as usize);
            let prior = if flags & 2 != 0 { dlg.triggers[trigger].clone() } else { Vec::new() };
            dlg.triggers.push([prior.as_slice(), b"Global(\"ModGate\",\"GLOBAL\",0)\r\n"].concat());
            let last = dlg.triggers.len() as u32 - 1;
            put_u32(&mut dlg.transitions[index], 0, flags | 2);
            put_u32(&mut dlg.transitions[index], 12, last);
        }
        for index in rows(&dlg, 10) {
            let (flags, action) = (u32_at(&dlg.transitions[index], 0), u32_at(&dlg.transitions[index], 16) as usize);
            let prior = if flags & 4 != 0 { dlg.actions[action].clone() } else { Vec::new() };
            dlg.actions.push([b"SetGlobal(\"ModVar\",\"GLOBAL\",2)\r\n" as &[u8], &prior].concat());
            let last = dlg.actions.len() as u32 - 1;
            put_u32(&mut dlg.transitions[index], 0, flags | 4);
            put_u32(&mut dlg.transitions[index], 16, last);
        }
        dlg.render()
    }

    /// Another mod rewrote the patched dialogue, which drops the recovery
    /// trailer, and changed it: Apply branches each reply once again, keeps
    /// the mod's changes and leads to new key states. The BG2:EE lab of
    /// 2026-11-23 had the old patch under the new one; the parity cases
    /// cover that input.
    #[test]
    fn a_rewritten_own_patch_is_replaced_once() {
        let resources = setup();
        let guard: &[u8] = b"Global(\"FLPR_KANGAXX\",\"GLOBAL\",1)\r\n";
        let gate: &[u8] = b"Global(\"ModGate\",\"GLOBAL\",0)\r\n";
        let moved: BTreeMap<i64, i64> = (0..22).map(|index| (index, 2000 + index)).collect();
        let patched = patch_hlskull(&resources["hlskull.dlg"], &refs()).unwrap();
        for (interjection, keys) in [(true, 24usize), (false, 16)] {
            let modded = mod_rewrite(&patched, interjection);
            let data = patch_hlskull(&modded, &moved).unwrap();
            let new = parse_dialogue(&data);
            assert_eq!(new.states.len(), keys + 7, "{interjection}");
            for (state, prior) in [(5, b"" as &[u8]), (6, gate), (10, b"")] {
                let replies = new.outgoing(state);
                let (excluded, selected) = (&replies[0], &replies[1]);
                assert_eq!(trigger_of(&new, excluded.trigger), [prior, b"!", guard].concat(), "{interjection} {state}");
                assert_eq!(trigger_of(&new, selected.trigger), [prior, guard].concat(), "{interjection} {state}");
                let flagged = replies
                    .iter()
                    .filter(|row| row.flags & 2 != 0 && contains(trigger_of(&new, row.trigger), guard))
                    .count();
                assert_eq!(flagged, 2, "{interjection} {state}");
                if state == 10 {
                    assert_eq!(selected.journal as i64, moved[&20]);
                    for row in replies.iter() {
                        assert!(new.actions[row.action as usize].starts_with(b"SetGlobal(\"ModVar\",\"GLOBAL\",2)\r\n"));
                    }
                } else {
                    assert_eq!(selected.next_state as usize, keys, "{interjection} {state}");
                }
            }
            let rest: Vec<(u32, u32)> = new.outgoing(5)[2..].iter().map(|row| (row.reply, row.next_state)).collect();
            let mut expected = vec![(0xFFFF_FFFF, 8)];
            if interjection {
                expected.push((777, 23));
            }
            assert_eq!(rest, expected);
            let texts: Vec<i64> = new.outgoing(keys).iter().map(|row| row.reply as i64).collect();
            assert_eq!(texts, [moved[&1], moved[&2], 56194]);
            assert_eq!(patch_hlskull(&data, &moved).unwrap(), data);
            let original = original_dialogue("hlskull.dlg", &data).unwrap();
            assert_eq!(original_dialogue("hlskull.dlg", &modded).unwrap(), original);
            let old = parse_dialogue(&original);
            assert!(!old
                .transitions
                .iter()
                .any(|row| row.flags & 2 != 0 && contains(trigger_of(&old, row.trigger), b"FLPR_KANGAXX")));
        }
    }

    /// The scan read the quest files as the game had them before Apply wrote
    /// them; the export takes the game's file as its own while it carries the
    /// option's patch, also after another mod rewrote it. In the BG2:EE lab
    /// of 2026-11-23 the second Apply stopped with "Installed resource
    /// changed"; the parity cases cover the previous version's double patch.
    #[test]
    fn the_export_takes_a_file_with_the_options_own_patch_as_its_own() {
        let resources = setup();
        let dialogue = &resources["hlskull.dlg"];
        let patched = patch_hlskull(dialogue, &refs()).unwrap();
        let modded = mod_rewrite(&patched, true);
        for data in [&patched, &modded, &patch_hlskull(&modded, &refs()).unwrap()] {
            assert!(kangaxx_own_patch("dlg:hlskull", data).unwrap());
        }
        for data in [dialogue, &mod_rewrite(dialogue, true)] {
            assert!(!kangaxx_own_patch("dlg:hlskull", data).unwrap());
        }
        for name in ["crypt526.bcs", "crypt202.bcs"] {
            let resource = format!("bcs:{}", &name[..name.len() - 4]);
            let original = &resources[name];
            let patched = patch_crypt(name, original, &BTreeMap::from([(1500, 100), (1501, 101)])).unwrap();
            assert!(kangaxx_own_patch(&resource, &patched).unwrap(), "{name}");
            assert!(!kangaxx_own_patch(&resource, original).unwrap(), "{name}");
        }
        let error = kangaxx_own_patch("dlg:other", dialogue).unwrap_err();
        assert_eq!(error.message, "Unsupported original-option resource");
    }

    /// Another mod compiled the patched crypt script again, with its own
    /// object format and a block of its own: Apply finds its blocks by their
    /// meaning and writes them once.
    #[test]
    fn a_rewritten_own_crypt_patch_is_replaced_once() {
        let resources = setup();
        let empty = "0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB\n";
        let mod_block = format!(
            "CR\nCO\nTR\n16399 0 0 0 0 \"GLOBALModVar\" \"\" OB\n{empty}TR\nCO\nRS\nRE\n100AC\n30OB\n{empty}OB\n{empty}OB\n{empty}1 0 0 0 0\"GLOBALModVar\" \"\" AC\nRE\nRS\nCR\n"
        )
        .into_bytes();
        for name in ["crypt526.bcs", "crypt202.bcs"] {
            let original = &resources[name];
            let patched = patch_crypt(name, original, &BTreeMap::from([(1500, 100), (1501, 101)])).unwrap();
            let modded = replace(
                &patched,
                b"\"GLOBALFLPR_KANGAXX\" \"\" OB\n0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB",
                b"\"GLOBALFLPR_KANGAXX\" \"\" OB\n0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB",
                None,
            );
            assert_eq!(count(&modded, b"0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB"), 3, "{name}");
            let modded = [&modded[..modded.len() - 3], &mod_block, &modded[modded.len() - 3..]].concat();
            let expected = [&original[..original.len() - 3], &mod_block, b"SC\n"].concat();
            assert_eq!(original_crypt(name, &modded).unwrap(), expected, "{name}");
            let refs = BTreeMap::from([(1500, 7), (1501, 8)]);
            assert_eq!(patch_crypt(name, &modded, &refs).unwrap(), patch_crypt(name, &expected, &refs).unwrap(), "{name}");
        }
    }

    /// The block that opens the crypt is found by its meaning: after a block
    /// another mod put first, with another opened text, or with none.
    #[test]
    fn another_mods_crypt_script_gets_the_same_decided_blocks() {
        let resources = setup();
        let empty = "0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB\n";
        let mod_block = format!(
            "CR\nCO\nTR\n16399 0 0 0 0 \"GLOBALModVar\" \"\" OB\n{empty}TR\nCO\nRS\nRE\n100AC\n30OB\n{empty}OB\n{empty}OB\n{empty}1 0 0 0 0\"GLOBALModVar\" \"\" AC\nRE\nRS\nCR\n"
        )
        .into_bytes();
        let original = &resources["crypt526.bcs"];
        let first_block = blocks(original, 6, b"\n").unwrap().0[0].clone();
        let no_display = [&first_block[..index(&first_block, b"AC\n269OB")], b"RE\nRS\nCR\n"].concat();
        let variants: [(&str, Vec<u8>); 4] = [
            ("mod block first", [b"SC\n" as &[u8], &mod_block, &original[3..]].concat()),
            ("other text", replace(original, b"35858 0 0 0 0", b"424242 0 0 0 0", Some(1))),
            ("no display", replace(original, &first_block, &no_display, Some(1))),
            ("crlf", replace(original, b"\n", b"\r\n", None)),
        ];
        let refs = BTreeMap::from([(1500, 100), (1501, 101)]);
        for (label, data) in variants {
            let nl: &[u8] = if label == "crlf" { b"\r\n" } else { b"\n" };
            let patched = patch_crypt("crypt526.bcs", &data, &refs).unwrap();
            let count_before = count(&data, &[b"CR" as &[u8], nl, b"CO", nl].concat());
            let (old, _, _) = blocks(&data, count_before, nl).unwrap();
            let (new, _, _) = blocks(&patched, count_before + 2, nl).unwrap();
            let at = usize::from(label == "mod block first");
            assert_eq!(new[..at], old[..at], "{label}");
            assert!(contains(&new[at], b"16521 2 0 0 0 \"\" \"\" OB"), "{label}");
            assert!(contains(&new[at], b"100 0 0 0 0\"\" \"\" AC"), "{label}");
            assert_eq!(count(&new[at + 1], b"116OB"), 1, "{label}");
            assert_eq!(count(&new[at + 1], b"101 0 0 0 0\"\" \"\" AC"), 1, "{label}");
            assert!(!contains(&new[at + 1], b"35858 0 0"), "{label}");
            assert!(contains(&new[at + 2], b"16399 1 1 0 0 \"GLOBALFLPR_KANGAXX\""), "{label}");
            assert_eq!(original_crypt("crypt526.bcs", &patched).unwrap(), data, "{label}");
            assert_eq!(patch_crypt("crypt526.bcs", &patched, &refs).unwrap(), patched, "{label}");
            let other = BTreeMap::from([(1500, 7), (1501, 8)]);
            assert_eq!(
                patch_crypt("crypt526.bcs", &patched, &other).unwrap(),
                patch_crypt("crypt526.bcs", &data, &other).unwrap(),
                "{label}"
            );
        }
    }

    /// A file that is missing, or that has no place the option changes,
    /// costs only this option, with the reason.
    #[test]
    fn quest_files_the_option_cannot_change() {
        let resources = setup();
        assert_eq!(problem(&[]), None);
        assert_eq!(problem(&[("dlg:hlskull", patch_hlskull(&resources["hlskull.dlg"], &refs()).unwrap())]), None);
        let mut short = Dialogue::new(&resources["hlskull.dlg"], "HLSKULL").unwrap();
        put_u32(&mut short.states[10], 8, 0);
        assert_eq!(
            problem(&[("dlg:hlskull", short.render())]).as_deref(),
            Some("Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG has no reply in state 10 to change")
        );
        let unreadable_reply = "Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG has a reply that cannot be read";
        let mut broken = Dialogue::new(&resources["hlskull.dlg"], "HLSKULL").unwrap();
        let first = u32_at(&broken.states[5], 4) as usize;
        put_u32(&mut broken.transitions[first], 0, 2);
        // A condition the file does not have.
        put_u32(&mut broken.transitions[first], 12, 9999);
        assert_eq!(problem(&[("dlg:hlskull", broken.render())]).as_deref(), Some(unreadable_reply));
        put_u32(&mut broken.transitions[first], 0, 0);
        // Replies beyond the table.
        let beyond = broken.transitions.len() as u32;
        put_u32(&mut broken.states[6], 4, beyond);
        assert_eq!(problem(&[("dlg:hlskull", broken.render())]).as_deref(), Some(unreadable_reply));
        let mut unreadable = resources["hlskull.dlg"].clone();
        // States beyond the file.
        let length = unreadable.len() as u32;
        put_u32(&mut unreadable, 12, length);
        for data in [b"not a dialogue".to_vec(), unreadable] {
            assert_eq!(
                problem(&[("dlg:hlskull", data)]).as_deref(),
                Some("Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG cannot be read as a dialogue")
            );
        }
        let unused = replace(&resources["crypt202.bcs"], b"16399 0 0 0 0 \"AR0202UsedCrypt\"", b"16399 5 0 0 0 \"AR0202UsedCrypt\"", None);
        assert_eq!(
            problem(&[("bcs:crypt202", unused)]).as_deref(),
            Some("Kangaxx items cannot change CRYPT202.BCS: CRYPT202.BCS has no block that opens the crypt on the first click")
        );
        assert_eq!(
            problem(&[("bcs:crypt526", b"not a script".to_vec())]).as_deref(),
            Some("Kangaxx items cannot change CRYPT526.BCS: CRYPT526.BCS cannot be read as a compiled script: it does not start and end with SC")
        );
        let only_dialogue = kangaxx_problem(|resource| (resource == "dlg:hlskull").then(String::new), |_| Ok(HashMap::new()));
        assert_eq!(
            only_dialogue.unwrap().as_deref(),
            Some("Kangaxx items need CRYPT526.BCS and CRYPT202.BCS, which this game does not have")
        );
    }
}
