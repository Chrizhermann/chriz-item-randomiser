"""EE Fixpack's consolidated Bernard store stock (AR0406.BCS -> bernard2.sto).

Without EE Fixpack, Bernard's post-Hendak weapons and scrolls sit in
BERNARD2.STO and move as ordinary shop sources. EE Fixpack's "consolidate
bernard's store" copies BERNARD.STO over BERNARD2.STO, lets Bernard open
BERNARD2 from Day 1, and moves the post-Hendak additions into one block in
AR0406.BCS (AddStoreItem("bernard2", ..., 1, 1) once Lehtinan dies or turns
friendly).

CIR detects that runtime store update when reading AR0406.BCS:
- Each of CIR's 11 moved items binds to bcs:ar0406 with adapter
  ``bernard-store-v1``, gated linearly in AR0406.BCS (1 main block rewrite
  plus 2 small helper blocks per item and 1 final open-flag block, avoiding
  2^N block explosion).
- Extended-pool shop targets pointing at bernard2.sto carry
  ``open_global = "FLPR_BERNARD"`` so shop delivery waits until AR0406.BCS
  runs Bernard's post-Lehtinan stock update.
"""
from __future__ import annotations

from .profiles import ProfileError
from .quest_rewards import _global_action, _global_guard
from .script_text import (block_actions, block_parts, block_triggers, naming,
                          response_spans, script_blocks)

ADAPTER_ID = "bernard-store-v1"
QUEST = "ar0406"
RESOURCE = "bcs:ar0406"
STORE_RESOURCE = "sto:bernard2"
OPEN_GLOBAL = "FLPR_BERNARD"
DISPATCH_GLOBAL = "FLPR_DBER"

ROWS = {
    "bg2:base:item:39": {"suffix": "B39", "item": "blun19", "source_ref": "lists/items/base/bg2.2da:39",
                         "family": "base", "tier": "2", "token": "13", "ident": "x"},
    "bg2:base:item:52": {"suffix": "B52", "item": "sw1h40", "source_ref": "lists/items/base/bg2.2da:52",
                         "family": "base", "tier": "3", "token": "06", "ident": "x"},
    "bg2:base:item:78": {"suffix": "B78", "item": "slng07", "source_ref": "lists/items/base/bg2.2da:78",
                         "family": "base", "tier": "4", "token": "11", "ident": "x"},
    "bg2:base:item:103": {"suffix": "B103", "item": "ax1h12", "source_ref": "lists/items/base/bg2.2da:103",
                          "family": "base", "tier": "5", "token": "15", "ident": "x"},
    "bg2:base:item:116": {"suffix": "B116", "item": "ax1h10", "source_ref": "lists/items/base/bg2.2da:116",
                          "family": "base", "tier": "6", "token": "11", "ident": "x"},
    "bg2:mode2:item:13": {"suffix": "M13", "item": "blun16", "source_ref": "lists/items/mode2/bg2.2da:13",
                          "family": "mode2", "tier": "2", "token": "w02", "ident": "x"},
    "bg2:mode2:item:195": {"suffix": "M195", "item": "scrl7s", "source_ref": "lists/items/mode2/bg2.2da:195",
                           "family": "mode2", "tier": "s6", "token": "w17", "ident": "sw26"},
    "bg2:mode2:item:239": {"suffix": "M239", "item": "scrl8l", "source_ref": "lists/items/mode2/bg2.2da:239",
                           "family": "mode2", "tier": "s7", "token": "w12", "ident": "sw16"},
    "bg2:mode2:item:243": {"suffix": "M243", "item": "scrl8i", "source_ref": "lists/items/mode2/bg2.2da:243",
                           "family": "mode2", "tier": "s7", "token": "w16", "ident": "x"},
    "bg2:mode2:item:248": {"suffix": "M248", "item": "scrl8d", "source_ref": "lists/items/mode2/bg2.2da:248",
                           "family": "mode2", "tier": "s7", "token": "w21", "ident": "sw1b"},
    "bg2:mode2:item:256": {"suffix": "M256", "item": "scrl9e", "source_ref": "lists/items/mode2/bg2.2da:256",
                           "family": "mode2", "tier": "s8", "token": "w05", "ident": "x"},
}
ITEMS = {spec["item"]: (row_id, spec["suffix"]) for row_id, spec in ROWS.items()}
SUFFIXES = {spec["suffix"]: spec["item"] for spec in ROWS.values()}
TARGET_IDS = frozenset(f"bg2:mode2:target:{n}" for n in (5, 12, 191, 244, 249))

_EMPTY_OBJECT = b'0 0 0 0 0 0 0 0 0 0 0 0 ""'
_EMPTY_OBJECTS = (_EMPTY_OBJECT, _EMPTY_OBJECT, _EMPTY_OBJECT)
_ROUTE_PREFIX = "The Bernard store route in AR0406.BCS cannot be used: "
_MODIFIED_ERROR = "AR0406.BCS carries a modified Chriz Item Randomiser Bernard patch"


def is_bernard_source_row(row: object) -> bool:
    """Whether <row> is one of the 11 Bernard store source rows EE Fixpack moves to AR0406.BCS."""
    if not isinstance(row, dict):
        return False
    spec = ROWS.get(row.get("id"))
    if spec is None:
        return False
    return (row.get("campaign") == "bg2" and row.get("source") == "bernard2.sto" and
            all(row.get(key) == spec[key] for key in ("source_ref", "family", "tier", "token", "ident")) and
            ("resref" not in row or row["resref"] == spec["item"]))


def source_spec(source_id: str) -> dict:
    """Exact Bernard store script binding for <source_id>."""
    row_id = source_id[16:] if source_id.startswith("original-source:") else ""
    spec = ROWS.get(row_id)
    if spec is None:
        raise ProfileError(f"Unsupported Bernard store source: {source_id}")
    suffix = spec["suffix"]
    return {
        "quest": QUEST, "resource": RESOURCE, "item": spec["item"],
        "selected_global": f"FLPR_QBER_{suffix}",
        "consumed_global": f"FLPR_XBER_{suffix}",
    }


def _continue_action(newline: bytes) -> bytes:
    object_line = _EMPTY_OBJECT + b"OB" + newline
    return (b"AC" + newline + b"36OB" + newline +
            object_line + (b"OB" + newline + object_line) * 2 +
            b'0 0 0 0 0"" "" AC' + newline)


def _is_bernard_markup(action) -> bool:
    return (action.opcode == 360 and action.objects == _EMPTY_OBJECTS and
            action.strings[0].lower() == b"bernard2")


def _is_bernard_add(action) -> bool:
    return (action.opcode == 363 and action.objects == _EMPTY_OBJECTS and
            action.strings[0].lower() == b"bernard2")


def _has_markers(data: bytes) -> bool:
    return any(marker in data for marker in
               (b"FLPR_BERNARD", b"FLPR_DBER", b"FLPR_QBER_", b"FLPR_XBER_"))


def _helper_block(triggers: bytes, body: bytes, newline: bytes) -> bytes:
    return (b"CR" + newline + b"CO" + newline + triggers + b"CO" + newline +
            b"RS" + newline + b"RE" + newline + b"100" + body + b"RE" + newline +
            b"RS" + newline + b"CR" + newline)


def _bernard_blocks(script) -> list[int]:
    indices = []
    for index, block in enumerate(script.blocks):
        _, _, responses = block_parts(block, script.newline)
        actions = block_actions(responses, script.newline)
        if any(_is_bernard_markup(action) or _is_bernard_add(action) for action in actions):
            indices.append(index)
    return indices


def _patch_raw(raw: bytes) -> bytes:
    if _has_markers(raw):
        raise ProfileError(_MODIFIED_ERROR)
    with naming("AR0406.BCS"):
        script = script_blocks(raw)
        nl = script.newline
        indices = _bernard_blocks(script)
        if not indices:
            raise ProfileError(_ROUTE_PREFIX + "AR0406.BCS has no BERNARD2 store update")
        if len(indices) > 1:
            raise ProfileError(_ROUTE_PREFIX + "AR0406.BCS updates BERNARD2 in more than one block")
        target = indices[0]
        head, conditions, responses = block_parts(script.blocks[target], nl)
        spans = response_spans(responses, nl)
        if len(spans) != 1:
            raise ProfileError(_ROUTE_PREFIX + "AR0406.BCS updates BERNARD2 in weighted responses")
        actions = block_actions(responses, nl)
    by_item: dict[str, list] = {}
    for action in actions:
        if _is_bernard_add(action):
            by_item.setdefault(action.strings[1].decode("ascii", "replace").lower(), []).append(action)
    edits: list[tuple[int, int, bytes]] = []
    helpers: list[tuple[str, bytes]] = []
    for action in actions:
        if not _is_bernard_add(action):
            continue
        item = action.strings[1].decode("ascii", "replace").lower()
        info = ITEMS.get(item)
        if info is None:
            continue
        group = by_item[item]
        if len(group) != 1 or action.integer != 1:
            continue
        _, suffix = info
        edits.append((action.start, action.end, _global_action(f"FLPR_DBER_{suffix}", nl)))
        helpers.append((suffix, responses[action.start:action.end]))
    tail_at = actions[-1].start if actions and actions[-1].opcode == 36 else spans[0][1] - len(b"RE" + nl)
    edits.append((tail_at, tail_at, _global_action(DISPATCH_GLOBAL, nl)))
    edits.sort(key=lambda item: (item[0], item[1]))
    parts, cursor = [], 0
    for start, end, replacement in edits:
        parts.append(responses[cursor:start])
        parts.append(replacement)
        cursor = end
    parts.append(responses[cursor:])
    rewritten_block = head + b"CO" + nl + conditions + b"CO" + nl + b"".join(parts)
    emitted = []
    for suffix, original_action in helpers:
        emitted.append(_helper_block(
            _global_guard(f"FLPR_DBER_{suffix}", True, nl) +
            _global_guard(f"FLPR_QBER_{suffix}", False, nl) +
            _global_guard(f"FLPR_XBER_{suffix}", False, nl),
            original_action + _global_action(f"FLPR_XBER_{suffix}", nl) + _continue_action(nl),
            nl))
        emitted.append(_helper_block(
            _global_guard(f"FLPR_DBER_{suffix}", True, nl) +
            _global_guard(f"FLPR_QBER_{suffix}", True, nl) +
            _global_guard(f"FLPR_XBER_{suffix}", False, nl),
            _global_action(f"FLPR_XBER_{suffix}", nl) + _continue_action(nl),
            nl))
    emitted.append(_helper_block(
        _global_guard(DISPATCH_GLOBAL, True, nl) + _global_guard(OPEN_GLOBAL, False, nl),
        _global_action(OPEN_GLOBAL, nl),
        nl))
    out_blocks = [*script.blocks[:target], rewritten_block, *emitted, *script.blocks[target + 1:]]
    return script.prefix + b"".join(out_blocks) + script.suffix


def unpatched_script(data: bytes) -> bytes:
    """Restore an unpatched AR0406.BCS from our Bernard patch, or return <data> unchanged."""
    if not _has_markers(data):
        return data
    try:
        script = script_blocks(data)
        nl = script.newline
        parsed = []
        originals: dict[str, bytes] = {}
        for block in script.blocks:
            head, conditions, responses = block_parts(block, nl)
            triggers = block_triggers(conditions, nl)
            actions = block_actions(responses, nl)
            dber_suffix = next(
                (trigger.strings[0][len(b"GLOBALFLPR_DBER_"):].decode("ascii", "replace") for trigger in triggers
                 if trigger.opcode == 16399 and trigger.value == 1 and not trigger.negated and
                 trigger.strings[1] == b"" and trigger.strings[0].startswith(b"GLOBALFLPR_DBER_")),
                None)
            is_final = any(trigger.opcode == 16399 and trigger.value == 1 and not trigger.negated and
                           trigger.strings == (b"GLOBALFLPR_DBER", b"") for trigger in triggers)
            if dber_suffix is not None:
                negated_q = any(trigger.opcode == 16399 and trigger.value == 1 and trigger.negated and
                                trigger.strings == (f"GLOBALFLPR_QBER_{dber_suffix}".encode("ascii"), b"")
                                for trigger in triggers)
                if negated_q:
                    if not actions or dber_suffix in originals:
                        raise ProfileError(_MODIFIED_ERROR)
                    originals[dber_suffix] = responses[actions[0].start:actions[0].end]
                continue
            if is_final:
                continue
            parsed.append((block, head, conditions, responses, actions))
        kept_blocks: list[bytes] = []
        for block, head, conditions, responses, actions in parsed:
            rewritten, cursor, modified = [], 0, False
            for action in actions:
                if (action.opcode == 30 and action.objects == _EMPTY_OBJECTS and action.integer == 1 and
                        action.strings[1] == b""):
                    name = action.strings[0]
                    if name == b"GLOBALFLPR_DBER":
                        rewritten.append(responses[cursor:action.start])
                        cursor = action.end
                        modified = True
                    elif name.startswith(b"GLOBALFLPR_DBER_"):
                        suffix = name[len(b"GLOBALFLPR_DBER_"):].decode("ascii", "replace")
                        if suffix not in originals:
                            raise ProfileError(_MODIFIED_ERROR)
                        rewritten.append(responses[cursor:action.start])
                        rewritten.append(originals[suffix])
                        cursor = action.end
                        modified = True
            if modified:
                rewritten.append(responses[cursor:])
                kept_blocks.append(head + b"CO" + nl + conditions + b"CO" + nl + b"".join(rewritten))
            else:
                kept_blocks.append(block)
        restored = script.prefix + b"".join(kept_blocks) + script.suffix
        if _patch_raw(restored) != data:
            raise ProfileError(_MODIFIED_ERROR)
        return restored
    except ProfileError:
        raise ProfileError(_MODIFIED_ERROR) from None


def own_patch(data: bytes) -> bool:
    """Whether <data> carries CIR's own Bernard store patch."""
    if not _has_markers(data):
        return False
    unpatched_script(data)
    return True


def patch_script(data: bytes) -> bytes:
    """Return AR0406.BCS with CIR's Bernard store gates applied (idempotent)."""
    return _patch_raw(unpatched_script(data))


def inspect_script(data: bytes) -> tuple[bool, str | None, dict[str, str]]:
    """Inspect AR0406.BCS for EE Fixpack's Bernard store update.

    Returns ``(has_update_block, block_error, reasons_by_item)``.
    """
    try:
        raw = unpatched_script(data)
        with naming("AR0406.BCS"):
            script = script_blocks(raw)
            indices = _bernard_blocks(script)
    except ProfileError as exc:
        msg = str(exc)
        return True, msg, {item: msg for item in ITEMS}
    if not indices:
        return False, None, {item: f"AR0406.BCS does not add {item.upper()} to BERNARD2" for item in ITEMS}
    if len(indices) > 1:
        msg = "AR0406.BCS updates BERNARD2 in more than one block"
        return True, msg, {item: msg for item in ITEMS}
    try:
        with naming("AR0406.BCS"):
            _, _, responses = block_parts(script.blocks[indices[0]], script.newline)
            spans = response_spans(responses, script.newline)
            if len(spans) != 1:
                msg = "AR0406.BCS updates BERNARD2 in weighted responses"
                return True, msg, {item: msg for item in ITEMS}
            actions = block_actions(responses, script.newline)
    except ProfileError as exc:
        msg = str(exc)
        return True, msg, {item: msg for item in ITEMS}
    by_item: dict[str, list] = {}
    for action in actions:
        if _is_bernard_add(action):
            by_item.setdefault(action.strings[1].decode("ascii", "replace").lower(), []).append(action)
    reasons = {}
    for item in ITEMS:
        found = by_item.get(item, [])
        if not found:
            reasons[item] = f"AR0406.BCS does not add {item.upper()} to BERNARD2"
        elif len(found) > 1:
            reasons[item] = f"AR0406.BCS adds {item.upper()} to BERNARD2 more than once"
        elif found[0].integer != 1:
            reasons[item] = f"AR0406.BCS adds {found[0].integer} copies of {item.upper()} to BERNARD2"
    return True, None, reasons
