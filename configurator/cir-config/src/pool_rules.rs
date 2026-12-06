//! Configurable shop-stack, spell-level, and campaign copy-cap rules
//! (the reference's `pool_rules.py`).

use crate::bernard_store::is_bernard_source_row;
use crate::campaigns::{compile_campaign, OVERFLOW_TARGET_KINDS};
use crate::error::{Error, Result};
use crate::game_names::eet_names;
use crate::json::{py_str, Dict, Value};
use crate::native_export;
use crate::original_catalog::resolve_template;
use crate::original_configuration::{fit_from, fit_record, item_defaults, unchanged, FIT_RECORD};
use crate::original_options::{is_spell_shield_row, spell_shield_spec, SPELL_SHIELD_SOURCE};
use crate::original_registrations::target_record;
use crate::platform::preset_game;
use crate::profiles::{int_in, validate_catalog};
use crate::sources::{validate_world, Scans};
use crate::virtual_sources::{virtual_registration, ADAPTER_ID as VIRTUAL_ADAPTER_ID};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const SHOP_MODES: [&str; 5] = ["keep", "1", "2", "3", "stock"];
pub const CATEGORIES: [&str; 3] = ["equipment", "wands", "scrolls"];

pub fn scroll_tier_level(tier: &str) -> Option<i64> {
    match tier {
        "sa" => Some(1),
        "sb" => Some(2),
        "sc" => Some(3),
        "sd" => Some(4),
        "se" => Some(5),
        "s4" => Some(4),
        "s5" => Some(5),
        "s6" => Some(6),
        "s7" => Some(7),
        "s8" => Some(8),
        "s9" => Some(9),
        _ => None,
    }
}

/// Return a fresh copy of the default pool rules.
pub fn default_pool_rules() -> Value {
    Value::Dict(crate::dict! {
        "categories" => crate::dict! {
            "equipment" => crate::dict! {"shop_mode" => "1", "max_copies" => Value::Null},
            "wands" => crate::dict! {"shop_mode" => "1", "max_copies" => Value::Null},
            "scrolls" => crate::dict! {"shop_mode" => "1", "max_copies" => Value::Null, "min_two_from_shops" => true},
        },
        "scroll_min_level" => 1,
        "item_copies" => crate::dict! {},
    })
}

/// Map an ITM category number to its UI/rule category.
pub fn item_category(category: i64) -> &'static str {
    if category == 11 {
        "scrolls"
    } else if category == 35 {
        "wands"
    } else {
        "equipment"
    }
}

fn is_resref(text: &str) -> bool {
    (1..=8).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"#_-!$%&+=~".contains(&byte))
}

fn safe_selector(prefix: &str, item: &str) -> String {
    let mut encoded = String::with_capacity(item.len());
    for byte in item.bytes() {
        if byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_/-".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("_{byte:02x}_"));
        }
    }
    if prefix.is_empty() {
        format!("extra:{encoded}")
    } else {
        format!("{prefix}:extra:{encoded}")
    }
}

fn is_extra_virtual(registration: &Value) -> bool {
    if registration.get("adapter_id").and_then(Value::as_str) != Some(VIRTUAL_ADAPTER_ID) {
        return false;
    }
    registration
        .get("selector")
        .and_then(Value::as_str)
        .is_some_and(|selector| selector.starts_with("extra:") || selector.contains(":extra:"))
}

fn source_part(identity: &str, plan: &Dict) -> String {
    if let Some(tier) = plan
        .get("randomization")
        .and_then(Value::as_dict)
        .and_then(|rand| rand.get("sources"))
        .and_then(Value::as_dict)
        .and_then(|sources| sources.get(identity))
        .and_then(Value::as_dict)
        .and_then(|rule| rule.get("tier"))
        .and_then(Value::as_str)
    {
        if let Some((part, _)) = tier.split_once(':') {
            return part.to_string();
        }
    }
    "all".to_string()
}

/// Validate and copy configurable shop, scroll-level, and copy-cap rules.
pub fn validate_pool_rules(rules: &Value, selected_items: Option<&HashSet<&str>>) -> Result<Value> {
    let Some(fields) = rules
        .as_dict()
        .filter(|fields| fields.has_exact_keys(&["categories", "scroll_min_level", "item_copies"]))
    else {
        return Err(Error::profile("Unsupported pool rules fields"));
    };
    let Some(categories) = fields
        .get("categories")
        .and_then(Value::as_dict)
        .filter(|cats| cats.has_exact_keys(&CATEGORIES))
    else {
        return Err(Error::profile("Pool rules must define equipment, wands and scrolls"));
    };
    let mut normalized_categories = Dict::new();
    for name in CATEGORIES {
        let row = categories.get(name).and_then(Value::as_dict);
        let ok_keys = row.is_some_and(|row| {
            if name == "scrolls" {
                row.has_exact_keys(&["shop_mode", "max_copies", "min_two_from_shops"])
            } else {
                row.has_exact_keys(&["shop_mode", "max_copies"])
            }
        });
        if !ok_keys {
            return Err(Error::profile(format!("Unsupported pool rule fields for {name}")));
        }
        let row = row.expect("checked");
        let Some(shop_mode) = row
            .get("shop_mode")
            .and_then(Value::as_str)
            .filter(|mode| SHOP_MODES.contains(mode))
        else {
            return Err(Error::profile(format!("Invalid shop mode for {name}")));
        };
        let max_copies = row.get("max_copies").expect("checked");
        let normalized_max = if max_copies.is_null() {
            Value::Null
        } else {
            let count = int_in(Some(max_copies), 1, 99)
                .ok_or_else(|| Error::profile(format!("Invalid max copies for {name}")))?;
            Value::Int(count)
        };
        let mut entry = crate::dict! {
            "shop_mode" => shop_mode,
            "max_copies" => normalized_max,
        };
        if name == "scrolls" {
            let Some(Value::Bool(min_two)) = row.get("min_two_from_shops") else {
                return Err(Error::profile("Invalid min_two_from_shops flag for scrolls"));
            };
            entry.insert("min_two_from_shops", *min_two);
        }
        normalized_categories.insert(name, Value::Dict(entry));
    }
    let scroll_min_level = int_in(fields.get("scroll_min_level"), 1, 9)
        .ok_or_else(|| Error::profile("Scroll minimum level must be 1-9"))?;
    let Some(item_copies) = fields.get("item_copies").and_then(Value::as_dict) else {
        return Err(Error::profile("Per-item copy overrides must map item IDs to copy counts"));
    };
    let mut entries: Vec<(&str, i64)> = Vec::with_capacity(item_copies.len());
    for (key, value) in item_copies.iter() {
        if !is_resref(key) {
            return Err(Error::profile("Invalid item ID in per-item copy overrides"));
        }
        let count = int_in(Some(value), 1, 99)
            .ok_or_else(|| Error::profile(format!("Invalid copy count override for {key}")))?;
        entries.push((key, count));
    }
    entries.sort_by(|a, b| crate::json::str_cmp(a.0, b.0));
    if let Some(selected) = selected_items {
        if entries.iter().any(|(key, _)| !selected.contains(key)) {
            return Err(Error::profile("Per-item copy overrides must refer to selected items"));
        }
    }
    let mut normalized_overrides = Dict::new();
    for (key, count) in entries {
        normalized_overrides.insert(key, count);
    }
    Ok(Value::Dict(crate::dict! {
        "categories" => Value::Dict(normalized_categories),
        "scroll_min_level" => scroll_min_level,
        "item_copies" => Value::Dict(normalized_overrides),
    }))
}

fn item_meta_category(catalog: &Value, item: &str) -> Result<Option<i64>> {
    for row in catalog.at("items")?.as_list().into_iter().flatten() {
        if row.get("resref").and_then(Value::as_str) == Some(item) {
            return Ok(row.get("category").and_then(Value::as_int));
        }
    }
    Ok(None)
}

fn catalog_categories(catalog: &Value) -> Result<HashMap<String, i64>> {
    let mut map = HashMap::new();
    for row in catalog.at("items")?.as_list().into_iter().flatten() {
        if let (Some(resref), Some(cat)) = (
            row.get("resref").and_then(Value::as_str),
            row.get("category").and_then(Value::as_int),
        ) {
            map.insert(resref.to_string(), cat);
        }
    }
    Ok(map)
}

/// Disable preset rows excluded by `scroll_min_level` or `shop_mode == "keep"`.
pub fn filter_resolved_template(resolved: &Value, rules: &Value, catalog: &Value) -> Result<Value> {
    let validated = validate_pool_rules(rules, None)?;
    let min_level = validated.at("scroll_min_level")?.as_int().expect("checked");
    let cats = validated.at("categories")?.as_dict().expect("checked");
    let mut keep_shop_cats: HashSet<&str> = HashSet::new();
    for name in CATEGORIES {
        if cats.get(name).and_then(|c| c.get("shop_mode")).and_then(Value::as_str) == Some("keep") {
            keep_shop_cats.insert(name);
        }
    }
    if min_level == 1 && keep_shop_cats.is_empty() {
        return Ok(resolved.clone());
    }
    let categories = catalog_categories(catalog)?;
    let mut filtered = resolved.clone();
    let Some(fields) = filtered.as_dict_mut() else {
        return Err(filtered.subscript_error());
    };
    if min_level > 1 {
        for key in ["items", "targets"] {
            if let Some(Value::List(rows)) = fields.get_mut(key) {
                for row in rows {
                    let enabled = row.get("enabled").is_some_and(Value::truthy);
                    let tier = row.get("tier").and_then(Value::as_str).unwrap_or("");
                    if enabled && scroll_tier_level(tier).unwrap_or(99) < min_level {
                        if let Some(dict) = row.as_dict_mut() {
                            dict.insert("enabled", false);
                        }
                    }
                }
            }
        }
    }
    if !keep_shop_cats.is_empty() {
        if let Some(Value::List(rows)) = fields.get_mut("items") {
            for row in rows {
                let enabled = row.get("enabled").is_some_and(Value::truthy);
                let is_sto = row.get("source").and_then(Value::as_str).is_some_and(|s| s.ends_with(".sto"));
                if !enabled || !is_sto {
                    continue;
                }
                if let Some(resref) = row.get("item_resref").and_then(Value::as_str) {
                    if let Some(&cat) = categories.get(resref) {
                        if keep_shop_cats.contains(item_category(cat)) {
                            if let Some(dict) = row.as_dict_mut() {
                                dict.insert("enabled", false);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(filtered)
}

fn strip_existing_adjustments(
    profile: &Value,
    plan: &Value,
    world: &Value,
    catalog: &Value,
    rules: &Value,
    scans: &Scans<'_>,
) -> Result<(Value, Value)> {
    let (_, index) = scans.indexes(catalog, world)?;
    let categories = catalog_categories(catalog)?;
    let mut profile = profile.clone();
    let mut plan = plan.clone();

    let min_level = rules.at("scroll_min_level")?.as_int().expect("checked");
    let cats = rules.at("categories")?.as_dict().expect("checked");
    let mut keep_shop_cats: HashSet<&str> = HashSet::new();
    for name in CATEGORIES {
        if cats.get(name).and_then(|c| c.get("shop_mode")).and_then(Value::as_str) == Some("keep") {
            keep_shop_cats.insert(name);
        }
    }

    let plan_dict = plan.as_dict().ok_or_else(|| plan.subscript_error())?;
    let mut registrations_by_id: HashMap<&str, &Value> = HashMap::new();
    let mut drop_reg_ids: HashSet<String> = HashSet::new();
    for row in plan_dict.get("registrations").and_then(Value::as_list).into_iter().flatten() {
        let id = row.at("id")?.as_str().unwrap_or("");
        registrations_by_id.insert(id, row);
        if is_extra_virtual(row) {
            drop_reg_ids.insert(id.to_string());
        }
    }

    let rand_sources = plan_dict
        .get("randomization")
        .and_then(Value::as_dict)
        .and_then(|r| r.get("sources"))
        .and_then(Value::as_dict);

    let mut drop_source_ids: HashSet<String> = HashSet::new();
    for choice in plan_dict.get("sources").and_then(Value::as_list).into_iter().flatten() {
        let item = choice.at("item")?.as_str().unwrap_or("");
        let cat = item_category(*categories.get(item).ok_or_else(|| Error::key(item))?);
        for sid_val in choice.get("source_ids").and_then(Value::as_list).into_iter().flatten() {
            let sid = sid_val.as_str().unwrap_or("");
            if let Some(src) = index.source(world, sid) {
                if src.get("kind").and_then(Value::as_str) == Some("store") && keep_shop_cats.contains(cat) {
                    drop_source_ids.insert(sid.to_string());
                    continue;
                }
            }
            if min_level > 1 {
                if let Some(tier) = rand_sources
                    .and_then(|rs| rs.get(sid))
                    .and_then(Value::as_dict)
                    .and_then(|r| r.get("tier"))
                    .and_then(Value::as_str)
                {
                    let code = tier.split_once(':').map_or(tier, |(_, c)| c);
                    if scroll_tier_level(code).unwrap_or(99) < min_level {
                        drop_source_ids.insert(sid.to_string());
                    }
                }
            }
        }
        for rid_val in choice.get("registration_ids").and_then(Value::as_list).into_iter().flatten() {
            let rid = rid_val.as_str().unwrap_or("");
            if drop_reg_ids.contains(rid) {
                continue;
            }
            let Some(reg) = registrations_by_id.get(rid).copied() else {
                continue;
            };
            let authored = reg.get("authored").unwrap_or(&Value::Null);
            let is_shop_reg = reg
                .get("resource")
                .and_then(Value::as_str)
                .is_some_and(|r| r.starts_with("sto:"))
                || is_bernard_source_row(authored)
                || is_spell_shield_row(authored);
            if is_shop_reg && keep_shop_cats.contains(cat) {
                drop_reg_ids.insert(rid.to_string());
            } else if min_level > 1 {
                if let Some(tier) = rand_sources
                    .and_then(|rs| rs.get(rid))
                    .and_then(Value::as_dict)
                    .and_then(|r| r.get("tier"))
                    .and_then(Value::as_str)
                {
                    let code = tier.split_once(':').map_or(tier, |(_, c)| c);
                    if scroll_tier_level(code).unwrap_or(99) < min_level {
                        drop_reg_ids.insert(rid.to_string());
                    }
                }
            }
        }
    }

    let mut all_dropped: HashSet<String> = drop_source_ids.iter().cloned().collect();
    all_dropped.extend(drop_reg_ids.iter().cloned());

    let mut new_sources: Vec<Value> = Vec::new();
    let mut kept_items: HashSet<String> = HashSet::new();
    for choice in plan_dict.get("sources").and_then(Value::as_list).into_iter().flatten() {
        if choice.get("policy").and_then(Value::as_str) != Some("relocate") {
            new_sources.push(choice.clone());
            kept_items.insert(choice.at("item")?.as_str().unwrap_or("").to_string());
            continue;
        }
        let sids: Vec<Value> = choice
            .get("source_ids")
            .and_then(Value::as_list)
            .into_iter()
            .flatten()
            .filter(|v| !v.as_str().is_some_and(|s| drop_source_ids.contains(s)))
            .cloned()
            .collect();
        let rids: Vec<Value> = choice
            .get("registration_ids")
            .and_then(Value::as_list)
            .into_iter()
            .flatten()
            .filter(|v| !v.as_str().is_some_and(|r| drop_reg_ids.contains(r)))
            .cloned()
            .collect();
        if !sids.is_empty() || !rids.is_empty() {
            let mut updated = choice.as_dict().cloned().unwrap();
            updated.insert("source_ids", Value::List(sids));
            updated.insert("registration_ids", Value::List(rids));
            new_sources.push(Value::Dict(updated));
            kept_items.insert(choice.at("item")?.as_str().unwrap_or("").to_string());
        }
    }
    if kept_items.is_empty() {
        return Err(Error::profile("No randomized items remain with these pool and shop rules"));
    }

    let p_err = profile.subscript_error();
    let pfields = profile.as_dict_mut().ok_or(p_err)?;
    let kept_list: Vec<Value> = pfields
        .get("items")
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
        .filter(|v| v.as_str().is_some_and(|s| kept_items.contains(s)))
        .cloned()
        .collect();
    pfields.insert("items", Value::List(kept_list));
    if let Some(prices) = pfields
        .get_mut("shop_pricing")
        .and_then(Value::as_dict_mut)
        .and_then(|sp| sp.get_mut("base_prices"))
        .and_then(Value::as_dict_mut)
    {
        prices.retain(|k, _| kept_items.contains(k));
    }

    let plan_err = plan.subscript_error();
    let plan_mut = plan.as_dict_mut().ok_or(plan_err)?;
    plan_mut.insert("sources", Value::List(new_sources));
    let kept_regs: Vec<Value> = plan_mut
        .get("registrations")
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
        .filter(|row| !row.get("id").and_then(Value::as_str).is_some_and(|id| drop_reg_ids.contains(id)))
        .cloned()
        .collect();
    plan_mut.insert("registrations", Value::List(kept_regs));

    if let Some(repl) = plan_mut.get_mut("replacements").and_then(Value::as_dict_mut) {
        repl.retain(|k, _| !all_dropped.contains(k));
        if repl.is_empty() {
            plan_mut.remove("replacements");
        }
    }
    if let Some(Value::List(dups)) = plan_mut.get_mut("duplicates") {
        dups.retain(|row| {
            !row.get("source_id")
                .and_then(Value::as_str)
                .is_some_and(|sid| all_dropped.contains(sid))
        });
        if dups.is_empty() {
            plan_mut.remove("duplicates");
        }
    }
    if let Some(rand) = plan_mut.get_mut("randomization").and_then(Value::as_dict_mut) {
        if let Some(rs) = rand.get_mut("sources").and_then(Value::as_dict_mut) {
            rs.retain(|k, _| !all_dropped.contains(k));
        }
        if let Some(rfs) = rand
            .get_mut("row_filters")
            .and_then(Value::as_dict_mut)
            .and_then(|rf| rf.get_mut("sources"))
            .and_then(Value::as_dict_mut)
        {
            rfs.retain(|k, _| !all_dropped.contains(k));
        }
        rand.remove("item_caps");
    }
    plan_mut.remove("source_quantities");
    if plan_mut.contains_key("spell_shield") && drop_reg_ids.contains(SPELL_SHIELD_SOURCE) {
        plan_mut.insert("spell_shield", spell_shield_spec(world, false)?);
    }
    Ok((profile, plan))
}

fn apply_to_plan(
    profile: &Value,
    plan: &Value,
    rules: &Value,
    catalog: &Value,
    world: &Value,
    scans: &Scans<'_>,
) -> Result<(Value, Value)> {
    let (catalog_items, index) = scans.indexes(catalog, world)?;
    let profile = profile.clone();
    let mut plan = plan.clone();

    let plan_dict = plan.as_dict().ok_or_else(|| plan.subscript_error())?;
    let mut reg_copies: HashMap<String, i64> = HashMap::new();
    for row in plan_dict.get("registrations").and_then(Value::as_list).into_iter().flatten() {
        reg_copies.insert(
            py_str(row.at("id")?),
            row.at("copies")?.as_int().expect("checked"),
        );
    }

    let cats = rules.at("categories")?.as_dict().expect("checked");
    let item_copies_rules = rules.at("item_copies")?.as_dict().expect("checked");
    let min_two_scrolls = cats
        .get("scrolls")
        .and_then(Value::as_dict)
        .and_then(|s| s.get("min_two_from_shops"))
        .is_some_and(Value::truthy);

    let mut qty: BTreeMap<String, i64> = BTreeMap::new();
    // Pass 1: assign per-shop-row quantities from shop rules.
    for choice in plan_dict.get("sources").and_then(Value::as_list).into_iter().flatten() {
        if choice.get("policy").and_then(Value::as_str) != Some("relocate") {
            continue;
        }
        let item = choice.at("item")?.as_str().unwrap_or("");
        let cat = item_category(item_meta_category(catalog, item)?.ok_or_else(|| Error::key(item))?);
        let smode = cats
            .get(cat)
            .and_then(Value::as_dict)
            .and_then(|c| c.get("shop_mode"))
            .and_then(Value::as_str)
            .expect("checked");
        for sid_val in choice.get("source_ids").and_then(Value::as_list).into_iter().flatten() {
            let sid = sid_val.as_str().unwrap_or("");
            let src = index.source(world, sid).ok_or_else(|| Error::key(sid))?;
            if src.get("kind").and_then(Value::as_str) == Some("store") {
                let stock = src.at("record")?.at("quantity")?.as_int().expect("checked");
                let value = if smode == "stock" {
                    stock
                } else if smode == "keep" {
                    1
                } else {
                    stock.min(smode.parse::<i64>().expect("checked"))
                };
                qty.insert(sid.to_string(), value);
            }
        }
        if cat == "scrolls" && smode == "1" && min_two_scrolls {
            let mut by_part: HashMap<String, Vec<(bool, String)>> = HashMap::new();
            for sid_val in choice.get("source_ids").and_then(Value::as_list).into_iter().flatten() {
                let sid = sid_val.as_str().unwrap_or("").to_string();
                by_part.entry(source_part(&sid, plan_dict)).or_default().push((false, sid));
            }
            for rid_val in choice.get("registration_ids").and_then(Value::as_list).into_iter().flatten() {
                let rid = rid_val.as_str().unwrap_or("").to_string();
                by_part.entry(source_part(&rid, plan_dict)).or_default().push((true, rid));
            }
            for rows in by_part.values() {
                if rows.len() == 1 && !rows[0].0 {
                    let sid = &rows[0].1;
                    let src = index.source(world, sid).ok_or_else(|| Error::key(sid))?;
                    if src.get("kind").and_then(Value::as_str) == Some("store")
                        && src.at("record")?.at("quantity")?.as_int().expect("checked") >= 2
                    {
                        qty.insert(sid.clone(), 2);
                    }
                }
            }
        }
    }

    // Determine which items need upward virtual copies so ITM charges are read once.
    let mut need_charges: BTreeSet<String> = BTreeSet::new();
    for choice in plan_dict.get("sources").and_then(Value::as_list).into_iter().flatten() {
        if choice.get("policy").and_then(Value::as_str) != Some("relocate") {
            continue;
        }
        let item = choice.at("item")?.as_str().unwrap_or("");
        let Some(override_count) = item_copies_rules.get(item).and_then(Value::as_int) else {
            continue;
        };
        let mut max_possible: i64 = 0;
        for sid_val in choice.get("source_ids").and_then(Value::as_list).into_iter().flatten() {
            let sid = sid_val.as_str().unwrap_or("");
            let q = qty.get(sid).copied().unwrap_or(1);
            max_possible += q;
            let src = index.source(world, sid).ok_or_else(|| Error::key(sid))?;
            if src.get("kind").and_then(Value::as_str) == Some("store") {
                max_possible += src.at("record")?.at("quantity")?.as_int().expect("checked") - q;
            }
        }
        for rid_val in choice.get("registration_ids").and_then(Value::as_list).into_iter().flatten() {
            let rid = rid_val.as_str().unwrap_or("");
            let c = reg_copies.get(rid).copied().ok_or_else(|| Error::key(rid))?;
            max_possible += c;
        }
        if override_count > max_possible {
            need_charges.insert(item.to_string());
        }
    }
    let defaults = item_defaults(catalog, &catalog_items, &need_charges)?;

    let mut reg_target_kinds: HashMap<String, String> = HashMap::new();
    for reg in plan_dict
        .get("target_registrations")
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
    {
        let kind = target_record(reg)?.at("kind")?.as_str().unwrap_or("").to_string();
        reg_target_kinds.insert(py_str(reg.at("id")?), kind);
    }

    let plan_err = plan.subscript_error();
    let plan_mut = plan.as_dict_mut().ok_or(plan_err)?;
    let has_randomization = plan_mut.get("randomization").is_some_and(|v| v.is_dict());
    let mut item_caps: BTreeMap<String, i64> = BTreeMap::new();
    let mut added_regs: Vec<Value> = Vec::new();

    // Snapshot targets & claimed slots for overflow eligibility checks when needed.
    let (overflow_eligible, claimed_slots) = if has_randomization {
        let rand_dict = plan_mut.get("randomization").unwrap().as_dict().unwrap();
        let rand_targets = rand_dict.get("targets").and_then(Value::as_dict);
        let rand_sources = rand_dict.get("sources").and_then(Value::as_dict);
        let unrand = rand_dict
            .get("unrandomized_percent")
            .and_then(Value::as_int)
            .unwrap_or(0);
        let mut by_tier: HashMap<String, HashSet<(String, usize)>> = HashMap::new();
        for target in plan_mut.get("targets").and_then(Value::as_list).into_iter().flatten() {
            let tid = target.at("id")?.as_str().unwrap_or("");
            let kind = reg_target_kinds
                .get(tid)
                .map(String::as_str)
                .or_else(|| index.target(world, tid).and_then(|t| t.get("kind")).and_then(Value::as_str));
            if kind.is_some_and(|k| OVERFLOW_TARGET_KINDS.contains(&k)) {
                if let Some(slots) = rand_targets.and_then(|rt| rt.get(tid)).and_then(Value::as_list) {
                    for (idx, slot_tier) in slots.iter().enumerate() {
                        if let Some(t) = slot_tier.as_str() {
                            by_tier
                                .entry(t.to_string())
                                .or_default()
                                .insert((tid.to_string(), idx + 1));
                        }
                    }
                }
            }
        }
        let mut claimed: HashSet<(String, usize)> = HashSet::new();
        if unrand > 0 {
            for rule in rand_sources.into_iter().flat_map(|rs| rs.values()) {
                for excl in rule
                    .get("exclude_targets")
                    .and_then(Value::as_list)
                    .into_iter()
                    .flatten()
                {
                    if let (Some(id), Some(ord)) = (
                        excl.get("id").and_then(Value::as_str),
                        excl.get("ordinal").and_then(Value::as_int),
                    ) {
                        if ord > 0 {
                            claimed.insert((id.to_string(), ord as usize));
                        }
                    }
                }
            }
        }
        (by_tier, claimed)
    } else {
        (HashMap::new(), HashSet::new())
    };

    // Pass 2: apply per-item overrides and category max_copies caps.
    let mut new_source_choices: Vec<Value> = Vec::new();
    let mut new_rand_sources: Vec<(String, Value)> = Vec::new();
    let mut set_overflow = false;

    for choice_val in plan_mut
        .get("sources")
        .and_then(Value::as_list)
        .cloned()
        .unwrap_or_default()
    {
        if choice_val.get("policy").and_then(Value::as_str) != Some("relocate") {
            new_source_choices.push(choice_val);
            continue;
        }
        let mut choice = choice_val.as_dict().cloned().unwrap();
        let item = choice.get("item").and_then(Value::as_str).unwrap_or("").to_string();
        let cat = item_category(item_meta_category(catalog, &item)?.ok_or_else(|| Error::key(&item))?);
        let override_limit = item_copies_rules.get(&item).and_then(Value::as_int);
        let cat_limit = cats
            .get(cat)
            .and_then(Value::as_dict)
            .and_then(|c| c.get("max_copies"))
            .and_then(Value::as_int);
        let limit = override_limit.or(cat_limit);

        let sids: Vec<String> = choice
            .get("source_ids")
            .and_then(Value::as_list)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let mut rids: Vec<String> = choice
            .get("registration_ids")
            .and_then(Value::as_list)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();

        let mut cur: i64 = sids.iter().map(|sid| qty.get(sid).copied().unwrap_or(1)).sum::<i64>()
            + rids.iter().map(|rid| reg_copies.get(rid).copied().unwrap_or(1)).sum::<i64>();
        let mut store_sids: Vec<String> = sids
            .iter()
            .filter(|sid| {
                index
                    .source(world, sid)
                    .and_then(|s| s.get("kind"))
                    .and_then(Value::as_str)
                    == Some("store")
            })
            .cloned()
            .collect();

        if let Some(lim) = limit {
            if cur > lim {
                store_sids.sort_by(|a, b| crate::json::str_cmp(b, a));
                for sid in &store_sids {
                    if cur <= lim {
                        break;
                    }
                    let current_q = qty.get(sid).copied().unwrap_or(1);
                    let reducible = current_q - 1;
                    if reducible > 0 {
                        let take = reducible.min(cur - lim);
                        qty.insert(sid.clone(), current_q - take);
                        cur -= take;
                    }
                }
                if cur > lim {
                    if !has_randomization {
                        let item_name = catalog_items
                            .row(catalog, &item)
                            .and_then(|r| r.get("name"))
                            .and_then(Value::as_str)
                            .unwrap_or(&item);
                        return Err(Error::profile(format!(
                            "Uncheck extra source records of {item_name} to lower its copies below {cur}"
                        )));
                    }
                    let rand_sources = plan_mut
                        .get("randomization")
                        .and_then(Value::as_dict)
                        .and_then(|r| r.get("sources"))
                        .and_then(Value::as_dict)
                        .expect("checked");
                    let exempt: i64 = sids
                        .iter()
                        .filter(|sid| {
                            rand_sources
                                .get(sid)
                                .and_then(Value::as_dict)
                                .and_then(|r| r.get("loss_exempt"))
                                .is_some_and(Value::truthy)
                        })
                        .map(|sid| qty.get(sid).copied().unwrap_or(1))
                        .sum::<i64>()
                        + rids
                            .iter()
                            .filter(|rid| {
                                rand_sources
                                    .get(rid)
                                    .and_then(Value::as_dict)
                                    .and_then(|r| r.get("loss_exempt"))
                                    .is_some_and(Value::truthy)
                            })
                            .map(|rid| reg_copies.get(rid).copied().unwrap_or(1))
                            .sum::<i64>();
                    let effective_cap = lim.max(exempt);
                    if effective_cap < cur {
                        item_caps.insert(item.clone(), effective_cap);
                    }
                    new_source_choices.push(Value::Dict(choice));
                    continue;
                }
            }
        }
        if let Some(target_override) = override_limit {
            if cur < target_override {
                store_sids.sort_by(|a, b| crate::json::str_cmp(a, b));
                for sid in &store_sids {
                    if cur >= target_override {
                        break;
                    }
                    let stock = index
                        .source(world, sid)
                        .ok_or_else(|| Error::key(sid))?
                        .at("record")?
                        .at("quantity")?
                        .as_int()
                        .expect("checked");
                    let current_q = qty.get(sid).copied().unwrap_or(1);
                    let room = stock - current_q;
                    if room > 0 {
                        let add = room.min(target_override - cur);
                        qty.insert(sid.clone(), current_q + add);
                        cur += add;
                    }
                }
                if cur < target_override {
                    let extra = target_override - cur;
                    let (tier_opt, prefix) = if has_randomization {
                        let first_id = sids.first().or_else(|| rids.first()).ok_or_else(|| Error::key("0"))?;
                        let tier = plan_mut
                            .get("randomization")
                            .and_then(Value::as_dict)
                            .and_then(|r| r.get("sources"))
                            .and_then(Value::as_dict)
                            .and_then(|rs| rs.get(first_id))
                            .and_then(Value::as_dict)
                            .and_then(|r| r.get("tier"))
                            .and_then(Value::as_str)
                            .ok_or_else(|| Error::key(first_id))?
                            .to_string();
                        let slots = overflow_eligible.get(&tier);
                        let has_free = slots.is_some_and(|set| set.difference(&claimed_slots).next().is_some());
                        if !has_free {
                            let item_name = catalog_items
                                .row(catalog, &item)
                                .and_then(|r| r.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or(&item);
                            return Err(Error::profile(format!(
                                "Cannot add extra copies of {item_name}: its tier has only fixed quest slots"
                            )));
                        }
                        let prefix = tier
                            .split_once(':')
                            .map(|(p, _)| p)
                            .filter(|p| ["bg1", "sod", "bg2"].contains(p))
                            .unwrap_or("")
                            .to_string();
                        (Some(tier), prefix)
                    } else {
                        (None, String::new())
                    };
                    let selector = safe_selector(&prefix, &item);
                    let sha = catalog_items
                        .row(catalog, &item)
                        .and_then(|r| r.get("sha256"))
                        .and_then(Value::as_str)
                        .ok_or_else(|| Error::key(&item))?;
                    let charges = defaults.get(&item).ok_or_else(|| Error::key(&item))?;
                    let reg = virtual_registration(&item, &selector, extra, sha, charges)?;
                    let reg_id = reg.at("id")?.as_str().unwrap_or("").to_string();
                    rids.push(reg_id.clone());
                    rids.sort_by(|a, b| crate::json::str_cmp(a, b));
                    choice.insert("registration_ids", Value::from(rids));
                    added_regs.push(reg);
                    if let Some(tier) = tier_opt {
                        new_rand_sources.push((
                            reg_id,
                            Value::Dict(crate::dict! {
                                "tier" => tier,
                                "loss_exempt" => false,
                                "exclude_targets" => crate::list![],
                            }),
                        ));
                        set_overflow = true;
                    }
                }
            }
        }
        new_source_choices.push(Value::Dict(choice));
    }

    plan_mut.insert("sources", Value::List(new_source_choices));
    if !added_regs.is_empty() {
        let mut all_regs = plan_mut
            .get("registrations")
            .and_then(Value::as_list)
            .cloned()
            .unwrap_or_default();
        all_regs.extend(added_regs);
        all_regs.sort_by(|a, b| {
            crate::json::str_cmp(
                a.get("id").and_then(Value::as_str).unwrap_or(""),
                b.get("id").and_then(Value::as_str).unwrap_or(""),
            )
        });
        plan_mut.insert("registrations", Value::List(all_regs));
    } else if let Some(Value::List(all_regs)) = plan_mut.get_mut("registrations") {
        all_regs.sort_by(|a, b| {
            crate::json::str_cmp(
                a.get("id").and_then(Value::as_str).unwrap_or(""),
                b.get("id").and_then(Value::as_str).unwrap_or(""),
            )
        });
    }

    let mut sq = Dict::new();
    for (sid, value) in &qty {
        if *value > 1 {
            sq.insert(sid.as_str(), *value);
        }
    }
    if !sq.is_empty() {
        plan_mut.insert("source_quantities", Value::Dict(sq));
    } else {
        plan_mut.remove("source_quantities");
    }

    let kept_profile_items: HashSet<String> = profile
        .at("items")?
        .as_list()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let mut pruned_rules = rules.clone();
    if let Some(pruned_dict) = pruned_rules.as_dict_mut() {
        let mut pruned_overrides = Dict::new();
        let mut entries: Vec<(&str, &Value)> = item_copies_rules
            .iter()
            .filter(|(k, _)| kept_profile_items.contains(*k))
            .collect();
        entries.sort_by(|a, b| crate::json::str_cmp(a.0, b.0));
        for (k, v) in entries {
            pruned_overrides.insert(k, v.clone());
        }
        pruned_dict.insert("item_copies", Value::Dict(pruned_overrides));
    }
    plan_mut.insert("pool_rules", pruned_rules);

    if has_randomization {
        let rand_mut = plan_mut.get_mut("randomization").and_then(Value::as_dict_mut).expect("checked");
        if set_overflow {
            rand_mut.insert("overflow", true);
        }
        for (reg_id, rule) in &new_rand_sources {
            if let Some(rs) = rand_mut.get_mut("sources").and_then(Value::as_dict_mut) {
                rs.insert(reg_id.as_str(), rule.clone());
            }
            if let Some(rfs) = rand_mut
                .get_mut("row_filters")
                .and_then(Value::as_dict_mut)
                .and_then(|rf| rf.get_mut("sources"))
                .and_then(Value::as_dict_mut)
            {
                rfs.insert(
                    reg_id.as_str(),
                    Value::Dict(crate::dict! {"chance" => 100, "group" => ""}),
                );
            }
        }
        rand_mut.insert("spread_duplicates", true);
        if !item_caps.is_empty() {
            let mut caps_dict = Dict::new();
            for (k, v) in item_caps {
                caps_dict.insert(k.as_str(), v);
            }
            rand_mut.insert("item_caps", Value::Dict(caps_dict));
        } else {
            rand_mut.remove("item_caps");
        }
    }

    let campaign = compile_campaign(&profile, catalog, world, &plan, Some(scans))?;
    native_export::compile(
        &campaign,
        world,
        index,
        catalog_items,
        catalog,
        None,
        false,
        None,
        None,
        None,
    )?;
    Ok((profile, plan))
}

/// Apply `rules` to a draft (or an unchanged preset result), returning updated `{profile, plan}`
/// (or updating `checked_preset` in place when supplied).
pub fn apply_pool_rules(
    draft: &Value,
    rules: &Value,
    catalog: &Value,
    world: &Value,
    scans: Option<&Scans>,
    checked_preset: Option<&Value>,
) -> Result<Value> {
    let owned_items;
    let owned_index;
    let owned_scans;
    let scans = match scans {
        Some(scans) => scans,
        None => {
            owned_items = validate_catalog(catalog)?;
            owned_index = validate_world(world, catalog)?;
            owned_scans = Scans::new(catalog, world, &owned_items, &owned_index);
            &owned_scans
        }
    };
    let validated_rules = validate_pool_rules(rules, None)?;

    if let Some(preset) = checked_preset {
        let base_profile = preset.at("profile")?;
        let base_plan = preset.at("plan")?;
        let (applied_profile, mut applied_plan) = apply_to_plan(
            base_profile,
            base_plan,
            &validated_rules,
            catalog,
            world,
            scans,
        )?;
        let record = fit_record(&applied_profile, &applied_plan)?;
        let ap_err = applied_plan.subscript_error();
        applied_plan
            .as_dict_mut()
            .ok_or(ap_err)?
            .insert(FIT_RECORD, record);
        let p_err = preset.subscript_error();
        let mut updated = preset.as_dict().cloned().ok_or(p_err)?;
        updated.insert("profile", applied_profile);
        updated.insert("plan", applied_plan);
        return Ok(Value::Dict(updated));
    }

    let profile = draft.at("profile")?.clone();
    let plan = draft.at("plan")?.clone();
    if plan.get("original_template_id").is_some() && unchanged(&profile, &plan)? {
        let template_id = plan.at("original_template_id")?.as_str().unwrap_or("");
        let choices = plan.at("original_choices")?;
        let options = plan.at("original_options")?;
        let game = preset_game(world, template_id)?;
        let names = if game == "eet" {
            Some(eet_names(&crate::paths::path_argument(world.at("game_root")?)?)?)
        } else {
            None
        };
        let resolved = filter_resolved_template(
            &resolve_template(
                catalog,
                world,
                template_id,
                game,
                choices.get("items"),
                choices.get("targets"),
                Some(options),
                names.as_ref(),
            )?,
            &validated_rules,
            catalog,
        )?;
        let fitted = fit_from(
            catalog,
            world,
            &Value::from(template_id),
            Some(scans),
            &|_, _, _| Ok(resolved.clone()),
        )?;
        let mut fitted_profile = fitted.at("profile")?.clone();
        if let Some(pdict) = fitted_profile.as_dict_mut() {
            pdict.insert("id", profile.at("id")?.clone());
            pdict.insert("name", profile.at("name")?.clone());
            if let Some(pricing) = profile.get("shop_pricing").and_then(Value::as_dict) {
                let kept: HashSet<String> = pdict
                    .get("items")
                    .and_then(Value::as_list)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                let mut new_base = Dict::new();
                if let Some(base_prices) = pricing.get("base_prices").and_then(Value::as_dict) {
                    for (k, v) in base_prices.iter() {
                        if kept.contains(k) {
                            new_base.insert(k, v.clone());
                        }
                    }
                }
                pdict.insert(
                    "shop_pricing",
                    Value::Dict(crate::dict! {
                        "percent" => pricing.get("percent").cloned().unwrap_or(Value::Int(120)),
                        "base_prices" => Value::Dict(new_base),
                    }),
                );
            }
        }
        let (applied_profile, mut applied_plan) = apply_to_plan(
            &fitted_profile,
            fitted.at("plan")?,
            &validated_rules,
            catalog,
            world,
            scans,
        )?;
        let record = fit_record(&applied_profile, &applied_plan)?;
        let ap_err = applied_plan.subscript_error();
        applied_plan
            .as_dict_mut()
            .ok_or(ap_err)?
            .insert(FIT_RECORD, record);
        return Ok(Value::Dict(crate::dict! {
            "profile" => applied_profile,
            "plan" => applied_plan,
        }));
    }

    let (stripped_profile, stripped_plan) =
        strip_existing_adjustments(&profile, &plan, world, catalog, &validated_rules, scans)?;
    let (applied_profile, applied_plan) = apply_to_plan(
        &stripped_profile,
        &stripped_plan,
        &validated_rules,
        catalog,
        world,
        scans,
    )?;
    Ok(Value::Dict(crate::dict! {
        "profile" => applied_profile,
        "plan" => applied_plan,
    }))
}
