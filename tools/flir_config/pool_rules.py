"""Configurable shop-stack, spell-level, and campaign copy-cap rules."""

from __future__ import annotations

from collections import defaultdict
from collections.abc import Collection
from copy import deepcopy
import re

from .bernard_store import is_bernard_source_row
from .original_options import SPELL_SHIELD_SOURCE, is_spell_shield_row, spell_shield_randomized, spell_shield_spec
from .profiles import ProfileError, validate_catalog
from .sources import Scans, validate_world
from .virtual_sources import ADAPTER_ID as VIRTUAL_ADAPTER_ID, virtual_registration

SHOP_MODES = ("keep", "1", "2", "3", "stock")
CATEGORIES = ("equipment", "wands", "scrolls")
SCROLL_TIER_LEVELS = {
    "sa": 1, "sb": 2, "sc": 3, "sd": 4, "se": 5,
    "s4": 4, "s5": 5, "s6": 6, "s7": 7, "s8": 8, "s9": 9,
}
DEFAULT_POOL_RULES = {
    "categories": {
        "equipment": {"shop_mode": "1", "max_copies": None},
        "wands": {"shop_mode": "1", "max_copies": None},
        "scrolls": {"shop_mode": "1", "max_copies": None, "min_two_from_shops": True},
    },
    "scroll_min_level": 1,
    "item_copies": {},
}
_RESREF = re.compile(r"^[a-z0-9#_!$%&+=~-]{1,8}$")
_SAFE_PART = re.compile(r"[^a-z0-9_/-]")


def default_pool_rules() -> dict:
    """Return a fresh copy of the default pool rules."""
    return deepcopy(DEFAULT_POOL_RULES)


def item_category(category: int) -> str:
    """Map an ITM category number to its UI/rule category."""
    if category == 11:
        return "scrolls"
    if category == 35:
        return "wands"
    return "equipment"


def _int_in(value: object, low: int, high: int, message: str) -> int:
    if type(value) is not int or not low <= value <= high:
        raise ProfileError(message)
    return value


def validate_pool_rules(rules: object, selected_items: Collection[str] | None = None) -> dict:
    """Validate and copy configurable shop, scroll-level, and copy-cap rules."""
    if not isinstance(rules, dict) or set(rules) != {"categories", "scroll_min_level", "item_copies"}:
        raise ProfileError("Unsupported pool rules fields")
    categories = rules["categories"]
    if not isinstance(categories, dict) or set(categories) != set(CATEGORIES):
        raise ProfileError("Pool rules must define equipment, wands and scrolls")
    normalized_categories = {}
    for name in CATEGORIES:
        row = categories[name]
        expected = {"shop_mode", "max_copies"} | ({"min_two_from_shops"} if name == "scrolls" else set())
        if not isinstance(row, dict) or set(row) != expected:
            raise ProfileError(f"Unsupported pool rule fields for {name}")
        shop_mode = row["shop_mode"]
        if not isinstance(shop_mode, str) or shop_mode not in SHOP_MODES:
            raise ProfileError(f"Invalid shop mode for {name}")
        max_copies = row["max_copies"]
        if max_copies is not None:
            _int_in(max_copies, 1, 99, f"Invalid max copies for {name}")
        entry = {"shop_mode": shop_mode, "max_copies": max_copies}
        if name == "scrolls":
            if type(row["min_two_from_shops"]) is not bool:
                raise ProfileError("Invalid min_two_from_shops flag for scrolls")
            entry["min_two_from_shops"] = row["min_two_from_shops"]
        normalized_categories[name] = entry
    scroll_min_level = _int_in(rules["scroll_min_level"], 1, 9, "Scroll minimum level must be 1-9")
    item_copies = rules["item_copies"]
    if not isinstance(item_copies, dict):
        raise ProfileError("Per-item copy overrides must map item IDs to copy counts")
    normalized_overrides = {}
    for key, value in sorted(item_copies.items()):
        if not isinstance(key, str) or _RESREF.fullmatch(key) is None:
            raise ProfileError("Invalid item ID in per-item copy overrides")
        _int_in(value, 1, 99, f"Invalid copy count override for {key}")
        normalized_overrides[key] = value
    if selected_items is not None:
        unknown = set(normalized_overrides) - set(selected_items)
        if unknown:
            raise ProfileError("Per-item copy overrides must refer to selected items")
    return {
        "categories": normalized_categories,
        "scroll_min_level": scroll_min_level,
        "item_copies": normalized_overrides,
    }


def filter_resolved_template(resolved: dict, rules: dict, catalog_items: dict[str, dict]) -> dict:
    """Disable preset rows excluded by ``scroll_min_level`` or ``shop_mode == 'keep'``."""
    rules = validate_pool_rules(rules)
    min_level = rules["scroll_min_level"]
    keep_shop_cats = {name for name in CATEGORIES if rules["categories"][name]["shop_mode"] == "keep"}
    if min_level == 1 and not keep_shop_cats:
        return resolved
    filtered = deepcopy(resolved)
    if min_level > 1:
        for row in filtered["items"]:
            if row["enabled"] and SCROLL_TIER_LEVELS.get(row["tier"], 99) < min_level:
                row["enabled"] = False
        for row in filtered["targets"]:
            if row["enabled"] and SCROLL_TIER_LEVELS.get(row["tier"], 99) < min_level:
                row["enabled"] = False
    if keep_shop_cats:
        for row in filtered["items"]:
            if not row["enabled"] or not row["source"].endswith(".sto"):
                continue
            item_meta = catalog_items.get(row["item_resref"])
            if item_meta is not None and item_category(item_meta["category"]) in keep_shop_cats:
                row["enabled"] = False
    return filtered


def _safe_selector(prefix: str, item: str) -> str:
    encoded = _SAFE_PART.sub(lambda match: f"_{ord(match.group(0)):02x}_", item)
    return f"{prefix}:extra:{encoded}" if prefix else f"extra:{encoded}"


def _is_extra_virtual(registration: dict) -> bool:
    if registration.get("adapter_id") != VIRTUAL_ADAPTER_ID:
        return False
    selector = registration.get("selector", "")
    return isinstance(selector, str) and (selector.startswith("extra:") or ":extra:" in selector)


def _source_part(identity: str, plan: dict) -> str:
    randomization = plan.get("randomization")
    if isinstance(randomization, dict):
        tier = randomization.get("sources", {}).get(identity, {}).get("tier", "")
        if ":" in tier:
            return tier.split(":", 1)[0]
    return "all"


def _strip_existing_adjustments(profile: dict, plan: dict, world: dict, index: dict,
                                catalog_items: dict[str, dict], rules: dict) -> tuple[dict, dict]:
    profile, plan = deepcopy(profile), deepcopy(plan)
    randomization = plan.get("randomization")
    row_filters = randomization.get("row_filters", {}).get("sources", {}) if isinstance(randomization, dict) else None
    keep_shop_cats = {name for name in CATEGORIES if rules["categories"][name]["shop_mode"] == "keep"}
    min_level = rules["scroll_min_level"]

    registrations_by_id = {row["id"]: row for row in plan["registrations"]}
    drop_reg_ids = {row["id"] for row in plan["registrations"] if _is_extra_virtual(row)}

    drop_source_ids = set()
    for choice in plan["sources"]:
        item = choice["item"]
        cat = item_category(catalog_items[item]["category"])
        for sid in choice.get("source_ids", ()):
            src = index["sources"].get(sid)
            if src is not None and src["kind"] == "store" and cat in keep_shop_cats:
                drop_source_ids.add(sid)
            elif min_level > 1 and isinstance(randomization, dict):
                tier = randomization.get("sources", {}).get(sid, {}).get("tier", "")
                code = tier.split(":", 1)[1] if ":" in tier else tier
                if SCROLL_TIER_LEVELS.get(code, 99) < min_level:
                    drop_source_ids.add(sid)
        for rid in choice.get("registration_ids", ()):
            if rid in drop_reg_ids:
                continue
            reg = registrations_by_id.get(rid)
            if reg is None:
                continue
            authored = reg.get("authored")
            is_shop_reg = (reg.get("resource", "").startswith("sto:")
                           or is_bernard_source_row(authored)
                           or is_spell_shield_row(authored))
            if is_shop_reg and cat in keep_shop_cats:
                drop_reg_ids.add(rid)
            elif min_level > 1 and isinstance(randomization, dict):
                tier = randomization.get("sources", {}).get(rid, {}).get("tier", "")
                code = tier.split(":", 1)[1] if ":" in tier else tier
                if SCROLL_TIER_LEVELS.get(code, 99) < min_level:
                    drop_reg_ids.add(rid)

    all_dropped = drop_source_ids | drop_reg_ids
    new_sources = []
    kept_items = set()
    for choice in plan["sources"]:
        if choice.get("policy") != "relocate":
            new_sources.append(choice)
            kept_items.add(choice["item"])
            continue
        sids = [sid for sid in choice["source_ids"] if sid not in drop_source_ids]
        rids = [rid for rid in choice["registration_ids"] if rid not in drop_reg_ids]
        if sids or rids:
            new_sources.append({**choice, "source_ids": sids, "registration_ids": rids})
            kept_items.add(choice["item"])
    if not kept_items:
        raise ProfileError("No randomized items remain with these pool and shop rules")

    plan["sources"] = new_sources
    plan["registrations"] = [row for row in plan["registrations"] if row["id"] not in drop_reg_ids]
    profile["items"] = [item for item in profile["items"] if item in kept_items]
    pricing = profile.get("shop_pricing")
    if isinstance(pricing, dict) and isinstance(pricing.get("base_prices"), dict):
        pricing["base_prices"] = {k: v for k, v in pricing["base_prices"].items() if k in kept_items}
    if "replacements" in plan:
        plan["replacements"] = {k: v for k, v in plan["replacements"].items() if k not in all_dropped}
        if not plan["replacements"]:
            del plan["replacements"]
    if "duplicates" in plan:
        plan["duplicates"] = [row for row in plan["duplicates"] if row["source_id"] not in all_dropped]
        if not plan["duplicates"]:
            del plan["duplicates"]
    if isinstance(randomization, dict):
        for identity in all_dropped:
            randomization["sources"].pop(identity, None)
            if isinstance(row_filters, dict):
                row_filters.pop(identity, None)
        randomization.pop("item_caps", None)
    plan.pop("source_quantities", None)
    if "spell_shield" in plan and SPELL_SHIELD_SOURCE in drop_reg_ids:
        plan["spell_shield"] = spell_shield_spec(world, randomized=False)
    return profile, plan


def _apply_to_plan(profile: dict, plan: dict, rules: dict, catalog: dict, world: dict,
                   scans: Scans) -> tuple[dict, dict]:
    from .campaigns import OVERFLOW_TARGET_KINDS, compile_campaign
    from .native_export import _compile
    from .original_configuration import _item_defaults

    catalog_items, index = scans.indexes(catalog, world)
    reg_by_id = {row["id"]: row for row in plan["registrations"]}
    randomization = plan.get("randomization")
    qty: dict[str, int] = {}

    # Pass 1: assign per-shop-row quantities from shop rules.
    for choice in plan["sources"]:
        if choice.get("policy") != "relocate":
            continue
        item = choice["item"]
        cat = item_category(catalog_items[item]["category"])
        smode = rules["categories"][cat]["shop_mode"]
        for sid in choice["source_ids"]:
            src = index["sources"][sid]
            if src["kind"] == "store":
                stock = src["record"]["quantity"]
                qty[sid] = stock if smode == "stock" else 1 if smode == "keep" else min(stock, int(smode))
        if cat == "scrolls" and smode == "1" and rules["categories"]["scrolls"]["min_two_from_shops"]:
            by_part: dict[str, list[tuple[str, str]]] = defaultdict(list)
            for sid in choice["source_ids"]:
                by_part[_source_part(sid, plan)].append(("phys", sid))
            for rid in choice["registration_ids"]:
                by_part[_source_part(rid, plan)].append(("reg", rid))
            for part_rows in by_part.values():
                if len(part_rows) == 1 and part_rows[0][0] == "phys":
                    sid = part_rows[0][1]
                    src = index["sources"][sid]
                    if src["kind"] == "store" and src["record"]["quantity"] >= 2:
                        qty[sid] = 2

    # Determine which items need upward virtual copies so ITM charges are read once.
    need_charges: set[str] = set()
    for choice in plan["sources"]:
        if choice.get("policy") != "relocate":
            continue
        item = choice["item"]
        override = rules["item_copies"].get(item)
        if override is None:
            continue
        cur = (sum(qty.get(sid, 1) for sid in choice["source_ids"])
               + sum(reg_by_id[rid]["copies"] for rid in choice["registration_ids"]))
        max_possible = cur
        for sid in choice["source_ids"]:
            src = index["sources"][sid]
            if src["kind"] == "store":
                max_possible += src["record"]["quantity"] - qty[sid]
        if override > max_possible:
            need_charges.add(item)
    defaults = _item_defaults(catalog, {name: catalog_items[name]["sha256"] for name in need_charges}, need_charges)

    # Pass 2: apply per-item overrides and category max_copies caps.
    from .original_registrations import target_record as original_target_record
    reg_target_kinds = {reg["id"]: original_target_record(reg)["kind"]
                        for reg in plan.get("target_registrations", ())}
    item_caps: dict[str, int] = {}
    for choice in plan["sources"]:
        if choice.get("policy") != "relocate":
            continue
        item = choice["item"]
        cat = item_category(catalog_items[item]["category"])
        override = rules["item_copies"].get(item)
        limit = override if override is not None else rules["categories"][cat]["max_copies"]
        cur = (sum(qty.get(sid, 1) for sid in choice["source_ids"])
               + sum(reg_by_id[rid]["copies"] for rid in choice["registration_ids"]))
        store_sids = [sid for sid in choice["source_ids"] if index["sources"][sid]["kind"] == "store"]

        if limit is not None and cur > limit:
            for sid in reversed(sorted(store_sids)):
                if cur <= limit:
                    break
                reducible = qty[sid] - 1
                if reducible > 0:
                    take = min(reducible, cur - limit)
                    qty[sid] -= take
                    cur -= take
            if cur > limit:
                if not isinstance(randomization, dict):
                    raise ProfileError(
                        f"Uncheck extra source records of {catalog_items[item]['name']} to lower its copies below {cur}"
                    )
                exempt = (sum(qty.get(sid, 1) for sid in choice["source_ids"]
                              if randomization["sources"][sid]["loss_exempt"])
                          + sum(reg_by_id[rid]["copies"] for rid in choice["registration_ids"]
                                if randomization["sources"][rid]["loss_exempt"]))
                effective_cap = max(limit, exempt)
                if effective_cap < cur:
                    item_caps[item] = effective_cap
        elif override is not None and cur < override:
            for sid in sorted(store_sids):
                if cur >= override:
                    break
                stock = index["sources"][sid]["record"]["quantity"]
                room = stock - qty[sid]
                if room > 0:
                    add = min(room, override - cur)
                    qty[sid] += add
                    cur += add
            if cur < override:
                extra = override - cur
                if isinstance(randomization, dict):
                    first_id = (choice["source_ids"] + choice["registration_ids"])[0]
                    tier = randomization["sources"][first_id]["tier"]
                    eligible_slots = {
                        (target["id"], ordinal)
                        for target in plan["targets"]
                        if (reg_target_kinds.get(target["id"])
                            or index["targets"].get(target["id"], {}).get("kind")) in OVERFLOW_TARGET_KINDS
                        for ordinal, slot_tier in enumerate(randomization["targets"][target["id"]], 1)
                        if slot_tier == tier
                    }
                    claimed = (
                        {(excl["id"], excl["ordinal"])
                         for rule in randomization["sources"].values()
                         for excl in rule["exclude_targets"]}
                        if randomization.get("unrandomized_percent", 0) > 0 else set()
                    )
                    if not (eligible_slots - claimed):
                        raise ProfileError(
                            f"Cannot add extra copies of {catalog_items[item]['name']}: "
                            "its tier has only fixed quest slots"
                        )
                    prefix = tier.split(":", 1)[0] if ":" in tier and tier.split(":", 1)[0] in ("bg1", "sod", "bg2") else ""
                else:
                    tier = None
                    prefix = ""
                selector = _safe_selector(prefix, item)
                reg = virtual_registration(item, selector, extra, catalog_items[item]["sha256"], defaults[item])
                plan["registrations"].append(reg)
                choice["registration_ids"].append(reg["id"])
                choice["registration_ids"].sort()
                if isinstance(randomization, dict) and tier is not None:
                    randomization["sources"][reg["id"]] = {"tier": tier, "loss_exempt": False, "exclude_targets": []}
                    randomization["overflow"] = True
                    if "row_filters" in randomization:
                        randomization["row_filters"]["sources"][reg["id"]] = {"chance": 100, "group": ""}

    plan["registrations"].sort(key=lambda row: row["id"])
    source_quantities = {sid: value for sid, value in sorted(qty.items()) if value > 1}
    if source_quantities:
        plan["source_quantities"] = source_quantities
    else:
        plan.pop("source_quantities", None)

    pruned_rules = deepcopy(rules)
    pruned_rules["item_copies"] = {k: v for k, v in sorted(rules["item_copies"].items()) if k in set(profile["items"])}
    plan["pool_rules"] = pruned_rules
    if isinstance(randomization, dict):
        randomization["spread_duplicates"] = True
        if item_caps:
            randomization["item_caps"] = dict(sorted(item_caps.items()))
        else:
            randomization.pop("item_caps", None)

    campaign = compile_campaign(profile, catalog, world, plan, scans=scans)
    _compile(campaign, world, index, catalog_items, catalog=catalog)
    return profile, plan


def apply_pool_rules(draft: dict, rules: object, catalog: dict, world: dict, *,
                     scans: Scans | None = None,
                     checked_preset: dict | None = None) -> dict:
    """Apply ``rules`` to a draft (or an unchanged preset result), returning updated ``{profile, plan}``."""
    from .game_names import eet_names
    from .original_catalog import resolve_template
    from .original_configuration import FIT_RECORD, _fit, fit_record, unchanged
    from .platform import preset_game

    scans = Scans(catalog, world) if scans is None else scans
    catalog_items, index = scans.indexes(catalog, world)
    validated_rules = validate_pool_rules(rules)

    if checked_preset is not None:
        base_profile = deepcopy(checked_preset["profile"])
        base_plan = deepcopy(checked_preset["plan"])
        applied_profile, applied_plan = _apply_to_plan(
            base_profile, base_plan, validated_rules, catalog, world, scans
        )
        applied_plan[FIT_RECORD] = fit_record(applied_profile, applied_plan)
        return {**checked_preset, "profile": applied_profile, "plan": applied_plan}

    profile, plan = deepcopy(draft["profile"]), deepcopy(draft["plan"])
    if "original_template_id" in plan and unchanged(profile, plan):
        template_id = plan["original_template_id"]
        choices = plan["original_choices"]
        options = plan["original_options"]
        game = preset_game(world, template_id)
        names = eet_names(world["game_root"]) if game == "eet" else None
        resolved = filter_resolved_template(
            resolve_template(catalog, world, template_id, game=game, items=choices["items"],
                             targets=choices["targets"], options=options, names=names),
            validated_rules, catalog_items,
        )
        fitted = _fit(catalog, world, template_id, scans, lambda _g, _n: resolved)
        fitted["profile"]["id"] = profile["id"]
        fitted["profile"]["name"] = profile["name"]
        pricing = profile.get("shop_pricing")
        if isinstance(pricing, dict):
            kept = set(fitted["profile"]["items"])
            fitted["profile"]["shop_pricing"] = {
                "percent": pricing.get("percent", 120),
                "base_prices": {k: v for k, v in pricing.get("base_prices", {}).items() if k in kept},
            }
        applied_profile, applied_plan = _apply_to_plan(
            fitted["profile"], fitted["plan"], validated_rules, catalog, world, scans
        )
        applied_plan[FIT_RECORD] = fit_record(applied_profile, applied_plan)
        return {"profile": applied_profile, "plan": applied_plan}

    stripped_profile, stripped_plan = _strip_existing_adjustments(
        profile, plan, world, index, catalog_items, validated_rules
    )
    applied_profile, applied_plan = _apply_to_plan(
        stripped_profile, stripped_plan, validated_rules, catalog, world, scans
    )
    return {"profile": applied_profile, "plan": applied_plan}
