"""The reviewed Deck of Many Things Key spell's one Create Item effect.

Original Mode 2 replaces opcode 122 through an EFF in lib/weidu_action.tpa.
The native campaign instead invokes FLPRKEY at that same effect position;
the callback retains or suppresses the original ring and records its recipient.
"""
from __future__ import annotations

import struct

from .profiles import ProfileError

EFFECT_OFFSET = 0x12A
SPELL = {
    "quest": "key", "resource": "spl:spin621", "item": "ring41",
    "selected_global": "FLPR_QKEY", "consumed_global": "FLPR_XKEY",
    "event_global": "FLPR_EKEY", "recipient_local": "FLPR_RKEY",
}
PAYLOAD = {"resref": "ring41", "expiration": 0, "charges": [1, 0, 0], "flags": 0}


def _key_effect_offset(data: bytes) -> int:
    """Locate the one ring41 grant (opcode 122 or our 402 FLPRKEY) in an SPL V1 file."""
    if len(data) < 0x72 or data[:8] != b"SPL V1  ":
        raise ProfileError("Unsupported Deck of Many Things Key spell layout")
    abilities_offset, abilities_count, effects_offset, casting_first, casting_count = struct.unpack_from(
        "<IHIHH", data, 0x64
    )
    abilities_end = abilities_offset + abilities_count * 0x28
    if abilities_count and (abilities_offset < 0x72 or abilities_end > len(data)):
        raise ProfileError("Unsupported Deck of Many Things Key spell layout")
    ranges = [(casting_first, casting_count)] if casting_count else []
    for index in range(abilities_count):
        ability = abilities_offset + index * 0x28
        count, first = struct.unpack_from("<HH", data, ability + 0x1E)
        if count:
            ranges.append((first, count))
    total_effects = max((first + count for first, count in ranges), default=0)
    effects_end = effects_offset + total_effects * 0x30
    if total_effects and (
        effects_offset < 0x72
        or effects_end > len(data)
        or (abilities_count and effects_offset < abilities_end and effects_end > abilities_offset)
    ):
        raise ProfileError("Unsupported Deck of Many Things Key spell layout")
    expected_len = max(
        0x72,
        abilities_end if abilities_count else 0x72,
        effects_end if total_effects else 0x72,
    )
    if expected_len != len(data):
        raise ProfileError("Unsupported Deck of Many Things Key spell layout")
    matches = []
    for effect_index in sorted({idx for first, count in ranges for idx in range(first, first + count)}):
        offset = effects_offset + effect_index * 0x30
        opcode = struct.unpack_from("<H", data, offset)[0]
        raw_res = data[offset + 0x14:offset + 0x1C]
        trimmed = raw_res.rstrip(b"\x00")
        is_orig = opcode == 122 and b"\x00" not in trimmed and trimmed.lower() == b"ring41"
        is_patched = opcode == 402 and raw_res == b"FLPRKEY\x00"
        if is_orig or is_patched:
            matches.append(offset)
    if len(matches) != 1:
        raise ProfileError("Unsupported Deck of Many Things Key item effect")
    return matches[0]


def original_key_spell(data: bytes) -> bytes:
    """Return the unpatched SPL V1 bytes or restore opcode 122/ring41 at the located effect."""
    offset = _key_effect_offset(data)
    if struct.unpack_from("<H", data, offset)[0] == 122:
        return bytes(data)
    original = bytearray(data)
    struct.pack_into("<H", original, offset, 122)
    original[offset + 0x14:offset + 0x1C] = b"ring41\0\0"
    return bytes(original)


def patch_key_spell(data: bytes) -> bytes:
    """Replace only the located item effect's opcode and resref; retain timing and targeting."""
    offset = _key_effect_offset(data)
    out = bytearray(data)
    struct.pack_into("<H", out, offset, 402)
    out[offset + 0x14:offset + 0x1C] = b"FLPRKEY\0"
    return bytes(out)
