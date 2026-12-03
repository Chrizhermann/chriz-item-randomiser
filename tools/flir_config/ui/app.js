"use strict";

const $ = (id) => document.getElementById(id);
const ui = Object.fromEntries([
  "appShell", "gameContext", "tourButton", "savedSelect", "newButton", "presetButton", "profileName",
  "saveButton", "copyButton", "validateButton", "prepareButton", "prepareButtonLabel", "status", "statusSpinner",
  "statusText", "statusElapsed", "validation", "applySafetyNote", "applyDevelopmentNote",
  "quickSetupCard", "quickModeBadge", "quickPresetSelect", "quickItemsPool", "quickTargetsPool",
  "quickScrolls", "quickScrollMinLevel", "quickMoreSpellShield", "quickTotscTome", "quickFlailHeads",
  "quickKangaxx", "quickCursedDisguise", "quickUnrandomizedPercent", "quickLossPercent",
  "quickUnavailableDetails", "quickUnavailableText",
  "shopRulesCard", "shopPercent", "ruleEquipmentShop", "ruleEquipmentMax", "ruleWandsShop", "ruleWandsMax",
  "ruleScrollsShop", "ruleScrollsMax", "ruleScrollMinTwo",
  "poolSummaryCard", "summaryTotalCopies", "summaryTotalSlots", "summaryCatEquipment", "summaryCatWands",
  "summaryCatScrolls", "summarySpreadBadge", "frequentItemsDetails", "frequentItemsList",
  "itemsTab", "enemiesTab", "searchLabel", "librarySearch", "searchSummary", "libraryResults",
  "recipientFilterRow", "moreResults", "selectionPanel", "dirtyMark", "selectedItemsSection",
  "selectedTargetsSection", "itemCount", "targetCount", "selectedItems", "selectedTargets",
  "selectionFilter", "partFilter", "tierFilter", "workspacePath",
  "tourBackdrop", "tourHighlight", "tourCard", "tourStepCount", "tourTitle", "tourBody",
  "tourSkip", "tourBack", "tourNext",
  "newDialog", "newForm", "newName", "cancelNew",
  "presetDialog", "presetForm", "presetSelect", "presetItems", "presetTargets", "presetScrolls",
  "presetKangaxx", "presetFlailHeads", "presetTotscTome", "presetMoreSpellShield",
  "presetCursedDisguise", "presetLossMode", "presetLossPercent", "presetUnrandomizedPercent",
  "presetNote", "presetError", "presetFields", "presetProgress", "presetElapsed", "createPreset",
  "cancelPreset", "tierDialog", "tierForm", "tierTitle", "tierPrompt", "tierSelect", "cancelTier"
].map((id) => [id, $(id)]));

const TOUR_STORAGE_KEY = "cir_tutorial_seen_v1";

// The parts of the game, in game order: the names the editor shows and the full titles.
const PART_NAMES = { bg1: "BG1", sod: "SoD", soa: "BG2", wk: "Watcher's Keep", tob: "ToB" };
const PART_TITLES = {
  bg1: "Baldur's Gate", sod: "Siege of Dragonspear", soa: "Shadows of Amn",
  wk: "Watcher's Keep", tob: "Throne of Bhaal"
};
const TABLE_PARTS = { bg1: "bg1", sod: "sod", bg2: "soa" };
const TABLE_ORDER = ["bg1", "sod", "bg2"];
const TABLE_TITLES = { bg1: "Baldur's Gate", sod: "Siege of Dragonspear", bg2: "Baldur's Gate II" };
const TIER_NAMES = {
  bg1: [["24", "Tier 1", "weakest"], ["25", "Tier 2"], ["26", "Tier 3"], ["27", "Tier 4"], ["28", "Tier 5"],
    ["29", "Tier 6"], ["30", "Tier 7"], ["31", "Tier 8", "strongest"],
    ["sa", "Spell scrolls · Tier 1"], ["sb", "Spell scrolls · Tier 2"], ["sc", "Spell scrolls · Tier 3"],
    ["sd", "Spell scrolls · Tier 4"], ["se", "Spell scrolls · Tier 5"], ["ma", "Wizard items"]],
  bg2: [["1", "Tier 1", "weakest"], ["2", "Tier 2"], ["3", "Tier 3"], ["4", "Tier 4"], ["5", "Tier 5"],
    ["6", "Tier 6"], ["7", "Tier 7"], ["10", "Tier 8"], ["11", "Tier 9"], ["13", "Tier 10", "strongest"],
    ["12", "Forging components"],
    ["s4", "Spell scrolls · Tier 1"], ["s5", "Spell scrolls · Tier 2"], ["s6", "Spell scrolls · Tier 3"],
    ["s7", "Spell scrolls · Tier 4"], ["s8", "Spell scrolls · Tier 5"], ["s9", "Spell scrolls · Tier 6"],
    ["fa", "Flail of Ages heads"], ["ka", "Kangaxx items"]]
};
const ITEM_TYPES = ["Miscellaneous", "Amulet", "Armor", "Belt", "Boots", "Arrows", "Bracers or gauntlets",
  "Headgear", "Key", "Potion", "Ring", "Scroll", "Shield", "Food", "Bullets", "Bow", "Dagger", "Mace", "Sling",
  "Small sword", "Large sword", "Hammer", "Morning star", "Flail", "Darts", "Axe", "Quarterstaff", "Crossbow",
  "Hand-to-hand weapon", "Spear", "Halberd", "Bolts", "Cloak or robe", "Gold", "Gem", "Wand"];

const ICON_PATHS = {
  equipment: { paths: [["M10 2.8 15.5 5v4.3c0 3.6-2.3 6.3-5.5 7.7-3.2-1.4-5.5-4.1-5.5-7.7V5L10 2.8Z", 1.6]], cls: "cat-equipment" },
  wands: { paths: [["m4 16 8.5-8.5M14.5 2.5v3M13 4h3M16.5 8.5v2M15.5 9.5h2", 1.6]], cls: "cat-wands" },
  scrolls: { paths: [["M5.5 4.5h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2Z", 1.5], ["M6.8 8.2h6.4M6.8 11.2h6.4M6.8 14h4.2", 1.5]], cls: "cat-scrolls" },
  store: { paths: [["M3 7.5 4.3 3.5h11.4L17 7.5", 1.6], ["M3 7.5a2.3 2.3 0 0 0 4.6 0 2.3 2.3 0 0 0 4.8 0 2.3 2.3 0 0 0 4.6 0M4.5 9.8V16.5h11V9.8", 1.6]], cls: "" },
  creature: { paths: [["M5.2 9.5a4.8 4.8 0 0 1 9.6 0v3.2c0 2.2-2.1 4.1-4.8 4.1s-4.8-1.9-4.8-4.1V9.5Z", 1.6], ["M5.2 8.2 3.5 5l2.8 1.5M14.8 8.2 16.5 5l-2.8 1.5", 1.6]], cls: "" },
  container: { paths: [["M3.5 7.5h13v8.5h-13V7.5ZM4.5 4.5h11l1 3h-13l1-3ZM10 7.5v3.2", 1.6]], cls: "" },
  special: { paths: [["m10 2.8 2 4.6 4.8.5-3.6 3.3 1 4.8-4.2-2.5L5.8 16l1-4.8L3.2 7.9 8 7.4l2-4.6Z", 1.6]], cls: "" }
};

let profile = null;
let plan = null;
let selectedItems = new Map();
let selectedTargets = new Map();
let targetInputDrafts = new Map();
let basePriceDrafts = new Map();
let itemCopyDrafts = new Map();
let shopPercentDraft = "120";
let sourcePages = new Map();
let sourceChoiceTouched = new Set();
let expandedItems = new Set();
let activeTab = "items";
let dirty = false;
let busy = false;
let applyEnabled = false;
let generation = 0;
let searchTimer = null;
let rulesTimer = null;
let quickPercentTimer = null;
let recommendedPreset = null;
let presetTemplates = null;
let pendingItemTiers = new Map();
let sourceParts = new Map();
let filterTimer = null;
let tourIndex = -1;

const searches = {
  items: { query: "", records: [], total: 0, next: null, sequence: 0, loading: false, searched: false },
  enemies: { query: "", records: [], total: 0, next: null, sequence: 0, loading: false, searched: false }
};

function defaultPoolRules() {
  return {
    categories: {
      equipment: { shop_mode: "1", max_copies: null },
      wands: { shop_mode: "1", max_copies: null },
      scrolls: { shop_mode: "1", max_copies: null, min_two_from_shops: true }
    },
    scroll_min_level: 1,
    item_copies: {}
  };
}

function currentPoolRules() {
  const saved = plan?.pool_rules;
  const base = defaultPoolRules();
  if (!saved || typeof saved !== "object") return base;
  for (const cat of ["equipment", "wands", "scrolls"]) {
    const row = saved.categories?.[cat];
    if (row && typeof row === "object") {
      if (typeof row.shop_mode === "string") base.categories[cat].shop_mode = row.shop_mode;
      base.categories[cat].max_copies = Number.isInteger(row.max_copies) ? row.max_copies : null;
      if (cat === "scrolls" && typeof row.min_two_from_shops === "boolean") {
        base.categories.scrolls.min_two_from_shops = row.min_two_from_shops;
      }
    }
  }
  if (Number.isInteger(saved.scroll_min_level)) base.scroll_min_level = saved.scroll_min_level;
  if (saved.item_copies && typeof saved.item_copies === "object") {
    base.item_copies = { ...saved.item_copies };
  }
  return base;
}

function itemCategory(category) {
  if (category === 11) return "scrolls";
  if (category === 35) return "wands";
  return "equipment";
}

function svgIcon(kind) {
  const spec = ICON_PATHS[kind] || ICON_PATHS.equipment;
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 20 20");
  svg.setAttribute("fill", "none");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", `ui-icon${spec.cls ? ` ${spec.cls}` : ""}`);
  for (const [d, width] of spec.paths) {
    const p = document.createElementNS(ns, "path");
    p.setAttribute("d", d);
    p.setAttribute("stroke", "currentColor");
    p.setAttribute("stroke-width", String(width));
    p.setAttribute("stroke-linecap", "round");
    p.setAttribute("stroke-linejoin", "round");
    svg.append(p);
  }
  return svg;
}

function targetIconKind(kind) {
  if (kind === "store") return "store";
  if (kind === "special") return "special";
  if (kind === "actor" || kind === "cre-template" || kind === "embedded-cre") return "creature";
  return "container";
}

function node(tag, className, content) {
  const result = document.createElement(tag);
  if (className) result.className = className;
  if (content !== undefined) result.textContent = String(content);
  return result;
}

function setStatus(message, error = false) {
  ui.statusText.textContent = message;
  ui.status.classList.toggle("error", error);
}

function seconds(started) {
  return Math.floor((Date.now() - started) / 1000);
}

function canPrepare() {
  return !busy && Boolean(profile?.items?.length && plan?.targets?.length);
}

function refreshPrepareButton() {
  ui.prepareButton.disabled = !canPrepare();
}

let statusTimer = null;
let actionStarted = 0;
function setBusy(value) {
  busy = value;
  ui.appShell.inert = value;
  ui.appShell.setAttribute("aria-busy", String(value));
  ui.status.classList.toggle("working", value);
  ui.statusSpinner.hidden = !value;
  clearInterval(statusTimer);
  statusTimer = null;
  ui.statusElapsed.textContent = "";
  refreshPrepareButton();
  if (!value) return;
  actionStarted = Date.now();
  statusTimer = setInterval(() => { ui.statusElapsed.textContent = `${seconds(actionStarted)} s`; }, 1000);
}

function took() {
  const elapsed = seconds(actionStarted);
  return elapsed >= 2 ? ` (${elapsed} s)` : "";
}

function sentence(text) {
  return /[.!?]$/.test(text) ? text : text + ".";
}

function counts(result) {
  const units = result.reward_units, slots = result.target_capacity;
  if (result.valid !== true || !Number.isInteger(units) || !Number.isInteger(slots)) return "";
  const balance = units > slots ? " Some recipients receive more than one item."
    : units < slots ? " Some recipient slots stay empty." : "";
  return ` ${units.toLocaleString()} item copies for ${slots.toLocaleString()} recipient slots.${balance}`;
}

function changed() {
  dirty = true;
  ui.dirtyMark.hidden = false;
  ui.validation.hidden = true;
  refreshPrepareButton();
  setStatus("Unsaved changes. Save this draft or apply it directly.");
}

function askDiscard() {
  return !dirty || window.confirm("Discard unsaved changes to this configuration?");
}

function recordError(error) {
  setStatus(error instanceof Error ? error.message : String(error), true);
}

async function request(path, options = {}) {
  let response;
  try {
    response = await fetch(path, { cache: "no-store", ...options });
  } catch (error) {
    throw new Error("Cannot reach the local editor. Check that it is still running.");
  }
  let body;
  try {
    body = await response.json();
  } catch (error) {
    throw new Error(`The local editor returned an unreadable response (${response.status}).`);
  }
  if (!response.ok || !body || body.ok !== true) {
    throw new Error(body && typeof body.error === "string" ? body.error : `Request failed (${response.status}).`);
  }
  return body.result;
}

function post(path, value) {
  return request(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(value) });
}

function acceptState(state, message, preserveSourceChoices = false) {
  if (!state || !state.profile || !state.plan) throw new Error("The local editor returned an incomplete configuration.");
  generation += 1;
  profile = state.profile;
  plan = state.plan;
  selectedItems = new Map((state.items || []).map((row) => [row.resref, row]));
  selectedTargets = new Map((state.targets || []).map((row) => [row.id, row]));
  targetInputDrafts = new Map();
  basePriceDrafts = new Map();
  itemCopyDrafts = new Map();
  shopPercentDraft = String(profile.shop_pricing?.percent ?? 120);
  sourcePages = new Map();
  sourceParts = new Map(Object.entries(state.source_parts || {}));
  if (!preserveSourceChoices) sourceChoiceTouched = new Set();
  const keptExpanded = preserveSourceChoices
    ? [...expandedItems].filter((id) => state.profile.items.includes(id))
    : [];
  expandedItems = new Set(keptExpanded);
  pendingItemTiers = new Map();
  dirty = false;
  applyEnabled = state.apply_enabled === true;
  ui.prepareButtonLabel.textContent = applyEnabled ? "Apply for next game" : "Prepare test settings";
  ui.applySafetyNote.hidden = !applyEnabled;
  ui.applyDevelopmentNote.hidden = !applyEnabled;
  ui.dirtyMark.hidden = true;
  ui.validation.hidden = true;
  ui.profileName.value = profile.name;
  ui.shopPercent.value = shopPercentDraft;
  ui.workspacePath.textContent = state.workspace ? `Draft workspace: ${state.workspace}` : "";
  const catalogue = state.catalog || {};
  const count = Number.isInteger(catalogue.item_count) ? `${catalogue.item_count.toLocaleString()} scanned items` : "Scanned items";
  ui.gameContext.textContent = [catalogue.game_name, catalogue.language, count].filter(Boolean).join(" · ");
  renderSaved(state.saved || []);
  syncQuickSetupUI();
  renderPoolSummary();
  renderSelected();
  renderResults();
  refreshPrepareButton();
  for (const id of expandedItems) {
    if (!sourcePages.has(id)) fetchSources(id);
  }
  setStatus(message);
}

function renderSaved(saved) {
  ui.savedSelect.replaceChildren();
  ui.savedSelect.add(new Option("Saved configurations…", ""));
  for (const row of saved) ui.savedSelect.add(new Option(row.name, row.id));
  ui.savedSelect.value = saved.some((row) => row.id === profile.id) ? profile.id : "";
}

function restoreSavedSelection() {
  ui.savedSelect.value = [...ui.savedSelect.options].some((option) => option.value === profile?.id)
    ? profile.id : "";
}

function sourceEntry(item) {
  return plan.sources.find((row) => row.item === item);
}

function getItem(item) {
  return selectedItems.get(item) || { resref: item, name: item };
}

function getTarget(id) {
  return selectedTargets.get(id) || { id, label: id };
}

function shopPricing() {
  if (!profile.shop_pricing) profile.shop_pricing = { percent: 120, base_prices: {} };
  return profile.shop_pricing;
}

function tierRules() {
  return plan?.randomization || null;
}

function registrationMap() {
  return new Map((plan?.registrations || []).map((row) => [row.id, row]));
}

function itemCopyCounts(item, regs = registrationMap(), rules = currentPoolRules()) {
  const entry = sourceEntry(item);
  if (!entry) return { raw: 0, effective: 0, capped: false, override: null };
  let raw = 0;
  if (entry.policy === "add") {
    raw = Number.isInteger(entry.copies) ? entry.copies : 0;
  } else {
    const sq = plan.source_quantities || {};
    for (const sid of entry.source_ids || []) raw += Number.isInteger(sq[sid]) ? sq[sid] : 1;
    for (const rid of entry.registration_ids || []) raw += regs.get(rid)?.copies ?? 1;
  }
  const cap = plan.randomization?.item_caps?.[item];
  const effective = Number.isInteger(cap) ? Math.min(raw, cap) : raw;
  const override = Number.isInteger(rules.item_copies?.[item]) ? rules.item_copies[item] : null;
  return { raw, effective, capped: Number.isInteger(cap) && cap < raw, override };
}

function renderPoolSummary() {
  if (!profile || !plan) return;
  const regs = registrationMap();
  const rules = currentPoolRules();
  const catStats = {
    equipment: { label: "Equipment", items: 0, copies: 0 },
    wands: { label: "Wands", items: 0, copies: 0 },
    scrolls: { label: "Scrolls", items: 0, copies: 0 }
  };
  let totalCopies = 0;
  const itemCounts = [];
  for (const item of profile.items) {
    const data = getItem(item);
    const cat = itemCategory(data.category);
    const info = itemCopyCounts(item, regs, rules);
    totalCopies += info.effective;
    catStats[cat].items += 1;
    catStats[cat].copies += info.effective;
    itemCounts.push({ item, name: data.name || item, cat, copies: info.effective, info });
  }
  const totalSlots = (plan.targets || []).reduce((sum, row) => sum + (Number.isInteger(row.capacity) ? row.capacity : 0), 0);
  ui.summaryTotalCopies.textContent = totalCopies.toLocaleString();
  ui.summaryTotalSlots.textContent = totalSlots.toLocaleString();

  for (const [cat, el] of [
    ["equipment", ui.summaryCatEquipment],
    ["wands", ui.summaryCatWands],
    ["scrolls", ui.summaryCatScrolls]
  ]) {
    const st = catStats[cat];
    el.replaceChildren(svgIcon(cat), node("span", "", `${st.label}: ${st.items.toLocaleString()} (${st.copies.toLocaleString()} copies)`));
  }

  ui.summarySpreadBadge.hidden = !(plan.randomization?.spread_duplicates === true || profile.items.length > 0);
  const topFrequent = itemCounts
    .filter((row) => row.copies > 1)
    .sort((a, b) => b.copies - a.copies || a.name.localeCompare(b.name))
    .slice(0, 14);
  ui.frequentItemsList.replaceChildren();
  if (!topFrequent.length) {
    ui.frequentItemsList.append(node("span", "small-note", "All randomized items appear at most once in this run."));
  } else {
    for (const row of topFrequent) {
      const chip = node("button", "freq-chip");
      chip.type = "button";
      chip.title = `Inspect ${row.name} (${row.item})`;
      chip.append(svgIcon(row.cat), node("span", "", `${row.name} ×${row.copies}`));
      chip.addEventListener("click", () => focusSelectedItem(row.item));
      ui.frequentItemsList.append(chip);
    }
  }
}

function focusSelectedItem(item) {
  ui.selectionFilter.value = item;
  ui.partFilter.value = "";
  ui.tierFilter.value = "";
  expandedItems.add(item);
  openSection(ui.selectedItems);
  renderSelected();
  const details = ui.selectedItems.querySelector(`[data-item-resref="${CSS.escape(item)}"]`);
  if (details) {
    details.open = true;
    if (!sourcePages.has(item)) fetchSources(item);
    details.scrollIntoView({ behavior: "smooth", block: "nearest" });
  }
}

function syncQuickSetupUI() {
  if (!profile || !plan) return;
  const templates = presetTemplates || [];
  ui.quickPresetSelect.replaceChildren();
  if (!templates.length) {
    ui.quickPresetSelect.add(new Option("No game preset needed (custom)", ""));
    ui.quickPresetSelect.disabled = true;
  } else {
    ui.quickPresetSelect.disabled = false;
    if (!plan.original_template_id) ui.quickPresetSelect.add(new Option("Choose a preset to load…", ""));
    for (const row of templates) ui.quickPresetSelect.add(new Option(row.name, row.id));
  }

  const isPreset = Boolean(plan.original_template_id);
  const fallbackPreset = recommendedPreset || templates[0];
  ui.quickModeBadge.textContent = isPreset ? "Preset active" : "Custom draft";
  ui.quickModeBadge.classList.toggle("preset-active", isPreset);
  ui.quickPresetSelect.value = isPreset ? plan.original_template_id : (fallbackPreset?.id || "");
  if (!isPreset && templates.length) ui.quickPresetSelect.value = "";

  const choices = plan.original_choices || {};
  ui.quickItemsPool.value = choices.items === "standard" ? "standard" : "extended";
  ui.quickTargetsPool.value = choices.targets === "standard" ? "standard" : "extended";

  const opts = plan.original_options || recommendedPreset?.options || {};
  const unavailable = recommendedPreset?.unavailable || {};
  const optionBindings = [
    ["scrolls", ui.quickScrolls],
    ["more_spell_shield", ui.quickMoreSpellShield],
    ["totsc_tome", ui.quickTotscTome],
    ["flail_heads", ui.quickFlailHeads],
    ["kangaxx", ui.quickKangaxx],
    ["cursed_disguise", ui.quickCursedDisguise]
  ];
  for (const [key, box] of optionBindings) {
    const blocked = key in unavailable;
    box.disabled = blocked || !templates.length;
    box.checked = blocked ? false : Boolean(opts[key]);
    if (box.parentElement) box.parentElement.style.display = blocked ? "none" : "";
  }
  const unavailableReasons = Object.values(unavailable).map((r) => sentence(r)).join(" ");
  ui.quickUnavailableText.textContent = unavailableReasons;
  ui.quickUnavailableDetails.hidden = !unavailableReasons;

  ui.quickUnrandomizedPercent.value = String(opts.unrandomized_percent ?? 0);
  ui.quickLossPercent.value = opts.loss_mode === "some" ? String(opts.loss_percent ?? 0) : "0";
  ui.quickUnrandomizedPercent.disabled = !templates.length;
  ui.quickLossPercent.disabled = !templates.length;

  const rules = currentPoolRules();
  ui.quickScrollMinLevel.value = String(rules.scroll_min_level);
  ui.quickScrollMinLevel.disabled = isPreset ? !ui.quickScrolls.checked : false;

  ui.ruleEquipmentShop.value = rules.categories.equipment.shop_mode;
  ui.ruleEquipmentMax.value = rules.categories.equipment.max_copies === null ? "" : String(rules.categories.equipment.max_copies);
  ui.ruleWandsShop.value = rules.categories.wands.shop_mode;
  ui.ruleWandsMax.value = rules.categories.wands.max_copies === null ? "" : String(rules.categories.wands.max_copies);
  ui.ruleScrollsShop.value = rules.categories.scrolls.shop_mode;
  ui.ruleScrollsMax.value = rules.categories.scrolls.max_copies === null ? "" : String(rules.categories.scrolls.max_copies);
  ui.ruleScrollMinTwo.checked = Boolean(rules.categories.scrolls.min_two_from_shops);
  ui.ruleScrollMinTwo.disabled = rules.categories.scrolls.shop_mode !== "1";
}

function readPoolRulesFromControls() {
  const base = currentPoolRules();
  const parseMax = (input, label) => {
    const raw = input.value.trim();
    if (!raw) return null;
    if (!wholeNumber(raw, 1, 99)) throw new Error(`${label} max copies must be a whole number from 1 to 99 (or blank for no limit).`);
    return Number(raw);
  };
  base.categories.equipment.shop_mode = ui.ruleEquipmentShop.value;
  base.categories.equipment.max_copies = parseMax(ui.ruleEquipmentMax, "Equipment");
  base.categories.wands.shop_mode = ui.ruleWandsShop.value;
  base.categories.wands.max_copies = parseMax(ui.ruleWandsMax, "Wands");
  base.categories.scrolls.shop_mode = ui.ruleScrollsShop.value;
  base.categories.scrolls.max_copies = parseMax(ui.ruleScrollsMax, "Spell scrolls");
  base.categories.scrolls.min_two_from_shops = ui.ruleScrollMinTwo.checked;
  base.scroll_min_level = Number(ui.quickScrollMinLevel.value || "1");
  return base;
}

function syncProfileInputsToModel() {
  if (!profile) return;
  if (ui.profileName.value.trim()) profile.name = ui.profileName.value.trim();
  if (ui.shopPercent.validity.valid && wholeNumber(ui.shopPercent.value, 0, 4294967295)) {
    shopPricing().percent = Number(ui.shopPercent.value);
  }
}

async function applyPoolRulesToServer(nextRules, message = "Pool and shop rules applied.") {
  if (!profile || !plan || busy) return;
  if (!profile.items.length || !plan.targets.length) {
    plan.pool_rules = nextRules;
    syncQuickSetupUI();
    renderPoolSummary();
    changed();
    return;
  }
  syncProfileInputsToModel();
  await perform(async () => {
    const state = await post("/api/rules", { profile, plan, pool_rules: nextRules });
    acceptState(state, `${message}${took()}`, true);
  }, "Updating shop stock and copy rules…");
}

function readQuickOptions() {
  const unrand = Number(ui.quickUnrandomizedPercent.value || "0");
  const loss = Number(ui.quickLossPercent.value || "0");
  if (!wholeNumber(String(ui.quickUnrandomizedPercent.value || "0"), 0, 100)
      || !wholeNumber(String(ui.quickLossPercent.value || "0"), 0, 100)) {
    throw new Error("Percentages must be whole numbers from 0 to 100.");
  }
  const unavailable = recommendedPreset?.unavailable || {};
  const opt = (key, box) => (key in unavailable ? false : Boolean(box.checked));
  return {
    scrolls: opt("scrolls", ui.quickScrolls),
    kangaxx: opt("kangaxx", ui.quickKangaxx),
    flail_heads: opt("flail_heads", ui.quickFlailHeads),
    totsc_tome: opt("totsc_tome", ui.quickTotscTome),
    more_spell_shield: opt("more_spell_shield", ui.quickMoreSpellShield),
    cursed_disguise: opt("cursed_disguise", ui.quickCursedDisguise),
    loss_mode: loss > 0 ? "some" : "none",
    loss_percent: loss,
    unrandomized_percent: unrand
  };
}

async function rebuildQuickPreset() {
  const id = ui.quickPresetSelect.value || recommendedPreset?.id || presetTemplates?.[0]?.id;
  if (!id || busy) return;
  if (!plan?.original_template_id && (profile?.items?.length || plan?.targets?.length) && !askDiscard()) {
    syncQuickSetupUI();
    return;
  }
  let options;
  try {
    options = readQuickOptions();
  } catch (error) {
    recordError(error);
    syncQuickSetupUI();
    return;
  }
  syncProfileInputsToModel();
  await perform(async () => {
    const state = await post("/api/template", {
      id,
      items: ui.quickItemsPool.value,
      targets: ui.quickTargetsPool.value,
      options,
      pool_rules: currentPoolRules(),
      preserve_id: profile?.id,
      preserve_name: ui.profileName.value.trim() || profile?.name,
      shop_pricing: profile?.shop_pricing
    });
    const leftOut = (state.left_out || []).map((r) => " " + r + ".").join("");
    const absentMods = (state.absent_mods || []).map((r) => " " + r + ".").join("");
    acceptState(state, `Preset settings updated${took()}.` + (leftOut ? " Kept in place:" + leftOut : "") + absentMods);
  }, "Applying preset and pool rules…");
}

function namedTiers() {
  const rules = tierRules();
  if (!rules) return [];
  const names = new Set([
    ...Object.values(rules.sources || {}).map((row) => row.tier),
    ...Object.values(rules.targets || {}).flat()
  ]);
  return [...names].filter((value) => typeof value === "string" && value).sort(compareTiers);
}

function itemType(category) {
  return Number.isInteger(category) ? ITEM_TYPES[category] || `Category ${category}` : "";
}

function tierCode(tier) {
  return tier.slice(tier.indexOf(":") + 1);
}

function tierTable(tier) {
  const colon = tier.indexOf(":");
  return colon > 0 ? tier.slice(0, colon) : "";
}

function tierIndex(tier) {
  return (TIER_NAMES[tierTable(tier)] || []).findIndex(([code]) => code === tierCode(tier));
}

function tierLabel(tier, noted = false) {
  const named = (TIER_NAMES[tierTable(tier)] || [])[tierIndex(tier)];
  if (!named) return `Tier ${tierCode(tier)}`;
  return noted && named[2] ? `${named[1]} · ${named[2]}` : named[1];
}

function tierName(tier) {
  const table = PART_NAMES[TABLE_PARTS[tierTable(tier)]];
  return `${table ? `${table} · ` : ""}${tierLabel(tier)}`;
}

function compareTiers(a, b) {
  const rank = (tier) => {
    const index = TABLE_ORDER.indexOf(tierTable(tier));
    return index < 0 ? TABLE_ORDER.length : index;
  };
  const named = (tier) => {
    const index = tierIndex(tier);
    return index < 0 ? Infinity : index;
  };
  return rank(a) - rank(b) || named(a) - named(b) || a.localeCompare(b, undefined, { numeric: true });
}

function tierOptions(tiers) {
  const groups = [];
  for (const tier of tiers) {
    const title = TABLE_TITLES[tierTable(tier)] || "Other tiers";
    if (groups.at(-1)?.label !== title) {
      const group = document.createElement("optgroup");
      group.label = title;
      groups.push(group);
    }
    groups.at(-1).append(new Option(tierLabel(tier, true), tier));
  }
  return groups;
}

function partNames(parts) {
  return (parts || []).map((part) => PART_NAMES[part] || part).join(", ");
}

function recipientName(text, record) {
  const name = node("div", "record-name");
  name.append(svgIcon(targetIconKind(record.kind)), " ", text);
  if (record.kind === "special") name.append(" ", node("span", "special-badge", record.kind_label || "Special place"));
  if (record.hint) name.append(" ", node("span", "hint-badge", record.hint.label));
  return name;
}

function hintNote(record) {
  return record.hint ? node("div", "record-detail hint-note", record.hint.note) : null;
}

function recipientKind(record) {
  return record.kind === "special" ? "" : record.kind_label || record.kind || "";
}

function targetChosen(row) {
  return plan.targets.some((target) => target.id === row.id
    || (row.place && getTarget(target.id).place === row.place));
}

function chipsOf(pairs) {
  const chips = new Map();
  for (const [parts, slotTier] of pairs) {
    const tier = typeof slotTier === "string" ? slotTier : "";
    const known = parts && parts.length ? parts : [TABLE_PARTS[tierTable(tier)] || ""];
    for (const part of known) {
      const key = `${part}\u0000${tier}`;
      const chip = chips.get(key) || { part, tier, count: 0 };
      chip.count += 1;
      chips.set(key, chip);
    }
  }
  const order = Object.keys(PART_NAMES);
  const rank = (part) => (order.includes(part) ? order.indexOf(part) : order.length);
  return [...chips.values()].filter((chip) => chip.part || chip.tier)
    .sort((a, b) => rank(a.part) - rank(b.part) || compareTiers(a.tier, b.tier));
}

function itemChips(item) {
  const entry = sourceEntry(item);
  const ids = [...(entry?.source_ids || []), ...(entry?.registration_ids || [])];
  const rules = tierRules();
  return chipsOf(ids.map((id) => [sourceParts.get(id), rules?.sources?.[id]?.tier]));
}

function slotPairs(target) {
  const parts = getTarget(target.id).parts;
  const slots = tierRules()?.targets?.[target.id];
  const tiers = Array.isArray(slots) && slots.length ? slots
    : Array(Number.isInteger(target.capacity) && target.capacity > 0 ? target.capacity : 1).fill("");
  return tiers.map((tier) => [parts, tier]);
}

function chipLabel(chip, counted) {
  const part = chip.part ? PART_NAMES[chip.part] || chip.part : "Place unknown";
  return `${part}${chip.tier ? ` · ${tierLabel(chip.tier)}` : ""}${counted && chip.count > 1 ? ` ×${chip.count}` : ""}`;
}

function chipList(chips, counted) {
  const list = node("span", "chips");
  const shown = chips.length > 6 ? chips.slice(0, 5) : chips;
  for (const chip of shown) {
    const element = node("span", `chip${chip.part ? ` part-${chip.part}` : ""}`, chipLabel(chip, counted));
    element.title = [PART_TITLES[chip.part], chip.tier ? tierName(chip.tier) : ""].filter(Boolean).join(", ");
    list.append(element);
  }
  if (shown.length < chips.length) list.append(node("span", "chip", `+${chips.length - shown.length} more`));
  return list;
}

function chipText(chips) {
  return chips.map((chip) => [chip.part, PART_NAMES[chip.part], PART_TITLES[chip.part], chip.tier,
    chip.tier ? tierLabel(chip.tier) : ""].filter(Boolean).join(" ")).join(" ");
}

function openSection(list) {
  list.closest("details").open = true;
}

function filterSelection() {
  if (listFilter()) for (const list of [ui.selectedItems, ui.selectedTargets]) openSection(list);
  renderSelected();
}

function listFilter() {
  const terms = ui.selectionFilter.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const part = ui.partFilter.value;
  const tier = ui.tierFilter.value;
  return terms.length || part || tier ? { terms, part, tier } : null;
}

function chipMatches(filter, chip) {
  return (!filter.part || chip.part === filter.part) && (!filter.tier || chip.tier === filter.tier);
}

function textMatches(filter, text) {
  const haystack = text.toLowerCase();
  return filter.terms.every((term) => haystack.includes(term));
}

function updateFilterOptions(chips) {
  const order = Object.keys(PART_NAMES);
  const parts = new Set(chips.map((chip) => chip.part).filter(Boolean));
  const tiers = new Set(chips.map((chip) => chip.tier).filter(Boolean));
  if (ui.partFilter.value) parts.add(ui.partFilter.value);
  if (ui.tierFilter.value) tiers.add(ui.tierFilter.value);
  const partList = [...parts].sort((a, b) => order.indexOf(a) - order.indexOf(b));
  const tierList = [...tiers].sort(compareTiers);
  const signature = JSON.stringify([partList, tierList]);
  if (ui.partFilter.dataset.signature === signature) return;
  ui.partFilter.dataset.signature = signature;
  const [part, tier] = [ui.partFilter.value, ui.tierFilter.value];
  ui.partFilter.replaceChildren(new Option("All parts", ""), ...partList.map((name) => new Option(PART_NAMES[name] || name, name)));
  ui.tierFilter.replaceChildren(new Option("All tiers", ""), ...tierOptions(tierList));
  ui.partFilter.value = part;
  ui.tierFilter.value = tier;
}

function chooseTier(prompt, suggested = "") {
  const tiers = namedTiers();
  if (!tiers.length) {
    setStatus("This preset has no existing tier to choose. Check its original pool settings.", true);
    return Promise.resolve(null);
  }
  ui.tierPrompt.textContent = prompt;
  ui.tierSelect.replaceChildren(new Option("Choose a tier", ""), ...tierOptions(tiers));
  ui.tierSelect.value = tiers.includes(suggested) ? suggested : "";
  ui.tierDialog.returnValue = "";
  return new Promise((resolve) => {
    ui.tierDialog.addEventListener("close", () => {
      resolve(tiers.includes(ui.tierDialog.returnValue) ? ui.tierDialog.returnValue : null);
    }, { once: true });
    ui.tierDialog.showModal();
    ui.tierSelect.focus();
  });
}

function pruneTargetExclusions(id, maximum = 0) {
  const rules = tierRules();
  if (!rules) return;
  for (const entry of Object.values(rules.sources || {})) {
    entry.exclude_targets = (entry.exclude_targets || []).filter((choice) =>
      choice.id !== id || (maximum > 0 && choice.ordinal <= maximum));
  }
}

function pruneSourceRules(ids) {
  const rules = tierRules();
  for (const id of ids) {
    if (rules) delete rules.sources[id];
    if (rules?.row_filters) delete rules.row_filters.sources[id];
    if (plan.replacements) delete plan.replacements[id];
    if (plan.source_quantities) delete plan.source_quantities[id];
  }
  if (plan.duplicates) {
    plan.duplicates = plan.duplicates.filter((row) => !ids.includes(row.source_id));
    if (!plan.duplicates.length) delete plan.duplicates;
  }
}

function wholeNumber(value, min, max = Number.MAX_SAFE_INTEGER) {
  return /^\d+$/.test(value) && Number.isSafeInteger(Number(value))
    && Number(value) >= min && Number(value) <= max;
}

function renderSelected() {
  if (!profile || !plan) return;
  ui.selectedItems.replaceChildren();
  ui.selectedTargets.replaceChildren();
  const filter = listFilter();
  const regs = registrationMap();
  const rules = currentPoolRules();
  const itemRows = profile.items.map((item) => ({
    item,
    data: getItem(item),
    chips: itemChips(item),
    copies: itemCopyCounts(item, regs, rules)
  }));
  const targetRows = plan.targets.map((target) => {
    const pairs = slotPairs(target);
    return { target, data: getTarget(target.id), pairs, chips: chipsOf(pairs) };
  });
  updateFilterOptions([...itemRows, ...targetRows].flatMap((row) => row.chips));
  const shownItems = itemRows.filter(({ item, data, chips }) => !filter
    || (textMatches(filter, [data.name, item, itemType(data.category), chipText(chips)].join(" "))
      && (!filter.part && !filter.tier || chips.some((chip) => chipMatches(filter, chip)))));
  const itemTotal = `${profile.items.length} ${profile.items.length === 1 ? "item" : "items"}`;
  ui.itemCount.textContent = filter ? `${shownItems.length} of ${itemTotal}` : itemTotal;
  const slots = plan.targets.reduce((sum, row) => sum + (Number.isInteger(row.capacity) ? row.capacity : 0), 0);
  const slotTotal = `${slots} ${slots === 1 ? "slot" : "slots"}`;
  let shownSlots = 0;
  const shownTargets = targetRows.filter(({ target, data, pairs, chips }) => {
    if (!filter) return true;
    if (!textMatches(filter, [data.label, target.id, data.kind_label || data.kind, data.hint ? data.hint.label : "",
      chipText(chips)].join(" "))) return false;
    if (!filter.part && !filter.tier) {
      shownSlots += Number.isInteger(target.capacity) ? target.capacity : 0;
      return true;
    }
    const matching = pairs.filter((pair) => chipsOf([pair]).some((chip) => chipMatches(filter, chip))).length;
    shownSlots += matching;
    return matching > 0;
  });
  ui.targetCount.textContent = filter ? `${shownSlots} of ${slotTotal}` : slotTotal;
  if (!profile.items.length) ui.selectedItems.append(node("p", "empty", "No items selected. Search the library to add one."));
  else if (!shownItems.length) ui.selectedItems.append(node("p", "empty", "No selected item matches this search."));

  for (const { item, data, chips, copies } of shownItems) {
    const details = node("details", "chosen-row");
    details.dataset.itemResref = item;
    details.open = expandedItems.has(item);
    const summary = node("summary");
    const cat = itemCategory(data.category);
    const title = node("span", "chosen-main");
    const nameLine = node("span", "record-name");
    nameLine.append(svgIcon(cat), " ", data.name || item);
    const copyLabel = copies.override !== null
      ? `×${copies.effective} override`
      : copies.capped
        ? `×${copies.effective} capped`
        : `×${copies.effective}`;
    const pillClass = copies.override !== null ? "copy-pill is-override" : copies.capped ? "copy-pill is-capped" : "copy-pill";
    title.append(nameLine, node("span", "record-detail", [item, itemType(data.category)].filter(Boolean).join(" · ")));
    if (chips.length) title.append(chipList(chips, false));
    summary.append(title, node("span", pillClass, copyLabel));
    details.append(summary);

    const body = node("div", "chosen-body");
    const overrideRow = node("div", "item-override-row");
    const ovLabel = node("label", "", "Copies in run");
    const ovInput = node("input");
    ovInput.type = "number";
    ovInput.min = "1";
    ovInput.max = "99";
    ovInput.step = "1";
    ovInput.inputMode = "numeric";
    ovInput.id = `copy-override-${item}`;
    ovLabel.htmlFor = ovInput.id;
    ovInput.placeholder = `Auto (×${copies.effective})`;
    ovInput.value = itemCopyDrafts.has(item) ? itemCopyDrafts.get(item) : (copies.override !== null ? String(copies.override) : "");
    ovInput.setAttribute("aria-label", `Exact copy count override for ${data.name || item}`);
    ovInput.addEventListener("input", () => {
      itemCopyDrafts.set(item, ovInput.value);
    });
    const ovApply = node("button", "button secondary", "Set copies");
    ovApply.type = "button";
    ovApply.addEventListener("click", () => {
      const val = ovInput.value.trim();
      const nextRules = currentPoolRules();
      if (!val) {
        delete nextRules.item_copies[item];
      } else if (!wholeNumber(val, 1, 99)) {
        setStatus("Per-item copy count must be a whole number from 1 to 99.", true);
        return;
      } else {
        nextRules.item_copies[item] = Number(val);
      }
      applyPoolRulesToServer(nextRules, `Updated copy count for ${data.name || item}.`);
    });
    overrideRow.append(ovLabel, ovInput, ovApply);
    if (copies.override !== null) {
      const ovReset = node("button", "text-button", "Use rule default");
      ovReset.type = "button";
      ovReset.addEventListener("click", () => {
        const nextRules = currentPoolRules();
        delete nextRules.item_copies[item];
        applyPoolRulesToServer(nextRules, `Reset ${data.name || item} to rule default.`);
      });
      overrideRow.append(ovReset);
    }
    body.append(overrideRow);

    const basePrice = node("div", "base-price-row");
    const priceLabel = node("label", "", "Optional base price (gold)");
    const priceInput = node("input");
    priceInput.type = "number";
    priceInput.min = "0";
    priceInput.max = "4294967295";
    priceInput.step = "1";
    priceInput.inputMode = "numeric";
    priceInput.id = `base-price-${item}`;
    priceInput.placeholder = Number.isInteger(data.price) ? String(data.price) : "Catalog price";
    priceInput.value = basePriceDrafts.has(item) ? basePriceDrafts.get(item)
      : String(profile.shop_pricing?.base_prices?.[item] ?? "");
    priceLabel.htmlFor = priceInput.id;
    priceInput.setAttribute("aria-label", `Optional base price in gold for ${data.name || item}`);
    priceInput.addEventListener("input", () => {
      changed();
      if (priceInput.value === "") {
        if (profile.shop_pricing) delete profile.shop_pricing.base_prices[item];
        basePriceDrafts.delete(item);
      } else if (priceInput.validity.valid && wholeNumber(priceInput.value, 0, 4294967295)) {
        shopPricing().base_prices[item] = Number(priceInput.value);
        basePriceDrafts.delete(item);
      } else {
        basePriceDrafts.set(item, priceInput.value);
      }
    });
    const priceHint = node("span", "small-note", Number.isInteger(data.price)
      ? `Catalog base price: ${data.price.toLocaleString()} gold. Leave blank to use it.`
      : "Leave blank to use the catalog base price.");
    basePrice.append(priceLabel, priceInput, priceHint);
    body.append(basePrice);
    renderSourcePicker(item, body, regs);
    const actions = node("div", "chosen-actions");
    const remove = node("button", "text-button remove", "Remove item");
    remove.type = "button";
    remove.setAttribute("aria-label", `Remove ${data.name || item}`);
    remove.addEventListener("click", () => removeItem(item));
    actions.append(remove);
    body.append(actions);
    details.append(body);
    details.addEventListener("toggle", () => {
      if (details.open) {
        expandedItems.add(item);
        if (!sourcePages.has(item)) fetchSources(item);
      } else {
        expandedItems.delete(item);
      }
    });
    ui.selectedItems.append(details);
  }

  if (!plan.targets.length) ui.selectedTargets.append(node("p", "empty", "No recipients selected. Search Recipients to add reward slots."));
  else if (!shownTargets.length) ui.selectedTargets.append(node("p", "empty", "No recipient matches this search."));
  for (const { target, data, chips } of shownTargets) {
    const row = node("div", "chosen-row");
    const heading = node("div", "result-row");
    const main = node("div", "result-main");
    main.append(recipientName(data.label || target.id, data),
      node("div", "record-detail", [target.id, recipientKind(data)].filter(Boolean).join(" · ")));
    if (data.kind === "special" && data.note) main.append(node("div", "record-detail special-note", data.note));
    if (data.hint) main.append(hintNote(data));
    if (chips.length) main.append(chipList(chips, true));
    const remove = node("button", "text-button remove", "Remove");
    remove.type = "button";
    remove.setAttribute("aria-label", `Remove ${data.label || target.id}`);
    remove.addEventListener("click", () => removeTarget(target.id));
    heading.append(main, remove);
    const capacity = node("div", "capacity-row");
    const label = node("label", "", "Reward slots");
    const input = node("input");
    input.type = "number";
    input.min = "1";
    input.max = "4096";
    input.step = "1";
    input.value = targetInputDrafts.has(target.id) ? targetInputDrafts.get(target.id) : String(target.capacity);
    input.id = `capacity-${plan.targets.indexOf(target)}`;
    label.htmlFor = input.id;
    input.setAttribute("aria-label", `Reward slots for ${data.label || target.id}`);
    input.addEventListener("input", () => {
      targetInputDrafts.set(target.id, input.value);
    });
    input.addEventListener("change", async () => {
      if (!input.validity.valid || !wholeNumber(input.value, 1, 4096)) {
        input.setCustomValidity("Enter a whole number from 1 to 4096.");
        input.reportValidity();
        input.setCustomValidity("");
        setStatus("Reward slots must be a whole number from 1 to 4096.", true);
        return;
      }
      const next = Number(input.value);
      if (next === target.capacity) { targetInputDrafts.delete(target.id); return; }
      const rules = tierRules();
      if (rules) {
        const slots = rules.targets?.[target.id];
        if (!Array.isArray(slots) || slots.length !== target.capacity) {
          input.value = String(target.capacity);
          targetInputDrafts.delete(target.id);
          setStatus("This recipient's preset tiers need review before changing its slots.", true);
          return;
        }
        if (next > target.capacity) {
          setBusy(true);
          let tier;
          try { tier = await chooseTier(`Choose a tier for ${next - target.capacity} new reward slot${next - target.capacity === 1 ? "" : "s"} on ${data.label || target.id}.`); }
          finally { setBusy(false); }
          if (!tier) {
            input.value = String(target.capacity);
            targetInputDrafts.delete(target.id);
            return;
          }
          slots.push(...Array(next - target.capacity).fill(tier));
        } else {
          slots.length = next;
          pruneTargetExclusions(target.id, next);
        }
      }
      target.capacity = next;
      const registration = (plan.target_registrations || []).find((row) => row.id === target.id);
      if (registration) registration.capacity = next;
      targetInputDrafts.delete(target.id);
      renderPoolSummary();
      changed();
      renderSelected();
    });
    capacity.append(label, input);
    row.append(heading, capacity);
    ui.selectedTargets.append(row);
  }
}

function renderSourcePicker(item, body, regs = registrationMap()) {
  const entry = sourceEntry(item);
  const ids = [...(entry?.source_ids || []), ...(entry?.registration_ids || [])];
  const authoredRegistrations = (plan.registrations || []).filter((row) =>
    row.item === item && (row.adapter_id === "original-source-v1" || row.adapter_id === "virtual-stock-v1") && ids.includes(row.id));
  const selection = ids.length
    ? `${ids.length} ${ids.length === 1 ? "source" : "sources"} selected`
    : "No originals selected. Choose one or more records below.";
  body.append(node("p", `source-selection${ids.length ? "" : " missing"}`, selection));
  body.append(node("p", "source-note", "Shop records follow your Shop Stock & Copy rules (removing shop stock while putting your chosen copy count into the pool)."));

  for (const registration of authoredRegistrations) {
    const isVirtual = registration.adapter_id === "virtual-stock-v1";
    const authored = registration.authored || {};
    const label = node("label", "source-option");
    const checkbox = node("input");
    checkbox.type = "checkbox";
    checkbox.checked = true;
    checkbox.setAttribute("aria-label", `Keep source ${authored.source || registration.id}`);
    checkbox.addEventListener("change", () => setSourceSelected(item, registration.id, checkbox.checked));
    const text = node("span");
    const where = partNames(sourceParts.get(registration.id));
    const copyTag = registration.copies > 1 ? ` · ×${registration.copies}` : "";
    const detail = isVirtual
      ? `${registration.selector}${copyTag}`
      : [authored.tier ? tierName(`${authored.campaign || ""}:${authored.tier}`) : "Original",
        where, authored.source_ref || registration.id].filter(Boolean).join(" · ") + copyTag;
    text.append(node("span", "record-name", isVirtual ? `Extra copies (${registration.copies})` : (authored.source || registration.id)),
      node("span", "record-detail", detail));
    label.append(checkbox, text);
    body.append(label);
  }
  const page = sourcePages.get(item);
  if (!page || (page.loading && !page.records.length)) {
    body.append(node("p", "small-note", "Loading physical records…"));
    return;
  }
  if (page.error) {
    body.append(node("p", "source-selection missing", page.error));
    const retry = node("button", "button secondary", "Retry originals");
    retry.type = "button";
    retry.addEventListener("click", () => fetchSources(item));
    body.append(retry);
    return;
  }
  if (!page.records.length) {
    body.append(node("p", "small-note", authoredRegistrations.length
      ? "No additional physical records were found for this item."
      : "No original record was found for this item. This draft cannot be used yet."));
    return;
  }
  const group = node("fieldset", "source-list");
  group.append(node("legend", "", "Physical world & shop records"));
  const sq = plan.source_quantities || {};
  for (const source of page.records) {
    const label = node("label", "source-option");
    const checkbox = node("input");
    checkbox.type = "checkbox";
    checkbox.value = source.id;
    checkbox.checked = ids.includes(source.id);
    checkbox.addEventListener("change", () => setSourceSelected(item, source.id, checkbox.checked));
    const text = node("span");
    const usedQty = ids.includes(source.id) ? (Number.isInteger(sq[source.id]) ? sq[source.id] : 1) : source.quantity;
    const stock = source.concerns?.includes("infinite-stock")
      ? "infinite stock"
      : source.kind === "store" && Number.isInteger(source.stock)
        ? `${usedQty} of ${source.stock} shop stock randomized`
        : `${source.quantity.toLocaleString()} ${source.quantity === 1 ? "copy" : "copies"}`;
    const where = partNames(source.parts);
    text.append(node("span", "record-name", source.label || source.id),
      node("span", "record-detail", `${source.id}${source.kind_label || source.kind ? ` · ${source.kind_label || source.kind}` : ""}${where ? ` · ${where}` : ""} · ${stock}`));
    if (source.note) text.append(node("span", "record-detail", source.note));
    if (source.concerns && source.concerns.length) text.append(node("span", "record-detail", `Scan notes: ${source.concerns.join(", ")}`));
    label.append(checkbox, text);
    group.append(label);
  }
  body.append(group);
  if (page.loading) body.append(node("p", "small-note", "Loading more originals…"));
  if (page.next !== null && page.next !== undefined) {
    const more = node("button", "button secondary", "Show more originals");
    more.type = "button";
    more.addEventListener("click", () => fetchSources(item, true));
    body.append(more);
  }
}

async function fetchSources(item, append = false) {
  if (!profile || !profile.items.includes(item)) return;
  const previous = sourcePages.get(item);
  if (previous && previous.loading) return;
  const page = append && previous ? previous : { records: [], next: 0, total: 0 };
  const offset = append ? page.next : 0;
  if (offset === null || offset === undefined) return;
  page.loading = true;
  page.error = "";
  sourcePages.set(item, page);
  renderSelected();
  const currentGeneration = generation;
  try {
    const result = await request(`/api/sources?item=${encodeURIComponent(item)}&offset=${offset}`);
    if (generation !== currentGeneration || !profile.items.includes(item) || sourcePages.get(item) !== page) return;
    page.records = append ? [...page.records, ...(result.records || [])] : (result.records || []);
    for (const record of result.records || []) {
      if (typeof record.id === "string" && Array.isArray(record.parts)) sourceParts.set(record.id, record.parts);
    }
    page.next = result.next_offset;
    page.total = result.total;
    const entry = sourceEntry(item);
    if (!tierRules() && !append && !sourceChoiceTouched.has(item) && result.total === 1 && page.records.length === 1
      && (!entry || (entry.policy === "relocate"
        && Array.isArray(entry.source_ids) && entry.source_ids.length === 0
        && (!Array.isArray(entry.registration_ids) || entry.registration_ids.length === 0)))
      && typeof page.records[0].id === "string" && page.records[0].id) {
      setSourceSelected(item, page.records[0].id, true, true);
    }
  } catch (error) {
    if (generation !== currentGeneration || !profile.items.includes(item) || sourcePages.get(item) !== page) return;
    page.error = error.message;
    recordError(error);
  } finally {
    if (generation === currentGeneration && profile.items.includes(item) && sourcePages.get(item) === page) {
      page.loading = false;
      renderSelected();
    }
  }
}

async function setSourceSelected(item, id, selected, automatic = false) {
  if (!profile.items.includes(item)) return;
  if (!automatic) sourceChoiceTouched.add(item);
  let entry = sourceEntry(item);
  if (entry && entry.policy !== "relocate") {
    setStatus("This item's source policy needs review before selecting an original record.", true);
    renderSelected();
    return;
  }
  if (!entry) {
    entry = { item, policy: "relocate", source_ids: [], registration_ids: [] };
  }
  const registration = sourcePages.get(item)?.records.find((row) => row.id === id)?.registration
    || plan.registrations.find((row) => row.id === id);
  const field = registration ? "registration_ids" : "source_ids";
  const ids = Array.isArray(entry[field]) ? entry[field] : [];
  if (selected === ids.includes(id)) return;
  const rules = tierRules();
  if (selected && rules) {
    let tier = pendingItemTiers.get(item);
    if (!tier) {
      setBusy(true);
      try { tier = await chooseTier(`Choose the tier for this original record of ${getItem(item).name || item}.`); }
      finally { setBusy(false); }
    }
    if (!tier) { renderSelected(); return; }
    rules.sources[id] = { tier, loss_exempt: false, exclude_targets: [] };
    if (rules.row_filters) rules.row_filters.sources[id] = { chance: 100, group: "" };
  }
  if (!sourceEntry(item)) plan.sources.push(entry);
  entry[field] = selected ? [...ids, id] : ids.filter((choice) => choice !== id);
  if (!selected) pruneSourceRules([id]);
  if (registration) {
    plan.registrations = plan.registrations.filter((row) => row.id !== id);
    if (selected) plan.registrations.push(registration);
  }
  renderPoolSummary();
  changed();
  renderSelected();
}

async function addItem(row) {
  if (profile.items.includes(row.resref)) return;
  if (tierRules()) {
    setBusy(true);
    let tier;
    try { tier = await chooseTier(`Choose the tier for new item ${row.name || row.resref}. Its selected original records will use this tier.`); }
    finally { setBusy(false); }
    if (!tier) return;
    pendingItemTiers.set(row.resref, tier);
  }
  profile.items.push(row.resref);
  profile.items.sort();
  if (!sourceEntry(row.resref)) plan.sources.push({ item: row.resref, policy: "relocate", source_ids: [], registration_ids: [] });
  plan.sources.sort((a, b) => a.item.localeCompare(b.item));
  selectedItems.set(row.resref, row);
  expandedItems.add(row.resref);
  openSection(ui.selectedItems);
  renderPoolSummary();
  changed();
  renderSelected();
  renderResults();
  fetchSources(row.resref);
}

function removeItem(item) {
  const entry = sourceEntry(item);
  if (entry) pruneSourceRules([...(entry.source_ids || []), ...(entry.registration_ids || [])]);
  profile.items = profile.items.filter((id) => id !== item);
  if (profile.shop_pricing) delete profile.shop_pricing.base_prices[item];
  if (plan.pool_rules?.item_copies) delete plan.pool_rules.item_copies[item];
  if (plan.randomization?.item_caps) delete plan.randomization.item_caps[item];
  basePriceDrafts.delete(item);
  itemCopyDrafts.delete(item);
  plan.sources = plan.sources.filter((row) => row.item !== item);
  plan.registrations = plan.registrations.filter((row) => row.item !== item);
  sourcePages.delete(item);
  expandedItems.delete(item);
  pendingItemTiers.delete(item);
  renderPoolSummary();
  changed();
  renderSelected();
  renderResults();
}

async function addTarget(row) {
  if (targetChosen(row)) return;
  const rules = tierRules();
  if (rules) {
    setBusy(true);
    let tier;
    try { tier = await chooseTier(`Choose the tier for new recipient ${row.label || row.id}.`, row.tier); }
    finally { setBusy(false); }
    if (!tier) return;
    rules.targets[row.id] = [tier];
    if (rules.row_filters) rules.row_filters.targets[row.id] = { chance: 100, group: "" };
  }
  if (row.registration) {
    plan.target_registrations = [...(plan.target_registrations || []), structuredClone(row.registration)]
      .sort((a, b) => a.id.localeCompare(b.id));
  }
  plan.targets.push({ id: row.id, capacity: 1, optional: false });
  plan.targets.sort((a, b) => a.id.localeCompare(b.id));
  selectedTargets.set(row.id, row);
  openSection(ui.selectedTargets);
  renderPoolSummary();
  changed();
  renderSelected();
  renderResults();
}

function removeTarget(id) {
  const rules = tierRules();
  if (rules) {
    delete rules.targets[id];
    if (rules.row_filters) delete rules.row_filters.targets[id];
    pruneTargetExclusions(id);
  }
  plan.targets = plan.targets.filter((row) => row.id !== id);
  if (plan.target_registrations) {
    plan.target_registrations = plan.target_registrations.filter((row) => row.id !== id);
    if (!plan.target_registrations.length && !("original_template_id" in plan)) delete plan.target_registrations;
  }
  targetInputDrafts.delete(id);
  renderPoolSummary();
  changed();
  renderSelected();
  renderResults();
}

function selectedRecipientKinds() {
  return [...ui.recipientFilterRow.querySelectorAll("input:checked")].map((input) => input.value);
}

function searchable(tab) {
  if (searches[tab].query.trim()) return true;
  const kinds = tab === "enemies" ? selectedRecipientKinds() : [];
  return kinds.length === 1 && kinds[0] === "special";
}

function renderResults() {
  const search = searches[activeTab];
  ui.libraryResults.replaceChildren();
  ui.moreResults.hidden = search.next === null || search.next === undefined || search.loading;
  if (activeTab === "enemies" && !selectedRecipientKinds().length) {
    ui.searchSummary.textContent = "Select at least one recipient type.";
    ui.moreResults.hidden = true;
    return;
  }
  if (!searchable(activeTab)) {
    ui.searchSummary.textContent = activeTab === "items" ? "Search to browse the scanned items."
      : "Search creatures, containers, shops and special places. With only Special places chosen, all of them are listed.";
    return;
  }
  if (search.loading && !search.records.length) ui.searchSummary.textContent = "Searching the scan…";
  else if (search.searched) {
    ui.searchSummary.textContent = `${search.total.toLocaleString()} ${activeTab === "items" ? "items" : "recipients"} found`
      + (search.notice ? `. ${sentence(search.notice)}` : "");
  }
  if (search.searched && !search.records.length) {
    ui.libraryResults.append(node("p", "empty", "No matches. Try a different name or resource ID."));
    return;
  }
  for (const row of search.records) {
    const isItem = activeTab === "items";
    const id = isItem ? row.resref : row.id;
    const chosen = isItem ? profile.items.includes(id) : targetChosen(row);
    const result = node("div", "result-row");
    const main = node("div", "result-main");
    const kind = isItem ? itemType(row.category) : [recipientKind(row), partNames(row.parts)].filter(Boolean).join(" · ");
    if (isItem) {
      const nameDiv = node("div", "record-name");
      nameDiv.append(svgIcon(itemCategory(row.category)), " ", row.name || id);
      main.append(nameDiv, node("div", "record-detail", `${id}${kind ? ` · ${kind}` : ""}`));
    } else {
      main.append(recipientName(row.label || id, row), node("div", "record-detail", `${id}${kind ? ` · ${kind}` : ""}`));
    }
    if (row.note) main.append(node("div", row.kind === "special" ? "record-detail special-note" : "record-detail", row.note));
    if (!isItem && row.hint) main.append(hintNote(row));
    const button = node("button", "button secondary", chosen ? "Added" : "Add");
    button.type = "button";
    button.disabled = chosen;
    button.setAttribute("aria-label", `${chosen ? "Already added" : "Add"} ${isItem ? row.name || id : row.label || id}`);
    button.addEventListener("click", () => isItem ? addItem(row) : addTarget(row));
    result.append(main, button);
    ui.libraryResults.append(result);
  }
}

async function searchPage(tab, append = false) {
  const search = searches[tab];
  const query = search.query.trim();
  if (!searchable(tab)) return;
  const kinds = tab === "enemies" ? selectedRecipientKinds() : [];
  if (tab === "enemies" && !kinds.length) return;
  if (append && (search.next === null || search.loading)) return;
  const offset = append ? search.next : 0;
  const sequence = ++search.sequence;
  search.loading = true;
  if (!append) {
    search.records = [];
    search.searched = false;
  }
  if (activeTab === tab) renderResults();
  try {
    const params = `q=${encodeURIComponent(query)}&offset=${offset}`;
    let result;
    if (tab === "items") {
      result = await request(`/api/items?${params}`);
    } else {
      const every = kinds.length === ui.recipientFilterRow.querySelectorAll("input").length;
      const pages = await Promise.all((every ? ["all"] : kinds)
        .map((kind) => request(`/api/targets?${params}&kind=${kind}`)));
      result = {
        records: pages.flatMap((page) => page.records),
        total: pages.reduce((total, page) => total + page.total, 0),
        next_offset: pages.find((page) => page.next_offset !== null)?.next_offset ?? null,
        notice: pages.map((page) => page.notice).find(Boolean) || ""
      };
    }
    if (search.sequence !== sequence || search.query.trim() !== query) return;
    search.records = append ? [...search.records, ...(result.items || result.records || [])] : (result.items || result.records || []);
    search.total = result.total;
    search.next = result.next_offset;
    search.notice = result.notice || "";
    search.searched = true;
  } catch (error) {
    if (search.sequence !== sequence) return;
    recordError(error);
  } finally {
    if (search.sequence === sequence) {
      search.loading = false;
      if (activeTab === tab) renderResults();
    }
  }
}

function setTab(tab) {
  activeTab = tab;
  ui.itemsTab.setAttribute("aria-selected", String(tab === "items"));
  ui.enemiesTab.setAttribute("aria-selected", String(tab === "enemies"));
  ui.libraryResults.setAttribute("aria-labelledby", tab === "items" ? "itemsTab" : "enemiesTab");
  ui.recipientFilterRow.hidden = tab !== "enemies";
  ui.searchLabel.textContent = tab === "items" ? "Search items by name or resource ID" : "Search recipients by name, area, game part or resource ID";
  ui.librarySearch.placeholder = tab === "items" ? "Enter an item name or ID" : "Enter a name, area, game part or ID";
  ui.librarySearch.value = searches[tab].query;
  renderResults();
  if (searchable(tab) && !searches[tab].searched && !searches[tab].loading) searchPage(tab);
}

function localInputValid() {
  if (!ui.profileName.value.trim()) {
    ui.profileName.setCustomValidity("Enter a configuration name.");
    ui.profileName.reportValidity();
    ui.profileName.setCustomValidity("");
    return false;
  }
  if (!ui.shopPercent.validity.valid || !wholeNumber(ui.shopPercent.value, 0, 4294967295)) {
    ui.shopPercent.setCustomValidity("Enter a whole percentage from 0 to 4,294,967,295.");
    ui.shopPercent.reportValidity();
    ui.shopPercent.setCustomValidity("");
    setStatus("The shop price multiplier must be a whole percentage from 0 to 4,294,967,295.", true);
    return false;
  }
  const invalidPrice = [...ui.selectedItems.querySelectorAll(".base-price-row input")]
    .find((input) => input.value !== "" && (!input.validity.valid || !wholeNumber(input.value, 0, 4294967295)));
  if (invalidPrice) {
    openSection(ui.selectedItems);
    invalidPrice.closest("details").open = true;
    invalidPrice.setCustomValidity("Enter a whole gold amount from 0 to 4,294,967,295, or leave it blank.");
    invalidPrice.reportValidity();
    invalidPrice.setCustomValidity("");
    setStatus("An item base price must be a whole gold amount, or blank to use its catalog price.", true);
    return false;
  }
  const invalid = [...ui.selectedTargets.querySelectorAll(".capacity-row input")]
    .find((input) => !input.validity.valid || !/^\d+$/.test(input.value));
  if (invalid) {
    openSection(ui.selectedTargets);
    invalid.setCustomValidity("Enter a whole number from 1 to 4096.");
    invalid.reportValidity();
    invalid.setCustomValidity("");
    setStatus("Reward slots must be a whole number from 1 to 4096.", true);
    return false;
  }
  return true;
}

async function perform(action, busyMessage) {
  if (busy) return;
  setBusy(true);
  setStatus(busyMessage);
  try { await action(); } catch (error) { recordError(error); }
  finally { setBusy(false); }
}

// Interactive 5-step Guided Tutorial ("Quick tour")
const TOUR_STEPS = [
  {
    target: () => ui.quickSetupCard,
    title: "1. Recommended Extended Preset",
    body: "CIR starts ready with the recommended Extended item & recipient pools for your game. Adjust campaign options, spell scroll toggle, or percentages right here."
  },
  {
    target: () => ui.shopRulesCard,
    title: "2. Tame Shop Stacks & Copy Limits",
    body: "By default each shop row contributes 1 copy (and single-shop 2+ scrolls keep 2 copies) with no arbitrary global caps. Customize shop stock, minimum scroll spell level, or max copies anytime."
  },
  {
    target: () => ui.poolSummaryCard,
    title: "3. Spoiler-Free Pool Overview",
    body: "Verify item counts per category, active anti-clumping, and most frequent multi-copy items without seeing where anything drops. Click any frequent chip to jump straight to that item."
  },
  {
    target: () => ui.selectionPanel,
    title: "4. Optional Per-Item Fine-Tuning",
    body: "Most players are already good to go! Need more or fewer copies of a specific sword, wand, or scroll? Filter below, expand an item, and set its exact copy count or gold price."
  },
  {
    target: () => ui.prepareButton,
    title: "5. Apply in One Click",
    body: "No extra pre-check step needed — click Apply for next game when ready and start a new Baldur's Gate adventure. You can re-open this tour anytime from the header."
  }
];

function markTourSeen() {
  try { window.localStorage.setItem(TOUR_STORAGE_KEY, "1"); } catch {}
}

function closeTour() {
  tourIndex = -1;
  ui.tourBackdrop.hidden = true;
  ui.tourHighlight.hidden = true;
  ui.tourCard.hidden = true;
  markTourSeen();
}

function positionTour() {
  if (tourIndex < 0 || tourIndex >= TOUR_STEPS.length) return;
  const step = TOUR_STEPS[tourIndex];
  const el = step.target();
  if (!el) { closeTour(); return; }
  const rect = el.getBoundingClientRect();
  const pad = 6;
  ui.tourHighlight.style.left = `${Math.max(4, rect.left - pad)}px`;
  ui.tourHighlight.style.top = `${Math.max(4, rect.top - pad)}px`;
  ui.tourHighlight.style.width = `${Math.min(window.innerWidth - 8, rect.width + pad * 2)}px`;
  ui.tourHighlight.style.height = `${Math.min(window.innerHeight - 8, rect.height + pad * 2)}px`;

  const cardW = Math.min(400, window.innerWidth - 24);
  const cardH = ui.tourCard.offsetHeight || 220;
  let top = rect.bottom + 14;
  if (top + cardH > window.innerHeight - 12) top = rect.top - cardH - 14;
  if (top < 12) top = Math.max(12, Math.min(window.innerHeight - cardH - 12, rect.top + 16));
  const left = Math.max(12, Math.min(window.innerWidth - cardW - 12, rect.left + (rect.width - cardW) / 2));
  ui.tourCard.style.left = `${left}px`;
  ui.tourCard.style.top = `${top}px`;
}

function showTourStep(index) {
  tourIndex = index;
  const step = TOUR_STEPS[index];
  const el = step.target();
  if (!el) { closeTour(); return; }
  ui.tourBackdrop.hidden = false;
  ui.tourHighlight.hidden = false;
  ui.tourCard.hidden = false;
  ui.tourStepCount.textContent = `Step ${index + 1} of ${TOUR_STEPS.length}`;
  ui.tourTitle.textContent = step.title;
  ui.tourBody.textContent = step.body;
  ui.tourBack.disabled = index === 0;
  ui.tourNext.textContent = index === TOUR_STEPS.length - 1 ? "Done" : "Next";
  el.scrollIntoView({ behavior: "instant", block: "nearest" });
  positionTour();
  requestAnimationFrame(positionTour);
}

let presetTimer = null;
function presetOptionBoxes() {
  return {
    scrolls: ui.presetScrolls, kangaxx: ui.presetKangaxx, flail_heads: ui.presetFlailHeads,
    totsc_tome: ui.presetTotscTome, more_spell_shield: ui.presetMoreSpellShield,
    cursed_disguise: ui.presetCursedDisguise
  };
}

function setPresetBusy(value) {
  ui.presetFields.disabled = value;
  ui.presetForm.setAttribute("aria-busy", String(value));
  ui.createPreset.textContent = value ? "Creating…" : "Create preset draft";
  ui.presetProgress.hidden = !value;
  clearInterval(presetTimer);
  presetTimer = null;
  if (!value) return;
  const started = Date.now();
  const showElapsed = () => { ui.presetElapsed.textContent = `${seconds(started)} s`; };
  showElapsed();
  presetTimer = setInterval(showElapsed, 1000);
}

ui.librarySearch.addEventListener("input", () => {
  const search = searches[activeTab];
  search.query = ui.librarySearch.value;
  search.records = [];
  search.next = null;
  search.searched = false;
  search.sequence += 1;
  clearTimeout(searchTimer);
  renderResults();
  if (searchable(activeTab)) {
    const tab = activeTab;
    searchTimer = setTimeout(() => searchPage(tab), 240);
  }
});
ui.itemsTab.addEventListener("click", () => setTab("items"));
ui.enemiesTab.addEventListener("click", () => setTab("enemies"));
ui.recipientFilterRow.addEventListener("change", () => {
  clearTimeout(searchTimer);
  const search = searches.enemies;
  search.records = [];
  search.total = 0;
  search.next = null;
  search.loading = false;
  search.searched = false;
  search.sequence += 1;
  if (activeTab === "enemies") renderResults();
  if (searchable("enemies")) searchPage("enemies");
});
ui.moreResults.addEventListener("click", () => searchPage(activeTab, true));
ui.selectionFilter.addEventListener("input", () => {
  clearTimeout(filterTimer);
  filterTimer = setTimeout(filterSelection, 150);
});
ui.partFilter.addEventListener("change", filterSelection);
ui.tierFilter.addEventListener("change", filterSelection);
ui.profileName.addEventListener("input", () => { if (profile) { profile.name = ui.profileName.value; changed(); } });
ui.shopPercent.addEventListener("input", () => {
  if (!profile) return;
  shopPercentDraft = ui.shopPercent.value;
  changed();
  if (ui.shopPercent.validity.valid && wholeNumber(shopPercentDraft, 0, 4294967295)) {
    shopPricing().percent = Number(shopPercentDraft);
  }
});

// Quick Setup card listeners
for (const el of [
  ui.quickPresetSelect, ui.quickItemsPool, ui.quickTargetsPool,
  ui.quickScrolls, ui.quickMoreSpellShield, ui.quickTotscTome,
  ui.quickFlailHeads, ui.quickKangaxx, ui.quickCursedDisguise
]) {
  el.addEventListener("change", () => rebuildQuickPreset());
}
for (const el of [ui.quickUnrandomizedPercent, ui.quickLossPercent]) {
  el.addEventListener("change", () => rebuildQuickPreset());
  el.addEventListener("input", () => {
    clearTimeout(quickPercentTimer);
    quickPercentTimer = setTimeout(() => {
      if (wholeNumber(el.value, 0, 100)) rebuildQuickPreset();
    }, 650);
  });
}

// Shop & Copy rules listeners
for (const el of [ui.ruleEquipmentShop, ui.ruleWandsShop, ui.ruleScrollsShop, ui.ruleScrollMinTwo, ui.quickScrollMinLevel]) {
  el.addEventListener("change", () => {
    try { applyPoolRulesToServer(readPoolRulesFromControls()); }
    catch (error) { recordError(error); }
  });
}
for (const el of [ui.ruleEquipmentMax, ui.ruleWandsMax, ui.ruleScrollsMax]) {
  const trigger = () => {
    clearTimeout(rulesTimer);
    try {
      const rules = readPoolRulesFromControls();
      applyPoolRulesToServer(rules);
    } catch (error) { recordError(error); }
  };
  el.addEventListener("change", trigger);
  el.addEventListener("input", () => {
    clearTimeout(rulesTimer);
    rulesTimer = setTimeout(() => {
      const v = el.value.trim();
      if (!v || wholeNumber(v, 1, 99)) trigger();
    }, 450);
  });
}

// Guided tour events
ui.tourButton.addEventListener("click", () => showTourStep(0));
ui.tourSkip.addEventListener("click", closeTour);
ui.tourBack.addEventListener("click", () => { if (tourIndex > 0) showTourStep(tourIndex - 1); });
ui.tourNext.addEventListener("click", () => {
  if (tourIndex < TOUR_STEPS.length - 1) showTourStep(tourIndex + 1);
  else closeTour();
});
window.addEventListener("keydown", (event) => { if (event.key === "Escape" && tourIndex >= 0) closeTour(); });
window.addEventListener("resize", positionTour);
window.addEventListener("scroll", positionTour, true);

ui.savedSelect.addEventListener("change", () => {
  const id = ui.savedSelect.value;
  if (!id || id === profile?.id || !askDiscard()) { restoreSavedSelection(); return; }
  perform(async () => {
    try { acceptState(await post("/api/load", { id }), "Saved configuration loaded."); }
    catch (error) { restoreSavedSelection(); throw error; }
  }, "Loading configuration…");
});
ui.newButton.addEventListener("click", () => {
  if (!askDiscard()) return;
  ui.newName.value = "";
  ui.newDialog.showModal();
  ui.newName.focus();
});
ui.cancelNew.addEventListener("click", () => ui.newDialog.close());
ui.newForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const name = ui.newName.value.trim();
  if (!name) { ui.newName.reportValidity(); return; }
  ui.newDialog.close();
  perform(async () => acceptState(await post("/api/new", { name }), "New draft created."), "Creating draft…");
});
ui.presetButton.addEventListener("click", () => {
  perform(async () => {
    if (!presetTemplates) presetTemplates = await request("/api/templates");
    if (!recommendedPreset) recommendedPreset = await request("/api/recommended");
    ui.presetSelect.replaceChildren(new Option("Choose a preset", ""));
    for (const row of presetTemplates) ui.presetSelect.add(new Option(row.name, row.id));
    const preset = recommendedPreset;
    ui.presetSelect.value = plan?.original_template_id || preset.id;
    ui.presetItems.value = plan?.original_choices?.items || preset.items;
    ui.presetTargets.value = plan?.original_choices?.targets || preset.targets;
    const opts = plan?.original_options || preset.options;
    ui.presetScrolls.checked = opts.scrolls;
    ui.presetKangaxx.checked = opts.kangaxx;
    ui.presetFlailHeads.checked = opts.flail_heads;
    ui.presetTotscTome.checked = opts.totsc_tome;
    ui.presetMoreSpellShield.checked = opts.more_spell_shield;
    ui.presetCursedDisguise.checked = opts.cursed_disguise;
    ui.presetLossMode.value = opts.loss_mode;
    ui.presetLossPercent.value = String(opts.loss_percent);
    ui.presetLossPercent.disabled = opts.loss_mode !== "some";
    ui.presetUnrandomizedPercent.value = String(opts.unrandomized_percent);
    const unavailable = preset.unavailable || {};
    for (const [option, box] of Object.entries(presetOptionBoxes())) box.disabled = option in unavailable;
    ui.presetNote.textContent = Object.values(unavailable).map((reason) => reason + ".").join(" ");
    ui.presetNote.hidden = !ui.presetNote.textContent;
    ui.presetError.hidden = true;
    ui.presetDialog.showModal();
    ui.presetSelect.focus();
    setStatus("Choose preset settings to create a new draft.");
  }, "Loading presets…");
});
ui.presetLossMode.addEventListener("change", () => {
  ui.presetLossPercent.disabled = ui.presetLossMode.value !== "some";
  if (ui.presetLossPercent.disabled) ui.presetLossPercent.value = "0";
});
ui.cancelPreset.addEventListener("click", () => ui.presetDialog.close());
ui.presetDialog.addEventListener("cancel", (event) => {
  if (ui.presetFields.disabled) event.preventDefault();
});
ui.cancelTier.addEventListener("click", () => ui.tierDialog.close(""));
ui.tierForm.addEventListener("submit", (event) => {
  event.preventDefault();
  if (ui.tierForm.reportValidity()) ui.tierDialog.close(ui.tierSelect.value);
});
ui.presetForm.addEventListener("submit", (event) => {
  event.preventDefault();
  if (!ui.presetForm.reportValidity() || !askDiscard()) return;
  const wholePercent = (input) => /^\d+$/.test(input.value) && Number(input.value) <= 100;
  if (!wholePercent(ui.presetUnrandomizedPercent) ||
      (ui.presetLossMode.value === "some" && !wholePercent(ui.presetLossPercent))) {
    ui.presetError.textContent = "Percentages must be whole numbers from 0 to 100.";
    ui.presetError.hidden = false;
    return;
  }
  const options = {
    scrolls: ui.presetScrolls.checked,
    kangaxx: ui.presetKangaxx.checked,
    flail_heads: ui.presetFlailHeads.checked,
    totsc_tome: ui.presetTotscTome.checked,
    more_spell_shield: ui.presetMoreSpellShield.checked,
    cursed_disguise: ui.presetCursedDisguise.checked,
    loss_mode: ui.presetLossMode.value,
    loss_percent: ui.presetLossMode.value === "some" ? Number(ui.presetLossPercent.value) : 0,
    unrandomized_percent: Number(ui.presetUnrandomizedPercent.value)
  };
  if (busy) return;
  ui.presetError.hidden = true;
  setPresetBusy(true);
  perform(async () => {
    try {
      const state = await post("/api/template", {
        id: ui.presetSelect.value, items: ui.presetItems.value,
        targets: ui.presetTargets.value, options,
        pool_rules: currentPoolRules()
      });
      const leftOut = (state.left_out || []).map((reason) => " " + reason + ".").join("");
      const absentMods = (state.absent_mods || []).map((reason) => " " + reason + ".").join("");
      const notUsed = (state.not_used || []).map((reason) => " " + reason + ".").join("");
      acceptState(state, `Preset draft created${took()}.` +
        (leftOut ? " Rewards that stay as installed:" + leftOut : "") + absentMods + notUsed);
      ui.presetDialog.close();
    } catch (error) {
      ui.presetError.textContent = error instanceof Error ? error.message : String(error);
      ui.presetError.hidden = false;
      throw error;
    }
  }, "Creating preset draft…").finally(() => setPresetBusy(false));
});
ui.saveButton.addEventListener("click", () => {
  if (!localInputValid()) return;
  syncProfileInputsToModel();
  perform(async () => acceptState(await post("/api/save", { profile, plan, copy: false }), "Draft saved.", true), "Saving draft…");
});
ui.copyButton.addEventListener("click", () => {
  if (!localInputValid()) return;
  syncProfileInputsToModel();
  perform(async () => acceptState(await post("/api/save", { profile, plan, copy: true }), "Copy saved as a new configuration.", true), "Saving copy…");
});
ui.validateButton.addEventListener("click", () => {
  if (!localInputValid()) return;
  syncProfileInputsToModel();
  ui.validation.hidden = true;
  perform(async () => {
    const result = await post("/api/validate", { profile, plan });
    ui.validation.hidden = false;
    ui.validation.className = `validation ${result.valid && result.runtime_supported ? "supported" : result.valid ? "warning" : "error"}`;
    ui.validation.textContent = sentence(result.message || "Configuration checked.") + counts(result);
    setStatus(`Configuration check complete${took()}. This check does not change the game.`);
  }, "Checking the configuration against your game…");
});
ui.prepareButton.addEventListener("click", () => {
  if (!canPrepare() || !localInputValid()) return;
  syncProfileInputsToModel();
  perform(async () => {
    if (applyEnabled) {
      const result = await post("/api/apply", { profile, plan });
      acceptState(await request("/api/state"), `Applied to the game${took()}.`);
      ui.validation.hidden = false;
      ui.validation.className = "validation supported";
      ui.validation.textContent = result.message || "Configuration applied for the next game.";
      return;
    }
    const result = await post("/api/prepare", { profile, plan });
    const location = result.store ? ` Saved in ${result.store}.` : "";
    ui.validation.hidden = false;
    ui.validation.className = "validation supported";
    ui.validation.textContent = `${result.message || "Test settings prepared."}${location}`;
    setStatus(`Test settings prepared outside the game${took()}.`);
  }, applyEnabled ? "Applying: building randomized settings for each game start and writing them into your game…"
    : "Preparing test settings…");
});
window.addEventListener("beforeunload", (event) => { if (dirty) { event.preventDefault(); event.returnValue = ""; } });

perform(async () => {
  let state = await request("/api/state");
  try {
    presetTemplates = await request("/api/templates");
    recommendedPreset = await request("/api/recommended");
  } catch {
    presetTemplates = [];
    recommendedPreset = null;
  }

  const isBlankWorkspace = (state.saved || []).length === 0
    && (!state.profile?.items?.length)
    && (!state.plan?.targets?.length)
    && !state.plan?.original_template_id;

  if (isBlankWorkspace && presetTemplates.length && recommendedPreset?.id) {
    try {
      const safeOptions = { ...(recommendedPreset.options || {}) };
      for (const blocked of Object.keys(recommendedPreset.unavailable || {})) {
        safeOptions[blocked] = false;
      }
      state = await post("/api/template", {
        id: recommendedPreset.id,
        items: recommendedPreset.items,
        targets: recommendedPreset.targets,
        options: safeOptions,
        pool_rules: defaultPoolRules()
      });
      acceptState(state, `Extended preset ready${took()}. Click Apply when you are ready to play.`);
    } catch {
      acceptState(state, "Ready. Search the library to edit this draft.");
    }
  } else {
    acceptState(state, state.profile?.items?.length
      ? "Configuration loaded. Adjust rules or click Apply when ready."
      : "Ready. Choose a preset or search the library.");
  }

  let seen = false;
  try { seen = window.localStorage.getItem(TOUR_STORAGE_KEY) === "1"; } catch {}
  if (!seen && presetTemplates.length) {
    setTimeout(() => showTourStep(0), 150);
  }
}, "Loading your game scan and recommended Extended preset…");
