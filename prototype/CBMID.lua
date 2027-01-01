-- Generic artwork for unidentified item *instances*. Never edits an ITM, TLK,
-- saved item, or the CItem itself.
CBMID = {}
local M = CBMID
local fields = {"inventory", "ground", "picture"}
local expected = {
    Inventory = {"rdi", 58, 0}, Ground = {"rdi", 68, 8},
    LuaIcon = {"rbx", 58, 0}, LuaPicture = {"rbx", 88, 16},
}

-- Shared by Chriz BG Modpack 630 and Chriz Item Randomiser. Both packages
-- install this file at the same path. The first bootstrap owns the four calls.
-- Only stock resource names, never a donor item's potentially unique artwork.
local function art(inventory, ground, picture)
    return {inventory=inventory, ground=ground, picture=picture}
end
M.types = {
    [0] = art("IBAG02", "GSACK01", "CBAG02"),
    [1] = art("IAMUL02", "GAMUL02", "CAMUL02"),
    [2] = art("ILEAT01", "GLEAT01", "CLEAT01"),
    [3] = art("IBELT01", "GBELT01", "CBELT01"),
    [4] = art("IBOOT01", "GBOOT01", "CBOOT01"),
    [5] = art("IAROW01", "GAROW01", "CAROW01"),
    [6] = art("IBRAC05", "GBRAC01", "CBRAC05"),
    [7] = art("1HELM01", "GHELM01", "CHELM01"),
    [8] = art("IMISC4B", "GMISC83", "CMISC4B"),
    [9] = art("IPOTN08", "GPOTN01", "CPOTN02"),
    [10] = art("IRING01", "GRING01", "CRING01"),
    [11] = art("ISCRL02", "GSCRL01", "CSCRL01"),
    [12] = art("ISHLDS01", "GSSHLD", "CSHLD25"),
    [13] = art("IGBER01", "GBULL01", "CGBER01"),
    [14] = art("IBULL01", "GBULL03", "CBULL01"),
    [15] = art("IBOW03", "GBOW01", "CBOW03"),
    [16] = art("IDAGG01", "GDAGG01", "CDAGG01"),
    [17] = art("IBLUN04", "GBLUN06", "CBLUN05"),
    [18] = art("ISLNG01", "GSLNG01", "CSLNG01"),
    [19] = art("ISW1H07", "GSW1H07", "CSW1H07"),
    [20] = art("ISW1H04", "GSW1H01", "CSW1H04"),
    [21] = art("IHAMM01", "GHAMM01", "CHAMM01"),
    [22] = art("IBLUN06", "GBLUN06", "CBLUN06"),
    [23] = art("IBLUN02", "GBLUN06", "CBLUN02"),
    [24] = art("IDART01", "GDART01", "CDART01"),
    [25] = art("IAX1H01", "GAX1H01", "CAX1H01"),
    [26] = art("ISTAF01", "GSTAF01", "CSTAF01"),
    [27] = art("IXBOW01", "GXBOW01", "CXBOW01"),
    [28] = art("IBRAC05", "GBRAC01", "CBRAC05"),
    [29] = art("ISPER01", "GSPER01", "CSPER01"),
    [30] = art("IHALB01", "GHALB01", "CHALB01"),
    [31] = art("IBOLT01", "GBOLT01", "CBOLT01"),
    [32] = art("ICLCK01", "GCLCK01", "CCLCK01"),
    [33] = art("IMISC07", "GTREAS01", "CMISC07"),
    [34] = art("IMISC16", "GGEM01", "CMISC16"),
    [35] = art("IWAND03", "GWAND01", "CWAND03"),
    [36] = art("IBAG02", "GSACK01", "CBAG02"),
    [37] = art("IBOOK01", "GBOOK01", "CBOOK09"),
    [50] = art("ISCRL02", "GSCRL01", "CSCRL01"),
    [56] = art("IPOTN08", "GPOTN01", "CPOTN02"),
    [72] = art("1HELM01", "GHELM01", "CHELM01"),
}
M.fallback = M.types[0] -- a closed pouch, also for custom categories

-- An ITM category is broader than the physical kind. Classify using the
-- equipment animation (0x22) or weapon proficiency (0x31), never the curse,
-- enchantment, text, unique icon or resource name. First match wins.
local function animation(code)
    return {0x22, "word", code:byte(1) + 256 * code:byte(2)}
end
local function proficiency(id) return {0x31, "byte", id} end
local variants = {
    {2, art("ICLCK09", "GCLCK02", "CCLCK09"), animation("1W"), animation("2W"), animation("3W"), animation("4W")}, -- robe
    {2, art("ICHAN01", "GCHAN01", "CCHAN01"), animation("3A")}, -- chain / splint
    {2, art("IPLAT01", "GPLAT01", "CPLAT01"), animation("4A")}, -- plate
    {12, art("ISHLDB01", "GBSHLD", "1CSHLDB1"), animation("C4"), animation("D1")}, -- buckler
    {12, art("ISHLDM01", "GMSHLD", "CSHLD03"), animation("C1"), animation("C3"), animation("C5"), animation("C7"), animation("D3")}, -- medium shield
    {12, art("ISHLDL01", "GLSHLD", "CSHLD30"), animation("C2"), animation("C6"), animation("D4")}, -- large shield
    {15, art("IBOW05", "GBOW02", "CBOW05"), proficiency(105), animation("BS")}, -- shortbow
    {17, art("IBLUN01", "GBLUN01", "CBLUN01"), proficiency(115), animation("CL")}, -- club
    {19, art("ISW1H46", "GSW1H07", "CSW1H46"), proficiency(95)}, -- wakizashi
    {20, art("ISW1H01", "GSW1H01", "CSW1H01"), proficiency(89)}, -- bastard sword
    {20, art("ISW2H01", "GSW2H01", "CSW2H01"), proficiency(93)}, -- two-handed sword
    {20, art("ISW1H43", "GSW1H01", "CSW1H43"), proficiency(94)}, -- katana
    {20, art("ISW1H20", "GSW1H01", "CSW1H20"), animation("SC")}, -- scimitar
    {20, art("ISW1H48", "GSW1H01", "CSW1H48"), proficiency(95)}, -- ninja-to
}
M.variants = variants

local function checkArt(art)
    assert(type(art) == "table", "Missing generic artwork")
    for _, key in ipairs(fields) do
        local value = art[key]
        assert(type(value) == "string" and #value <= 8
            and (value == "" or value:match("^[%w_#%-]+$")), "Invalid BAM reference: " .. key)
        if key == "inventory" then assert(value ~= "", "Missing inventory artwork") end
    end
end

function M.validate(config)
    assert(type(config) == "table" and config.schema == 1, "Unsupported artwork configuration")
    checkArt(M.fallback)
    assert(type(config.hooks) == "table", "Incomplete configuration")
    for _, variant in ipairs(variants) do checkArt(variant[2]) end
    local maxType = 0
    for itemType, art in pairs(M.types) do
        assert(type(itemType) == "number" and itemType % 1 == 0
            and itemType >= 0 and itemType <= 65535, "Invalid item type")
        checkArt(art)
        maxType = math.max(maxType, itemType)
    end
    assert(#config.hooks == 4, "All four display hooks are required")
    local seen = {}
    for _, hook in ipairs(config.hooks) do
        local spec = expected[hook.name]
        assert(spec and not seen[hook.name], "Invalid or duplicate display hook")
        seen[hook.name] = true
        assert(hook.itemRegister == spec[1] and hook.fieldOffset == spec[2]
            and hook.mapOffset == spec[3], "Unexpected display hook layout")
        assert(type(hook.pattern) == "string" and hook.pattern:match("^%x+$")
            and #hook.pattern % 2 == 0 and #hook.pattern >= 20
            and hook.callOffset == #hook.pattern / 2, "Invalid display hook signature")
    end
    return maxType
end

-- This small stub runs without Lua callbacks or resource lookups during paint.
-- R8 is the input CResRef pointer for the native copy call. Every other
-- register and the flags are preserved, including on the identified path.
function M.assembly(hook, buffer, maxType, active)
    local code = {}
    local function emit(line, ...) code[#code+1] = string.format(line, ...) end
    emit("pushfq\npush rax\ntest byte ptr [%s+0x24], 1\njnz cbmid_keep", hook.itemRegister)
    if active then
        emit("mov rax, %.0f\ncmp qword ptr [rax], 0\nje cbmid_keep", active)
    end
    emit("movzx eax, word ptr [r8-%d]", hook.fieldOffset - 0x1C)
    emit("cmp eax, %d\nja cbmid_fallback", maxType)
    for i, variant in ipairs(variants) do
        emit("cmp eax, %d\njne cbmid_next%d", variant[1], i)
        for j = 3, #variant do
            local match = variant[j]
            emit("cmp %s ptr [r8-%d], %d", match[2], hook.fieldOffset - match[1], match[3])
            emit("je cbmid_variant%d", i)
        end
        emit("cbmid_next%d:", i)
    end
    emit("inc eax\njmp cbmid_selected")
    for i = 1, #variants do
        emit("cbmid_variant%d:\nmov eax, %d\njmp cbmid_selected", i, maxType + 1 + i)
    end
    emit([[
    cbmid_fallback:
        xor eax, eax
    cbmid_selected:
        shl rax, 5
        mov r8, %.0f
        add r8, rax
    cbmid_keep:
        pop rax
        popfq
    ]], buffer + hook.mapOffset)
    return table.concat(code, "\n")
end

function M.install(config, active, locate)
    -- Component 630 enables the same display globally. If its bootstrap runs
    -- after CIR, promote the existing hooks without installing a second set.
    if CBMID_State and CBMID_State.installed then
        if not active and CBMID_State.enabled then
            EEex_Write64(CBMID_State.enabled, 1)
            CBMID_State.global = true
        end
        return false
    end
    assert(EEex_Active, "Generic unidentified artwork requires EEex / InfinityLoader")
    for _, name in ipairs({"EEex_TryLabel", "EEex_ReadU8", "EEex_Read32", "EEex_WriteU8",
        "EEex_Malloc", "EEex_Free", "EEex_WriteLString", "EEex_HookBeforeCallWithLabels",
        "EEex_DisableCodeProtection", "EEex_EnableCodeProtection"}) do
        assert(type(_G[name]) == "function", "Required EEex API is missing: " .. name)
    end
    assert(EEex_HookIntegrityWatchdogRegister and EEex_HookIntegrityWatchdogRegister.R8,
        "Required EEex hook support is missing")
    local maxType = M.validate(config)
    local hooks, target, addresses = {}, nil, {}
    -- Check *all* hook sites before allocating or modifying native code. This
    -- rejects stale loader addresses and another mod already owning a site.
    for _, hook in ipairs(config.hooks) do
        local address = locate and locate(hook) or EEex_TryLabel("CBMID::" .. hook.name)
        assert(type(address) == "number" and address > hook.callOffset
            and not addresses[address], "Missing or duplicate display address: " .. hook.name)
        addresses[address] = true
        for i = 1, #hook.pattern, 2 do
            assert(EEex_ReadU8(address - hook.callOffset + (i - 1) / 2)
                == tonumber(hook.pattern:sub(i, i + 1), 16),
                "Unsupported or modified display code: " .. hook.name)
        end
        assert(EEex_ReadU8(address) == 0xE8, "Display call already changed: " .. hook.name)
        local callTarget = address + 5 + EEex_Read32(address + 1)
        assert(not target or target == callTarget, "Display copy targets do not match")
        target = callTarget
        local saved = {}
        for i = 0, 4 do saved[i + 1] = EEex_ReadU8(address + i) end
        hooks[#hooks + 1] = {definition = hook, address = address, saved = saved}
    end
    -- Entry 0 is the fallback; type N lives at entry N+1. Unknown/custom
    -- types are bounded before indexing and never reveal the original icon.
    local buffer = EEex_Malloc((maxType + 2 + #variants) * 32)
    assert(type(buffer) == "number" and buffer > 0, "Could not allocate generic artwork")
    local ok, err = pcall(function()
        for itemType = -1, maxType + #variants do
            local art = itemType > maxType and variants[itemType - maxType][2]
                or M.types[itemType] or M.fallback
            for index, key in ipairs(fields) do
                local padded = art[key] .. string.rep("\0", 8 - #art[key])
                EEex_WriteLString(buffer + (itemType + 1) * 32 + (index - 1) * 8, padded, 8)
            end
        end
    end)
    if not ok then EEex_Free(buffer); error(err) end

    EEex_DisableCodeProtection()
    ok, err = pcall(function()
        for _, hook in ipairs(hooks) do
            EEex_HookBeforeCallWithLabels(hook.address, {
                {"hook_integrity_watchdog_ignore_registers", {EEex_HookIntegrityWatchdogRegister.R8}},
            }, {M.assembly(hook.definition, buffer, maxType, active)})
        end
    end)
    if not ok then
        -- Startup is synchronous. Restore all original call bytes before any
        -- game screen can execute a partially installed set of hooks.
        for _, hook in ipairs(hooks) do
            for i = 1, 5 do EEex_WriteU8(hook.address + i - 1, hook.saved[i]) end
        end
    end
    EEex_EnableCodeProtection()
    if not ok then EEex_Free(buffer); error(err) end
    -- Keep this process-owned buffer for the hooks' lifetime; no game object
    -- pointers or campaign-specific data are retained across loads.
    CBMID_State = {installed = true, buffer = buffer, enabled = active, global = not active}
    return true
end

return M
