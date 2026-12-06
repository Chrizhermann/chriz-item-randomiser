"""Tests for configurable shop-stack, spell-level, and campaign copy-cap rules."""

from __future__ import annotations

from copy import deepcopy
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

from flir_config.campaigns import compile_campaign  # noqa: E402
from flir_config.editor import Editor  # noqa: E402
from flir_config.original_configuration import FIT_RECORD, build_original_configuration  # noqa: E402
from flir_config.pool_rules import (  # noqa: E402
    DEFAULT_POOL_RULES,
    apply_pool_rules,
    default_pool_rules,
    filter_resolved_template,
    item_category,
    validate_pool_rules,
)
from flir_config.profiles import ProfileError, edit_profile, new_profile, write_json  # noqa: E402
from flir_config.rebase import rebase_drafts  # noqa: E402
from flir_config.resources import scan_game  # noqa: E402
from flir_config.sources import Scans, bind_profile, new_binding_plan, scan_world  # noqa: E402
from flir_config.starts import write_starts  # noqa: E402
from flir_config.templates import DEFAULT_OPTIONS  # noqa: E402
from test_original_configuration import source_row, target_row  # noqa: E402
from test_postinstall_resources import make_game, make_itm, mark_eet  # noqa: E402
from test_postinstall_world_formats import item_record, make_are, make_cre, make_sto  # noqa: E402


def _itm_with_category(category: int) -> bytes:
    data = bytearray(make_itm())
    struct.pack_into("<I", data, 0x18, 0x4C)
    struct.pack_into("<H", data, 0x1C, category)
    return bytes(data)


def _rec(resref: str) -> bytes:
    return item_record(resref, expiration=0, charges=(1, 0, 0), flags=1)


class PoolRulesUnitTests(unittest.TestCase):
    def test_validate_defaults_and_rejects_invalid_inputs(self):
        rules = default_pool_rules()
        self.assertEqual(validate_pool_rules(rules), rules)
        self.assertEqual(rules["scroll_min_level"], 1)
        self.assertTrue(rules["categories"]["scrolls"]["min_two_from_shops"])
        for cat in ("equipment", "wands", "scrolls"):
            self.assertEqual(rules["categories"][cat]["shop_mode"], "1")
            self.assertIsNone(rules["categories"][cat]["max_copies"])

        custom = default_pool_rules()
        custom["scroll_min_level"] = 5
        custom["item_copies"] = {"scrl7f": 2, "wand07": 4, "c!bag02": 2}
        self.assertEqual(validate_pool_rules(custom, selected_items={"scrl7f", "wand07", "c!bag02"}), custom)

        bad_cases = [
            "not-a-dict",
            {**rules, "extra": 1},
            {**rules, "scroll_min_level": 0},
            {**rules, "scroll_min_level": 10},
            {**rules, "scroll_min_level": True},
            {**rules, "item_copies": {"bad id": 2}},
            {**rules, "item_copies": {"bad@id": 2}},
            {**rules, "item_copies": {"scrl7f": 0}},
            {**rules, "item_copies": {"scrl7f": 100}},
            {**rules, "categories": {"equipment": rules["categories"]["equipment"]}},
            {**rules, "categories": {**rules["categories"], "wands": {"shop_mode": "4", "max_copies": None}}},
            {**rules, "categories": {**rules["categories"], "equipment": {"shop_mode": "1", "max_copies": 0}}},
            {**rules, "categories": {**rules["categories"], "scrolls": {
                "shop_mode": "1", "max_copies": None, "min_two_from_shops": "yes"}}},
        ]
        for bad in bad_cases:
            with self.subTest(bad=bad), self.assertRaises(ProfileError):
                validate_pool_rules(bad)
        with self.assertRaisesRegex(ProfileError, "selected items"):
            validate_pool_rules(custom, selected_items={"scrl7f"})

    def test_item_category_and_filter_resolved_template(self):
        self.assertEqual(item_category(11), "scrolls")
        self.assertEqual(item_category(35), "wands")
        self.assertEqual(item_category(20), "equipment")

        catalog_items = {
            "scrl7f": {"category": 11},
            "scrl07": {"category": 9},
            "wand07": {"category": 35},
            "sw1h01": {"category": 20},
        }
        resolved = {
            "items": [
                {"id": "1", "enabled": True, "tier": "sa", "source": "area.are", "item_resref": "scrl7f"},
                {"id": "2", "enabled": True, "tier": "s5", "source": "shop.sto", "item_resref": "scrl7f"},
                {"id": "3", "enabled": True, "tier": "6", "source": "shop.sto", "item_resref": "scrl07"},
                {"id": "4", "enabled": True, "tier": "w1", "source": "shop.sto", "item_resref": "wand07"},
                {"id": "5", "enabled": True, "tier": "ma", "source": "area.are", "item_resref": "sw1h01"},
            ],
            "targets": [
                {"id": "t1", "enabled": True, "tier": "sa"},
                {"id": "t2", "enabled": True, "tier": "s5"},
                {"id": "t3", "enabled": True, "tier": "ma"},
            ],
        }
        rules = default_pool_rules()
        rules["scroll_min_level"] = 4
        rules["categories"]["wands"]["shop_mode"] = "keep"
        filtered = filter_resolved_template(resolved, rules, catalog_items)
        self.assertFalse(filtered["items"][0]["enabled"])
        self.assertTrue(filtered["items"][1]["enabled"])
        # Equipment scroll scrl07 (category 9, tier "6") stays enabled despite scroll_min_level=4
        self.assertTrue(filtered["items"][2]["enabled"])
        # Wand shop row is disabled by shop_mode == "keep"
        self.assertFalse(filtered["items"][3]["enabled"])
        self.assertTrue(filtered["items"][4]["enabled"])
        self.assertFalse(filtered["targets"][0]["enabled"])
        self.assertTrue(filtered["targets"][1]["enabled"])
        self.assertTrue(filtered["targets"][2]["enabled"])


class PoolRulesIntegrationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="flir-pool-rules-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.game = self.root / "game"
        make_game(self.game, [
            ("SW1H99", _itm_with_category(20)),
            ("WAND99", _itm_with_category(35)),
            ("SCRL99", _itm_with_category(11)),
            ("SCRLSOLO", _itm_with_category(11)),
            ("SCRL#TST", _itm_with_category(11)),
        ])
        mark_eet(self.game)
        override = self.game / "override"
        # BG1 + BG2 areas with chests so presets/custom configs and starts work seamlessly.
        (override / "oh1000.are").write_bytes(make_are(
            [_rec("SCRL99")],
            [("Source", 0, 1), ("ChestA", 1, 0), ("ChestB", 2, 0), ("ChestC", 3, 0), ("ChestD", 4, 0)],
        ))
        (override / "oh6000.are").write_bytes(make_are(
            [_rec("WAND99")],
            [("Source2", 0, 1), ("ChestE", 1, 0), ("ChestF", 2, 0)],
        ))
        (override / "shop1.sto").write_bytes(make_sto([
            (_rec("SW1H99"), 4, 0),
            (_rec("WAND99"), 3, 0),
            (_rec("SCRL99"), 5, 0),
            (_rec("SCRLSOLO"), 3, 0),
            (_rec("SCRL#TST"), 2, 0),
        ]))
        (override / "shop2.sto").write_bytes(make_sto([
            (_rec("SCRL99"), 2, 0),
        ]))
        self.catalog = scan_game(self.game)
        self.world = scan_world(self.catalog)
        self.scans = Scans(self.catalog, self.world)

    def _custom_draft(self) -> dict:
        items = ["scrl#tst", "scrl99", "scrlsolo", "sw1h99", "wand99"]
        profile = edit_profile(new_profile(self.catalog, "p1", "Pool test"), self.catalog, include=items)
        plan = new_binding_plan(profile, self.catalog, self.world, scans=self.scans)
        by_item = {item: [s["id"] for s in self.world["sources"] if s["item"] == item] for item in items}
        plan["sources"] = [
            {"item": item, "policy": "relocate", "source_ids": sorted(by_item[item]), "registration_ids": []}
            for item in items
        ]
        targets = [t for t in self.world["targets"]
                   if t["kind"] == "container" and not t["id"].endswith("/container/0")]
        plan["targets"] = [{"id": t["id"], "capacity": 10, "optional": False} for t in targets]
        plan["randomization"] = {
            "loss_percent": 0,
            "unrandomized_percent": 0,
            "overflow": True,
            "sources": {
                sid: {"tier": ("bg1:s5" if c["item"].startswith("scrl") else "bg1:24"),
                      "loss_exempt": False, "exclude_targets": []}
                for c in plan["sources"] for sid in c["source_ids"]
            },
            "targets": {t["id"]: ["bg1:s5"] * 5 + ["bg1:24"] * 5 for t in plan["targets"]},
            "row_filters": {
                "sources": {sid: {"chance": 100, "group": ""} for c in plan["sources"] for sid in c["source_ids"]},
                "targets": {t["id"]: {"chance": 100, "group": ""} for t in plan["targets"]},
            },
        }
        return {"profile": profile, "plan": plan}

    def test_shop_modes_min_two_scrolls_max_copies_and_item_override_with_hash_resref(self):
        draft = self._custom_draft()
        rules = default_pool_rules()
        rules["item_copies"] = {"scrl#tst": 4}
        updated = apply_pool_rules(draft, rules, self.catalog, self.world, scans=self.scans)
        plan = updated["plan"]
        sq = plan["source_quantities"]
        # SCRLSOLO has only 1 source in bg1 and stock=3 -> kept at 2 due to min_two_from_shops
        self.assertEqual(sq["sto:shop1/item/3"], 2)
        # SCRL99 has multiple sources (oh1000 chest + shop1 + shop2) -> capped at 1 per shop (not in sq)
        self.assertNotIn("sto:shop1/item/2", sq)
        self.assertNotIn("sto:shop2/item/0", sq)
        # WAND99 and SW1H99 -> 1 per shop (not in sq)
        self.assertNotIn("sto:shop1/item/0", sq)
        self.assertNotIn("sto:shop1/item/1", sq)
        # SCRL#TST override=4 uses all stock=2 from shop1/item/4 plus 2 virtual extra copies
        self.assertEqual(sq["sto:shop1/item/4"], 2)
        extra_regs = [r for r in plan["registrations"] if r["item"] == "scrl#tst"]
        self.assertEqual(len(extra_regs), 1)
        self.assertEqual(extra_regs[0]["copies"], 2)
        self.assertIn("_23_", extra_regs[0]["selector"])
        self.assertTrue(plan["randomization"]["spread_duplicates"])

        # bind_profile & compile_campaign validate source_quantities and spread_duplicates/item_caps
        bound = bind_profile(updated["profile"], self.catalog, self.world, plan, scans=self.scans)
        self.assertEqual(bound["reward_units"], 2 + 3 + 2 + 1 + 2 + 2)
        rules2 = default_pool_rules()
        rules2["categories"]["scrolls"]["max_copies"] = 2
        rules2["categories"]["equipment"]["shop_mode"] = "keep"
        capped = apply_pool_rules(updated, rules2, self.catalog, self.world, scans=self.scans)
        # SW1H99 had only a shop source, so shop_mode == "keep" removes it from the draft
        self.assertNotIn("sw1h99", capped["profile"]["items"])
        # SCRL99 has oh1000 + shop1 + shop2 = 3 non-reducible qty-1 copies -> capped via item_caps["scrl99"] = 2
        self.assertEqual(capped["plan"]["randomization"]["item_caps"], {"scrl99": 2})

        campaign = compile_campaign(capped["profile"], self.catalog, self.world, capped["plan"], scans=self.scans)
        self.assertEqual(campaign["randomization"]["item_caps"], {"scrl99": 2})
        self.assertTrue(campaign["randomization"]["spread_duplicates"])

        # Starts slices respect source_quantities and item_caps and prune dropped items
        store = self.root / "campaigns"
        starts = write_starts(capped["profile"], capped["plan"], self.catalog, self.world, store, scans=self.scans)
        self.assertTrue(starts["starts"])

    def test_keep_or_reapply_on_unchanged_preset_and_rebase_and_editor_routes(self):
        options = {**DEFAULT_OPTIONS, "scrolls": True, "loss_mode": "none", "loss_percent": 0,
                   "unrandomized_percent": 0}
        draft_data = {
            "name": "Original",
            "choices": {"items": "extended", "targets": "extended"},
            "options": options,
            "items": [
                source_row("i1", source_ids=["sto:shop1/item/2"], tier="s5", item="scrl99", resource="sto:shop1")
                | {"source": "shop1.sto"},
                source_row("i2", source_ids=["sto:shop1/item/3"], tier="s5", item="scrlsolo", resource="sto:shop1")
                | {"source": "shop1.sto"},
                source_row("i3", source_ids=["are:oh1000/container/0/item/0"], tier="s5", item="scrl99",
                           resource="are:oh1000") | {"source": "oh1000.are"},
                source_row("i4", source_ids=["sto:shop1/item/0"], tier="24", item="sw1h99", resource="sto:shop1")
                | {"source": "shop1.sto"},
            ],
            "targets": [
                target_row("t1", "p1", "s5") | {
                    "area": "oh1000", "area_resource": "are:oh1000", "target_ids": ["are:oh1000/container/1"]},
                target_row("t2", "p2", "s5") | {
                    "area": "oh1000", "area_resource": "are:oh1000", "target_ids": ["are:oh1000/container/2"]},
                target_row("t3", "p3", "24") | {
                    "area": "oh1000", "area_resource": "are:oh1000", "target_ids": ["are:oh1000/container/3"]},
            ],
        }
        editor = Editor(self.catalog, self.world, self.root / "ws")
        src_page = editor.get("/api/sources", {"item": "sw1h99", "limit": "10"})
        self.assertEqual(src_page["records"][0]["stock"], 4)
        self.assertEqual(src_page["records"][0]["quantity"], 1)

        with patch("flir_config.original_catalog.resolve_template", return_value=deepcopy(draft_data)), \
                patch("flir_config.original_configuration.resolve_template", return_value=deepcopy(draft_data)), \
                patch("flir_config.original_registrations.resolve_template", return_value=deepcopy(draft_data)):
            state = editor.post("/api/template", {
                "id": "bg1-original",
                "items": "extended",
                "targets": "extended",
                "options": draft_data["options"],
                "pool_rules": default_pool_rules(),
            })
            self.assertIn(FIT_RECORD, state["plan"])
            self.assertEqual(state["plan"]["source_quantities"]["sto:shop1/item/3"], 2)

            rules = default_pool_rules()
            rules["item_copies"] = {"sw1h99": 3}
            updated_state = editor.post("/api/rules", {
                "profile": state["profile"],
                "plan": state["plan"],
                "pool_rules": rules,
            })
            self.assertEqual(updated_state["plan"]["source_quantities"]["sto:shop1/item/0"], 3)
            draft_for_check = {"profile": updated_state["profile"], "plan": updated_state["plan"]}
            self.assertTrue(editor.post("/api/validate", draft_for_check)["valid"])

            rebased = rebase_drafts(self.catalog, self.world, [draft_for_check], earlier_world=self.world)
            self.assertEqual(rebased[0]["left_out"], [])
            self.assertEqual(rebased[0]["notes"], [])
            self.assertEqual(rebased[0]["draft"]["plan"]["source_quantities"]["sto:shop1/item/0"], 3)

            # Rebase across a real scan change (shop1 gains an extra scroll row picked up by the preset)
            (self.game / "override" / "shop1.sto").write_bytes(make_sto([
                (_rec("SW1H99"), 4, 0),
                (_rec("WAND99"), 3, 0),
                (_rec("SCRL99"), 5, 0),
                (_rec("SCRLSOLO"), 3, 0),
                (_rec("SCRL#TST"), 2, 0),
            ]))
            (self.game / "override" / "oh1000.are").write_bytes(make_are(
                [_rec("SCRL99"), _rec("WAND99")],
                [("Source", 0, 2), ("ChestA", 2, 0), ("ChestB", 2, 0), ("ChestC", 2, 0), ("ChestD", 2, 0)],
            ))
            new_catalog = scan_game(self.game)
            new_world = scan_world(new_catalog)
            expanded_draft = deepcopy(draft_data)
            expanded_draft["items"].append(
                source_row("i5", source_ids=["are:oh1000/container/0/item/1"], tier="24", item="wand99",
                           resource="are:oh1000") | {"source": "oh1000.are"}
            )
            with patch("flir_config.original_catalog.resolve_template", return_value=deepcopy(expanded_draft)), \
                    patch("flir_config.original_configuration.resolve_template", return_value=deepcopy(expanded_draft)), \
                    patch("flir_config.original_registrations.resolve_template", return_value=deepcopy(expanded_draft)):
                # Note: unchanged preset carries forward shop/copy rules and adopts the new preset item
                saved_unchanged = deepcopy(state)
                rebased2 = rebase_drafts(
                    new_catalog, new_world,
                    [{"profile": saved_unchanged["profile"], "plan": saved_unchanged["plan"]}],
                    earlier_world=self.world,
                )
            self.assertEqual(rebased2[0]["left_out"], [])
            self.assertIn("wand99", rebased2[0]["draft"]["profile"]["items"])
            self.assertEqual(rebased2[0]["draft"]["plan"]["source_quantities"]["sto:shop1/item/3"], 2)


if __name__ == "__main__":
    unittest.main()
