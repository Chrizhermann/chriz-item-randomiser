-- Bounded, opt-in native fixture host. This is not the general game adapter.
-- The caller owns the validated immutable artifact library and world boundary.
local Host = {}
Host.__index = Host
-- An unavailable target is retried after this many game ticks (15/second).
-- Deferral itself never creates anything or picks another recipient; the
-- adapter's rule may name another one on a later try (a quest reward's, FLPRNat
-- Adapter:_recipient). A dead creature target's reward goes to the ground at
-- its corpse instead; if a creature left no body or a container is gone, the
-- reward is lost cleanly.
Host.DEFER_TICKS = 30
-- Guarded sources whose lease, and whose removal, one step observes.
Host.LEASE_CHECKS = 16
Host.REMOVAL_CHECKS = 16
-- Target inspection failures that describe current availability, reported
-- before the core journals anything. Every other failure disables the host.
Host.DEFERRABLE = { AREA_UNAVAILABLE = true, OWNER_MISSING = true, OWNER_AMBIGUOUS = true,
    TARGET_NOT_ALIVE = true, TARGET_FAMILIAR = true,
    TARGET_INVENTORY_FULL = true, TARGET_QUEUE_BUSY = true, TARGET_NOT_EMPTY = true,
    TARGET_STACK_COLLISION = true, QUEST_NOT_CLAIMED = true, CORPSE_ITEM_AMBIGUOUS = true,
    TARGET_ALIVE = true, TARGET_PARKED = true, TARGET_REMOTE_CONTROL = true }
-- Observation failures of a reward on its way that only say the world changed
-- around it (FLPRNat): another item of its name, a lost or reused message, its
-- pinned instance changed, its holder replaced. Since 1.0.5 such a delivery
-- parks with its counts, as for a party that left, instead of stopping the
-- randomiser for the adventure (the audit of 2026-11-02, finding 4): its
-- settle counts the items of its name at its place, and one more is the
-- reward, else it is given again. One begun without counts still stops.
Host.UNSETTLED = { DELIVERY_QUEUE_CONFLICT = true, DELIVERY_EARLY_ITEM = true, DELIVERY_SETTLING_TIMEOUT = true,
    CREATED_INSTANCE_CHANGED = true, DELIVERY_MESSAGE_LOST = true, DELIVERY_MESSAGE_REUSED = true,
    DELIVERY_PLACEMENT_UNEXPECTED = true, DELIVERY_PAYLOAD_CHANGED = true, DROPPED_REWARD_AMBIGUOUS = true,
    OWNER_CHANGED = true, INVENTORY_CHANGED = true, GROUND_PILE_MISSING = true }

function Host.new(deps)
    assert(type(deps) == "table" and deps.core and deps.storage)
    return setmetatable({ deps = deps, status = "waiting", last_tick = nil, deferred = {}, deferred_sources = {},
        faulted = {}, faulted_sources = {}, faulted_checks = {} }, Host)
end

function Host:destroy()
    if self.controller then self.controller:destroy() end
    if self.native then self.native:destroy() end
    if self.guard then self.guard:destroy() end
    self.controller, self.native, self.pending = nil, nil, nil
    self.guard, self.guarded, self.guard_pending, self.guard_order = nil, nil, nil, nil
    self.view, self.view_phases, self.view_controller, self.view_version = nil, nil, nil, nil
    self.guard_monitor, self.container_latch_monitor = nil, nil
    self.last_tick, self.bundle, self.error = nil, nil, nil
    self.deferred, self.deferred_sources = {}, {}
    self.faulted, self.faulted_sources, self.faulted_checks = {}, {}, {}
    self.status = "waiting"
end

function Host:_fault_unit(unit, reason)
    local text = tostring(reason or "HOST_OPERATION_FAILED")
    if unit ~= nil then
        self.faulted[unit] = text
        self.deferred[unit] = nil
    end
    if self.deps.report then self.deps.report("fault", text, unit) end
end

function Host:_fault_source(index, reason)
    local text = tostring(reason or "HOST_OPERATION_FAILED")
    if index ~= nil then
        self.faulted_sources[index] = text
        self.deferred_sources[index] = nil
    end
    if self.deps.report then self.deps.report("fault", text, "source:" .. tostring(index)) end
end

function Host:_fault_check(key, reason)
    local text = tostring(reason or "HOST_OPERATION_FAILED")
    if self.faulted_checks[key] == text then return end
    self.faulted_checks[key] = text
    if self.deps.report then self.deps.report("fault", text, key) end
end

function Host:_disable(reason)
    self.error, self.status = tostring(reason), "disabled"
    -- A reward on its way now is never settled from a later save
    -- (Core:forfeit_settle); a failure here leaves the first one reported.
    if self.controller then pcall(self.controller.forfeit_settle, self.controller) end
    if self.deps.report then self.deps.report("disabled", self.error) end
end

local function require_result(value, failure)
    if value == nil or value == false then error(failure or "HOST_OPERATION_FAILED", 0) end
    return value
end

-- Each configured source has independent protection and removal state.
local function guarded_indices(bundle)
    local config, endpoints = bundle.fixture.source_gate, {}
    for id, endpoint in pairs(bundle.fixture.sources or {}) do
        if endpoint.kind == "guarded-container" or endpoint.kind == "guarded-creature" or
            endpoint.kind == "guarded-store" or endpoint.kind == "guarded-script" or
            endpoint.kind == "guarded-template" then
            endpoints[id] = endpoint.kind
        end
    end
    if config == nil then
        assert(next(endpoints) == nil, "SOURCE_GUARD_CONFIG_INVALID")
        return nil
    end
    assert(type(config) == "table" and config.schema == "flpr-unvisited-fixture-gate-v1" and
        (config.source_id == nil) ~= (config.source_ids == nil), "SOURCE_GUARD_CONFIG_INVALID")
    local ids = config.source_ids or {config.source_id}
    assert(type(ids) == "table" and (#ids > 0 or type(bundle.fixture.spell_shield) == "table" or
        type(bundle.fixture.cursed_disguises) == "table" or type(bundle.fixture.duplicates) == "table"),
        "SOURCE_GUARD_CONFIG_INVALID")
    local selected, result, count = {}, {}, 0
    for key, id in pairs(ids) do
        assert(type(key) == "number" and key == math.floor(key) and key >= 1 and key <= #ids and
            type(id) == "string" and endpoints[id] and not selected[id], "SOURCE_GUARD_CONFIG_INVALID")
        selected[id], endpoints[id] = endpoints[id], nil
        count = count + 1
    end
    assert(count == #ids and next(endpoints) == nil, "SOURCE_GUARD_CONFIG_INVALID")
    for index, source in ipairs(bundle.manifest.sources) do
        if selected[source.id] then
            local endpoint_kind, source_kind = selected[source.id], source.record.kind
            assert((endpoint_kind == "guarded-store" and source_kind == "store") or (source.quantity == 1 and
                ((endpoint_kind == "guarded-script" and (source_kind == "scripted" or source_kind == "authored-source")) or
                 (endpoint_kind == "guarded-container" and source_kind == "container") or
                 ((endpoint_kind == "guarded-creature" or endpoint_kind == "guarded-template") and
                  (source_kind == "cre-template" or source_kind == "embedded-cre" or source_kind == "authored-source")))),
                "SOURCE_GUARD_CONFIG_INVALID")
            result[index], selected[source.id] = {}, nil
        end
    end
    assert(next(selected) == nil, "SOURCE_GUARD_CONFIG_INVALID")
    return result
end

function Host:_initialize()
    local deps = self.deps
    local selected
    self.controller = require_result(deps.core.new(deps.storage, function(revision)
        local bundle = deps.resolve(revision)
        if bundle then selected = bundle; return bundle.manifest end
    end))
    local state = deps.storage:get(deps.core.G.state)
    if state == 0 then
        -- Even an armed template marker in a loaded early autosave is not
        -- permission to redraw. Only the confirmed character-accept path can
        -- capture a campaign, before the engine has an opportunity to save it.
        self.status = "inactive"
        return
    else
        require_result(self.controller:restore())
        -- A crash after the core commit but before marker consumption cannot
        -- cause a redraw: state takes precedence over the template marker.
        if deps.storage:get("FLPR_FRESH") == 1 then deps.storage:set("FLPR_FRESH", 0) end
    end
    self.bundle = assert(selected, "REVISION_UNAVAILABLE")
    self.guarded = guarded_indices(selected)
    self.guard_order, self.lease_cursor, self.removal_cursor = {}, 0, 0
    for index in pairs(self.guarded or {}) do self.guard_order[#self.guard_order + 1] = index end
    table.sort(self.guard_order)
    self.native = require_result(deps.native(selected.fixture))
    if self.guarded then
        assert(type(deps.source_guard) == "function", "SOURCE_GUARD_ADAPTER_MISSING")
        self.guard = require_result(deps.source_guard(selected, self.native))
        assert(type(self.guard) == "table" and type(self.guard.observe_guard) == "function" and
            type(self.guard.observe_removal) == "function" and type(self.guard.destroy) == "function",
            "SOURCE_GUARD_ADAPTER_INVALID")
    end
    self.status = "running"
    if deps.storage:get(deps.core.G.journal) ~= 0 then
        -- No item-pointer provenance survives loading, and no queued message.
        -- Nothing is replayed or inferred from a matching item already present:
        -- a reward on its way parks with its counts before it, and the next
        -- visit of its place settles it (Host:_settle_parked). An unparkable
        -- in-flight operation is quarantined to its own unit/source instead of
        -- stopping the adventure.
        local parked, park_reason = self.controller:park_unproven()
        if not parked then
            local kind, idx = self.controller:quarantine_unproven()
            if kind == "deliver" then self:_fault_unit(idx, park_reason or "PENDING_RELOAD_UNPROVEN")
            elseif kind == "suppress" then self:_fault_source(idx, park_reason or "PENDING_RELOAD_UNPROVEN")
            else self:_fault_check("reload_journal", park_reason or "PENDING_RELOAD_UNPROVEN") end
        end
    end
end

-- The holders of the parked rewards, for the adapter (Adapter:set_parked):
-- until one settles, no other item of its name goes there. From <view>, else
-- from the controller's assignments as they are now.
function Host:_refresh_parked(view)
    if not self.native.set_parked then return end
    local parked, requests = self.deps.core.PHASE.parked, {}
    for _, assignment in ipairs(view or require_result(self.controller:assignments())) do
        if assignment.delivery_phase == parked then
            requests[#requests + 1] = require_result(self.controller:parked_request(assignment.unit))
        end
    end
    require_result(self.native:set_parked(requests))
end

local function retry_ready(deferral, tick, area)
    if not deferral then return true end
    if deferral.area ~= nil and area ~= nil then
        return area ~= deferral.area
    end
    return tick >= deferral.retry
end

local function make_deferral(reason, tick, area, immediate_area_retry)
    local retry = tick + Host.DEFER_TICKS
    if reason == "TARGET_QUEUE_BUSY" or (immediate_area_retry and reason == "AREA_UNAVAILABLE") then
        retry = tick + 1
    end
    return {
        reason = reason,
        retry = retry,
        area = (reason == "AREA_UNAVAILABLE" and area ~= nil) and area or nil,
    }
end

-- Parked rewards (Core.PHASE.parked), settled by an observation of their
-- place: arrived, or pending for a new delivery. Outside their area this
-- waits until the visible area changes when deps.area is available (else
-- checked after tick + 1, so that a visit settles them before anyone there
-- can take or move anything and before any other reward there begins); so is
-- a queue that is busy for a moment. Other waits are retried after
-- DEFER_TICKS. Returns true after a settle.
function Host:_settle_parked(assignments, tick, area)
    local parked = self.deps.core.PHASE.parked
    for _, assignment in ipairs(assignments) do
        local unit, deferral = assignment.unit, self.deferred[assignment.unit]
        if assignment.delivery_phase == parked and not self.faulted[unit] and retry_ready(deferral, tick, area) then
            local request = require_result(self.controller:parked_request(unit))
            local ok, receipt, reason = pcall(self.native.settle_parked, self.native, request)
            if not ok then
                pcall(self.controller.quarantine_parked, self.controller, unit)
                self:_fault_unit(unit, receipt)
                pcall(self._refresh_parked, self)
                return true
            elseif receipt then
                self.deferred[unit] = nil
                require_result(self.controller:confirm_parked(receipt))
                self:_refresh_parked()
                return true
            elseif not Host.DEFERRABLE[reason] then
                pcall(self.controller.quarantine_parked, self.controller, unit)
                self:_fault_unit(unit, reason)
                pcall(self._refresh_parked, self)
                return true
            else
                self.deferred[unit] = make_deferral(reason, tick, area, true)
            end
        end
    end
    return false
end

-- Capture is atomic: a failure undoes every GLOBAL written while capturing, so
-- the caller may start the same game without randomisation instead.
function Host:capture_new(handoff)
    local ok, failure = pcall(function()
        assert(handoff == "confirmed-character-accept", "NEW_GAME_HANDOFF_REQUIRED")
        local deps, storage = self.deps, self.deps.storage
        assert(type(storage.begin) == "function" and type(storage.commit) == "function" and
            type(storage.rollback) == "function", "STORAGE_TRANSACTION_UNSUPPORTED")
        local state = storage:get(deps.core.G.state)
        if state == 2 and storage:get("FLPR_FRESH") == 0 then return end
        assert(state == 0 and storage:get("FLPR_FRESH") == 1, "FRESH_TEMPLATE_REQUIRED")
        local selected = require_result(deps.next(), "NEXT_REVISION_UNAVAILABLE")
        local guarded = guarded_indices(selected)
        if guarded then assert(type(deps.prepare_source_guard) == "function", "SOURCE_GUARD_PREPARER_MISSING") end
        storage:begin()
        local captured, reason = pcall(function()
            local controller = require_result(deps.core.new(storage, function() return nil end))
            require_result(controller:capture(selected.manifest, deps.seed(), "confirmed-new-game"))
            if deps.prepare_campaign then require_result(deps.prepare_campaign(selected,controller)) end
            -- Before engine character acceptance can load an original's area, the
            -- native adapter must already protect this exact frozen campaign.
            if guarded then require_result(deps.prepare_source_guard(selected, controller)) end
            storage:set("FLPR_FRESH", 0)
            assert(storage:get("FLPR_FRESH") == 0, "FRESH_MARKER_WRITE_FAILED")
        end)
        if not captured then
            storage:rollback()
            error(reason, 0)
        end
        storage:commit()
        -- A retry after a refused capture starts clean.
        self.status, self.error = "waiting", nil
    end)
    if not ok then self:_disable(failure); return nil, failure end
    return true
end

function Host:_step(tick)
    if self.status == "waiting" then self:_initialize() end
    if self.status ~= "running" and self.status ~= "complete" then return end
    if self.guard and self.guard.check then
        local g_ok, g_res, g_err = pcall(self.guard.check, self.guard)
        if not g_ok or not g_res then
            self:_fault_check("guard_check", (not g_ok and g_res) or g_err or "HOST_OPERATION_FAILED")
        end
    end
    self.controller:on_observation_boundary()
    require_result(self.native:on_observation_boundary(tick))
    local area = type(self.deps.area) == "function" and self.deps.area() or nil
    -- The assignments change only with the controller's state. Rebuilding them
    -- on every engine tick cost milliseconds in campaigns of a few hundred units.
    local version = self.controller:state_version()
    if self.view_controller ~= self.controller or self.view_version ~= version then
        local view, phases = require_result(self.controller:assignments()), {}
        for _, assignment in ipairs(view) do phases[assignment.source] = assignment.source_phase end
        self.view, self.view_phases = view, phases
        self.view_controller, self.view_version = self.controller, version
        self:_refresh_parked(view)
    end
    local assignments, source_phases = self.view, self.view_phases
    -- Proving every protected source's lease on every engine tick took longer
    -- than a frame with a few hundred guarded sources. Each step proves a share
    -- of them in turn, so a lapsed lease still stops the host within seconds; a
    -- delivery always needs its own source's lease (Core:_begin, Core:observe).
    local order = self.guard_order or {}
    for _ = 1, math.min(Host.LEASE_CHECKS, #order) do
        self.lease_cursor = self.lease_cursor % #order + 1
        local index = order[self.lease_cursor]
        if self.guarded[index].bound and source_phases[index] == self.deps.core.PHASE.protected and
            not self.faulted_sources[index] then
            if not self.controller:source_guard_active(index) then
                pcall(self.controller.quarantine_source, self.controller, index)
                self.guarded[index].bound, self.guarded[index].removal_pending = nil, nil
                self:_fault_source(index, "SOURCE_GUARD_INACTIVE")
            end
        end
    end
    if self.pending then
        if self.pending.kind == "deliver" then
            local unit = self.pending.index
            local ok, receipt, reason = pcall(self.native.observe, self.native, self.pending)
            if ok and receipt == nil and reason == "DELIVERY_SETTLING" then
                return
            end
            if ok and receipt == nil and Host.UNSETTLED[reason] and self.native.unsettle and
                self.controller:parkable() then
                ok, receipt, reason = pcall(self.native.unsettle, self.native, self.pending, reason)
            end
            if not ok or not receipt then
                local err = (not ok and receipt) or reason or "HOST_OPERATION_FAILED"
                self.native.pending = nil
                self.pending = nil
                if self.deps.storage:get(self.deps.core.G.journal) == 2 then
                    pcall(self.controller.quarantine_delivery, self.controller)
                end
                self:_fault_unit(unit, err)
                return
            end
            if receipt.parked then
                local p_ok, p_err = self.controller:park(receipt)
                if not p_ok then
                    self.native.pending = nil
                    self.pending = nil
                    if self.deps.storage:get(self.deps.core.G.journal) == 2 then
                        pcall(self.controller.quarantine_delivery, self.controller)
                    end
                    self:_fault_unit(unit, p_err or "HOST_OPERATION_FAILED")
                    return
                end
                self:_refresh_parked()
            else
                local observed, obs_reason = self.controller:observe(receipt)
                if not observed then
                    self.native.pending = nil
                    self.pending = nil
                    if self.deps.storage:get(self.deps.core.G.journal) == 2 then
                        pcall(self.controller.quarantine_delivery, self.controller)
                    end
                    self:_fault_unit(unit, obs_reason or "HOST_OPERATION_FAILED")
                    return
                end
            end
            self.pending = nil
            return
        end
        local source_index = self.pending.index
        local ok, receipt, reason = pcall(self.native.observe, self.native, self.pending)
        if ok and receipt == nil and reason == "DELIVERY_SETTLING" then
            self.native.pending = nil
            self.pending = nil
            pcall(self.controller.quarantine_source, self.controller, source_index)
            self:_fault_source(source_index, "UNEXPECTED_SETTLING_SOURCE")
            return
        end
        if not ok or not receipt then
            local err = (not ok and receipt) or reason or "HOST_OPERATION_FAILED"
            self.native.pending = nil
            self.pending = nil
            pcall(self.controller.quarantine_source, self.controller, source_index)
            self:_fault_source(source_index, err)
            return
        end
        local c_ok, observed, obs_reason = pcall(self.controller.observe, self.controller, receipt)
        if not c_ok or not observed then
            local err = (not c_ok and observed) or obs_reason or "HOST_OPERATION_FAILED"
            self.native.pending = nil
            self.pending = nil
            pcall(self.controller.quarantine_source, self.controller, source_index)
            self:_fault_source(source_index, err)
            return
        end
        self.pending = nil
        return
    end
    if self:_settle_parked(assignments, tick, area) then return end
    if self.native.observe_container_latches then
        local l_ok, observed, monitor = pcall(self.native.observe_container_latches, self.native, assignments,
            self.deps.core.PHASE.confirmed)
        if not l_ok or not observed then
            self:_fault_check("container_latch", (not l_ok and observed) or monitor or "HOST_OPERATION_FAILED")
        else
            self.container_latch_monitor = monitor == true
        end
    end
    -- The Sahuagin treasury's rewards the king's reply could not hand over yet.
    if self.native.retry_handovers then
        local h_ok, handed, h_err = pcall(self.native.retry_handovers, self.native, assignments, self.deps.core.PHASE)
        if not h_ok or not handed then
            self:_fault_check("handover_retry", (not h_ok and handed) or h_err or "HOST_OPERATION_FAILED")
        end
    end
    if self.guard_pending then
        local any_bound = false
        for _, request in ipairs(self.guard_pending) do
            local ok, err = pcall(function()
                local receipt, reason = self.guard:observe_guard(request)
                require_result(receipt, reason)
                require_result(self.controller:confirm_source_guard(receipt))
                self.guarded[request.index].bound = true
                any_bound = true
            end)
            if not ok then
                pcall(self.controller.quarantine_source, self.controller, request.index)
                self.guarded[request.index].bound = nil
                self.guarded[request.index].removal_pending = nil
                self:_fault_source(request.index, err)
            end
        end
        self.guard_pending = nil
        if any_bound then self.guard_monitor = true end
        return
    end
    -- Guard requests are independent observations. Register them together, then
    -- confirm each on the next boundary before any source or reward mutation.
    local requests = {}
    for index in ipairs(self.bundle.manifest.sources) do
        local phase, state = source_phases[index], self.guarded and self.guarded[index]
        if state and not state.bound and not self.faulted_sources[index] and
            phase ~= self.deps.core.PHASE.confirmed and phase ~= self.deps.core.PHASE.kept and
            phase ~= self.deps.core.PHASE.quarantined then
            if phase ~= self.deps.core.PHASE.pending and phase ~= self.deps.core.PHASE.protected then
                pcall(self.controller.quarantine_source, self.controller, index)
                self:_fault_source(index, "SOURCE_NOT_READY")
            else
                local r_ok, req, r_err = pcall(self.controller.source_guard_request, self.controller, index)
                if not r_ok or not req then
                    pcall(self.controller.quarantine_source, self.controller, index)
                    self:_fault_source(index, (not r_ok and req) or r_err or "HOST_OPERATION_FAILED")
                else
                    requests[#requests + 1] = req
                end
            end
        end
    end
    if #requests > 0 then self.guard_pending = requests; return end
    self.guard_monitor = false
    -- Waiting for removal proof withholds no reward (see below), so each step
    -- observes the removal of a share of the guarded sources in turn.
    local observe_removal = {}
    for _ = 1, math.min(Host.REMOVAL_CHECKS, #order) do
        self.removal_cursor = self.removal_cursor % #order + 1
        observe_removal[order[self.removal_cursor]] = true
    end
    local sources_waiting = false
    -- Every original must be removed or protected before exposing any rewards.
    for index, source in ipairs(self.bundle.manifest.sources) do
        local phase, state = source_phases[index], self.guarded and self.guarded[index]
        if phase == self.deps.core.PHASE.kept or phase == self.deps.core.PHASE.quarantined or
            self.faulted_sources[index] then
            -- Left at its original source, or isolated by a per-source fault.
        elseif state and phase ~= self.deps.core.PHASE.confirmed then
            if (phase ~= self.deps.core.PHASE.pending and phase ~= self.deps.core.PHASE.protected) or not state.bound then
                local err = not state.bound and "SOURCE_GUARD_INACTIVE" or "SOURCE_NOT_READY"
                pcall(self.controller.quarantine_source, self.controller, index)
                state.removal_pending, state.bound = nil, nil
                self:_fault_source(index, err)
            elseif state.removal_pending then
                local receipt, reason = nil, "SOURCE_NOT_LOADED"
                local o_ok = true
                if observe_removal[index] then
                    o_ok, receipt, reason = pcall(self.guard.observe_removal, self.guard, state.removal_pending)
                end
                if o_ok and receipt == nil and reason == "SOURCE_NOT_LOADED" then
                    -- Waiting for physical proof never withholds an already
                    -- protected source's reward and never repeats suppression.
                elseif not o_ok or not receipt then
                    state.removal_pending, state.bound = nil, nil
                    if phase == self.deps.core.PHASE.pending then
                        pcall(self.controller.quarantine_source, self.controller, index)
                    end
                    self:_fault_source(index, (not o_ok and receipt) or reason or "HOST_OPERATION_FAILED")
                else
                    local c_ok, c_res, c_err = pcall(self.controller.confirm_guarded_source_removal,
                        self.controller, receipt)
                    if not c_ok or not c_res then
                        state.removal_pending, state.bound = nil, nil
                        self:_fault_source(index, (not c_ok and c_res) or c_err or "HOST_OPERATION_FAILED")
                    else
                        state.removal_pending, state.bound, phase = nil, nil, self.deps.core.PHASE.confirmed
                    end
                end
            else
                local rr_ok, req, rr_err = pcall(self.controller.guarded_source_removal_request,
                    self.controller, index)
                if not rr_ok or not req then
                    state.removal_pending, state.bound = nil, nil
                    self:_fault_source(index, (not rr_ok and req) or rr_err or "HOST_OPERATION_FAILED")
                else
                    state.removal_pending = req
                end
            end
            if not self.faulted_sources[index] and phase ~= self.deps.core.PHASE.confirmed and
                phase ~= self.deps.core.PHASE.quarantined then
                self.guard_monitor = true
            end
        elseif phase ~= 2 then
            if phase ~= 0 then
                pcall(self.controller.quarantine_source, self.controller, index)
                self:_fault_source(index, "SOURCE_NOT_READY")
            elseif retry_ready(self.deferred_sources[index], tick, area) then
                local ok, witness, reason = pcall(self.native.inspect_source, self.native, source.id)
                if ok and witness then
                    self.deferred_sources[index] = nil
                    local b_ok, command, b_err = pcall(self.controller.begin_source, self.controller, index, witness)
                    if not b_ok or not command then
                        pcall(self.controller.quarantine_source, self.controller, index)
                        self:_fault_source(index, (not b_ok and command) or b_err or "HOST_OPERATION_FAILED")
                    else
                        self.pending = command
                        local exec_ok, executed, exec_reason = pcall(self.native.execute, self.native, command)
                        if not exec_ok or not executed then
                            local err = (not exec_ok and executed) or exec_reason or "HOST_OPERATION_FAILED"
                            self.native.pending = nil
                            self.pending = nil
                            pcall(self.controller.quarantine_source, self.controller, index)
                            self:_fault_source(index, err)
                        end
                        return
                    end
                elseif ok and (Host.DEFERRABLE[reason] or reason == "SOURCE_NOT_ALIVE") then
                    self.deferred_sources[index] = make_deferral(reason, tick, area, false)
                    sources_waiting = true
                else
                    local err = (not ok and witness) or reason or "HOST_OPERATION_FAILED"
                    pcall(self.controller.quarantine_source, self.controller, index)
                    self:_fault_source(index, err)
                end
            else
                sources_waiting = true
            end
        end
    end
    if sources_waiting then return end
    local phases, waiting = self.deps.core.PHASE, false
    for _, assignment in ipairs(assignments) do
        local phase = assignment.delivery_phase
        -- A parked reward's holder gets no other item of its name meanwhile
        -- (Adapter:set_parked): such a delivery waits as TARGET_PARKED.
        if phase == phases.parked then waiting = true
        elseif phase ~= phases.confirmed and phase ~= phases.held and phase ~= phases.kept and
            phase ~= phases.lost and phase ~= phases.quarantined then
            assert(phase == phases.pending, "DELIVERY_NOT_READY")
            if self.faulted[assignment.unit] then
                waiting = true
            else
                local deferral = self.deferred[assignment.unit]
                if retry_ready(deferral, tick, area) then
                    local ok, witness, reason = pcall(self.native.inspect_target, self.native,
                        assignment.target_id, assignment.source_id, assignment.unit)
                    if ok and witness then
                        self.deferred[assignment.unit] = nil
                        local b_ok, command, b_err = pcall(self.controller.begin_delivery, self.controller,
                            assignment.unit, witness)
                        if not b_ok or not command then
                            self:_fault_unit(assignment.unit, (not b_ok and command) or b_err or "HOST_OPERATION_FAILED")
                        else
                            self.pending = command
                            local exec_ok, executed, exec_reason = pcall(self.native.execute, self.native, command)
                            if not exec_ok or not executed then
                                local err = (not exec_ok and executed) or exec_reason or "HOST_OPERATION_FAILED"
                                self.native.pending = nil
                                self.pending = nil
                                if self.deps.storage:get(self.deps.core.G.journal) == 2 then
                                    pcall(self.controller.quarantine_delivery, self.controller)
                                end
                                self:_fault_unit(assignment.unit, err)
                                return
                            end
                            return
                        end
                    elseif ok and reason == "TARGET_GONE" then
                        self.deferred[assignment.unit] = nil
                        require_result(self.controller:lose_delivery(assignment.unit))
                        return
                    elseif ok and Host.DEFERRABLE[reason] then
                        local target_spec = self.bundle and self.bundle.fixture and self.bundle.fixture.targets and
                            self.bundle.fixture.targets[assignment.target_id]
                        local deferral_area = (not (target_spec and target_spec.handover ~= nil)) and area or nil
                        self.deferred[assignment.unit] = make_deferral(reason, tick, deferral_area, false)
                    else
                        local err = (not ok and witness) or reason or "HOST_OPERATION_FAILED"
                        self:_fault_unit(assignment.unit, err)
                    end
                end
                waiting = true
            end
        end
    end
    -- Deferred rewards keep the campaign running; nothing is placed elsewhere.
    if waiting then return end
    if self.status ~= "complete" then
        self.status = "complete"
        if self.deps.report then self.deps.report("complete") end
    end
end

function Host:poll()
    if self.status == "disabled" or self.status == "inactive" or
        (self.status == "complete" and not self.guard_monitor and not self.container_latch_monitor and
         not (self.native and self.native.owes_handover and self.native:owes_handover())) then return end
    local was_active = (self.status == "running" or self.status == "complete")
    local ok, failure = pcall(function()
        if not self.deps.world() then return end
        local tick = self.deps.tick()
        assert(type(tick) == "number" and tick >= 0 and tick < math.huge and tick == math.floor(tick), "ENGINE_TIME_UNAVAILABLE")
        if self.last_tick == nil then self.last_tick = tick; return end
        if tick <= self.last_tick then return end
        self.last_tick = tick
        self:_step(tick)
    end)
    if not ok then
        if was_active then
            if self.native then self.native.pending = nil end
            self.pending = nil
            if self.controller and self.deps.storage:get(self.deps.core.G.journal) ~= 0 then
                pcall(self.controller.quarantine_unproven, self.controller)
            end
            self:_fault_check("step:" .. tostring(failure), failure)
        else
            self:_disable(failure)
        end
    end
end

function Host:inspect()
    local result = { status = self.status, error = self.error, tick = self.last_tick, deferred = {}, faulted = {},
        faulted_sources = {}, source_guard_monitor = self.guard_monitor == true,
        container_latch_monitor = self.container_latch_monitor == true }
    for unit, deferral in pairs(self.deferred) do
        result.deferred[#result.deferred + 1] = { unit = unit, reason = deferral.reason, retry = deferral.retry }
    end
    table.sort(result.deferred, function(a, b) return a.unit < b.unit end)
    for unit, reason in pairs(self.faulted) do
        result.faulted[#result.faulted + 1] = { unit = unit, reason = reason }
    end
    table.sort(result.faulted, function(a, b) return a.unit < b.unit end)
    for source, reason in pairs(self.faulted_sources) do
        result.faulted_sources[#result.faulted_sources + 1] = { source = source, reason = reason }
    end
    table.sort(result.faulted_sources, function(a, b) return a.source < b.source end)
    if self.controller and self.controller.manifest then
        result.revision = self.controller.manifest.revision
        result.seed = self.deps.storage:get(self.deps.core.G.seed)
        result.assignments = self.controller:assignments()
    end
    if self.native and self.native.diagnostics then result.native = self.native:diagnostics() end
    return result
end

return Host
