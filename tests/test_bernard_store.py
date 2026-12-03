"""EE Fixpack Bernard store consolidation tests (Python, Rust parity, and Lua runtime)."""
from __future__ import annotations

import json
from pathlib import Path
import struct
import sys
import unittest
from unittest.mock import patch

from lupa.lua51 import LuaRuntime as Lua51
from lupa.lua53 import LuaRuntime as Lua53
from lupa.luajit21 import LuaRuntime as LuaJIT21

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tests"))

import test_postinstall_native_export as native_tests  # noqa: E402
from test_postinstall_resources import snapshot  # noqa: E402
from test_postinstall_world_formats import item_record, make_are, make_sto  # noqa: E402
from flir_config import bernard_store  # noqa: E402
from flir_config.campaigns import write_campaign  # noqa: E402
from flir_config.original_catalog import resolve_template  # noqa: E402
from flir_config.original_configuration import build_original_configuration  # noqa: E402
from flir_config.profiles import ProfileError  # noqa: E402

SCRIPT_LUA = (ROOT / "prototype" / "FLPRScript.lua").read_text(encoding="utf-8")
CORE_LUA = (ROOT / "prototype" / "FLPRCore.lua").read_text(encoding="utf-8")
GATE_LUA = (ROOT / "prototype" / "FLPRGat.lua").read_text(encoding="utf-8")
NATIVE_LUA = (ROOT / "prototype" / "FLPRNat.lua").read_text(encoding="utf-8")
SHOP_LUA = (ROOT / "prototype" / "FLPRShop.lua").read_text(encoding="utf-8")

_OBJ = b'0 0 0 0 0 0 0 0 0 0 0 0 ""'


def _ac(nl: bytes, opcode: int, integer: int, p4: int, s1: bytes, s2: bytes) -> bytes:
    obj = b"OB" + nl + _OBJ + b"OB" + nl
    return (b"AC" + nl + f"{opcode}".encode("ascii") + obj * 3 +
            f"{integer} 0 0 {p4} 0".encode("ascii") +
            b'"' + s1 + b'" "' + s2 + b'" AC' + nl)


def _tr(nl: bytes, opcode: int, value: int, negated: bool, s1: bytes, s2: bytes = b"") -> bytes:
    neg = 1 if negated else 0
    return (b"TR" + nl + f"{opcode} {value} {neg} 0 0 ".encode("ascii") +
            b'"' + s1 + b'" "' + s2 + b'" OB' + nl + _OBJ + b"OB" + nl + b"TR" + nl)


def _block(nl: bytes, triggers: bytes, actions: list[bytes]) -> bytes:
    return (b"CR" + nl + b"CO" + nl + triggers + b"CO" + nl +
            b"RS" + nl + b"RE" + nl + b"100" + b"".join(actions) + b"RE" + nl +
            b"RS" + nl + b"CR" + nl)


def _itm_with_charges(template: bytes, charges: tuple[int, int, int]) -> bytes:
    data = bytearray(template)
    offset = len(data)
    for charge in charges:
        ability = bytearray(0x38)
        struct.pack_into("<H", ability, 0x22, charge)
        data.extend(ability)
    struct.pack_into("<IH", data, 0x64, offset, len(charges))
    return bytes(data)


def _ee_fixpack_ar0406(nl: bytes = b"\n", items: tuple[str, ...] | None = None, *, with_continue: bool = False) -> bytes:
    if items is None:
        items = tuple(sorted(bernard_store.ITEMS)) + ("scrl8p",)
    intro = _block(nl, _tr(nl, 16399, 1, False, b"GLOBALInitialised"),
                   [_ac(nl, 30, 1, 0, b"GLOBALInitialised", b"")])
    actions = [_ac(nl, 360, 100, 30, b"bernard2", b"")]
    for item in items:
        actions.append(_ac(nl, 363, 1, 1, b"bernard2", item.encode("ascii")))
    actions.append(_ac(nl, 30, 1, 0, b"AR0406cd_update_store", b""))
    if with_continue:
        actions.append(_ac(nl, 36, 0, 0, b"", b""))
    trigs = (_tr(nl, 16399, 0, False, b"AR0406cd_update_store") +
             _tr(nl, 16465, 0, False, b"Lehtinan") +
             _tr(nl, 16399, 0, True, b"GLOBALLehtinanCheap"))
    tail = _block(nl, _tr(nl, 16399, 1, False, b"GLOBALAfter"),
                  [_ac(nl, 30, 1, 0, b"GLOBALAfter", b"")])
    return b"SC" + nl + intro + _block(nl, trigs, actions) + tail + b"SC" + nl


class BernardStoreTests(unittest.TestCase):
    def test_patch_and_byte_exact_unpatch_preserve_unrelated_items(self):
        for nl, with_continue in ((b"\n", False), (b"\r\n", False), (b"\n", True)):
            with self.subTest(nl=nl, with_continue=with_continue):
                raw = _ee_fixpack_ar0406(nl=nl, with_continue=with_continue)
                self.assertFalse(bernard_store.own_patch(raw))
                has_update, block_error, reasons = bernard_store.inspect_script(raw)
                self.assertTrue(has_update)
                self.assertIsNone(block_error)
                self.assertEqual(reasons, {})
                patched = bernard_store.patch_script(raw)
                self.assertNotEqual(patched, raw)
                self.assertIn(b'"bernard2" "scrl8p" AC', patched)
                self.assertIn(b'"GLOBALFLPR_BERNARD"', patched)
                self.assertTrue(bernard_store.own_patch(patched))
                self.assertEqual(bernard_store.patch_script(patched), patched)
                self.assertEqual(bernard_store.unpatched_script(patched), raw)
                # Tampering must be detected cleanly.
                tampered = patched.replace(b'"GLOBALFLPR_XBER_B39"', b'"GLOBALFLPR_XBER_ZZZ"', 1)
                with self.assertRaisesRegex(ProfileError, "modified Chriz Item Randomiser Bernard patch"):
                    bernard_store.own_patch(tampered)
                _, err, _ = bernard_store.inspect_script(tampered)
                self.assertIn("modified Chriz Item Randomiser Bernard patch", err)

    def test_inspect_diagnostics_and_vanilla_script(self):
        plain = b"SC\n" + _block(b"\n", _tr(b"\n", 16399, 1, False, b"GLOBALFoo"),
                                 [_ac(b"\n", 30, 1, 0, b"GLOBALBar", b"")]) + b"SC\n"
        has_update, err, reasons = bernard_store.inspect_script(plain)
        self.assertFalse(has_update)
        self.assertIsNone(err)
        self.assertEqual(len(reasons), len(bernard_store.ITEMS))
        # Missing one item, duplicate another, wrong quantity for another.
        partial = _ee_fixpack_ar0406(items=("blun19", "blun19", "sw1h40"))
        partial = partial.replace(b'1 0 0 1 0"bernard2" "sw1h40"', b'2 0 0 1 0"bernard2" "sw1h40"')
        has_update, err, reasons = bernard_store.inspect_script(partial)
        self.assertTrue(has_update)
        self.assertIsNone(err)
        self.assertEqual(reasons["blun19"], "AR0406.BCS adds BLUN19 to BERNARD2 more than once")
        self.assertEqual(reasons["sw1h40"], "AR0406.BCS adds 2 copies of SW1H40 to BERNARD2")
        self.assertEqual(reasons["ax1h10"], "AR0406.BCS does not add AX1H10 to BERNARD2")

    def test_ee_fixpack_and_vanilla_bernard_export_parity(self):
        f = native_tests.NativeExportTests()
        f.setUp()
        self.addCleanup(f.doCleanups)
        template_itm = (f.override / "synth001.itm").read_bytes()
        for spec in bernard_store.ROWS.values():
            charges = (1, 1, 0) if spec["item"] in ("scrl7s", "scrl8i", "scrl8d", "scrl9e") else (0, 0, 0)
            (f.override / f"{spec['item']}.itm").write_bytes(_itm_with_charges(template_itm, charges))
        (f.override / "ar0406.are").write_bytes(make_are())
        # Buying store (flags=1) with no Bernard sources inside (EE Fixpack layout).
        sto_bytes = bytearray(make_sto([]))
        struct.pack_into("<I", sto_bytes, 0x10, 1)
        (f.override / "bernard2.sto").write_bytes(bytes(sto_bytes))
        raw_bcs = _ee_fixpack_ar0406()
        (f.override / "ar0406.bcs").write_bytes(raw_bcs)
        f.refresh()

        draft = resolve_template(f.catalog, f.world, "bg2-original", items="extended", targets="extended",
                                 options={"scrolls": True})
        by_id = {row["id"]: row for row in draft["items"]}
        for row_id in bernard_store.ROWS:
            self.assertEqual(by_id[row_id]["source_resource"], "bcs:ar0406")
            self.assertEqual(by_id[row_id]["adapter"], "scripted")
            self.assertEqual(by_id[row_id]["binding_problem"], "scripted-source-requires-adapter")

        # Keep the 11 Bernard sources and 5 Bernard targets (no tier gate so all pair freely).
        kept_targets = sorted(bernard_store.TARGET_IDS)
        draft["items"] = [row for row in draft["items"] if row["id"] in bernard_store.ROWS]
        draft["targets"] = [row for row in draft["targets"] if row["id"] in bernard_store.TARGET_IDS]
        with patch("flir_config.original_configuration.resolve_template", return_value=draft):
            config = build_original_configuration(f.catalog, f.world, "bg2-original",
                                                  items="extended", targets="extended",
                                                  options={"scrolls": True})
        self.assertEqual(config["not_used"], [])
        del config["plan"]["randomization"]
        for entry in config["plan"]["targets"]:
            entry["capacity"] = 3
        for reg in config["plan"]["target_registrations"]:
            reg["capacity"] = 3
        revision = write_campaign(config["profile"], f.catalog, f.world, config["plan"], f.store)["revision"]
        f.export(revision)

        base = f.output / "campaign-store" / "revisions" / revision
        native = json.loads(Path(str(base) + ".native.json").read_text())
        for row_id, spec in bernard_store.ROWS.items():
            endpoint = native["sources"][f"original-source:{row_id}"]
            self.assertEqual(endpoint["kind"], "guarded-script")
            self.assertEqual(endpoint["adapter_id"], "bernard-store-v1")
            self.assertEqual(endpoint["selected_global"], f"FLPR_QBER_{spec['suffix']}")
            self.assertEqual(endpoint["consumed_global"], f"FLPR_XBER_{spec['suffix']}")
        for tid in kept_targets:
            endpoint = native["targets"][f"original-target:{tid}"]
            self.assertEqual(endpoint["kind"], "store")
            self.assertEqual(endpoint["store"], "bernard2")
            self.assertEqual(endpoint["open_global"], "FLPR_BERNARD")
            self.assertEqual(endpoint["reward_resource"], "bcs:ar0406")
        patched_bcs = (f.output / "resource-overrides" / "AR0406.BCS").read_bytes()
        self.assertEqual(patched_bcs, bernard_store.patch_script(raw_bcs))

        # Apply AR0406.BCS to override and rescan: re-export produces identical bytes!
        first_export = snapshot(f.output)
        (f.override / "ar0406.bcs").write_bytes(patched_bcs)
        f.refresh()
        f.export(revision)
        self.assertEqual(snapshot(f.output), first_export)

        # Target-only config with EE Fixpack still patches AR0406.BCS and sets open_global.
        draft_target_only = resolve_template(f.catalog, f.world, "bg2-original",
                                             items="standard", targets="extended")
        draft_target_only["items"] = [row for row in draft_target_only["items"]
                                      if row["id"] == "bg2:base:item:39"]
        draft_target_only["targets"] = [row for row in draft_target_only["targets"]
                                        if row["id"] == "bg2:mode2:target:5"]
        with patch("flir_config.original_configuration.resolve_template", return_value=draft_target_only):
            cfg2 = build_original_configuration(f.catalog, f.world, "bg2-original",
                                                items="standard", targets="extended")
        del cfg2["plan"]["randomization"]
        rev2 = write_campaign(cfg2["profile"], f.catalog, f.world, cfg2["plan"], f.store)["revision"]
        f.export(rev2)
        nat2 = json.loads((f.output / "campaign-store" / "revisions" / f"{rev2}.native.json").read_text())
        self.assertEqual(nat2["targets"]["original-target:bg2:mode2:target:5"]["open_global"], "FLPR_BERNARD")

        # Vanilla layout (no EE Fixpack): bernard2.sto holds blun19, AR0406.BCS has no bernard2 update.
        sto_vanilla = bytearray(make_sto([(item_record("blun19", 0, (0, 0, 0), 1), 1, 0)]))
        struct.pack_into("<I", sto_vanilla, 0x10, 1)
        (f.override / "bernard2.sto").write_bytes(bytes(sto_vanilla))
        (f.override / "ar0406.bcs").write_bytes(
            b"SC\n" + _block(b"\n", _tr(b"\n", 16399, 1, False, b"GLOBALVan"),
                             [_ac(b"\n", 30, 1, 0, b"GLOBALVan", b"")]) + b"SC\n")
        f.refresh()
        vanilla_draft = resolve_template(f.catalog, f.world, "bg2-original",
                                         items="standard", targets="extended")
        van_src = next(row for row in vanilla_draft["items"] if row["id"] == "bg2:base:item:39")
        self.assertEqual(van_src["source_resource"], "sto:bernard2")
        self.assertIsNone(van_src["adapter"])
        vanilla_draft["items"] = [van_src]
        vanilla_draft["targets"] = [row for row in vanilla_draft["targets"] if row["id"] == "bg2:mode2:target:5"]
        with patch("flir_config.original_configuration.resolve_template", return_value=vanilla_draft):
            van_cfg = build_original_configuration(f.catalog, f.world, "bg2-original",
                                                   items="standard", targets="extended")
        del van_cfg["plan"]["randomization"]
        van_rev = write_campaign(van_cfg["profile"], f.catalog, f.world, van_cfg["plan"], f.store)["revision"]
        f.export(van_rev)
        van_native = json.loads((f.output / "campaign-store" / "revisions" / f"{van_rev}.native.json").read_text())
        self.assertEqual(van_native["sources"][van_src["source_ids"][0]]["kind"], "guarded-store")
        self.assertNotIn("open_global", van_native["targets"]["original-target:bg2:mode2:target:5"])

    def test_lua_script_guard_and_shop_open_global(self):
        scenario = r'''
        return function(Core, Script, Native, Shop)
            -- 1. Script.new + prepare_new + observe_removal for bernard-store-v1
            local REV = string.rep('a', 64)
            local ID = 'original-source:bg2:base:item:116'
            local PAYLOAD = {resref='ax1h10', expiration=0, charges={0,0,0}, flags=0}
            local BYTES = 'EXPECTED_AR0406_BCS_BYTES'
            local globals = {}
            local values = {}
            local storage = {
                get = function(_, k) return values[k] or 0 end,
                set = function(_, k, v) values[k] = v end,
            }
            local api = {
                EEex_GameState_GetGlobalInt = function(k) return globals[k] or 0 end,
                EEex_GameState_SetGlobalInt = function(k, v) globals[k] = v end,
            }
            local manifest = {
                schema = Core.SCHEMA, revision = REV,
                state = 'prototype-not-playable',
                bound_revision = string.rep('b', 64),
                world_fingerprint = string.rep('c', 64),
                profile_id = 'bernard-store-test',
                sources = {{
                    id = ID, quantity = 1, resource_sha256 = string.rep('1', 64),
                    record = {id=ID, kind='authored-source', adapter_id='original-source-v1',
                              resource='bcs:ar0406', record=PAYLOAD},
                }},
                targets = {{id='original-target:bg2:mode2:target:5', capacity=1, resource_sha256=string.rep('2', 64),
                            record={id='original-target:bg2:mode2:target:5', kind='store'}}},
            }
            local bundle = {
                manifest = manifest,
                fixture = {
                    revision = REV,
                    source_gate = {schema='flpr-unvisited-fixture-gate-v1', source_id=ID},
                    sources = {[ID] = {
                        kind='guarded-script', adapter_id='bernard-store-v1',
                        quest='ar0406', resource='bcs:ar0406',
                        selected_global='FLPR_QBER_B116', consumed_global='FLPR_XBER_B116',
                        payload=PAYLOAD, identity=string.rep('5', 64),
                    }},
                    targets = {['original-target:bg2:mode2:target:5'] = {
                        kind='store', store='bernard2', open_global='FLPR_BERNARD',
                        identity=string.rep('3', 64),
                    }},
                },
            }
            local old_open = io.open
            io.open = function(path, mode)
                assert(path == 'override/AR0406.BCS' and mode == 'rb', tostring(path))
                return {read=function() return BYTES end, close=function() return true end}
            end
            local ok, member = pcall(Script.new, api, bundle, ID, BYTES)
            io.open = old_open
            assert(ok, tostring(member))
            local ctrl = assert(Core.new(storage, function(r) if r == REV then return manifest end end))
            assert(ctrl:capture(manifest, 17, 'confirmed-new-game'))
            globals.FLPR_FRESH = 1
            assert(member:prepare_new(bundle, ctrl))
            assert(globals.FLPR_QBER_B116 == 1)
            member.installed = true
            local adapter = member:adapter(bundle)
            local req = {
                kind='source-guard', mode='observe-only', index=1, revision=REV, source_id=ID,
                resource_sha256=string.rep('1', 64), quantity=1, payload=PAYLOAD,
                session={}, token={}, guard_generation=1,
            }
            local gr = assert(adapter:observe_guard(req))
            assert(gr.pre_access == 1)
            req.kind = 'guarded-source-removal'
            local rr, rerr = adapter:observe_removal(req)
            assert(rr == nil and rerr == 'SOURCE_NOT_LOADED')
            globals.FLPR_XBER_B116 = 1
            rr, rerr = adapter:observe_removal(req)
            assert(rr and rr.removed == 1, tostring(rerr))

            -- 2. Shop:inspect_target defers with QUEST_NOT_CLAIMED until FLPR_BERNARD == 1
            api.EngineGlobals = {g_pBaldurChitin={cNetwork={m_bConnectionEstablished=0}}}
            api.EEex_Sprite_GetInPortrait = function() return {id=1} end
            local ready, why = Shop.inspect_target({api=api}, {kind='store', store='bernard2', open_global='FLPR_BERNARD'})
            assert(ready == nil and why == 'QUEST_NOT_CLAIMED', tostring(why))
            globals.FLPR_BERNARD = 1
            ready, why = Shop.inspect_target({api=api}, {kind='store', store='bernard2', open_global='FLPR_BERNARD'})
            assert(ready == true and why == nil, tostring(why))

            -- 3. FLPRNat.new accepts bernard-store-v1 and FLPR_BERNARD, rejects unknown open_global
            local nat_api = {
                EEex_GameState_GetGlobalInt = api.EEex_GameState_GetGlobalInt,
                FLPR = {Shop = {inspect_target=function() return true end, deliver=function() return true end}},
            }
            for _, name in ipairs({
                'EEex_Area_GetVisible', 'EEex_GameObject_Get', 'EEex_GameObject_CastUserType',
                'EEex_GameObject_IsSprite', 'EEex_Utility_IterateCPtrList', 'EEex_UDToPtr',
                'EEex_Resource_Demand', 'EEex_Action_ExecuteResponseStringOnAIBaseInstantly',
                'EEex_CastUD', 'EEex_Sprite_GetPortraitIndex', 'EEex_Sprite_GetInPortrait',
            }) do nat_api[name] = function() end end
            local ok_nat, nat = pcall(Native.new, nat_api, {
                schema='flir-native-fixture-v1', revision=REV, shop_prices={ax1h10=500},
                source_gate={schema='flpr-unvisited-fixture-gate-v1', source_id=ID},
                sources=bundle.fixture.sources,
                targets=bundle.fixture.targets,
            }, 17)
            assert(ok_nat, tostring(nat))
            assert(nat.targets['original-target:bg2:mode2:target:5'].open_global == 'FLPR_BERNARD')
            local bad_fixture = {
                schema='flir-native-fixture-v1', revision=REV,
                sources={},
                targets={['original-target:bg2:mode2:target:5'] = {
                    kind='store', store='bernard2', open_global='FLPR_OTHER',
                    identity=string.rep('4', 64),
                }},
            }
            local ok_bad, bad_err = pcall(Native.new, nat_api, bad_fixture, 17)
            assert(not ok_bad and tostring(bad_err):find('NATIVE_STORE_TARGET_INVALID', 1, true), tostring(bad_err))
        end
        '''
        for runtime in (Lua51(), Lua53(), LuaJIT21()):
            with self.subTest(runtime=type(runtime).__name__):
                core = runtime.execute(CORE_LUA)
                script = runtime.execute(SCRIPT_LUA)
                native = runtime.execute(NATIVE_LUA)
                shop = runtime.execute(
                    "return (function(...) " + SHOP_LUA + " end)({locate=function() return 0 end})"
                )
                runtime.execute(scenario)(core, script, native, shop)


if __name__ == "__main__":
    unittest.main()
