"""Local configuration editor; applying settings to a game requires explicit CLI opt-in."""
from __future__ import annotations

from collections import defaultdict
from copy import deepcopy
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
from urllib.parse import parse_qs, urlsplit
from uuid import uuid4

from . import carrier_hints, pool_rules, special_places
from .campaigns import compile_campaign, write_campaign
from .native_export import _compile as compile_native
from .profiles import (PROFILE_ID, ProfileError, ensure_output_outside_game,
                       new_profile, read_json, search_items, validate_catalog,
                       validate_profile, write_json)
from .sources import PLAN_FIELDS, PLAN_OPTIONAL_FIELDS, Scans, new_binding_plan, validate_world
from .prepared import applied
from .scripted_sources import blpool_registration
from .platform import area_part, game_platform, preset_campaigns, preset_game, recommended_campaign
from .templates import list_templates, recommended_preset


KIND_LABELS = {"actor": "Creature", "cre-template": "Creature template",
               "embedded-cre": "Creature", "container": "Container", "store": "Shop"}
# The parts of the game, in game order, with the names the editor shows.
PART_NAMES = {"bg1": "BG1", "sod": "SoD", "soa": "BG2", "wk": "Watcher's Keep", "tob": "ToB"}


def checked_draft(catalog: dict, world: dict, data: dict) -> dict:
    """A configuration (profile and plan) checked against these scans, as the
    editor checks what it saves and lists. Incomplete drafts may be saved;
    full binding checks happen on Check."""
    profile = validate_profile(data["profile"], catalog)
    plan = deepcopy(data["plan"])
    # The fields binding accepts: a preset's options add their own.
    expected = PLAN_FIELDS | (set(plan) & PLAN_OPTIONAL_FIELDS)
    if (set(plan) != expected or plan["schema"] != "flir-binding-plan-v1" or
            plan["catalog_fingerprint"] != catalog["fingerprint"] or
            plan["world_fingerprint"] != world["fingerprint"] or
            any(not isinstance(plan[k], list) for k in ("sources", "targets", "registrations")) or
            ("target_registrations" in plan and not isinstance(plan["target_registrations"], list))):
        raise ProfileError("These selections belong to a different scan or an unsupported draft")
    return {"profile": profile, "plan": plan}


class Editor:
    def __init__(self, catalog: dict, world: dict, workspace: Path,
                 profile: dict | None = None, plan: dict | None = None,
                 apply_game: Path | None = None):
        self.items = validate_catalog(catalog)
        self.index = validate_world(world, catalog)
        self.catalog, self.world = catalog, world
        self.workspace = ensure_output_outside_game(workspace, catalog)
        self.apply_game = None
        if apply_game is not None:
            from .activation import validate_runtime
            self.apply_game = validate_runtime(apply_game, catalog)
        self.sources = defaultdict(list)
        for source in world["sources"]:
            self.sources[source["item"]].append(source)
        try:
            self.platform = game_platform(world)
        except ProfileError:
            # No preset is for this game; its area names do not tell the parts.
            self.platform = None
        # The parts of the game each creature template is placed in, and the
        # names its actors have in each area.
        self.template_parts = defaultdict(set)
        self.actor_names = defaultdict(list)
        for row in world["targets"]:
            template = row["selector"].get("template_resource") if row["kind"] == "actor" else None
            if isinstance(template, str):
                self.template_parts[template] |= self.area_parts(row["resource"])
                name = row["selector"].get("name")
                if isinstance(name, str) and name and name not in self.actor_names[row["resource"], template]:
                    self.actor_names[row["resource"], template].append(name)
        # The creatures whose place's item may not show up (carrier_hints).
        self.hints = carrier_hints.hints(world)
        # The special places this game can deliver, as search records, or why
        # they cannot be listed; found on the first search for them.
        self.special: list[tuple[str, dict]] | ProfileError | None = None
        if (profile is None) != (plan is None):
            raise ProfileError("Supply both an initial profile and its binding plan")
        applied = self.workspace / "prepared/last-applied.json"
        if profile is None and self.apply_game is not None and applied.is_file():
            previous = read_json(self.path(read_json(applied)["id"]))
            profile, plan = previous["profile"], previous["plan"]
        if profile is None:
            profile = new_profile(catalog, self.new_id(), "My next adventure")
            plan = new_binding_plan(profile, catalog, world, scans=self.scans())
        self.draft = self.checked({"profile": profile, "plan": plan})

    @staticmethod
    def new_id() -> str:
        return "adventure-" + uuid4().hex[:12]

    def scans(self) -> Scans:
        """The scans, validated when the editor started, for one request."""
        return Scans(self.catalog, self.world, items=self.items, index=self.index)

    def checked(self, data: dict) -> dict:
        """Incomplete drafts may be saved; full binding checks happen on Check."""
        return checked_draft(self.catalog, self.world, data)

    def check(self, draft: dict, scans: Scans | None = None) -> dict:
        result = {"valid": False, "runtime_supported": False, "reward_units": 0, "target_capacity": 0}
        try:
            campaign = compile_campaign(draft["profile"], self.catalog, self.world, draft["plan"],
                                        scans=self.scans() if scans is None else scans)
            result.update(valid=True, reward_units=sum(s["quantity"] for s in campaign["sources"]),
                          target_capacity=sum(t["capacity"] for t in campaign["targets"]))
            compile_native(campaign, self.world, self.index, self.items, catalog=self.catalog)
        except ProfileError as exc:
            return {**result, "message": str(exc)}
        return {**result, "runtime_supported": True,
                "message": "Configuration checks passed."}

    def path(self, identity: str) -> Path:
        if not isinstance(identity, str) or not PROFILE_ID.fullmatch(identity):
            raise ProfileError("Unknown configuration")
        return ensure_output_outside_game(self.workspace / (identity + ".json"), self.catalog)

    def label(self, target: dict) -> str:
        selector = target["selector"]
        template = self.index["targets"].get(selector.get("template_resource"), {})
        name = (selector.get("name") or selector.get("script_name") or
                template.get("selector", {}).get("script_name") or selector.get("cre_resref") or target["id"])
        return f"{name} ({target['resource'].split(':', 1)[1].upper()})"

    def target(self, row: dict) -> dict:
        notes = {"actor": "Encounter availability and drops need a game test.",
                 "cre-template": "Creature definition; choosing a specific spawn still needs runtime support.",
                 "container": "Container destination; existing contents, locks and traps are preserved.",
                 "store": "Shop destination; prototype delivery is available when this configuration passes its check."}
        record = {"id": row["id"], "label": self.label(row), "kind": row["kind"],
                  "kind_label": KIND_LABELS[row["kind"]], "note": notes[row["kind"]],
                  "parts": self.parts(row["resource"])}
        # The scan's creature in an area; a creature template is not one place.
        if row["kind"] == "actor":
            self.add_hint(record, row["resource"], [row["selector"].get("template_resource")])
        return record

    def add_hint(self, record: dict, area: object, creatures: list) -> None:
        """Mark <record> when its item may not show up (carrier_hints.mark)."""
        hint = carrier_hints.mark(area, [creature for creature in creatures if isinstance(creature, str)],
                                  self.hints, self.member_names)
        if hint is not None:
            record["hint"] = hint

    def area_parts(self, resource: str) -> set[str]:
        kind, _, name = resource.partition(":")
        part = area_part(self.platform, name) if kind == "are" and self.platform is not None else None
        return {part} if part is not None else set()

    def parts(self, resource: object) -> list[str]:
        """The parts of the game a place is in, in game order: its area's part,
        or the parts its creature template is placed in."""
        if not isinstance(resource, str):
            return []
        found = self.template_parts.get(resource, set()) if resource.startswith("cre:") else self.area_parts(resource)
        return [part for part in PART_NAMES if part in found]

    def source_parts(self, plan: dict) -> dict[str, list[str]]:
        """The parts of the game each original record a draft moves is in."""
        registrations: dict = {}
        for row in plan["registrations"]:
            if isinstance(row, dict) and isinstance(row.get("id"), str):
                registrations.setdefault(row["id"], row)
        parts: dict[str, list[str]] = {}
        for entry in plan["sources"]:
            if not isinstance(entry, dict):
                continue
            for key, rows in (("source_ids", self.index["sources"]), ("registration_ids", registrations)):
                identities = entry.get(key)
                if not isinstance(identities, list):
                    continue
                for identity in identities:
                    if isinstance(identity, str) and identity not in parts:
                        row = rows.get(identity)
                        parts[identity] = [] if row is None else self.parts(row.get("resource"))
        return parts

    def search_text(self, row: dict) -> str:
        selector = row["selector"]
        template = self.index["targets"].get(selector.get("template_resource"), {})
        names = [row["id"], self.label(row)]
        for fields in (selector, template.get("selector", {})):
            names.extend(fields.get(key, "") for key in ("name", "script_name", "cre_resref"))
        names.extend(f"{part} {PART_NAMES[part]}" for part in self.parts(row["resource"]))
        return " ".join(names).casefold()

    def member_names(self, area: str, member: str) -> list[str]:
        """The names a group's member has in its area: its actors' there."""
        return self.actor_names.get((area, member), [])

    def special_parts(self, authored: dict) -> list[str]:
        """The parts of the game a special place is in, in game order."""
        parts = special_places.table_parts(authored)
        if parts:
            return [part for part in PART_NAMES if part in parts]
        return self.parts(special_places.area(authored))

    def special_label(self, identity: str, authored: object) -> dict | None:
        """A special place's recipient record (special_places.describe), or None."""
        described = special_places.describe(authored, self.member_names) if isinstance(authored, dict) else None
        if described is None:
            return None
        record = {"id": identity, "label": described["label"], "kind": special_places.KIND,
                  "kind_label": special_places.KIND_LABEL, "note": described["note"],
                  "place": described["place"], "parts": self.special_parts(authored)}
        self.add_hint(record, authored.get("area_resource"), carrier_hints.carried_by(authored))
        return record

    def special_places(self) -> list[tuple[str, dict]]:
        """The special places this game can deliver (fit_special_places): the
        words a search finds each by and its recipient search record, with the
        registration a draft adds and the tier of its row; found once, on the
        first search for them."""
        if self.special is None:
            from .original_configuration import fit_special_places
            try:
                registrations = fit_special_places(self.catalog, self.world, scans=self.scans())
            except ProfileError as exc:
                self.special = exc
            else:
                self.special = []
                for registration in registrations:
                    authored = registration["authored"]
                    record = self.special_label(registration["id"], authored)
                    record["tier"] = f"{authored['campaign']}:{authored['tier']}"
                    record["registration"] = registration
                    words = [record["id"], record["label"], record["note"], record["kind_label"],
                             str(authored["target"]), special_places.area(authored) or ""]
                    words.extend(f"{part} {PART_NAMES[part]}" for part in record["parts"])
                    self.special.append((" ".join(words).casefold(), record))
        if isinstance(self.special, ProfileError):
            raise ProfileError(f"Special places cannot be listed for this game: {self.special}")
        return self.special

    def state(self) -> dict:
        saved = []
        for path in sorted(self.workspace.glob("*.json")):
            value = self.checked(read_json(path))
            saved.append({key: value["profile"][key] for key in ("id", "name")})
        targets = []
        authored_targets = {row.get("id"): row for row in self.draft["plan"].get("target_registrations", [])}
        for choice in self.draft["plan"]["targets"]:
            row = self.index["targets"].get(choice["id"])
            registration = authored_targets.get(choice["id"], {})
            authored = registration.get("authored", {})
            special = self.special_label(choice["id"], authored) if not row else None
            if row:
                label = self.target(row)
            elif special:
                label = special
            elif authored:
                name = authored.get("target") or authored.get("endpoint_id") or choice["id"]
                area = authored.get("area_resource") or authored.get("area") or ""
                label = {"id": choice["id"], "label": f"{name} ({area})",
                         "kind": "original", "kind_label": "Original recipient",
                         "parts": self.parts(registration.get("resource"))}
                self.add_hint(label, authored.get("area_resource"), carrier_hints.carried_by(authored))
            else:
                label = {"id": choice["id"], "label": choice["id"], "kind": "missing", "parts": []}
            targets.append({**label,
                            "capacity": choice["capacity"]})
        return {**deepcopy(self.draft), "apply_enabled": self.apply_game is not None,
                "items": [self.items[i] for i in self.draft["profile"]["items"]],
                "source_parts": self.source_parts(self.draft["plan"]),
                "targets": targets, "saved": saved, "workspace": str(self.workspace),
                "catalog": {"item_count": len(self.items), "language": self.catalog["language"],
                            "game_name": Path(self.catalog["game_root"]).parent.name}}

    @staticmethod
    def page(rows: list[dict], offset: int) -> dict:
        if type(offset) is not int or offset < 0:
            raise ProfileError("Search offset must be nonnegative")
        return {"total": len(rows), "offset": offset, "records": rows[offset:offset + 20],
                "next_offset": offset + 20 if offset + 20 < len(rows) else None}

    def get(self, route: str, params: dict) -> dict:
        if route == "/api/state":
            return self.state()
        if route == "/api/templates":
            return list_templates(preset_campaigns(self.world))
        if route == "/api/recommended":
            from .original_configuration import unavailable_options
            preset = recommended_preset(recommended_campaign(self.world))
            # An option this game cannot apply is not offered; the player is told why.
            preset["unavailable"] = unavailable_options(self.catalog, self.world)
            for option in preset["unavailable"]:
                preset["options"][option] = False
            return preset
        offset = int(params.get("offset", "0"))
        query = params.get("q", "").strip()
        if route == "/api/items":
            if not query:
                return {"total": 0, "offset": 0, "items": [], "next_offset": None}
            return search_items(self.catalog, query, offset=offset)
        if route == "/api/sources":
            item = params.get("item", "").lower()
            if item not in self.items:
                raise ProfileError("Unknown item")
            rows = list(self.sources[item])
            if (item == "blun12" and "bcs:blpool" in self.index["resources"] and
                    applied(self.world["game_root"], "quest_pool")):
                registration = blpool_registration(self.world)
                rows.insert(0, {"id": registration["id"], "kind": "scripted", "concerns": [],
                               "registration": registration})
            page = self.page(rows, offset)
            page["records"] = [{"id": s["id"], "kind": s["kind"], "concerns": s["concerns"],
                "quantity": 1,
                **({"stock": s["record"]["quantity"]}
                   if s["kind"] == "store" and not s["record"].get("infinite_supply") else {}),
                "kind_label": KIND_LABELS[s["kind"]], "parts": self.parts(s["resource"]),
                "label": (self.label(self.index["targets"][s["owner"]]) if s["owner"] in self.index["targets"]
                          else s["owner"]) + f" · item record {s['record']['record_index']}",
                "note": ("Container source; check configuration for current runtime support."
                         if s["kind"] == "container" else "This source type still needs runtime support.")}
                if s["kind"] != "scripted" else {
                    **s, "quantity": 1, "kind_label": "Quest reward", "parts": [],
                    "label": "Blood pool reward (BLPOOL)",
                    "note": "Moves the Mace of Disruption; the pool's other actions remain. "
                            "Chriz Item Randomiser prepared the pool's script when it was installed."}
                for s in page["records"]]
            return page
        if route == "/api/targets":
            kinds = {"all": set(KIND_LABELS), "creature": {"actor", "cre-template"},
                     "container": {"container"}, "store": {"store"}, special_places.KIND: set()}
            kind = params.get("kind", "all")
            if kind not in kinds:
                raise ProfileError("Unknown recipient type")
            # Every special place is listed without words; the scan's
            # recipients are too many for that.
            if not query and kind != special_places.KIND:
                return self.page([], 0)
            terms = query.casefold().split()
            rows, notice = [], None
            if kind in ("all", special_places.KIND):
                try:
                    rows = [record for text, record in self.special_places() if all(term in text for term in terms)]
                except ProfileError as exc:
                    if kind == special_places.KIND:
                        raise
                    # The scan's recipients are still found; the search says why these are not.
                    notice = str(exc)
            rows += [row for row in self.world["targets"] if row["kind"] in kinds[kind] and
                     all(term in self.search_text(row) for term in terms)]
            page = self.page(rows, offset)
            page["records"] = [row if row["kind"] == special_places.KIND else self.target(row)
                               for row in page["records"]]
            if notice is not None:
                page["notice"] = notice
            return page
        raise ProfileError("Unknown editor request")

    def post(self, route: str, data: dict) -> dict:
        if route == "/api/load":
            self.draft = self.checked(read_json(self.path(data["id"])))
        elif route == "/api/new":
            profile = new_profile(self.catalog, self.new_id(), data.get("name") or "My next adventure")
            self.draft = {"profile": profile,
                          "plan": new_binding_plan(profile, self.catalog, self.world, scans=self.scans())}
        elif route == "/api/template":
            # Import here so the editor's ordinary draft workflow remains usable
            # independently of optional original-table runtime integration.
            from .original_configuration import fit_original_configuration
            scans = self.scans()
            raw_rules = data.get("pool_rules")
            if raw_rules is not None:
                from .original_configuration import _fit
                from .game_names import eet_names
                from .original_catalog import resolve_template
                validated_rules = pool_rules.validate_pool_rules(raw_rules)
                template_id = data["id"]
                game = preset_game(self.world, template_id)
                names = eet_names(self.world["game_root"]) if game == "eet" else None
                resolved = pool_rules.filter_resolved_template(
                    resolve_template(self.catalog, self.world, template_id, game=game,
                                     items=data.get("items"), targets=data.get("targets"),
                                     options=data.get("options"), names=names),
                    validated_rules, self.items,
                )
                generated = _fit(self.catalog, self.world, template_id, scans, lambda _g, _n: resolved)
                generated = pool_rules.apply_pool_rules(
                    {"profile": generated["profile"], "plan": generated["plan"]},
                    validated_rules, self.catalog, self.world, scans=scans, checked_preset=generated,
                )
            else:
                generated = fit_original_configuration(
                    self.catalog, self.world, data["id"], items=data.get("items"),
                    targets=data.get("targets"), options=data.get("options"), scans=scans)
            candidate = {"profile": deepcopy(generated["profile"]), "plan": deepcopy(generated["plan"])}
            preserve_id = data.get("preserve_id")
            candidate["profile"]["id"] = (preserve_id if isinstance(preserve_id, str)
                                          and PROFILE_ID.fullmatch(preserve_id) else self.new_id())
            preserve_name = data.get("preserve_name")
            if isinstance(preserve_name, str) and preserve_name.strip():
                candidate["profile"]["name"] = preserve_name.strip()
            if isinstance(data.get("shop_pricing"), dict):
                pricing = deepcopy(data["shop_pricing"])
                kept = set(candidate["profile"]["items"])
                if isinstance(pricing.get("base_prices"), dict):
                    pricing["base_prices"] = {k: v for k, v in pricing["base_prices"].items() if k in kept}
                candidate["profile"]["shop_pricing"] = pricing
            checked = self.checked(candidate)
            previous = self.draft
            self.draft = checked
            try:
                return {**self.state(), "left_out": generated["left_out"],
                        "absent_mods": generated["absent_mods"],
                        "not_used": generated["not_used_notes"],
                        "not_used_rows": generated["not_used"]}
            except Exception:
                self.draft = previous
                raise
        elif route == "/api/rules":
            checked = self.checked({"profile": data["profile"], "plan": data["plan"]})
            updated = pool_rules.apply_pool_rules(
                checked, data["pool_rules"], self.catalog, self.world, scans=self.scans())
            self.draft = self.checked(updated)
        elif route == "/api/save":
            draft = self.checked(data)
            if data.get("copy") is True:
                draft["profile"]["id"] = self.new_id()
            write_json(self.path(draft["profile"]["id"]), draft)
            self.draft = draft
        elif route == "/api/validate":
            return self.check(self.checked(data))
        elif route in ("/api/prepare", "/api/apply"):
            if route == "/api/apply" and self.apply_game is None:
                raise ProfileError("Game activation is not enabled for this editor")
            draft = self.checked(data)
            scans = self.scans()
            result = self.check(draft, scans)
            if not result["runtime_supported"]:
                raise ProfileError(result["message"])
            store = ensure_output_outside_game(self.workspace / "prepared", self.catalog)
            if route == "/api/apply":
                from .activation import adopt_revisions, require_closed, deploy_export
                from .native_export import export_native
                from .starts import describe_starts, write_starts
                require_closed(self.apply_game)
                written = write_starts(draft["profile"], draft["plan"], self.catalog, self.world, store,
                                       scans=scans)
                output = self.workspace / "native"
                # Older saves may use revisions another workspace applied.
                adopt_revisions(self.apply_game, output)
                exported = export_native(store, self.catalog, self.world, output,
                                         starts=written["starts"], main=written["main"], scans=scans)
                write_json(self.path(draft["profile"]["id"]), draft)
                deploy_export(self.apply_game, output)
                self.draft = draft
                try:
                    write_json(store / "last-applied.json", {"id": draft["profile"]["id"]})
                except OSError as exc:
                    raise ProfileError("Game settings were applied and saved, but the editor could not "
                                       "remember the selection for reopening: " + str(exc)) from exc
                return {"revision": written["starts"][written["full"]], "starts": written["starts"],
                        "game": str(self.apply_game),
                        "message": "Saved and applied. " + describe_starts(written) +
                                   " Each new game randomizes afresh; existing saves keep their settings." +
                                   "".join(" " + note + "." for note in exported.get("notes", ()))}
            prepared = write_campaign(draft["profile"], self.catalog, self.world, draft["plan"], store,
                                      scans=scans)
            return {"revision": prepared["revision"], "store": str(store),
                    "message": "Test settings prepared. They can now be exported for the test game; "
                               "nothing was installed or activated."}
        else:
            raise ProfileError("Unknown editor request")
        return self.state()


def create_server(editor: Editor, port: int = 0) -> HTTPServer:
    assets = Path(__file__).with_name("ui")
    static = {"/": ("index.html", "text/html"), "/style.css": ("style.css", "text/css"),
              "/app.js": ("app.js", "text/javascript")}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def reply(self, status: int, value: bytes, kind: str = "application/json") -> None:
            self.send_response(status)
            self.send_header("Content-Type", kind + "; charset=utf-8")
            self.send_header("Content-Length", str(len(value)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(value)

        def dispatch(self, post: bool = False) -> None:
            try:
                address = f"127.0.0.1:{self.server.server_port}"
                if self.headers.get("Host") != address:
                    raise ProfileError("Use the editor's local address")
                parsed = urlsplit(self.path)
                if not post and parsed.path in static:
                    name, kind = static[parsed.path]
                    self.reply(200, (assets / name).read_bytes(), kind)
                    return
                if post:
                    if (self.headers.get_content_type() != "application/json" or
                            self.headers.get("Origin") not in (None, "http://" + address)):
                        raise ProfileError("Use the local editor to change a configuration")
                    length = int(self.headers.get("Content-Length", "0"))
                    if not 0 < length <= 2_000_000:
                        raise ProfileError("Invalid configuration request size")
                    data = json.loads(self.rfile.read(length).decode("utf-8"))
                    if not isinstance(data, dict):
                        raise ProfileError("Expected a configuration object")
                    value = editor.post(parsed.path, data)
                else:
                    params = {key: values[0] for key, values in parse_qs(parsed.query).items()}
                    value = editor.get(parsed.path, params)
                self.reply(200, json.dumps({"ok": True, "result": value}, ensure_ascii=True).encode())
            except (ProfileError, OSError, ValueError, KeyError, TypeError) as exc:
                self.reply(400, json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=True).encode())

        def do_GET(self):
            self.dispatch()

        def do_POST(self):
            self.dispatch(post=True)

    return HTTPServer(("127.0.0.1", port), Handler)


def serve(catalog: Path, world: Path, workspace: Path, port: int = 0,
          profile: Path | None = None, plan: Path | None = None,
          apply_game: Path | None = None) -> dict:
    editor = Editor(read_json(catalog), read_json(world), workspace,
                    read_json(profile) if profile else None, read_json(plan) if plan else None,
                    apply_game=apply_game)
    with create_server(editor, port) as server:
        print(json.dumps({"url": f"http://127.0.0.1:{server.server_port}",
                          "workspace": str(editor.workspace)}), flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
    return {"state": "editor-closed"}
