"""Campaign-gated original Kangaxx quest alterations.

The option changes the quest's conversation (HLSKULL.DLG) and crypt entrance
scripts (CRYPT526/CRYPT202.BCS) of whatever game it finds: the patch finds the
places it changes by their meaning (the conversation's states 5, 6 and 10, the
crypt block that tests the area's UsedCrypt variable for 0) and keeps what
other mods added. Old dialogue transitions remain under the inverse campaign
flag; new routes follow Item Randomiser's d/hlskull.d. Its own earlier patch
is recognised and replaced: by a recovery trailer that gives the dialogue's
original bytes, and by its meaning, the replies and blocks that test the
campaign flag, where another mod rewrote the files since. All functions
operate on bytes supplied by the caller. CIR makes the Flail of Ages change itself when it is installed
(lib/campaign_patches.tpa).
"""
from __future__ import annotations

from collections.abc import Callable, Mapping
from pathlib import Path
import re
import struct

from .profiles import ProfileError
from .quest_rewards import _global_guard
from .game_text import GameText, GameTextError, _string, _table
from .script_text import (block_actions, block_parts, block_triggers, calls, integer_argument, naming,
                          script_blocks, string_argument)

ROOT = Path(__file__).resolve().parents[2]
KANGAXX_GLOBAL = "FLPR_KANGAXX"
# Kangaxx's conversation and ward stone texts, in the order they are added to
# the game text.
KANGAXX_LINES = (*(("hlskull.tra", key) for key in range(22)),
                 *(("in-game.tra", key) for key in range(1500, 1505)))
# The quest's files the Kangaxx option changes.
KANGAXX_RESOURCES = ("dlg:hlskull", "bcs:crypt526", "bcs:crypt202")
# The conversation's states the option branches: 5 and 6 lead to the item
# quest, 10 ends the conversation with the quest's journal entry.
KANGAXX_STATES = (5, 6, 10)
_TRAILER = b"FLPROPT1"


def _filenames(resources: list[str]) -> str:
    names = [f"{name.upper()}.{kind.upper()}" for kind, name in (resource.split(":") for resource in resources)]
    return names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]


def kangaxx_problem(hashes: Mapping[str, str],
                    read: Callable[[list[str]], Mapping[str, bytes]]) -> str | None:
    """Why a game cannot have the Kangaxx option, or None.

    <hashes> maps the game's resource identities to their SHA-256; only which
    files exist matters. <read>(identities) returns the bytes of the quest's
    files, which the option must be able to change: it is called once, unless a
    file is missing. Whatever another mod changed in them, the option is
    written over it.
    """
    missing = [resource for resource in KANGAXX_RESOURCES if resource not in hashes]
    if missing:
        return f"Kangaxx items need {_filenames(missing)}, which this game does not have"
    found = read(list(KANGAXX_RESOURCES))
    problems = []
    for resource in KANGAXX_RESOURCES:
        data = found[resource]
        try:
            if resource.startswith("dlg:"):
                patch_hlskull(data, {key: 1 for key in range(22)})
            else:
                patch_crypt("{1}.{0}".format(*resource.split(":")), data, {1500: 1, 1501: 1})
        except ProfileError as exc:
            problems.append((resource, str(exc)))
    if not problems:
        return None
    return (f"Kangaxx items cannot change {_filenames([resource for resource, _ in problems])}: "
            + "; ".join(reason for _, reason in problems))


def _texts(path: str) -> dict[int, str]:
    with (ROOT / path).open(encoding="utf-8", newline="") as stream:
        return tra_texts(stream.read())


# A TRA entry: @number = ~text~ [sound], optionally followed by its female
# wording ~text~ [sound], which WeiDU writes to dialogf.tlk.
_TRA_ENTRY = re.compile(r'(?m)^@(\d+)\s*=\s*([~"])(.*?)\2(?:\s*\[[^\]]*\])?(?:\s*([~"])(.*?)\4)?', re.DOTALL)


def tra_texts(source: str) -> dict[int, str]:
    """The texts of a TRA file's source, by number.

    Match original delimiters, including multiline text and duplicate @1502
    (WeiDU uses the last definition). Retain authored CRLFs.
    """
    return {number: male for number, (male, _) in tra_variants(source).items()}


def tra_variants(source: str) -> dict[int, tuple[str, str]]:
    """(text, female wording) of a TRA file's source, by number, as tra_texts reads them.

    An entry without a female wording has its text as both.
    """
    return {int(match[1]): (match[3], match[3] if match[4] is None else match[5])
            for match in _TRA_ENTRY.finditer(source)}


def _refs(refs: dict[int, int], required: range | tuple[int, ...]) -> None:
    if any(type(refs.get(key)) is not int or not 0 <= refs[key] < 0xFFFFFFFF
           for key in required):
        raise ProfileError("Original quest option requires allocated TLK text")


def _seal(data: bytes, original: bytes, refs: dict[int, int]) -> bytes:
    trailer = struct.pack("<I52sI", len(original), original[:0x34], len(refs))
    trailer += b"".join(struct.pack("<II", key, value) for key, value in sorted(refs.items()))
    return data + trailer + _TRAILER + struct.pack("<I", len(trailer))


def _recover_dialogue(data: bytes) -> bytes | None:
    """The dialogue under this option's own patch, or None when <data> is no such patch.

    The patch keeps the original bytes after the header and seals the original
    header, size and text references in a trailer; it counts as its own only
    when patching the recovered original with them gives <data> again.
    """
    if len(data) < 12 or data[-12:-4] != _TRAILER:
        return None
    length = struct.unpack_from("<I", data, len(data) - 4)[0]
    if length < 60 or length > len(data) - 12:
        return None
    trailer = data[-12 - length:-12]
    size, header, count = struct.unpack_from("<I52sI", trailer)
    if size < 0x34 or size > len(data) - length - 12 or length != 60 + count * 8:
        return None
    refs = dict(struct.unpack_from("<II", trailer, 60 + index * 8) for index in range(count))
    if len(refs) != count:
        return None
    original = header + data[0x34:size]
    try:
        if _patch_hlskull(original, refs) != data:
            return None
    except ProfileError:
        return None
    return original


_LINE_REST = re.compile(rb"[ \t]*(?:\r\n|\n)?")


def _flag_tests(text: bytes) -> list | None:
    """The calls of a reply's trigger text that test the campaign flag; None if it cannot be read."""
    found = calls(text)
    if found is None:
        return None
    return [call for call in found
            if call.name.lower() in (b"global", b"!global") and len(call.args) == 3
            and (string_argument(text, call, 0) or b"").upper() == KANGAXX_GLOBAL.encode()
            and (string_argument(text, call, 1) or b"").upper() == b"GLOBAL"
            and integer_argument(text, call, 2) == 1]


def _internal_target(dlg: "_Dialogue", row: bytes) -> int | None:
    """The state of this dialogue a reply leads to, or None."""
    if struct.unpack_from("<I", row, 0)[0] & 8 or bytes(row[20:28]).rstrip(b"\0").upper() != dlg.name:
        return None
    return struct.unpack_from("<I", row, 28)[0]


def _strip_dialogue(data: bytes) -> bytes | None:
    """The dialogue under this option's own patch, found by its meaning; None when no reply tests the flag.

    Another mod that rewrites the patched dialogue keeps its replies but not
    the recovery trailer. A reply that tests the campaign flag set is this
    option's and goes; one that tests it clear is the original reply and loses
    that test. The key states the removed replies led to go as well where they
    end the dialogue and no other reply leads there; else they stay, unreachable.
    """
    try:
        dlg = _Dialogue(data, "HLSKULL")
    except (GameTextError, ProfileError):
        return None
    found, keys, rows = False, set(), []
    for state in dlg.states:
        first, count = struct.unpack_from("<II", state, 4)
        if first + count > len(dlg.transitions):
            return None
        kept = []
        for transition in dlg.transitions[first:first + count]:
            flags, _reply, _journal, trigger = struct.unpack_from("<4I", transition)
            text = dlg.triggers[trigger] if flags & 2 and trigger < len(dlg.triggers) else b""
            tests = _flag_tests(text) if text else None
            if not tests:
                kept.append(transition)
                continue
            found = True
            if any(call.name.lower() == b"global" for call in tests):
                target = _internal_target(dlg, transition)
                if target is not None:
                    keys.add(target)
                continue
            rest, at = b"", 0
            for call in tests:
                rest += text[at:call.start]
                at = _LINE_REST.match(text, call.end).end()
            rest += text[at:]
            row = bytearray(transition)
            if rest.strip(b" \t\r\n"):
                dlg.triggers.append(rest)
                struct.pack_into("<I", row, 12, len(dlg.triggers) - 1)
            else:
                struct.pack_into("<I", row, 0, flags & ~2)
                struct.pack_into("<I", row, 12, 0)
            kept.append(row)
        rows.append(kept)
    if not found:
        return None
    for key in sorted(keys, reverse=True):
        if key + 7 == len(rows) and not any((_internal_target(dlg, row) or 0) >= key
                                            for kept in rows[:key] for row in kept):
            del rows[key:], dlg.states[key:]
    dlg.transitions = []
    for state, kept in zip(dlg.states, rows):
        struct.pack_into("<II", state, 4, len(dlg.transitions), len(kept))
        dlg.transitions.extend(kept)
    return dlg.render()


def original_dialogue(name: str, data: bytes) -> bytes:
    """The dialogue without this option's own earlier patch; any other bytes are the original.

    The recovery trailer gives the original bytes; where another mod rewrote
    the patched dialogue since, the patch is found by its meaning.
    """
    if name != "hlskull.dlg":
        raise ProfileError("Unsupported original-option dialogue")
    recovered = _recover_dialogue(data)
    original = data if recovered is None else recovered
    stripped = _strip_dialogue(original)
    return original if stripped is None else stripped


class _Dialogue:
    def __init__(self, data: bytes, name: str):
        if len(data) < 0x34 or data[:8] != b"DLG V1.0":
            raise ProfileError("Invalid original-option DLG header")
        self.data, self.name = data, name.encode("ascii")
        ns, so, nt, to, sto, nst, tto, ntt, ao, na = struct.unpack_from("<10I", data, 8)
        self.states = [bytearray(row) for row in _table(data, so, ns, 16)]
        self.transitions = [bytearray(row) for row in _table(data, to, nt, 32)]
        self.state_triggers = [_string(data, row) for row in _table(data, sto, nst, 8)]
        self.triggers = [_string(data, row) for row in _table(data, tto, ntt, 8)]
        self.actions = [_string(data, row) for row in _table(data, ao, na, 8)]

    def transition(self, target: int | None, *, reply: int | None = None,
                   trigger: str = "", action: str = "", journal: int | None = None) -> bytearray:
        flags = (1 if reply is not None else 0) | (2 if trigger else 0) | (4 if action else 0)
        flags |= 8 if target is None else 0
        flags |= 0x50 if journal is not None else 0
        trigger_id, action_id = 0, 0
        if trigger:
            trigger_id = len(self.triggers)
            self.triggers.append((trigger + "\r\n").encode("ascii"))
        if action:
            action_id = len(self.actions)
            self.actions.append((action + "\r\n").encode("ascii"))
        return bytearray(struct.pack("<5I8sI", flags, 0xFFFFFFFF if reply is None else reply,
                                     journal or 0, trigger_id, action_id,
                                     self.name if target is not None else b"", target or 0))

    def state(self, text: int, transitions: list[bytearray]) -> int:
        index = len(self.states)
        self.states.append(bytearray(struct.pack("<4I", text, len(self.transitions),
                                                len(transitions), 0xFFFFFFFF)))
        self.transitions.extend(transitions)
        return index

    def branch(self, state: int, ordinal: int, flag: str, *, target: int | None = None,
               journal: int | None = None) -> None:
        row = self.states[state]
        first, count = struct.unpack_from("<II", row, 4)
        unreadable = f"{self.name.decode('ascii')}.DLG has a reply that cannot be read"
        if ordinal >= count or first + count > len(self.transitions):
            raise ProfileError(unreadable)
        original = self.transitions[first + ordinal]
        flags, _reply, _journal, trigger_id = struct.unpack_from("<4I", original)
        if flags & 2 and trigger_id >= len(self.triggers):
            raise ProfileError(unreadable)
        prior = self.triggers[trigger_id] if flags & 2 else b""
        replacement = []
        for selected in (False, True):
            branch = bytearray(original)
            guard = f'{"" if selected else "!"}Global("{flag}","GLOBAL",1)\r\n'.encode("ascii")
            self.triggers.append(prior + guard)
            struct.pack_into("<I", branch, 0, flags | 2)
            struct.pack_into("<I", branch, 12, len(self.triggers) - 1)
            if selected and target is not None:
                struct.pack_into("<8sI", branch, 20, self.name, target)
            if selected and journal is not None:
                # The selected copy adds <journal> as an unsolved quest entry,
                # whatever kind of entry (if any) the original added.
                struct.pack_into("<I", branch, 0, (flags | 2) & ~0x180 | 0x50)
                struct.pack_into("<I", branch, 8, journal)
            replacement.append(branch)
        new_rows = (self.transitions[first:first + ordinal] + replacement +
                    self.transitions[first + ordinal + 1:first + count])
        struct.pack_into("<II", row, 4, len(self.transitions), len(new_rows))
        self.transitions.extend(new_rows)

    def render(self) -> bytes:
        out = bytearray(self.data)

        def strings(values: list[bytes]) -> list[bytes]:
            result = []
            for value in values:
                result.append(struct.pack("<II", len(out), len(value)))
                out.extend(value)
            return result

        st, tt, actions = strings(self.state_triggers), strings(self.triggers), strings(self.actions)

        def table(rows: list[bytes]) -> int:
            out.extend(b"\0" * (-len(out) % 4))
            position = len(out)
            out.extend(b"".join(rows))
            return position

        so, to, sto, tto, ao = (table(self.states), table(self.transitions),
                               table(st), table(tt), table(actions))
        struct.pack_into("<10I", out, 8, len(self.states), so, len(self.transitions), to,
                         sto, len(st), tto, len(tt), ao, len(actions))
        return bytes(out)


def _patch_hlskull(data: bytes, refs: dict[int, int]) -> bytes:
    """Branch states 5, 6 and 10 of this HLSKULL.DLG and append the key states after its own."""
    _refs(refs, range(22))
    try:
        dlg = _Dialogue(data, "HLSKULL")
    except (GameTextError, ProfileError):
        raise ProfileError("HLSKULL.DLG cannot be read as a dialogue") from None
    for state in KANGAXX_STATES:
        if state >= len(dlg.states) or struct.unpack_from("<I", dlg.states[state], 8)[0] == 0:
            raise ProfileError(f"HLSKULL.DLG has no reply in state {state} to change")
        first, count = struct.unpack_from("<II", dlg.states[state], 4)
        if first + count > len(dlg.transitions):
            raise ProfileError("HLSKULL.DLG has a reply that cannot be read")
    branch, keys, keys2, onekey, nokey, body, altexit = range(len(dlg.states), len(dlg.states) + 7)
    tr = dlg.transition
    dlg.state(refs[0], [tr(keys, reply=refs[1]), tr(body, reply=refs[2]), tr(6, reply=56194)])
    dlg.state(refs[3], [tr(keys2)])
    dlg.state(refs[4], [tr(10, reply=refs[5]), tr(body, reply=refs[6]),
                         tr(onekey, reply=refs[7], trigger='PartyHasItem("flrward1")'),
                         tr(nokey, reply=refs[7], trigger='!PartyHasItem("flrward1")'), tr(6, reply=refs[8])])
    dlg.state(refs[9], [tr(10, reply=refs[10]), tr(6, reply=refs[11])])
    dlg.state(refs[12], [tr(altexit, reply=refs[13]), tr(body, reply=refs[14]), tr(6, reply=refs[15])])
    dlg.state(refs[16], [tr(10, reply=refs[17]), tr(keys, reply=refs[21]), tr(6, reply=refs[18])])
    dlg.state(refs[19], [tr(None, action='SetGlobal("KangaxxQuest","GLOBAL",1)', journal=refs[20])])
    for state in (5, 6):
        dlg.branch(state, 0, KANGAXX_GLOBAL, target=branch)
    dlg.branch(10, 0, KANGAXX_GLOBAL, journal=refs[20])
    return _seal(dlg.render(), data, refs)


def patch_hlskull(data: bytes, refs: dict[int, int]) -> bytes:
    """Patch HLSKULL.DLG, or the dialogue under this option's own earlier patch, with refs[0..22]."""
    return _patch_hlskull(original_dialogue("hlskull.dlg", data), refs)


def _journal_pattern(ref: int) -> bytes:
    return (rb"(?m)^([ \t]*)createEntry[ \t]*\([ \t]*(\d+),[ \t]*-1,[ \t]*"
            + str(ref).encode() + rb",[ \t]*\{\},[ \t]*nil[ \t]*\)[ \t]*(\r?\n)")


def patch_kangaxx_journal(lua: bytes, patched_dialogue: bytes) -> bytes:
    """Register the appended journal under the installed Kangaxx quest title.

    The title is the quest of the original state 10 journal entry. Where the
    journal table has no such quest, or already lists the new entry, it stays
    as it is: the entry then shows without that title.
    """
    original = original_dialogue("hlskull.dlg", patched_dialogue)
    if original == patched_dialogue:
        return lua
    old, new = _Dialogue(original, "HLSKULL"), _Dialogue(patched_dialogue, "HLSKULL")
    old_first = struct.unpack_from("<I", old.states[10], 4)[0]
    new_first = struct.unpack_from("<I", new.states[10], 4)[0]
    old_ref = struct.unpack_from("<I", old.transitions[old_first], 8)[0]
    new_ref = struct.unpack_from("<I", new.transitions[new_first + 1], 8)[0]
    if re.search(_journal_pattern(new_ref), lua):
        return lua
    for anchor in re.finditer(_journal_pattern(old_ref), lua):
        title = anchor[2]
        quest = rb"(?m)^[ \t]*createQuest[ \t]*\([ \t]*" + title + rb"[ \t]*\)"
        if re.search(quest, lua[:anchor.start()]):
            entry = (anchor[1] + b"createEntry    ( " + title + b", -1, " + str(new_ref).encode()
                     + b", {}, nil )" + anchor[3])
            return lua[:anchor.end()] + entry + lua[anchor.end():]
    return lua


_CRYPTS = {"crypt526.bcs": "AR0526", "crypt202.bcs": "AR0202"}
_GLOBAL = 16399  # Global(), trigger.ids 0x400F
_SET_GLOBAL = 30  # SetGlobal(), action.ids
_DISPLAY_STRING_HEAD = 269  # DisplayStringHead(), action.ids


def _crypt_area(name: str) -> str:
    if name not in _CRYPTS:
        raise ProfileError("Unsupported original crypt script")
    return _CRYPTS[name]


def _nobody(nl: bytes) -> bytes:
    return b'0 0 0 0 0 0 0 0 0 0 0 0 ""OB' + nl


def _trigger(value: bytes, nl: bytes) -> bytes:
    return b"TR" + nl + value + nl + _nobody(nl) + b"TR" + nl


def _display(ref: int, nl: bytes) -> bytes:
    """DisplayStringHead(Myself,<ref>) as the compiler writes it."""
    return (b"AC" + nl + b"269OB" + nl + _nobody(nl) + b"OB" + nl + b'0 0 0 0 0 0 0 1 0 0 0 0 ""OB' + nl
            + b"OB" + nl + _nobody(nl) + str(ref).encode() + b' 0 0 0 0"" "" AC' + nl)


def _guarded(triggers, selected: bool) -> bool:
    """Whether a block tests Global("FLPR_KANGAXX","GLOBAL",1) (or its negation, for not <selected>)."""
    return any(trigger.opcode == _GLOBAL and trigger.value == 1 and trigger.negated != selected
               and trigger.strings[0].upper() == b"GLOBAL" + KANGAXX_GLOBAL.encode() for trigger in triggers)


def _crypt_patch(data: bytes, area: str, refs: dict[int, int]) -> bytes:
    """Put the ward stone's two blocks before the crypt block that opens it on the first click.

    That block tests the area's UsedCrypt variable for 0; it is found by its
    meaning, wherever other mods moved it. It stays for other campaigns.
    """
    _refs(refs, (1500, 1501))
    label = f"CRYPT{area[3:]}.BCS"
    variable = (area + "UsedCrypt").upper().encode()
    with naming(label):
        script = script_blocks(data)
        nl = script.newline
        found = None
        for index, block in enumerate(script.blocks):
            head, conditions, response = block_parts(block, nl)
            if any(trigger.opcode == _GLOBAL and trigger.value == 0 and not trigger.negated
                   and trigger.strings[0].upper() == variable for trigger in block_triggers(conditions, nl)):
                found = index, head, conditions, response, block_actions(response, nl)
                break
    if found is None:
        raise ProfileError(f"{label} has no block that opens the crypt on the first click")
    index, head, conditions, response, actions = found
    if not actions:
        raise ProfileError(f"{label} has no action in the block that opens the crypt")
    boundary = b"CO" + nl
    ward = _trigger(b'16450 0 0 0 0 "flrward1" "" OB', nl)  # PartyHasItem, trigger.ids 0x4042.
    quest = _trigger(b'16399 1 0 0 0 "GLOBALKangaxxQuest" "" OB', nl)
    guard = _global_guard(KANGAXX_GLOBAL, True, nl)
    excluded_guard = _global_guard(KANGAXX_GLOBAL, False, nl)
    take = (b"AC" + nl + b"116OB" + nl + _nobody(nl) + (b"OB" + nl + _nobody(nl)) * 2
            + b'0 0 0 0 0"flrward1" "" AC' + nl)  # TakePartyItem("flrward1")
    # The stone is taken right after the block marks the crypt used, or first;
    # the block's first DisplayStringHead shows the opened text, or it is added.
    advance = next((action for action in actions if action.opcode == _SET_GLOBAL and action.integer == 1
                    and action.strings[0].upper() == variable), None)
    display = next((action for action in actions if action.opcode == _DISPLAY_STRING_HEAD), None)
    at = advance.end if advance else actions[0].start
    edits = [(at, at, take)]
    if display is None:
        edits.append((actions[-1].end, actions[-1].end, _display(refs[1501], nl)))
    else:
        line = response.rindex(nl, display.start, display.end - len(nl)) + len(nl)
        number = re.match(rb"-?[0-9]+", response[line:display.end])
        edits.append((line, line + number.end(), str(refs[1501]).encode()))
    selected_response = response
    for start, end, value in sorted(edits, reverse=True):
        selected_response = selected_response[:start] + value + selected_response[end:]
    selected = head + boundary + conditions + guard + ward + quest + boundary + selected_response
    excluded = head + boundary + conditions + excluded_guard + boundary + response
    # The first action follows RESPONSE's weight directly (100AC).
    blocked_response = (b"RS" + nl + b"RE" + nl + b"100" + _display(refs[1500], nl)
                        + b"RE" + nl + b"RS" + nl + b"CR" + nl)
    either_missing = _trigger(b'16521 2 0 0 0 "" "" OB', nl)  # OR, trigger.ids 0x4089.
    either_missing += ward.replace(b'16450 0 0 ', b'16450 0 1 ', 1)
    either_missing += quest.replace(b'16399 1 0 ', b'16399 1 1 ', 1)
    blocked = head + boundary + conditions + guard + either_missing + boundary + blocked_response
    return (script.prefix + b"".join(script.blocks[:index]) + blocked + selected + excluded
            + b"".join(script.blocks[index + 1:]) + script.suffix)


def _recover_crypt(data: bytes) -> bytes | None:
    """The script under this option's own patch, found by its meaning; None when no block tests the flag.

    The patch puts the sealed and the opened crypt under the campaign flag and
    the original block under its negation. Blocks that test the flag set go,
    a block that tests it clear loses that test, wherever other mods moved or
    changed them.
    """
    try:
        script = script_blocks(data)
        nl = script.newline
        found, kept = False, []
        for block in script.blocks:
            head, conditions, response = block_parts(block, nl)
            triggers = block_triggers(conditions, nl)
            if _guarded(triggers, True):
                found = True
            elif _guarded(triggers, False):
                found = True
                for trigger in reversed(triggers):
                    if _guarded([trigger], False):
                        conditions = conditions[:trigger.start] + conditions[trigger.end:]
                kept.append(head + b"CO" + nl + conditions + b"CO" + nl + response)
            else:
                kept.append(block)
    except ProfileError:
        return None
    return script.prefix + b"".join(kept) + script.suffix if found else None


def original_crypt(name: str, data: bytes) -> bytes:
    """The crypt script without this option's own earlier patch; any other bytes are the original."""
    _crypt_area(name)
    recovered = _recover_crypt(data)
    return data if recovered is None else recovered


def patch_crypt(name: str, data: bytes, refs: dict[int, int]) -> bytes:
    """Patch a crypt script, or the script under this option's own earlier patch, with refs 1500 and 1501."""
    return _crypt_patch(original_crypt(name, data), _crypt_area(name), refs)


def kangaxx_own_patch(resource: str, data: bytes) -> bool:
    """Whether <data>, the game's file of one of KANGAXX_RESOURCES, carries this option's own patch.

    patch_hlskull and patch_crypt recognise it in the file as it is, whatever
    other mods changed there since, and patch that file again; the export
    takes such a file as its own, whatever the scan read before Apply wrote it.
    """
    if resource not in KANGAXX_RESOURCES:
        raise ProfileError("Unsupported original-option resource")
    kind, name = resource.split(":")
    recover = original_dialogue if kind == "dlg" else original_crypt
    return recover(f"{name}.{kind}", data) != data


def ward_item(refs: dict[int, int]) -> bytes:
    """Original copy/ward.itm with component-520 name, descriptions and icon."""
    _refs(refs, (1502, 1503, 1504))
    item = bytearray((ROOT / "copy/ward.itm").read_bytes())
    for offset, ref in ((8, refs[1503]), (12, refs[1503]), (0x50, refs[1504]), (0x54, refs[1502])):
        struct.pack_into("<I", item, offset, ref)
    item[0x3A:0x42] = b"flrward1"
    return bytes(item)


def prepare_quest_options(resources: dict[str, bytes], text: GameText, *,
                          kangaxx: bool = False,
                          language: str = "en_us") -> tuple[dict[str, bytes], GameText]:
    """Return selected patched resources and the game text, leaving file writes to caller.

    Input resource keys are lowercase filenames. Kangaxx needs HLSKULL.DLG and
    CRYPT526/CRYPT202.BCS. Generated ward ITM/BAM are included in Kangaxx
    output. Kangaxx's texts are in the game's <language> where CIR has all of
    them, otherwise in English, with their female wordings in dialogf.tlk.
    The caller sets the campaign flag explicitly.
    """
    from .translations import option_lines  # translations imports this module

    if type(kangaxx) is not bool:
        raise ProfileError("Original quest option selections must be Booleans")
    output = {}

    def resource(name: str) -> bytes:
        if name not in resources:
            raise ProfileError(f"Original quest option requires {name}")
        return resources[name]

    if kangaxx:
        found = option_lines(language, KANGAXX_LINES)
        text, refs = text.append(found[line] for line in KANGAXX_LINES)
        refs = dict(zip(KANGAXX_LINES, refs))
        dialogue_refs = {key: ref for (file, key), ref in refs.items() if file == "hlskull.tra"}
        item_refs = {key: ref for (file, key), ref in refs.items() if file == "in-game.tra"}
        output["hlskull.dlg"] = patch_hlskull(resource("hlskull.dlg"), dialogue_refs)
        for name in ("crypt526.bcs", "crypt202.bcs"):
            output[name] = patch_crypt(name, resource(name), item_refs)
        output["flrward1.itm"] = ward_item(item_refs)
        output["flrward1.bam"] = (ROOT / "copy/flrward1.bam").read_bytes()
    return output, text
