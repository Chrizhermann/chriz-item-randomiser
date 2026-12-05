-- Installed by cir.tp2, which points the user interface's New Game, Create Party,
-- character import, character acceptance and multiplayer New Game / Start calls
-- here, in UI.MENU and in other menu and Lua files. Loaded by the engine
-- itself, also without EEex. Without an applied configuration
-- (randomiser-campaigns/next.lua) the calls go straight to the engine. With one,
-- they run through the campaign runtime (M_FLPR.lua, which EEex loads). Whenever a
-- new adventure cannot be randomised, the player is told why and chooses between
-- starting it without randomised items and cancelling; it never starts
-- unrandomised silently.
local NEXT = "randomiser-campaigns/next.lua"

-- English fallbacks (languages/english/in-game.tra @1700-@1706). The installed
-- M_FLPRTX.lua maps the same keys to the strings the installer added to the
-- game text in the language chosen at installation.
local FALLBACK = {
    not_running = "Chriz Item Randomiser is set up but not running. "
        .. "Start the game with InfinityLoader.exe to randomise this adventure.",
    unsupported = "Chriz Item Randomiser does not support this game version yet. "
        .. "Details: randomiser-campaigns/last-error.txt",
    other_campaign = "Chriz Item Randomiser's settings have nothing to randomise in this campaign.",
    setup_failed = "Chriz Item Randomiser could not randomise this adventure. "
        .. "Details: randomiser-campaigns/last-error.txt",
    start_plain = "Start without randomiser",
    ready = "Tymora has scattered the treasures of the Realms anew.",
    stopped = "Chriz Item Randomiser stopped working in this adventure. Items it has not placed yet may be "
        .. "missing. Details: randomiser-campaigns/last-error.txt",
}

function FLPRUI_Text(key)
    local refs = FLPR_TEXT
    local ref = type(refs) == "table" and refs[key]
    if type(ref) == "number" and ref >= 0 and type(Infinity_FetchString) == "function" then
        local text = Infinity_FetchString(ref)
        if type(text) == "string" and text ~= "" then return text end
    end
    return FALLBACK[key] or key
end

-- New Game and Import close their start menu before they call here (the stock
-- START_SP pops itself), so a popup they show stands alone. Its Cancel opens
-- the start screen's menus again as the engine does when the start screen
-- returns: START, whose onOpen opens START_SP, START_MP or START_MAIN for the
-- engine state (BG:EE and EET pop START there, BG2:EE keeps it below).
local START_MENUS = { "START_SP", "START_MP", "START_MAIN" }
local cancel_context = nil

local function reopen_start()
    for _, name in ipairs(START_MENUS) do
        if Infinity_IsMenuOnStack(name) then return end
    end
    if Infinity_IsMenuOnStack("START") then Infinity_PopMenu("START") end
    Infinity_PushMenu("START")
end

-- CHARGEN_DIFFICULTY pops CHARGEN_DIFFICULTY, CONNECTION_NEWORSAVED,
-- CONNECTION_CREATE and CONNECTION before calling connectionScreen:OnNewGameButtonClick(),
-- so Cancel from that popup must open CONNECTION again.
local function reopen_connection()
    if not Infinity_IsMenuOnStack("CONNECTION") then Infinity_PushMenu("CONNECTION") end
end

local function start_cancel()
    if type(Infinity_IsMenuOnStack) ~= "function" or type(Infinity_PushMenu) ~= "function" then
        return nil
    end
    if cancel_context == "start" and type(Infinity_PopMenu) == "function" then
        return reopen_start
    end
    if cancel_context == "connection" then
        return reopen_connection
    end
end

-- Explains why this adventure cannot be randomised. The engine's own popup
-- offers "Start without randomiser" (start_plain) and Cancel, which returns to
-- the start screen's menus or, in character creation, to character creation.
function FLPRUI_Ask(key, start_plain)
    local text = FLPRUI_Text(key)
    if type(popup2Button) ~= "function" or type(uiStrings) ~= "table" then
        -- A UI without the stock popup: refuse rather than start unrandomised.
        error(text, 0)
    end
    uiStrings.FLPR_POPUP = text
    uiStrings.FLPR_START_PLAIN = FLPRUI_Text("start_plain")
    popup2Button("FLPR_POPUP", "FLPR_START_PLAIN", start_plain, "CANCEL_BUTTON", start_cancel())
end

-- Shows a message in the engine's info popup (util.lua's popupInfo), which the
-- player closes with Done. False when this user interface has no such popup.
function FLPRUI_TellText(message)
    if type(popupInfo) ~= "function" or type(uiStrings) ~= "table" then return false end
    uiStrings.FLPR_INFO = message
    popupInfo("FLPR_INFO")
    return true
end

function FLPRUI_Tell(key)
    return FLPRUI_TellText(FLPRUI_Text(key))
end

-- Runs a call under a popup cancel context ("start" or "connection"); popups it
-- shows (also the runtime's) get the matching Cancel callback.
local function with_cancel_context(context, call, ...)
    local previous = cancel_context
    cancel_context = context
    local ok, result = pcall(call, ...)
    cancel_context = previous
    if not ok then error(result, 0) end
    return result
end

local function configured()
    if type(io) == "table" and type(io.open) == "function" then
        local file = io.open(NEXT, "rb")
        if not file then return false end
        file:close()
        return true
    end
    -- The engine's own Lua has no io library. A configuration that exists but
    -- does not compile still counts, so the runtime reports it.
    if type(loadfile) ~= "function" then return false end
    local chunk, failure = loadfile(NEXT)
    return chunk ~= nil or not tostring(failure):find("cannot open", 1, true)
end

local function runtime(name)
    if type(FLPR) == "table" and type(FLPR[name]) == "function" then return FLPR[name] end
end

-- Mods built on DavidW's SFO library (SCS, IWDification) can send character
-- acceptance (and related UI calls) through their dispatcher, dwSystemCall,
-- whose default function (m_dw_osd.lua) calls the engine. The installer points
-- direct calls here; such a mod installed later writes the file anew, so a new
-- adventure points any matching default here again.
local hook_sfo_dispatcher

local function unpack_call(fn, arguments, count)
    return fn((unpack or table.unpack)(arguments, 1, count))
end

local function call_start(runtime_name, context, engine_call, ...)
    if not configured() then return engine_call(...) end
    hook_sfo_dispatcher()
    local handler = runtime(runtime_name)
    if not handler then
        local count, arguments = select("#", ...), { ... }
        return with_cancel_context(context, FLPRUI_Ask, "not_running", function()
            return unpack_call(engine_call, arguments, count)
        end)
    end
    return with_cancel_context(context, handler, ...)
end

local function call_confirm(runtime_name, engine_call, ...)
    if configured() then
        hook_sfo_dispatcher()
        local handler = runtime(runtime_name)
        if handler then return handler(...) end
    end
    return engine_call(...)
end

function FLPRUI_NewGame(...)
    return call_start("NewGame", "start", function(...) return startEngine:OnNewGameButtonClick(...) end, ...)
end

function FLPRUI_CreateParty(...)
    return call_start("CreateParty", "start", function(...) return startEngine:OnCreatePartyButtonClick(...) end, ...)
end

function FLPRUI_ImportCharacter(...)
    return call_start("ImportCharacter", "start", function(...) return startEngine:OnImportCharacterButtonClick(...) end, ...)
end

function FLPRUI_AcceptCharacter(...)
    return call_confirm("AcceptCharacter", function(...) return createCharScreen:AcceptCharacter(...) end, ...)
end

function FLPRUI_CreatePartyDone(...)
    return call_confirm("CreatePartyDone", function(...) return createPartyScreen:OnDoneButtonClick(...) end, ...)
end

function FLPRUI_MultiplayerNewGame(...)
    return call_start("MultiplayerNewGame", "connection",
        function(...) return connectionScreen:OnNewGameButtonClick(...) end, ...)
end

function FLPRUI_MultiplayerDone(...)
    return call_confirm("MultiplayerDone", function(...) return multiplayerScreen:OnMainDoneButtonClick(...) end, ...)
end

local function sfo_accept(difficulty)
    return FLPRUI_AcceptCharacter(difficulty)
end

local SFO_ADAPTERS = {
    ["createCharScreen:AcceptCharacter"] = sfo_accept,
    ["startEngine:OnNewGameButtonClick"] = FLPRUI_NewGame,
    ["startEngine:OnCreatePartyButtonClick"] = FLPRUI_CreateParty,
    ["startEngine:OnImportCharacterButtonClick"] = FLPRUI_ImportCharacter,
    ["createPartyScreen:OnDoneButtonClick"] = FLPRUI_CreatePartyDone,
    ["connectionScreen:OnNewGameButtonClick"] = FLPRUI_MultiplayerNewGame,
    ["multiplayerScreen:OnMainDoneButtonClick"] = FLPRUI_MultiplayerDone,
}

hook_sfo_dispatcher = function()
    local defaults = rawget(_G, "dwSystemCallDefault")
    if type(defaults) ~= "table" then return end
    for key, adapter in pairs(SFO_ADAPTERS) do
        if type(defaults[key]) == "function" then defaults[key] = adapter end
    end
end
