-- Campaign-local identification. Delivery owns the initial bit (FLPRNat and
-- FLPRShop). Copies and deserialization must not undo it for zero-lore loot.
-- Only the active campaign's pool is consulted, never a live inventory scan.
local Site=...
local Id={}
Id.__index=Id
local SITES={'id_copy','id_record','id_area','id_store'}
local display={
    {key='art_Inventory',name='Inventory',itemRegister='rdi',fieldOffset=58,mapOffset=0},
    {key='art_Ground',name='Ground',itemRegister='rdi',fieldOffset=68,mapOffset=8},
    {key='art_LuaIcon',name='LuaIcon',itemRegister='rbx',fieldOffset=58,mapOffset=0},
    {key='art_LuaPicture',name='LuaPicture',itemRegister='rbx',fieldOffset=88,mapOffset=16},
}

-- Unmarshal selects before CRE/ARE records are constructed. The immutable
-- zero-terminated list stays valid across reloads of the same revision.
function Id:register(bundle)
    local revision=bundle.manifest.revision
    if self.tables[revision] then return end
    local refs={}
    for _,source in pairs(bundle.fixture.sources) do
        if source.payload then refs[source.payload.resref]=true end
    end
    local rules=bundle.manifest.randomization
    for _,rule in pairs(rules and rules.sources or {}) do
        for _,name in ipairs(rule.reward_variants or {}) do refs[name]=true end
    end
    local names={}
    for name in pairs(refs) do names[#names+1]=name end
    table.sort(names)
    local api=self.api
    local ptr=assert(api.EEex_Malloc((#names+1)*8),'IDENTIFICATION_ALLOC_FAILED')
    for i,name in ipairs(names) do
        for j=1,8 do
            local b=name:byte(j) or 0
            -- Match the native case fold on both sides, including NUL padding.
            if math.floor(b/32)%2==0 then b=b+32 end
            api.EEex_WriteU8(ptr+(i-1)*8+j-1,b)
        end
    end
    api.EEex_Write64(ptr+#names*8,0)
    self.tables[revision]=ptr
end

function Id:select(revision)
    local ptr=self.tables[revision]
    self.api.EEex_Write64(self.active,ptr or 0)
    self.api.EEex_Write64(self.art,(ptr or (CBMID_State and CBMID_State.global)) and 1 or 0)
end

-- Fall-through normally ORs IDENTIFIED for zero lore. Only bypass that OR
-- for an explicitly unknown member. Containers on area reload use the
-- resref + counts constructor, while CRE records and item copies use their
-- own constructors. Ordinary player identification remains untouched.
-- Earlier resource checks branch straight to the OR itself, for example
-- while the engine reads an EFF through a temporary item during New Game.
-- Hook only the five-byte lore comparison. Keep both JNE and OR in place.
-- For an unknown pool member only, clear ZF (bit 6 of the saved flags)
-- so the original JNE skips identification, just as for nonzero lore.
local function preserve(active)
    return string.format([[
        jnz cir_done
        pushfq
        push rax
        push rdx
        test byte ptr [rbx+0x24], 1
        jnz cir_normal
        mov rax, %.0f
        mov rax, [rax]
        test rax, rax
        jz cir_normal
        mov rdx, 0x2020202020202020
        or rdx, [rbx+0x10]
    cir_find:
        cmp qword ptr [rax], 0
        je cir_normal
        cmp rdx, [rax]
        je cir_unknown
        add rax, 8
        jmp cir_find
    cir_unknown:
        and qword ptr [rsp+16], -65
    cir_normal:
        pop rdx
        pop rax
        popfq
    cir_done:
    ]],active)
end

-- GetItem tests for type 5 after applying zero-lore / infinite-stock
-- identification. A bag keeps the stored bit. Real merchant stock, including
-- stock which predated CIR, must be known both in the UI and on purchase.
local function store(active,bag)
    local label=bag and 'cir_bag_done' or 'cir_shop_done'
    return string.format([[
        pushfq
        push rax
        mov rax, %.0f
        cmp qword ptr [rax], 0
        je %s
        %s
    %s:
        pop rax
        popfq
    ]],active,label,bag and [[
        test byte ptr [rbp+0x10], 1
        jnz cir_bag_done
        and byte ptr [rdi+0x24], 0xFE
    ]] or 'or byte ptr [rdi+0x24], 1',label)
end

function Id.install(api,art)
    Site.check_layout(api,'identification','IDENTIFICATION')
    local sites={}
    for _,key in ipairs(SITES) do
        local address=Site.locate(api,key,'IDENTIFICATION')
        local saved={}
        local size=key=='id_store' and 6 or 5
        for i=0,size-1 do saved[i+1]=api.EEex_ReadU8(address+i) end
        sites[key]={address=address,saved=saved}
    end
    for _,h in ipairs(display) do
        local spec=Site.SPECS[h.key]
        h.callOffset=spec.at
        h.pattern=spec.pattern:sub(1,2*spec.at)
    end
    local active=assert(api.EEex_Malloc(16),'IDENTIFICATION_ALLOC_FAILED')
    local self=setmetatable({api=api,active=active,art=active+8,tables={}},Id)
    self:select(nil)
    api.EEex_DisableCodeProtection()
    local ok,err=pcall(function()
        for _,key in ipairs({'id_copy','id_record','id_area'}) do
            api.EEex_HookAfterRestore(sites[key].address,0,5,5,{preserve(active)})
        end
        api.EEex_HookConditionalJump(sites.id_store.address,0,{store(active,false)},{store(active,true)})
    end)
    api.EEex_EnableCodeProtection()
    if ok then
        ok,err=pcall(art.install,{schema=1,hooks=display},self.art,function(h)
            return Site.locate(api,h.key,'IDENTIFICATION')
        end)
    end
    if not ok then
        api.EEex_DisableCodeProtection()
        for _,site in pairs(sites) do
            for i,b in ipairs(site.saved) do api.EEex_WriteU8(site.address+i-1,b) end
        end
        api.EEex_EnableCodeProtection()
        api.EEex_Free(active)
        error(err,0)
    end
    return self
end
return Id
