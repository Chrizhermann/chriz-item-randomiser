//! The local configuration editor's state and API (the reference's
//! `editor.py` without its HTTP transport). Applying settings to a game
//! requires the explicit `apply_game` opt-in.

use crate::error::{Error, ErrorKind, Result};
use crate::json::{Dict, Value};
use crate::paths;
use crate::profiles::{
    ensure_output_outside_game, is_profile_id, new_profile_named, read_json, search_items_from, validate_catalog,
    validate_profile, write_json, ItemIndex,
};
use crate::platform::{area_part, game_platform, Part};
use crate::sources::{new_binding_plan, validate_world, Scans, WorldIndex};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const KIND_LABELS: [(&str, &str); 5] = [
    ("actor", "Creature"),
    ("cre-template", "Creature template"),
    ("embedded-cre", "Creature"),
    ("container", "Container"),
    ("store", "Shop"),
];

fn kind_label(kind: &str) -> Result<&'static str> {
    KIND_LABELS.iter().find(|(name, _)| *name == kind).map(|(_, label)| *label).ok_or_else(|| Error::key(kind))
}

/// The parts of the game, in game order, with the names the editor shows.
pub const PART_NAMES: [(&str, &str); 5] =
    [("bg1", "BG1"), ("sod", "SoD"), ("soa", "BG2"), ("wk", "Watcher's Keep"), ("tob", "ToB")];

/// The name the editor shows for a part of the game.
fn part_name(part: &str) -> &'static str {
    PART_NAMES.iter().find(|(known, _)| *known == part).map_or("", |(_, name)| *name)
}

/// The part of the game an area resource (`are:` and its name) is in, if
/// the game is one a preset is for and the name tells it.
fn area_parts(platform: Option<&str>, resource: &str) -> Option<Part> {
    let (kind, name) = resource.split_once(':')?;
    if kind != "are" {
        return None;
    }
    area_part(platform?, name)
}

const DEFAULT_NAME: &str = "My next adventure";

pub struct Editor {
    pub catalog: Value,
    pub world: Value,
    items: ItemIndex,
    index: WorldIndex,
    pub workspace: PathBuf,
    pub apply_game: Option<PathBuf>,
    sources: HashMap<String, Vec<usize>>,
    /// The game's platform; None for a game no preset is for, whose area
    /// names do not tell the parts.
    platform: Option<&'static str>,
    /// The parts of the game each creature template is placed in.
    template_parts: HashMap<String, HashSet<Part>>,
    /// The names each creature template's actors have in each area.
    actor_names: HashMap<(String, String), Vec<String>>,
    /// The creatures whose place's item may not show up (`carrier_hints`).
    hints: crate::carrier_hints::Hints,
    /// The special places this game can deliver, as search records, or why
    /// they cannot be listed; found on the first search for them.
    special: Option<std::result::Result<Vec<(String, Value)>, String>>,
    draft: Value,
}

/// `int(text)` of any size, with Python's ValueError message.
fn py_int(text: &str) -> Result<Value> {
    crate::py::int_value(text).map_err(Error::value)
}

/// Python's `set(plan)` compared with the fields binding accepts (a preset's
/// options add their own): Ok(true) when they are equal, the TypeError Python
/// raises for values that are not iterable or hold unhashable members.
fn plan_fields_match(plan: &Value) -> Result<bool> {
    use crate::sources::{PLAN_FIELDS as REQUIRED, PLAN_OPTIONAL_FIELDS as OPTIONAL};
    let members: Vec<Option<&str>> = match plan {
        Value::Dict(fields) => fields.keys().map(Some).collect(),
        Value::List(values) => {
            let mut members = Vec::with_capacity(values.len());
            for value in values {
                match value {
                    Value::List(_) | Value::Dict(_) => {
                        return Err(Error::type_error(format!("unhashable type: '{}'", value.type_name())))
                    }
                    Value::Str(text) => members.push(Some(text.as_str())),
                    _ => members.push(None),
                }
            }
            members
        }
        // A string's members are its characters; no field name is one character.
        Value::Str(_) => return Ok(false),
        other => return Err(Error::type_error(format!("'{}' object is not iterable", other.type_name()))),
    };
    let mut seen = std::collections::BTreeSet::new();
    for member in members {
        match member {
            Some(name) if REQUIRED.contains(&name) || OPTIONAL.contains(&name) => {
                seen.insert(name);
            }
            _ => return Ok(false),
        }
    }
    Ok(REQUIRED.iter().all(|name| seen.contains(name)))
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value> {
    value.at(key)
}

/// The saved configurations of a workspace, as the editor lists them: its
/// JSON files, not those in its folders.
pub fn saved_files(workspace: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let entries = match paths::list_dir(workspace) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(files),
        Err(error) => return Err(Error::win(&error, workspace)),
    };
    for name in entries {
        if crate::py::casefold(&name).ends_with(".json") {
            files.push(workspace.join(name));
        }
    }
    files.sort_by(|a, b| paths::path_cmp(a, b));
    Ok(files)
}

/// A configuration (`profile` and `plan`) checked against these scans, as
/// the editor checks what it saves and lists. Incomplete drafts may be
/// saved; full binding checks happen on Check.
pub fn checked_draft(catalog: &Value, world: &Value, data: &Value) -> Result<Value> {
    let profile = validate_profile(field(data, "profile")?, catalog, false)?;
    let plan = field(data, "plan")?.clone();
    let stale = || Error::profile("These selections belong to a different scan or an unsupported draft");
    if !plan_fields_match(&plan)? {
        return Err(stale());
    }
    // Only a list of the field names gets here without being a dict.
    let fields = plan.as_dict().ok_or_else(|| plan.subscript_error())?;
    let fingerprint = |value: &Value| value.get("fingerprint").cloned().unwrap_or(Value::Null);
    if fields.get("schema").and_then(Value::as_str) != Some("flir-binding-plan-v1")
        || !fields.get("catalog_fingerprint").unwrap().py_eq(&fingerprint(catalog))
        || !fields.get("world_fingerprint").unwrap().py_eq(&fingerprint(world))
        || ["sources", "targets", "registrations"].iter().any(|key| !fields.get(key).unwrap().is_list())
        || fields.get("target_registrations").is_some_and(|value| !value.is_list())
    {
        return Err(stale());
    }
    Ok(Value::Dict(crate::dict! {"profile" => profile, "plan" => plan}))
}

impl Editor {
    pub fn new(
        catalog: Value,
        world: Value,
        workspace: &Path,
        profile: Option<Value>,
        plan: Option<Value>,
        apply_game: Option<&Path>,
    ) -> Result<Editor> {
        let items = validate_catalog(&catalog)?;
        let index = validate_world(&world, &catalog)?;
        let workspace = ensure_output_outside_game(workspace, &catalog)?;
        let apply_game = match apply_game {
            Some(game) => Some(crate::activation::validate_runtime(game, &catalog)?),
            None => None,
        };
        let mut sources: HashMap<String, Vec<usize>> = HashMap::new();
        for (position, source) in world.at("sources")?.as_list().into_iter().flatten().enumerate() {
            let item = source.get("item").and_then(Value::as_str).unwrap_or("").to_string();
            sources.entry(item).or_default().push(position);
        }
        let platform = match game_platform(&world) {
            Ok(platform) => Some(platform),
            // No preset is for this game; its area names do not tell the parts.
            Err(error) if error.kind == ErrorKind::Profile => None,
            Err(error) => return Err(error),
        };
        let mut template_parts: HashMap<String, HashSet<Part>> = HashMap::new();
        let mut actor_names: HashMap<(String, String), Vec<String>> = HashMap::new();
        for row in world.at("targets")?.as_list().into_iter().flatten() {
            if row.get("kind").and_then(Value::as_str) != Some("actor") {
                continue;
            }
            let template = row.get("selector").and_then(|selector| selector.get("template_resource"));
            if let Some(template) = template.and_then(Value::as_str) {
                let resource = row.get("resource").and_then(Value::as_str).unwrap_or("");
                let parts = template_parts.entry(template.to_string()).or_default();
                parts.extend(area_parts(platform, resource));
                let name = row.get("selector").and_then(|selector| selector.get("name")).and_then(Value::as_str);
                if let Some(name) = name.filter(|name| !name.is_empty()) {
                    let names = actor_names.entry((resource.to_string(), template.to_string())).or_default();
                    if !names.iter().any(|known| known == name) {
                        names.push(name.to_string());
                    }
                }
            }
        }
        let hints = crate::carrier_hints::hints(&world)?;
        if profile.is_none() != plan.is_none() {
            return Err(Error::profile("Supply both an initial profile and its binding plan"));
        }
        let mut editor = Editor {
            catalog,
            world,
            items,
            index,
            workspace,
            apply_game,
            sources,
            platform,
            template_parts,
            actor_names,
            hints,
            special: None,
            draft: Value::Null,
        };
        let (mut profile, mut plan) = (profile, plan);
        let applied = editor.workspace.join("prepared").join("last-applied.json");
        if profile.is_none()
            && editor.apply_game.is_some()
            && paths::is_file(&applied).map_err(|error| Error::win(&error, &applied))?
        {
            let pointer = read_json(&applied)?;
            let identity = pointer.at("id")?.clone();
            let previous = read_json(&editor.path(&identity)?)?;
            profile = Some(previous.at("profile")?.clone());
            plan = Some(previous.at("plan")?.clone());
        }
        let (profile, plan) = match (profile, plan) {
            (Some(profile), Some(plan)) => (profile, plan),
            _ => Editor::new_draft(&editor.catalog, &editor.world, Some(&editor.scans()))?,
        };
        editor.draft = editor.checked(&Value::Dict(crate::dict! {"profile" => profile, "plan" => plan}))?;
        Ok(editor)
    }

    pub fn new_id() -> String {
        format!("adventure-{}", crate::profiles::random_hex(12))
    }

    /// The profile and binding plan of a new configuration for these scans,
    /// as the editor starts with when it reopens none.
    pub fn new_draft(catalog: &Value, world: &Value, scans: Option<&Scans>) -> Result<(Value, Value)> {
        let profile = new_profile_named(catalog, &Editor::new_id(), &Value::from(DEFAULT_NAME))?;
        let plan = new_binding_plan(&profile, catalog, world, scans)?;
        Ok((profile, plan))
    }

    /// The scans, validated when the editor started, for one request.
    pub fn scans(&self) -> Scans<'_> {
        Scans::new(&self.catalog, &self.world, &self.items, &self.index)
    }

    /// Incomplete drafts may be saved; full binding checks happen on Check.
    pub fn checked(&self, data: &Value) -> Result<Value> {
        checked_draft(&self.catalog, &self.world, data)
    }

    pub fn check(&self, draft: &Value, scans: Option<&Scans>) -> Result<Value> {
        let own;
        let scans = match scans {
            Some(scans) => scans,
            None => {
                own = self.scans();
                &own
            }
        };
        let mut result = crate::dict! {
            "valid" => false, "runtime_supported" => false, "reward_units" => 0, "target_capacity" => 0,
        };
        let attempt = (|| -> Result<()> {
            let campaign = crate::campaigns::compile_campaign(
                field(draft, "profile")?,
                &self.catalog,
                &self.world,
                field(draft, "plan")?,
                Some(scans),
            )?;
            let mut units: i128 = 0;
            for source in campaign.at("sources")?.as_list().into_iter().flatten() {
                units += source.at("quantity")?.as_int().unwrap_or(0) as i128;
            }
            let mut capacity: i128 = 0;
            for target in campaign.at("targets")?.as_list().into_iter().flatten() {
                capacity += target.at("capacity")?.as_int().unwrap_or(0) as i128;
            }
            result.insert("valid", true);
            result.insert("reward_units", Value::from(units));
            result.insert("target_capacity", Value::from(capacity));
            crate::native_export::compile(
                &campaign,
                &self.world,
                &self.index,
                &self.items,
                &self.catalog,
                None,
                false,
                None,
                None,
                None,
            )?;
            Ok(())
        })();
        match attempt {
            Ok(()) => {
                result.insert("runtime_supported", true);
                result.insert("message", "Configuration checks passed.");
                Ok(Value::Dict(result))
            }
            Err(error) if error.kind == crate::error::ErrorKind::Profile => {
                result.insert("message", error.message);
                Ok(Value::Dict(result))
            }
            Err(error) => Err(error),
        }
    }

    pub fn path(&self, identity: &Value) -> Result<PathBuf> {
        match identity.as_str() {
            Some(identity) if is_profile_id(identity) => {
                ensure_output_outside_game(&self.workspace.join(format!("{identity}.json")), &self.catalog)
            }
            _ => Err(Error::profile("Unknown configuration")),
        }
    }

    fn template_of(&self, selector: &Value) -> Option<&Value> {
        let reference = selector.get("template_resource")?.as_str()?;
        self.index.target(&self.world, reference)
    }

    pub fn label(&self, target: &Value) -> Result<String> {
        let selector = field(target, "selector")?;
        let template_selector = self.template_of(selector).and_then(|template| template.get("selector"));
        let candidates = [
            selector.get("name"),
            selector.get("script_name"),
            template_selector.and_then(|selector| selector.get("script_name")),
            selector.get("cre_resref"),
        ];
        let name = match candidates.into_iter().flatten().find(|value| value.truthy()) {
            Some(value) => crate::json::py_str(value),
            None => crate::json::py_str(field(target, "id")?),
        };
        let resource = field(target, "resource")?.as_str().unwrap_or("");
        let suffix = resource.split_once(':').map(|(_, rest)| rest).ok_or_else(|| Error::value("list index out of range"))?;
        Ok(format!("{name} ({})", crate::py::upper(suffix)))
    }

    /// The parts of the game a place is in, in game order: its area's part,
    /// or the parts its creature template is placed in.
    fn parts(&self, resource: Option<&Value>) -> Vec<Part> {
        let Some(resource) = resource.and_then(Value::as_str) else {
            return Vec::new();
        };
        let found: HashSet<Part> = if resource.starts_with("cre:") {
            self.template_parts.get(resource).cloned().unwrap_or_default()
        } else {
            area_parts(self.platform, resource).into_iter().collect()
        };
        PART_NAMES.iter().map(|(part, _)| *part).filter(|part| found.contains(part)).collect()
    }

    fn parts_value(&self, resource: Option<&Value>) -> Value {
        Value::List(self.parts(resource).into_iter().map(Value::from).collect())
    }

    /// The parts of the game each original record a draft moves is in.
    fn source_parts(&self, plan: &Value) -> Result<Value> {
        let mut registrations: HashMap<&str, &Value> = HashMap::new();
        for row in field(plan, "registrations")?.as_list().into_iter().flatten() {
            if let Some(identity) = row.as_dict().and_then(|row| row.get("id")).and_then(Value::as_str) {
                registrations.entry(identity).or_insert(row);
            }
        }
        let mut parts = Dict::new();
        for entry in field(plan, "sources")?.as_list().into_iter().flatten() {
            let Some(entry) = entry.as_dict() else {
                continue;
            };
            for key in ["source_ids", "registration_ids"] {
                let Some(identities) = entry.get(key).and_then(Value::as_list) else {
                    continue;
                };
                for identity in identities.iter().filter_map(Value::as_str) {
                    if parts.contains_key(identity) {
                        continue;
                    }
                    let row = if key == "source_ids" {
                        self.index.source(&self.world, identity)
                    } else {
                        registrations.get(identity).copied()
                    };
                    let found = match row {
                        Some(row) => self.parts_value(row.get("resource")),
                        None => Value::List(Vec::new()),
                    };
                    parts.insert(identity, found);
                }
            }
        }
        Ok(Value::Dict(parts))
    }

    pub fn target(&self, row: &Value) -> Result<Value> {
        let identity = field(row, "id")?.clone();
        let label = self.label(row)?;
        let kind = field(row, "kind")?.as_str().unwrap_or("");
        let kind_label = kind_label(kind)?;
        let note = match kind {
            "actor" => "Encounter availability and drops need a game test.",
            "cre-template" => "Creature definition; choosing a specific spawn still needs runtime support.",
            "container" => "Container destination; existing contents, locks and traps are preserved.",
            "store" => "Shop destination; prototype delivery is available when this configuration passes its check.",
            other => return Err(Error::key(other)),
        };
        let mut record = crate::dict! {
            "id" => identity, "label" => label, "kind" => kind, "kind_label" => kind_label, "note" => note,
            "parts" => self.parts_value(row.get("resource")),
        };
        // The scan's creature in an area; a creature template is not one place.
        if kind == "actor" {
            let template = row.get("selector").and_then(|selector| selector.get("template_resource"));
            let creatures: Vec<String> = template.and_then(Value::as_str).map(str::to_string).into_iter().collect();
            self.add_hint(&mut record, row.get("resource").and_then(Value::as_str), &creatures)?;
        }
        Ok(Value::Dict(record))
    }

    /// Mark `record` when its item may not show up (`carrier_hints::mark`).
    fn add_hint(&self, record: &mut Dict, area: Option<&str>, creatures: &[String]) -> Result<()> {
        let names: &crate::special_places::Names<'_> = &|area, member| self.member_names(area, member);
        if let Some(hint) = crate::carrier_hints::mark(area, creatures, &self.hints, Some(names))? {
            record.insert("hint", Value::Dict(hint));
        }
        Ok(())
    }

    pub fn search_text(&self, row: &Value) -> Result<String> {
        let selector = field(row, "selector")?;
        let identity = field(row, "id")?;
        let label = self.label(row)?;
        let Some(identity) = identity.as_str() else {
            return Err(Error::type_error(format!(
                "sequence item 0: expected str instance, {} found",
                identity.type_name()
            )));
        };
        let mut names = vec![identity.to_string(), label];
        let template_selector = self.template_of(selector).and_then(|template| template.get("selector")).cloned();
        let empty = Value::Dict(Dict::new());
        for fields in [selector, template_selector.as_ref().unwrap_or(&empty)] {
            for key in ["name", "script_name", "cre_resref"] {
                match fields.get(key) {
                    None => names.push(String::new()),
                    Some(Value::Str(text)) => names.push(text.clone()),
                    Some(other) => {
                        return Err(Error::type_error(format!(
                            "sequence item {}: expected str instance, {} found",
                            names.len(),
                            other.type_name()
                        )))
                    }
                }
            }
        }
        for part in self.parts(row.get("resource")) {
            names.push(format!("{part} {}", part_name(part)));
        }
        Ok(crate::py::casefold(&names.join(" ")))
    }

    /// The names a group's member has in its area: its actors' there.
    fn member_names(&self, area: &str, member: &str) -> Vec<String> {
        self.actor_names.get(&(area.to_string(), member.to_string())).cloned().unwrap_or_default()
    }

    /// The parts of the game a special place is in, in game order.
    fn special_parts(&self, authored: &Value) -> Result<Value> {
        let parts = crate::special_places::table_parts(authored);
        if !parts.is_empty() {
            let shown = PART_NAMES.iter().map(|(part, _)| *part).filter(|part| parts.contains(part));
            return Ok(Value::List(shown.map(Value::from).collect()));
        }
        Ok(self.parts_value(crate::special_places::area(authored)?.map(Value::from).as_ref()))
    }

    /// A special place's recipient record (`special_places::describe`), or None.
    fn special_label(&self, identity: &Value, authored: &Value) -> Result<Option<Dict>> {
        if authored.as_dict().is_none() {
            return Ok(None);
        }
        let names: &crate::special_places::Names<'_> = &|area, member| self.member_names(area, member);
        let Some(described) = crate::special_places::describe(authored, Some(names))? else {
            return Ok(None);
        };
        let mut record = crate::dict! {
            "id" => identity.clone(), "label" => described.get("label").cloned().unwrap_or(Value::Null),
            "kind" => crate::special_places::KIND, "kind_label" => crate::special_places::KIND_LABEL,
            "note" => described.get("note").cloned().unwrap_or(Value::Null),
            "place" => described.get("place").cloned().unwrap_or(Value::Null),
            "parts" => self.special_parts(authored)?,
        };
        let area = authored.get("area_resource").and_then(Value::as_str);
        self.add_hint(&mut record, area, &crate::carrier_hints::carried_by(authored))?;
        Ok(Some(record))
    }

    /// The special places this game can deliver (`fit_special_places`): the
    /// words a search finds each by and its recipient search record, with the
    /// registration a draft adds and the tier of its row; found once, on the
    /// first search for them.
    fn special_places(&mut self) -> Result<&[(String, Value)]> {
        if self.special.is_none() {
            let fitted =
                crate::original_configuration::fit_special_places(&self.catalog, &self.world, Some(&self.scans()));
            self.special = Some(match fitted {
                Ok(registrations) => {
                    let mut special = Vec::with_capacity(registrations.len());
                    for registration in registrations {
                        let authored = field(&registration, "authored")?;
                        let mut record = self
                            .special_label(field(&registration, "id")?, authored)?
                            .ok_or_else(|| Error::type_error("'NoneType' object does not support item assignment"))?;
                        let tier = format!(
                            "{}:{}",
                            crate::json::py_str(field(authored, "campaign")?),
                            crate::json::py_str(field(authored, "tier")?)
                        );
                        record.insert("tier", tier);
                        record.insert("registration", registration.clone());
                        let mut words: Vec<Value> = ["id", "label", "note", "kind_label"]
                            .iter()
                            .map(|key| record.get(key).cloned().unwrap_or(Value::Null))
                            .collect();
                        words.push(Value::from(crate::json::py_str(field(authored, "target")?)));
                        words.push(Value::from(crate::special_places::area(authored)?.unwrap_or_default()));
                        for part in record.get("parts").and_then(Value::as_list).into_iter().flatten() {
                            let part = part.as_str().unwrap_or("");
                            words.push(Value::from(format!("{part} {}", part_name(part))));
                        }
                        let mut texts = Vec::with_capacity(words.len());
                        for (position, word) in words.iter().enumerate() {
                            match word.as_str() {
                                Some(text) => texts.push(text),
                                None => {
                                    return Err(Error::type_error(format!(
                                        "sequence item {position}: expected str instance, {} found",
                                        word.type_name()
                                    )))
                                }
                            }
                        }
                        special.push((crate::py::casefold(&texts.join(" ")), Value::Dict(record)));
                    }
                    Ok(special)
                }
                Err(error) if error.kind == ErrorKind::Profile => Err(error.message),
                Err(error) => return Err(error),
            });
        }
        match self.special.as_ref().unwrap() {
            Ok(special) => Ok(special),
            Err(message) => Err(Error::profile(format!("Special places cannot be listed for this game: {message}"))),
        }
    }

    fn saved_files(&self) -> Result<Vec<PathBuf>> {
        saved_files(&self.workspace)
    }

    pub fn state(&self) -> Result<Value> {
        let mut saved = Vec::new();
        for path in self.saved_files()? {
            let value = self.checked(&read_json(&path)?)?;
            let profile = field(&value, "profile")?;
            saved.push(Value::Dict(crate::dict! {"id" => field(profile, "id")?.clone(), "name" => field(profile, "name")?.clone()}));
        }
        let plan = field(&self.draft, "plan")?;
        let mut authored_targets: HashMap<String, &Value> = HashMap::new();
        if let Some(rows) = plan.get("target_registrations").and_then(Value::as_list) {
            for row in rows {
                let key = row.get("id").map(crate::json::py_repr).unwrap_or_else(|| "None".into());
                authored_targets.insert(key, row);
            }
        }
        let mut targets = Vec::new();
        for choice in field(plan, "targets")?.as_list().into_iter().flatten() {
            let identity = field(choice, "id")?;
            let row = identity.as_str().and_then(|id| self.index.target(&self.world, id));
            let registration = authored_targets.get(&crate::json::py_repr(identity)).copied();
            let authored = registration
                .and_then(|row| row.get("authored"))
                .cloned()
                .unwrap_or(Value::Dict(Dict::new()));
            let special = if row.is_none() { self.special_label(identity, &authored)? } else { None };
            let mut label = if let Some(row) = row {
                self.target(row)?.as_dict().cloned().unwrap()
            } else if let Some(special) = special {
                special
            } else if authored.truthy() {
                let pick = |keys: &[&str], fallback: &Value| {
                    keys.iter().filter_map(|key| authored.get(key)).find(|value| value.truthy()).cloned().unwrap_or(fallback.clone())
                };
                let name = pick(&["target", "endpoint_id"], identity);
                let area = pick(&["area_resource", "area"], &Value::from(""));
                let mut record = crate::dict! {
                    "id" => identity.clone(),
                    "label" => format!("{} ({})", crate::json::py_str(&name), crate::json::py_str(&area)),
                    "kind" => "original", "kind_label" => "Original recipient",
                    "parts" => self.parts_value(registration.and_then(|row| row.get("resource"))),
                };
                let area = authored.get("area_resource").and_then(Value::as_str);
                self.add_hint(&mut record, area, &crate::carrier_hints::carried_by(&authored))?;
                record
            } else {
                crate::dict! {
                    "id" => identity.clone(), "label" => identity.clone(), "kind" => "missing",
                    "parts" => Value::List(Vec::new()),
                }
            };
            label.insert("capacity", field(choice, "capacity")?.clone());
            targets.push(Value::Dict(label));
        }
        let mut items = Vec::new();
        for resref in field(field(&self.draft, "profile")?, "items")?.as_list().into_iter().flatten() {
            let resref = resref.as_str().unwrap_or("");
            items.push(self.items.row_value(&self.catalog, resref).cloned().ok_or_else(|| Error::key(resref))?);
        }
        let game_root = self.catalog.at("game_root")?.as_str().unwrap_or("");
        let game_name = paths::name(&paths::parent(Path::new(game_root)));
        let mut state = self.draft.as_dict().cloned().unwrap_or_default();
        state.insert("apply_enabled", self.apply_game.is_some());
        state.insert("items", Value::List(items));
        state.insert("source_parts", self.source_parts(plan)?);
        state.insert("targets", Value::List(targets));
        state.insert("saved", Value::List(saved));
        state.insert("workspace", self.workspace.to_string_lossy().into_owned());
        state.insert(
            "catalog",
            crate::dict! {
                "item_count" => self.items.len(), "language" => self.catalog.at("language")?.clone(),
                "game_name" => game_name,
            },
        );
        Ok(Value::Dict(state))
    }

    /// Twenty rows from `offset` (a Python integer of any size).
    fn page(rows: Vec<Value>, offset: &Value) -> Result<Dict> {
        let start = match offset {
            Value::Int(value) if *value >= 0 => usize::try_from(*value).unwrap_or(usize::MAX),
            Value::BigInt(text) if !text.starts_with('-') => usize::MAX,
            _ => return Err(Error::profile("Search offset must be nonnegative")),
        };
        let first = start.min(rows.len());
        let end = start.saturating_add(20).min(rows.len());
        let next_offset = match start.checked_add(20) {
            Some(next) if next < rows.len() => Value::from(next),
            _ => Value::Null,
        };
        Ok(crate::dict! {
            "total" => rows.len(), "offset" => offset.clone(), "records" => rows[first..end].to_vec(),
            "next_offset" => next_offset,
        })
    }

    pub fn get(&mut self, route: &str, params: &HashMap<String, String>) -> Result<Value> {
        match route {
            "/api/state" => return self.state(),
            "/api/templates" => {
                return Ok(crate::templates::list_templates(Some(&crate::platform::preset_campaigns(&self.world)?)));
            }
            "/api/recommended" => {
                let mut preset = crate::templates::recommended_preset(crate::platform::recommended_campaign(&self.world)?)?;
                // An option this game cannot apply is not offered; the player is told why.
                let unavailable = crate::original_configuration::unavailable_options(&self.catalog, &self.world)?;
                let options = preset.get_mut("options").and_then(Value::as_dict_mut).unwrap();
                for option in unavailable.keys() {
                    options.insert(option, false);
                }
                preset.insert("unavailable", unavailable);
                return Ok(Value::Dict(preset));
            }
            _ => {}
        }
        let offset = py_int(params.get("offset").map(String::as_str).unwrap_or("0"))?;
        let query = crate::py::strip(params.get("q").map(String::as_str).unwrap_or("")).to_string();
        match route {
            "/api/items" => {
                if query.is_empty() {
                    return Ok(Value::Dict(crate::dict! {
                        "total" => 0, "offset" => 0, "items" => crate::list![], "next_offset" => Value::Null,
                    }));
                }
                search_items_from(&self.catalog, &query, None, &offset, 20)
            }
            "/api/sources" => {
                let item = crate::py::lower(params.get("item").map(String::as_str).unwrap_or(""));
                if !self.items.contains(&item) {
                    return Err(Error::profile("Unknown item"));
                }
                let world_sources = self.world.at("sources")?.as_list().cloned().unwrap_or_default();
                let mut rows: Vec<Value> =
                    self.sources.get(&item).into_iter().flatten().map(|position| world_sources[*position].clone()).collect();
                let game_root = self.world.at("game_root")?.as_str().unwrap_or("").to_string();
                if item == "blun12"
                    && self.index.resources.contains("bcs:blpool")
                    && crate::prepared::applied(&game_root, "quest_pool")?
                {
                    let registration = crate::scripted_sources::blpool_registration(&self.world)?;
                    rows.insert(
                        0,
                        Value::Dict(crate::dict! {
                            "id" => registration.at("id")?.clone(), "kind" => "scripted",
                            "concerns" => crate::list![], "registration" => registration,
                        }),
                    );
                }
                let mut page = Editor::page(rows, &offset)?;
                let records = page.get("records").and_then(Value::as_list).cloned().unwrap_or_default();
                let mut shown = Vec::with_capacity(records.len());
                for source in records {
                    let kind = field(&source, "kind")?.as_str().unwrap_or("").to_string();
                    if kind == "scripted" {
                        let mut row = source.as_dict().cloned().unwrap();
                        row.insert("quantity", 1);
                        row.insert("kind_label", "Quest reward");
                        row.insert("parts", Value::List(Vec::new()));
                        row.insert("label", "Blood pool reward (BLPOOL)");
                        row.insert(
                            "note",
                            "Moves the Mace of Disruption; the pool's other actions remain. \
                             Chriz Item Randomiser prepared the pool's script when it was installed.",
                        );
                        shown.push(Value::Dict(row));
                        continue;
                    }
                    let record = field(&source, "record")?;
                    if kind == "store" {
                        let _ = field(record, "quantity")?;
                    }
                    let quantity = Value::Int(1);
                    let owner = field(&source, "owner")?;
                    let owner_label = match owner.as_str().and_then(|owner| self.index.target(&self.world, owner)) {
                        Some(target) => self.label(target)?,
                        None => crate::json::py_str(owner),
                    };
                    let note = if kind == "container" {
                        "Container source; check configuration for current runtime support."
                    } else {
                        "This source type still needs runtime support."
                    };
                    let mut record_out = crate::dict! {
                        "id" => field(&source, "id")?.clone(), "kind" => kind.clone(),
                        "concerns" => field(&source, "concerns")?.clone(), "quantity" => quantity,
                    };
                    if kind == "store" && !record.get("infinite_supply").is_some_and(Value::truthy) {
                        record_out.insert("stock", field(record, "quantity")?.clone());
                    }
                    record_out.insert("kind_label", kind_label(&kind)?);
                    record_out.insert("parts", self.parts_value(source.get("resource")));
                    record_out.insert(
                        "label",
                        format!("{owner_label} \u{b7} item record {}", crate::json::py_str(field(record, "record_index")?)),
                    );
                    record_out.insert("note", note);
                    shown.push(Value::Dict(record_out));
                }
                page.insert("records", Value::List(shown));
                Ok(Value::Dict(page))
            }
            "/api/targets" => {
                let kind = params.get("kind").map(String::as_str).unwrap_or("all");
                let special_kind = crate::special_places::KIND;
                let kinds: &[&str] = match kind {
                    "all" => &["actor", "cre-template", "embedded-cre", "container", "store"],
                    "creature" => &["actor", "cre-template"],
                    "container" => &["container"],
                    "store" => &["store"],
                    _ if kind == special_kind => &[],
                    _ => return Err(Error::profile("Unknown recipient type")),
                };
                // Every special place is listed without words; the scan's
                // recipients are too many for that.
                if query.is_empty() && kind != special_kind {
                    return Ok(Value::Dict(Editor::page(Vec::new(), &Value::Int(0))?));
                }
                let folded = crate::py::casefold(&query);
                let terms = crate::py::split_whitespace(&folded);
                let mut rows = Vec::new();
                let mut notice = None;
                if kind == "all" || kind == special_kind {
                    match self.special_places() {
                        Ok(special) => rows.extend(
                            special
                                .iter()
                                .filter(|(text, _)| terms.iter().all(|term| text.contains(term)))
                                .map(|(_, record)| record.clone()),
                        ),
                        Err(error) if error.kind == ErrorKind::Profile && kind != special_kind => {
                            // The scan's recipients are still found; the search says why these are not.
                            notice = Some(error.message);
                        }
                        Err(error) => return Err(error),
                    }
                }
                for row in self.world.at("targets")?.as_list().into_iter().flatten() {
                    if !kinds.contains(&field(row, "kind")?.as_str().unwrap_or("")) {
                        continue;
                    }
                    let text = self.search_text(row)?;
                    if terms.iter().all(|term| text.contains(term)) {
                        rows.push(row.clone());
                    }
                }
                let mut page = Editor::page(rows, &offset)?;
                let records = page.get("records").and_then(Value::as_list).cloned().unwrap_or_default();
                let mut shown = Vec::with_capacity(records.len());
                for row in records {
                    if field(&row, "kind")?.as_str() == Some(special_kind) {
                        shown.push(row);
                    } else {
                        shown.push(self.target(&row)?);
                    }
                }
                page.insert("records", Value::List(shown));
                if let Some(notice) = notice {
                    page.insert("notice", notice);
                }
                Ok(Value::Dict(page))
            }
            _ => Err(Error::profile("Unknown editor request")),
        }
    }

    pub fn post(&mut self, route: &str, data: &Value) -> Result<Value> {
        match route {
            "/api/load" => {
                let path = self.path(field(data, "id")?)?;
                self.draft = self.checked(&read_json(&path)?)?;
            }
            "/api/new" => {
                let name = match data.get("name") {
                    Some(value) if value.truthy() => value.clone(),
                    _ => Value::from(DEFAULT_NAME),
                };
                let profile = new_profile_named(&self.catalog, &Editor::new_id(), &name)?;
                let plan = new_binding_plan(&profile, &self.catalog, &self.world, Some(&self.scans()))?;
                self.draft = Value::Dict(crate::dict! {"profile" => profile, "plan" => plan});
            }
            "/api/template" => {
                let template_id_val = field(data, "id")?;
                let scans = self.scans();
                let raw_rules = data.get("pool_rules").filter(|v| !v.is_null());
                let generated = if let Some(raw_rules) = raw_rules {
                    let validated_rules = crate::pool_rules::validate_pool_rules(raw_rules, None)?;
                    let template_id = template_id_val
                        .as_str()
                        .ok_or_else(|| Error::value(format!("Unknown original template: {}", crate::json::py_str(template_id_val))))?;
                    let game = crate::platform::preset_game(&self.world, template_id)?;
                    let names = if game == "eet" {
                        Some(crate::game_names::eet_names(&crate::paths::path_argument(self.world.at("game_root")?)?)?)
                    } else {
                        None
                    };
                    let resolved = crate::pool_rules::filter_resolved_template(
                        &crate::original_catalog::resolve_template(
                            &self.catalog,
                            &self.world,
                            template_id,
                            game,
                            data.get("items"),
                            data.get("targets"),
                            data.get("options"),
                            names.as_ref(),
                        )?,
                        &validated_rules,
                        &self.catalog,
                    )?;
                    let fitted = crate::original_configuration::fit_from(
                        &self.catalog,
                        &self.world,
                        template_id_val,
                        Some(&scans),
                        &|_, _, _| Ok(resolved.clone()),
                    )?;
                    let draft_pair = Value::Dict(crate::dict! {
                        "profile" => fitted.at("profile")?.clone(),
                        "plan" => fitted.at("plan")?.clone(),
                    });
                    crate::pool_rules::apply_pool_rules(
                        &draft_pair,
                        &validated_rules,
                        &self.catalog,
                        &self.world,
                        Some(&scans),
                        Some(&fitted),
                    )?
                } else {
                    crate::original_configuration::fit_original_configuration(
                        &self.catalog,
                        &self.world,
                        template_id_val,
                        data.get("items"),
                        data.get("targets"),
                        data.get("options"),
                        Some(&scans),
                    )?
                };
                let mut candidate = Value::Dict(crate::dict! {
                    "profile" => generated.at("profile")?.clone(),
                    "plan" => generated.at("plan")?.clone(),
                });
                let preserve_id = data.get("preserve_id").and_then(Value::as_str).filter(|id| is_profile_id(id));
                let profile_mut = candidate
                    .get_mut("profile")
                    .and_then(Value::as_dict_mut)
                    .ok_or_else(|| Error::key("profile"))?;
                profile_mut.insert("id", preserve_id.map_or_else(Editor::new_id, str::to_string));
                if let Some(preserve_name) = data
                    .get("preserve_name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    profile_mut.insert("name", preserve_name);
                }
                if let Some(pricing) = data.get("shop_pricing").and_then(Value::as_dict) {
                    let mut pricing = pricing.clone();
                    let kept: HashSet<String> = profile_mut
                        .get("items")
                        .and_then(Value::as_list)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect();
                    if let Some(base) = pricing.get_mut("base_prices").and_then(Value::as_dict_mut) {
                        base.retain(|k, _| kept.contains(k));
                    }
                    profile_mut.insert("shop_pricing", Value::Dict(pricing));
                }
                let checked = self.checked(&candidate)?;
                let previous = std::mem::replace(&mut self.draft, checked);
                let state = (|| -> Result<Value> {
                    let mut state = self.state()?.as_dict().cloned().unwrap();
                    state.insert("left_out", field(&generated, "left_out")?.clone());
                    state.insert("absent_mods", field(&generated, "absent_mods")?.clone());
                    state.insert("not_used", field(&generated, "not_used_notes")?.clone());
                    state.insert("not_used_rows", field(&generated, "not_used")?.clone());
                    Ok(Value::Dict(state))
                })();
                if state.is_err() {
                    self.draft = previous;
                }
                return state;
            }
            "/api/rules" => {
                let draft_input = Value::Dict(crate::dict! {
                    "profile" => field(data, "profile")?.clone(),
                    "plan" => field(data, "plan")?.clone(),
                });
                let checked = self.checked(&draft_input)?;
                let updated = crate::pool_rules::apply_pool_rules(
                    &checked,
                    field(data, "pool_rules")?,
                    &self.catalog,
                    &self.world,
                    Some(&self.scans()),
                    None,
                )?;
                self.draft = self.checked(&updated)?;
            }
            "/api/save" => {
                let mut draft = self.checked(data)?;
                if matches!(data.get("copy"), Some(Value::Bool(true))) {
                    draft.get_mut("profile").and_then(Value::as_dict_mut).unwrap().insert("id", Editor::new_id());
                }
                let identity = draft.at("profile")?.at("id")?.clone();
                write_json(&self.path(&identity)?, &draft, false)?;
                self.draft = draft;
            }
            "/api/validate" => {
                let draft = self.checked(data)?;
                return self.check(&draft, None);
            }
            "/api/prepare" | "/api/apply" => {
                if route == "/api/apply" && self.apply_game.is_none() {
                    return Err(Error::profile("Game activation is not enabled for this editor"));
                }
                let draft = self.checked(data)?;
                let scans = self.scans();
                let result = self.check(&draft, Some(&scans))?;
                if !result.get("runtime_supported").is_some_and(Value::truthy) {
                    return Err(Error::profile(result.get("message").and_then(Value::as_str).unwrap_or("").to_string()));
                }
                let store = ensure_output_outside_game(&self.workspace.join("prepared"), &self.catalog)?;
                if route == "/api/apply" {
                    let game = self.apply_game.clone().expect("checked");
                    crate::activation::require_closed(&game)?;
                    let written = crate::starts::write_starts(
                        draft.at("profile")?,
                        draft.at("plan")?,
                        &self.catalog,
                        &self.world,
                        &store,
                        Some(&scans),
                    )?;
                    let output = self.workspace.join("native");
                    // Older saves may use revisions another workspace applied.
                    crate::activation::adopt_revisions(&game, &output)?;
                    let starts: Vec<(String, String)> = written
                        .at("starts")?
                        .as_dict()
                        .into_iter()
                        .flat_map(|starts| starts.iter())
                        .map(|(start, revision)| (start.to_string(), crate::json::py_str(revision)))
                        .collect();
                    let main = written.at("main")?.as_str();
                    let exported = crate::native_export::export_native(
                        &store,
                        &self.catalog,
                        &self.world,
                        &output,
                        None,
                        Some(&starts),
                        main,
                        Some(&scans),
                    )?;
                    let identity = draft.at("profile")?.at("id")?.clone();
                    write_json(&self.path(&identity)?, &draft, false)?;
                    crate::activation::deploy_export(&game, &output)?;
                    self.draft = draft;
                    let remembered = write_json(
                        &store.join("last-applied.json"),
                        &Value::Dict(crate::dict! {"id" => identity}),
                        false,
                    );
                    if let Err(error) = remembered {
                        if error.kind == crate::error::ErrorKind::Os {
                            return Err(Error::profile(format!(
                                "Game settings were applied and saved, but the editor could not \
                                 remember the selection for reopening: {}",
                                error.message
                            )));
                        }
                        return Err(error);
                    }
                    let full = crate::json::py_str(written.at("full")?);
                    let notes: String = exported
                        .get("notes")
                        .map(crate::py::iter_value)
                        .transpose()?
                        .unwrap_or_default()
                        .iter()
                        .map(|note| format!(" {}.", crate::json::py_str(note)))
                        .collect();
                    return Ok(Value::Dict(crate::dict! {
                        "revision" => written.at("starts")?.at(&full)?.clone(),
                        "starts" => written.at("starts")?.clone(),
                        "game" => game.to_string_lossy().into_owned(),
                        "message" => format!(
                            "Saved and applied. {} Each new game randomizes afresh; existing saves keep their settings.{notes}",
                            crate::starts::describe_starts(&written)?
                        ),
                    }));
                }
                let prepared = crate::campaigns::write_campaign(
                    draft.at("profile")?,
                    &self.catalog,
                    &self.world,
                    draft.at("plan")?,
                    &store,
                    Some(&scans),
                )?;
                return Ok(Value::Dict(crate::dict! {
                    "revision" => prepared.at("revision")?.clone(), "store" => store.to_string_lossy().into_owned(),
                    "message" => "Test settings prepared. They can now be exported for the test game; \
                                  nothing was installed or activated.",
                }));
            }
            _ => return Err(Error::profile("Unknown editor request")),
        }
        self.state()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{PLAN_FIELDS, PLAN_OPTIONAL_FIELDS};

    fn plan(fields: &[&str]) -> Value {
        let mut plan = Dict::new();
        for field in fields {
            plan.insert(*field, Value::Null);
        }
        Value::Dict(plan)
    }

    fn with(extra: &[&str]) -> Value {
        plan(&PLAN_FIELDS.iter().chain(extra).copied().collect::<Vec<_>>())
    }

    #[test]
    fn drafts_may_hold_every_field_binding_accepts() {
        assert!(plan_fields_match(&with(&[])).unwrap());
        // A preset with More Spell Shield scrolls or cursed disguises adds their metadata.
        assert!(plan_fields_match(&with(&["spell_shield", "cursed_disguises"])).unwrap());
        for field in PLAN_OPTIONAL_FIELDS {
            assert!(plan_fields_match(&with(&[field])).unwrap(), "{field}");
        }
        assert!(plan_fields_match(&with(&PLAN_OPTIONAL_FIELDS)).unwrap());
        assert!(!plan_fields_match(&with(&["notes"])).unwrap());
        for field in PLAN_FIELDS {
            let fields: Vec<&str> = PLAN_FIELDS.iter().copied().filter(|name| *name != field).collect();
            assert!(!plan_fields_match(&plan(&fields)).unwrap(), "{field}");
        }
    }
}
