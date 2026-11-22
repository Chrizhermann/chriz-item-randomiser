"""Finite original-option DLG graphs and compiled crypt branches, offline."""
from pathlib import Path
import re
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from flir_config import quest_options as options, translations
from flir_config.game_text import GameText
from flir_config.quest_rewards import _blocks
from flir_config.resources import _Tlk
from test_postinstall_resources import make_tlk
from test_game_text import parse_dialogue


def dialogue_fixture(name, action=b'SetGlobal("KangaxxQuest","GLOBAL",1)\r\n'):
    kangaxx = name == "hlskull.dlg"
    states, transitions = [], []
    count = 16 if kangaxx else 10
    resource = name.split(".")[0].upper().encode()
    for index in range(count):
        first = len(transitions)
        n = 2 if kangaxx else (3 if index == 0 else 1)
        for ordinal in range(n):
            target = 8 if kangaxx and index in (5, 6) else 6 if not kangaxx and index == 5 else 0
            if kangaxx and index == 10 and ordinal == 0:
                transitions.append(struct.pack("<5I8sI", 92, 0xFFFFFFFF, 54293, 0, 0, b"", 0))
            else:
                transitions.append(struct.pack("<5I8sI", 0, 0xFFFFFFFF, 0, 0, 0, resource, target))
        states.append(struct.pack("<4I", 500 + index, first, n, 0xFFFFFFFF))
    data = bytearray(b"DLG V1.0" + bytes(0x34 - 8))
    so = len(data); data.extend(b"".join(states))
    to = len(data); data.extend(b"".join(transitions))
    text = len(data); data.extend(action)
    ao = len(data); data.extend(struct.pack("<II", text, len(action)))
    struct.pack_into("<10I", data, 8, len(states), so, len(transitions), to,
                     ao, 0, ao, 0, ao, 1)
    return bytes(data)


def crypt_fixture(area):
    empty = '0 0 0 0 0 0 0 0 0 0 0 0 ""OB\n'
    def trigger(value):
        return 'TR\n' + value + '\n' + empty + 'TR\n'
    def action(opcode, args, myself=False):
        obj = '0 0 0 0 0 0 0 1 0 0 0 0 ""OB\n' if myself else empty
        return 'AC\n' + str(opcode) + 'OB\n' + empty + 'OB\n' + obj + 'OB\n' + empty + args + ' AC\n'
    first = ('CR\nCO\n' + trigger('112 0 0 0 0 "" "" OB') +
             trigger('16408 12 0 0 0 "" "" OB') +
             trigger('16399 0 0 0 0 "' + area + 'UsedCrypt" "" OB') +
             'CO\nRS\nRE\n100' + action(30, '1 0 0 0 0"' + area + 'UsedCrypt" ""') +
             action(269, '35858 0 0 0 0"" ""', True) + 'RE\nRS\nCR\n')
    later = 'CR\nCO\n' + trigger('16399 3 0 0 0 "' + area + 'UsedCrypt" "" OB') + 'CO\nRS\nRE\n100' + action(269, '123 0 0 0 0"" ""', True) + 'RE\nRS\nCR\n'
    return ('SC\n' + first + later * 5 + 'SC\n').encode()


def outgoing(dialogue, state):
    first, count = dialogue["states"][state][1:3]
    return dialogue["transitions"][first:first + count]


class OriginalQuestOptionTests(unittest.TestCase):
    def setUp(self):
        self.resources = {"hlskull.dlg": dialogue_fixture("hlskull.dlg")}
        self.resources.update({"crypt526.bcs": crypt_fixture("AR0526"),
                               "crypt202.bcs": crypt_fixture("AR0202")})
        self.refs = dict(enumerate(range(1000, 1022)))

    def test_kangaxx_original_dialogue_choices_and_actions_remain_for_excluded_campaign(self):
        old = parse_dialogue(self.resources["hlskull.dlg"])
        data = options.patch_hlskull(self.resources["hlskull.dlg"], self.refs)
        new = parse_dialogue(data)
        self.assertEqual(new["transitions"][:32], old["transitions"])
        self.assertEqual(new["actions"][:len(old["actions"])], old["actions"])
        for state in (5, 6, 10):
            original = outgoing(old, state)[0]
            excluded, selected = outgoing(new, state)[:2]
            self.assertEqual(excluded[:3], (original[0] | 2, original[1], original[2]))
            self.assertEqual(excluded[4:], original[4:])
            self.assertEqual(new["transition_triggers"][excluded[3]], b'!Global("FLPR_KANGAXX","GLOBAL",1)\r\n')
            self.assertEqual(new["transition_triggers"][selected[3]], b'Global("FLPR_KANGAXX","GLOBAL",1)\r\n')
            if state in (5, 6): self.assertEqual(selected[6], 16)
            else: self.assertEqual(selected[2], self.refs[20])
        self.assertEqual(options.original_dialogue("hlskull.dlg", data), self.resources["hlskull.dlg"])
        self.assertEqual(options.patch_hlskull(data, self.refs), data)

    def test_kangaxx_takes_bg2ees_own_dialogue_too(self):
        """BG2:EE's own HLSKULL.DLG has EET's states and transitions; only the
        texts of its triggers and actions differ, which the patch copies."""
        game = dialogue_fixture("hlskull.dlg", action=b'SetGlobal("KangaxxQuest","GLOBAL",1)')
        eet = parse_dialogue(options.patch_hlskull(self.resources["hlskull.dlg"], self.refs))
        data = options.patch_hlskull(game, self.refs)
        new = parse_dialogue(data)
        self.assertEqual((new["states"], new["transitions"], new["transition_triggers"]),
                         (eet["states"], eet["transitions"], eet["transition_triggers"]))
        self.assertEqual(new["actions"][0], b'SetGlobal("KangaxxQuest","GLOBAL",1)')
        self.assertEqual(new["actions"][1:], eet["actions"][1:])
        self.assertEqual(options.original_dialogue("hlskull.dlg", data), game)
        self.assertEqual(options.patch_hlskull(data, self.refs), data)
        journal = (b'function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n'
                   b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n')
        self.assertIn(b'createEntry    ( 74458, -1, 1020, {}, nil )', options.patch_kangaxx_journal(journal, data))
        output, _ = options.prepare_quest_options({**self.resources, "hlskull.dlg": game},
                                                  GameText(make_tlk(["old"])), kangaxx=True)
        self.assertEqual(options.original_dialogue("hlskull.dlg", output["hlskull.dlg"]), game)

    def test_kangaxx_new_key_dialogue_has_exact_choices_and_journal_exit(self):
        new = parse_dialogue(options.patch_hlskull(self.resources["hlskull.dlg"], self.refs))
        self.assertEqual(len(new["states"]), 23)
        self.assertEqual([row[1] for row in outgoing(new, 16)], [self.refs[1], self.refs[2], 56194])
        keys = outgoing(new, 18)
        self.assertEqual([row[6] for row in keys], [10, 21, 19, 20, 6])
        self.assertEqual(new["transition_triggers"][keys[2][3]], b'PartyHasItem("flrward1")\r\n')
        self.assertEqual(new["transition_triggers"][keys[3][3]], b'!PartyHasItem("flrward1")\r\n')
        final = outgoing(new, 22)[0]
        self.assertEqual(final[0], 92)
        self.assertEqual(final[2], self.refs[20])
        self.assertEqual(new["actions"][final[4]], b'SetGlobal("KangaxxQuest","GLOBAL",1)\r\n')

    def test_crypt_enforces_one_ward_and_quest_only_for_selected_campaign(self):
        for name in ("crypt526.bcs", "crypt202.bcs"):
            original = self.resources[name]
            data = options.patch_crypt(name, original, {1500: 100, 1501: 101})
            blocks, _prefix, _suffix = _blocks(data, 8, b"\n")
            self.assertIn(b'16399 1 0 0 0 "GLOBALFLPR_KANGAXX"', blocks[0])
            self.assertIn(b'16521 2 0 0 0 "" "" OB', blocks[0])
            self.assertIn(b'16450 0 1 0 0 "flrward1"', blocks[0])
            self.assertIn(b'16399 1 1 0 0 "GLOBALKangaxxQuest"', blocks[0])
            self.assertNotIn(b'116OB', blocks[0])
            self.assertIn(b'16450 0 0 0 0 "flrward1"', blocks[1])
            self.assertIn(b'16399 1 0 0 0 "GLOBALKangaxxQuest"', blocks[1])
            self.assertEqual(blocks[1].count(b'116OB'), 1)
            self.assertIn(b'16399 1 1 0 0 "GLOBALFLPR_KANGAXX"', blocks[2])
            self.assertNotIn(b'flrward1', blocks[2])
            old_blocks, _, _ = _blocks(original, 6, b"\n")
            self.assertEqual(blocks[3:], old_blocks[1:])
            self.assertEqual(options.original_crypt(name, data), original)
            self.assertEqual(options.patch_crypt(name, data, {1500: 100, 1501: 101}), data)

    def test_complete_prepare_uses_authored_last_ward_text_and_is_idempotent(self):
        output, text = options.prepare_quest_options(self.resources, GameText(make_tlk(["old"])), kangaxx=True)
        self.assertEqual(set(output), set(self.resources) | {"flrward1.itm", "flrward1.bam"})
        self.assertIsNone(text.female)
        parsed = _Tlk(text.male)
        ward = output["flrward1.itm"]
        self.assertEqual(ward[0x3A:0x42], b"flrward1")
        self.assertEqual(parsed.text(struct.unpack_from("<I", ward, 8)[0], set()), "Ward Stone")
        description = parsed.text(struct.unpack_from("<I", ward, 0x54)[0], set())
        self.assertTrue(description.startswith("The cardinal points"))
        self.assertEqual(options.prepare_quest_options(output, text, kangaxx=True), (output, text))

    def test_no_selected_options_changes_nothing(self):
        original = GameText(make_tlk(["old"]), make_tlk(["old"]))
        self.assertEqual(options.prepare_quest_options({}, original), ({}, original))
        self.assertEqual(options.prepare_quest_options({}, original, language="de_de"), ({}, original))

    def test_kangaxx_texts_are_the_games_language_or_english(self):
        """German and Polish games get their own texts, a female protagonist her
        wording in dialogf.tlk; any other language gets the English ones."""
        def prepared(language):
            text = GameText(make_tlk(["old"]), make_tlk(["old (f)"]))
            output, text = options.prepare_quest_options(self.resources, text, kangaxx=True, language=language)
            male, female = _Tlk(text.male), _Tlk(text.female)
            self.assertEqual(male.count, female.count)
            appended = [(male.text(ref, set()), female.text(ref, set())) for ref in range(1, male.count)]
            ward = output["flrward1.itm"]
            return male.text(struct.unpack_from("<I", ward, 8)[0], set()), appended

        def lines(language):
            return translations.texts(language, "hlskull.tra"), translations.texts(language, "in-game.tra")

        for language, name, own in (("de_DE", "Bannstein", "de_DE"), ("pl_PL", None, "pl_PL"),
                                    ("es_ES", "Ward Stone", "en_US"), ("default", "Ward Stone", "en_US")):
            with self.subTest(language=language):
                ward, appended = prepared(language)
                dialogue, items = lines(own)
                expected = [dialogue[key] for key in range(22)] + [items[key] for key in range(1500, 1505)]
                # Each text once (two of the conversation's replies read the same).
                self.assertEqual(appended, list(dict.fromkeys(expected)))
                self.assertEqual(ward, items[1503][0])
                if name:
                    self.assertEqual(ward, name)
        # Polish addresses a female protagonist differently in four lines.
        polish = [key for key, (male, female) in lines("pl_PL")[0].items() if male != female]
        self.assertEqual(polish, [4, 7, 16, 20])
        self.assertIn(lines("pl_PL")[0][4], prepared("pl_PL")[1])

    def test_new_kangaxx_journal_joins_existing_quest(self):
        dialogue = options.patch_hlskull(self.resources["hlskull.dlg"], self.refs)
        original = (b'function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n'
                    b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n')
        patched = options.patch_kangaxx_journal(original, dialogue)
        self.assertIn(b'createEntry    ( 74458, -1, 1020, {}, nil )', patched)
        self.assertEqual(options.patch_kangaxx_journal(patched, dialogue), patched)
        self.assertEqual(patched.replace(b'\tcreateEntry    ( 74458, -1, 1020, {}, nil )\r\n', b''), original)

    def test_journal_table_without_the_quest_or_with_the_entry_stays_as_it_is(self):
        """The new entry then shows without the quest's title; nothing stops."""
        dialogue = options.patch_hlskull(self.resources["hlskull.dlg"], self.refs)
        quest = b'function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n'
        for lua in (quest + b'end\r\n',  # no entry of the original journal text
                    b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\n',  # no quest title
                    quest + b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\ncreateEntry ( 9, -1, 1020, {}, nil )\r\n'):
            with self.subTest(lua=lua):
                self.assertEqual(options.patch_kangaxx_journal(lua, dialogue), lua)
        # Two entries of the original text: the first one with a quest title.
        twice = (b'\tcreateEntry ( 1, -1, 54293, {}, nil )\r\n' + quest
                 + b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n')
        self.assertIn(b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\n\tcreateEntry    ( 74458, -1, 1020, {}, nil )\r\n',
                      options.patch_kangaxx_journal(twice, dialogue))

    def test_another_mods_dialogue_gets_the_same_decided_branches(self):
        """We overwrite: a dialogue other mods changed (more states, an
        interjection, other texts) gets the option's branches and key states
        after its own, and its additions stay."""
        dlg = options._Dialogue(dialogue_fixture("hlskull.dlg", action=b'SetGlobal("KangaxxQuest","GLOBAL",2)'),
                                "HLSKULL")
        interjection = dlg.state(9999, [dlg.transition(None, action='SetGlobal("ModVar","GLOBAL",1)')])
        row = dlg.states[4]
        first, count = struct.unpack_from("<II", row, 4)
        rows = dlg.transitions[first:first + count] + [dlg.transition(interjection, reply=777, trigger='Global("X","GLOBAL",0)')]
        struct.pack_into("<II", row, 4, len(dlg.transitions), len(rows))
        dlg.transitions.extend(rows)
        # The journal transition carries no journal entry in this version.
        struct.pack_into("<II", dlg.transitions[struct.unpack_from("<I", dlg.states[10], 4)[0]], 0, 0x0C, 0)
        modded = dlg.render()
        old = parse_dialogue(modded)
        data = options.patch_hlskull(modded, self.refs)
        new = parse_dialogue(data)
        base = len(old["states"])
        self.assertEqual(len(new["states"]), base + 7)
        self.assertEqual(new["states"][:base][4], old["states"][4])
        self.assertEqual(outgoing(new, 4), outgoing(old, 4))
        for state in (5, 6, 10):
            original = outgoing(old, state)[0]
            excluded, selected = outgoing(new, state)[:2]
            self.assertEqual(excluded[4:], original[4:])
            self.assertEqual(new["transition_triggers"][selected[3]], b'Global("FLPR_KANGAXX","GLOBAL",1)\r\n')
            if state in (5, 6):
                self.assertEqual(selected[6], base)
            else:
                self.assertEqual((selected[0] & 0x1D0, selected[2]), (0x50, self.refs[20]))
                self.assertEqual(excluded[:3], (original[0] | 2, original[1], original[2]))
        self.assertEqual([row[6] for row in outgoing(new, base + 2)], [10, base + 5, base + 3, base + 4, 6])
        self.assertEqual(options.original_dialogue("hlskull.dlg", data), modded)
        self.assertEqual(options.patch_hlskull(data, self.refs), data)
        files = {"dlg:hlskull": modded, "bcs:crypt526": self.resources["crypt526.bcs"],
                 "bcs:crypt202": self.resources["crypt202.bcs"]}
        self.assertIsNone(options.kangaxx_problem({key: "" for key in files}, lambda wanted: files))

    def test_changed_own_patch_bytes_still_give_the_decided_result(self):
        """Bytes changed in the option's own earlier patch: the dialogue is
        patched as it is now, and the result is the decided one again."""
        dlg = options.patch_hlskull(self.resources["hlskull.dlg"], self.refs)
        for offset in (0x34, len(self.resources["hlskull.dlg"]) + 3, len(dlg) - 1):
            changed = bytearray(dlg); changed[offset] ^= 1
            with self.subTest(offset=offset):
                data = options.patch_hlskull(bytes(changed), self.refs)
                new = parse_dialogue(data)
                for state in (5, 6, 10):
                    guards = [new["transition_triggers"][row[3]] for row in outgoing(new, state) if row[0] & 2]
                    self.assertEqual(guards, [b'!Global("FLPR_KANGAXX","GLOBAL",1)\r\n',
                                              b'Global("FLPR_KANGAXX","GLOBAL",1)\r\n'])
                self.assertEqual(len(new["states"]), 23)
                self.assertEqual(options.patch_hlskull(data, self.refs), data)

    @staticmethod
    def mod_rewrite(data, interjection=True):
        """<data> as another mod writes it back after its own changes, as
        WeiDU's EXTEND_BOTTOM, ADD_TRANS_TRIGGER and ADD_TRANS_ACTION do: the
        same replies in new tables, without the recovery trailer."""
        dlg = options._Dialogue(data, "HLSKULL")

        def rows(state):
            first, count = struct.unpack_from("<II", dlg.states[state], 4)
            return dlg.transitions[first:first + count]

        if interjection:
            added = dlg.state(9999, [dlg.transition(None, action='SetGlobal("ModVar","GLOBAL",1)')])
            new = rows(5) + [dlg.transition(added, reply=777, trigger="False()")]
            struct.pack_into("<II", dlg.states[5], 4, len(dlg.transitions), len(new))
            dlg.transitions.extend(new)
        for row in rows(6):
            flags, trigger = struct.unpack_from("<I", row, 0)[0], struct.unpack_from("<I", row, 12)[0]
            dlg.triggers.append((dlg.triggers[trigger] if flags & 2 else b"") + b'Global("ModGate","GLOBAL",0)\r\n')
            struct.pack_into("<I", row, 0, flags | 2)
            struct.pack_into("<I", row, 12, len(dlg.triggers) - 1)
        for row in rows(10):
            flags, action = struct.unpack_from("<I", row, 0)[0], struct.unpack_from("<I", row, 16)[0]
            dlg.actions.append(b'SetGlobal("ModVar","GLOBAL",2)\r\n' + (dlg.actions[action] if flags & 4 else b""))
            struct.pack_into("<I", row, 0, flags | 4)
            struct.pack_into("<I", row, 16, len(dlg.actions) - 1)
        return dlg.render()

    def test_a_rewritten_own_patch_is_replaced_once(self):
        """Another mod rewrote the patched dialogue, which drops the recovery
        trailer, and changed it: Apply branches each reply once again, keeps
        the mod's changes and leads to new key states. The BG2:EE lab of
        2026-11-23 had the old patch under the new one."""
        guard = b'Global("FLPR_KANGAXX","GLOBAL",1)\r\n'
        gate = b'Global("ModGate","GLOBAL",0)\r\n'
        refs = dict(enumerate(range(2000, 2022)))
        patched = options.patch_hlskull(self.resources["hlskull.dlg"], self.refs)
        for interjection, keys in ((True, 24), (False, 16)):
            with self.subTest(interjection=interjection):
                modded = self.mod_rewrite(patched, interjection)
                data = options.patch_hlskull(modded, refs)
                new = parse_dialogue(data)
                triggers = new["transition_triggers"]
                # Key states that end the dialogue go; before the mod's state
                # they stay, unreachable.
                self.assertEqual(len(new["states"]), keys + 7)
                for state, prior in ((5, b""), (6, gate), (10, b"")):
                    replies = outgoing(new, state)
                    excluded, selected = replies[:2]
                    self.assertEqual(triggers[excluded[3]], prior + b"!" + guard)
                    self.assertEqual(triggers[selected[3]], prior + guard)
                    self.assertEqual([row for row in replies if row[0] & 2 and guard in triggers[row[3]]],
                                     [excluded, selected])
                    if state in (5, 6):
                        self.assertEqual(selected[6], keys)
                    else:
                        self.assertEqual(selected[2], refs[20])
                        for row in replies:
                            self.assertEqual(new["actions"][row[4]][:32], b'SetGlobal("ModVar","GLOBAL",2)\r\n')
                self.assertEqual([(row[1], row[6]) for row in outgoing(new, 5)[2:]],
                                 [(0xFFFFFFFF, 8)] + ([(777, 23)] if interjection else []))
                self.assertEqual([row[1] for row in outgoing(new, keys)], [refs[1], refs[2], 56194])
                self.assertEqual(options.patch_hlskull(data, refs), data)
                original = options.original_dialogue("hlskull.dlg", data)
                self.assertEqual(options.original_dialogue("hlskull.dlg", modded), original)
                old = parse_dialogue(original)
                self.assertEqual([row for row in old["transitions"]
                                  if row[0] & 2 and b"FLPR_KANGAXX" in old["transition_triggers"][row[3]]], [])
                # The patch of the previous version left the old patch under
                # the new one; Apply takes that apart too.
                self.assertEqual(options.patch_hlskull(options._patch_hlskull(modded, refs), refs), data)
                journal = (b'function buildQuestsTable()\r\n\tcreateQuest ( 74458 )\r\n'
                           b'\tcreateEntry ( 74458, -1, 54293, {}, nil )\r\nend\r\n')
                self.assertIn(b'createEntry    ( 74458, -1, 2020, {}, nil )',
                              options.patch_kangaxx_journal(journal, data))

    def test_a_rewritten_own_crypt_patch_is_replaced_once(self):
        """Another mod compiled the patched crypt script again, with its own
        object format and a block of its own: Apply finds its blocks by their
        meaning and writes them once."""
        mod_block = (b'CR\nCO\nTR\n16399 0 0 0 0 "GLOBALModVar" "" OB\n0 0 0 0 0 0 0 0 0 0 0 0 ""OB\nTR\nCO\n'
                     b'RS\nRE\n100AC\n30OB\n0 0 0 0 0 0 0 0 0 0 0 0 ""OB\nOB\n0 0 0 0 0 0 0 0 0 0 0 0 ""OB\n'
                     b'OB\n0 0 0 0 0 0 0 0 0 0 0 0 ""OB\n1 0 0 0 0"GLOBALModVar" "" AC\nRE\nRS\nCR\n')
        for name in ("crypt526.bcs", "crypt202.bcs"):
            with self.subTest(name):
                original = self.resources[name]
                patched = options.patch_crypt(name, original, {1500: 100, 1501: 101})
                modded = patched.replace(b'"GLOBALFLPR_KANGAXX" "" OB\n0 0 0 0 0 0 0 0 0 0 0 0 ""OB',
                                         b'"GLOBALFLPR_KANGAXX" "" OB\n0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 ""OB')
                self.assertEqual(modded.count(b"0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \"\"OB"), 3)
                modded = modded[:-3] + mod_block + modded[-3:]
                self.assertEqual(options.original_crypt(name, modded), original[:-3] + mod_block + b"SC\n")
                self.assertEqual(options.patch_crypt(name, modded, {1500: 7, 1501: 8}),
                                 options.patch_crypt(name, original[:-3] + mod_block + b"SC\n", {1500: 7, 1501: 8}))
                # The previous version patched such a script once more.
                twice = options._crypt_patch(modded, options._crypt_area(name), {1500: 7, 1501: 8})
                self.assertEqual(options.patch_crypt(name, twice, {1500: 7, 1501: 8}),
                                 options.patch_crypt(name, modded, {1500: 7, 1501: 8}))

    def test_the_export_takes_a_file_with_the_options_own_patch_as_its_own(self):
        """The scan read the quest files as the game had them before Apply wrote
        them; the export takes the game's file as its own while it carries the
        option's patch, also after another mod rewrote it. In the BG2:EE lab of
        2026-11-23 the second Apply stopped with "Installed resource changed"."""
        dialogue = self.resources["hlskull.dlg"]
        patched = options.patch_hlskull(dialogue, self.refs)
        modded = self.mod_rewrite(patched)
        for data in (patched, modded, options._patch_hlskull(modded, self.refs),
                     options.patch_hlskull(modded, self.refs)):
            self.assertTrue(options.kangaxx_own_patch("dlg:hlskull", data))
        for data in (dialogue, self.mod_rewrite(dialogue)):
            self.assertFalse(options.kangaxx_own_patch("dlg:hlskull", data))
        for name in ("crypt526.bcs", "crypt202.bcs"):
            original = self.resources[name]
            patched = options.patch_crypt(name, original, {1500: 100, 1501: 101})
            self.assertTrue(options.kangaxx_own_patch("bcs:" + name[:-4], patched))
            self.assertFalse(options.kangaxx_own_patch("bcs:" + name[:-4], original))
        with self.assertRaisesRegex(options.ProfileError, "Unsupported original-option resource"):
            options.kangaxx_own_patch("dlg:other", dialogue)

    def test_another_mods_crypt_script_gets_the_same_decided_blocks(self):
        """The block that opens the crypt is found by its meaning: after a block
        another mod put first, with another opened text, or with none."""
        empty = '0 0 0 0 0 0 0 0 0 0 0 0 ""OB\n'
        mod_block = ('CR\nCO\nTR\n16399 0 0 0 0 "GLOBALModVar" "" OB\n' + empty + 'TR\nCO\nRS\nRE\n100AC\n30OB\n'
                     + empty + 'OB\n' + empty + 'OB\n' + empty + '1 0 0 0 0"GLOBALModVar" "" AC\nRE\nRS\nCR\n').encode()
        original = self.resources["crypt526.bcs"]
        first_block = _blocks(original, 6, b"\n")[0][0]
        no_display = first_block[:first_block.index(b"AC\n269OB")] + b"RE\nRS\nCR\n"
        variants = {"mod block first": b"SC\n" + mod_block + original[3:],
                    "other text": original.replace(b"35858 0 0 0 0", b"424242 0 0 0 0", 1),
                    "no display": original.replace(first_block, no_display, 1),
                    "crlf": original.replace(b"\n", b"\r\n")}
        for label, data in variants.items():
            with self.subTest(label):
                nl = b"\r\n" if label == "crlf" else b"\n"
                patched = options.patch_crypt("crypt526.bcs", data, {1500: 100, 1501: 101})
                count = len(_blocks(data, data.count(b"CR" + nl + b"CO" + nl), nl)[0])
                blocks, _, _ = _blocks(patched, count + 2, nl)
                at = 1 if label == "mod block first" else 0
                self.assertEqual(blocks[:at], _blocks(data, count, nl)[0][:at])
                self.assertIn(b'16521 2 0 0 0 "" "" OB', blocks[at])
                self.assertIn(b'100 0 0 0 0"" "" AC', blocks[at])
                self.assertEqual(blocks[at + 1].count(b"116OB"), 1)
                self.assertEqual(blocks[at + 1].count(b'101 0 0 0 0"" "" AC'), 1)
                self.assertNotIn(b"35858 0 0", blocks[at + 1])
                self.assertIn(b'16399 1 1 0 0 "GLOBALFLPR_KANGAXX"', blocks[at + 2])
                self.assertEqual(options.original_crypt("crypt526.bcs", patched), data)
                self.assertEqual(options.patch_crypt("crypt526.bcs", patched, {1500: 100, 1501: 101}), patched)
                self.assertEqual(options.patch_crypt("crypt526.bcs", patched, {1500: 7, 1501: 8}),
                                 options.patch_crypt("crypt526.bcs", data, {1500: 7, 1501: 8}))

    def test_quest_files_the_option_cannot_change(self):
        """A file that is missing, or that has no place the option changes,
        costs only this option, with the reason."""
        files = {"dlg:hlskull": self.resources["hlskull.dlg"], "bcs:crypt526": self.resources["crypt526.bcs"],
                 "bcs:crypt202": self.resources["crypt202.bcs"]}

        def problem(changed):
            found = {**files, **changed}
            return options.kangaxx_problem({key: "" for key in found}, lambda wanted: found)

        self.assertIsNone(problem({}))
        self.assertIsNone(problem({"dlg:hlskull": options.patch_hlskull(files["dlg:hlskull"], self.refs)}))
        short = options._Dialogue(files["dlg:hlskull"], "HLSKULL")
        struct.pack_into("<I", short.states[10], 8, 0)
        self.assertEqual(problem({"dlg:hlskull": short.render()}),
                         "Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG has no reply in state 10 to change")
        broken = options._Dialogue(files["dlg:hlskull"], "HLSKULL")
        first = struct.unpack_from("<I", broken.states[5], 4)[0]
        struct.pack_into("<I", broken.transitions[first], 0, 2)
        struct.pack_into("<I", broken.transitions[first], 12, 9999)  # a condition the file does not have
        self.assertEqual(problem({"dlg:hlskull": broken.render()}),
                         "Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG has a reply that cannot be read")
        struct.pack_into("<I", broken.transitions[first], 0, 0)
        struct.pack_into("<I", broken.states[6], 4, len(broken.transitions))  # replies beyond the table
        self.assertEqual(problem({"dlg:hlskull": broken.render()}),
                         "Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG has a reply that cannot be read")
        unreadable = bytearray(files["dlg:hlskull"])
        struct.pack_into("<I", unreadable, 12, len(unreadable))  # states beyond the file
        for data in (b"not a dialogue", bytes(unreadable)):
            self.assertEqual(problem({"dlg:hlskull": data}),
                             "Kangaxx items cannot change HLSKULL.DLG: HLSKULL.DLG cannot be read as a dialogue")
        unused = files["bcs:crypt202"].replace(b'16399 0 0 0 0 "AR0202UsedCrypt"', b'16399 5 0 0 0 "AR0202UsedCrypt"')
        self.assertEqual(problem({"bcs:crypt202": unused}),
                         "Kangaxx items cannot change CRYPT202.BCS: "
                         "CRYPT202.BCS has no block that opens the crypt on the first click")
        self.assertEqual(problem({"bcs:crypt526": b"not a script"}),
                         "Kangaxx items cannot change CRYPT526.BCS: CRYPT526.BCS cannot be read as a compiled "
                         "script: it does not start and end with SC")
        self.assertEqual(options.kangaxx_problem({"dlg:hlskull": ""}, lambda wanted: {}),
                         "Kangaxx items need CRYPT526.BCS and CRYPT202.BCS, which this game does not have")


if __name__ == "__main__":
    unittest.main()
