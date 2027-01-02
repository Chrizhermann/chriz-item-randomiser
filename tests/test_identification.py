"""Run the actual identification hook bodies and model their native branches."""
from pathlib import Path
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tests"), str(ROOT / "work/source-gate-20260927/analysis-deps")]
import engine_sites
from keystone import Ks, KS_ARCH_X86, KS_MODE_64
from lupa.lua51 import LuaRuntime as Lua51
from lupa.lua53 import LuaRuntime as Lua53
from lupa.luajit21 import LuaRuntime as LuaJIT
from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_PROT_READ
from unicorn import x86_const as reg

IMAGE, HEAP = 0x140000000, 0x123450000
CODE, STACK, ITEM, ROW = 0x100000, 0x200000, 0x300000, 0x400000
RUNTIME = (ROOT / "prototype/FLPRId.lua").read_text()
ART = (ROOT / "prototype/CBMID.lua").read_text()
SETUP = engine_sites.ENGINE_LUA + """
local site=...
memory, hooks, display = {}, {}, {}
local nextptr=0x123450000
EEex_Active=true
EEex_HookIntegrityWatchdogRegister={R8=8}
function EEex_WriteU8(a,v) memory[a]=v end
function EEex_ReadU8(a) return assert(memory[a]) end
function EEex_Read32(a)
    local v=0
    for i=3,0,-1 do v=v*256+memory[a+i] end
    return v
end
function EEex_Write64(a,v)
    for i=0,7 do memory[a+i]=v%256; v=math.floor(v/256) end
end
function EEex_WriteLString(a,v,n) for i=1,n do memory[a+i-1]=v:byte(i) end end
function EEex_Malloc(n) local p=nextptr; nextptr=p+n;return p end
function EEex_Free(a) end
function EEex_DisableCodeProtection() assert(not writable); writable=true end
function EEex_EnableCodeProtection() assert(writable); writable=false end
function EEex_HookAfterRestore(a,delay,size,resume,body)
    assert(writable and delay==0 and size==5 and resume==5)
    hooks[a]={size,body[1]}
    for i=0,4 do memory[a+i]=144 end
    if failure==a then error("interrupted installation") end
end
function EEex_HookConditionalJump(a,n,fail,success)
    assert(writable)
    hooks[a]={n,fail[1],success[1]}
    for i=0,5 do memory[a+i]=144 end
    if failure==a then error("interrupted installation") end
end
function EEex_HookBeforeCallWithLabels(a,labels,asm) assert(writable);display[a]=asm[1] end
engine_image(_G,0x140000000,EEex_WriteU8)
for key,spec in pairs(site.SPECS) do
    if key:match("^art_") then
        local a=site.locate(_G,key,"TEST")-spec.at
        for pair in spec.pattern:sub(1,spec.at*2):gmatch("..") do
            EEex_WriteU8(a,tonumber(pair,16)); a=a+1
        end
    end
end
"""
REGISTER = """
id=Id.install(_G,CBMID)
local bundle={manifest={revision='one',randomization={sources={
    a={reward_variants={'variant1','new'}},b={}}}},
    fixture={sources={a={payload={resref='scrl2d'}},b={payload={resref='12345678'}}}}}
id:register(bundle)
local first=id.tables.one
id:register(bundle)
assert(id.tables.one==first)
id:register({manifest={revision='two'},fixture={sources={x={payload={resref='extra'}}}}})
"""


def runtime(backend):
    lua = backend(unpack_returned_tuples=True)
    lua.globals().Id = engine_sites.load(lua, RUNTIME)
    lua.execute(ART)
    lua.execute(SETUP, engine_sites.site(lua))
    return lua


def address(key):
    return IMAGE + engine_sites.SITES_266[key][0]


def execute(g, key, name, flags, bag=False, recorded=0, *, lore=0, direct=False):
    hook = g.hooks[address(key)]
    if key == "id_store":
        assert hook[1] == 0
        asm = hook[3 if bag else 2]
    else:
        # Model the original OR entry as well as the ordinary lore path.
        assert hook[1] == 5
        site = address(key)
        tail = bytes(g.memory[site + i] for i in range(5, 11))
        assert tail == bytes.fromhex("7504834b2401")
        asm = "cmp word ptr [rcx+0x42], 0\n" + hook[2] + "\nnop"
    code, _ = Ks(KS_ARCH_X86, KS_MODE_64).asm(asm, CODE)
    start = CODE
    if key != "id_store":
        if direct:
            start += len(code) + 2
        code.extend(tail)
    machine = Uc(UC_ARCH_X86, UC_MODE_64)
    for p in (CODE, STACK, ITEM, ROW, HEAP):
        machine.mem_map(p, 4096)
    machine.mem_write(CODE, bytes(code))
    machine.mem_write(HEAP, bytes(g.memory[HEAP + i] or 0 for i in range(4096)))
    machine.mem_write(ITEM + 0x10, name.encode("ascii").ljust(8, b"\0"))
    machine.mem_write(ITEM + 0x24, struct.pack("<I", flags))
    machine.mem_write(ROW + 0x10, struct.pack("<I", recorded))
    machine.mem_write(ROW + 0x42, struct.pack("<H", lore))
    for p in (HEAP, ROW):
        machine.mem_protect(p, 4096, UC_PROT_READ)
    registers = {reg.UC_X86_REG_RCX: ROW, reg.UC_X86_REG_RBX: ITEM, reg.UC_X86_REG_RDI: ITEM, reg.UC_X86_REG_RBP: ROW,
                 reg.UC_X86_REG_RSP: STACK + 0x800, reg.UC_X86_REG_RAX: 0x123456789,
                 reg.UC_X86_REG_RDX: 0xABCDEF123, reg.UC_X86_REG_EFLAGS: 0xAD7}
    for r, value in registers.items():
        machine.reg_write(r, value)
    machine.emu_start(start, CODE + len(code), count=1000)
    assert machine.reg_read(reg.UC_X86_REG_RIP) == CODE + len(code)
    for r, value in registers.items():
        if r != reg.UC_X86_REG_EFLAGS:
            assert machine.reg_read(r) == value
    return struct.unpack("<I", machine.mem_read(ITEM + 0x24, 4))[0]


class IdentificationTests(unittest.TestCase):
    def test_campaign_selection_and_display(self):
        for backend in (Lua51, Lua53, LuaJIT):
            with self.subTest(backend=backend):
                lua = runtime(backend)
                lua.execute(REGISTER)
                g = lua.globals()
                self.assertEqual(len(list(g.display)), 4)
                self.assertEqual(g.memory[g.id.art], 0)
                self.assertFalse(g.writable)
                lua.execute("id:select('one')")
                self.assertEqual(g.memory[g.id.art], 1)
                lua.execute("id:select('missing')")
                self.assertEqual(g.memory[g.id.art], 0)
                lua.execute("CBMID.install({});id:select(nil)")
                self.assertEqual(g.memory[g.id.art], 1)
                self.assertEqual(g.memory[g.id.active], 0)
                self.assertEqual(len(list(g.display)), 4)

    def test_no_partial_install_on_failure(self):
        for fail in ("id_copy", "id_record", "id_area", "id_store", "art_Ground"):
            with self.subTest(fail=fail):
                lua = runtime(LuaJIT)
                g = lua.globals()
                g.failure = address(fail)
                if fail == "art_Ground":
                    g.memory[g.failure] = 0
                before = {a: v for a, v in g.memory.items() if a >= IMAGE}
                with self.assertRaises(Exception):
                    lua.execute(REGISTER)
                self.assertFalse(g.writable)
                self.assertEqual(before, {a: v for a, v in g.memory.items() if a >= IMAGE})
                self.assertIsNone(g.CBMID_State)

    def test_zero_lore_copies_creatures_and_area_reload(self):
        lua = runtime(LuaJIT)
        lua.execute(REGISTER)
        for key in ("id_copy", "id_record", "id_area"):
            with self.subTest(key=key):
                for revision, source, expected in [
                        (None, "scrl2d", 5), ("one", "ScRl2D", 4), ("one", "12345678", 4),
                        ("one", "VARIANT1", 4), ("one", "new", 4), ("one", "scrl2", 5),
                        ("two", "scrl2d", 5), ("two", "EXTRA", 4), (None, "EXTRA", 5)]:
                    g = lua.globals()
                    g.id.select(g.id, revision)
                    self.assertEqual(execute(g, key, source, 4), expected)
                    self.assertEqual(execute(g, key, source, 0x3E7), 0x3E7)

    def test_direct_identification_entry_and_nonzero_lore(self):
        lua = runtime(LuaJIT)
        lua.execute(REGISTER)
        g = lua.globals()
        for key in ("id_copy", "id_record", "id_area"):
            self.assertEqual(execute(g, key, "C0ARCAS1", 4, direct=True), 5)
        lua.execute("id:select('one')")
        for key in ("id_copy", "id_record", "id_area"):
            with self.subTest(key=key):
                self.assertEqual(execute(g, key, "scrl2d", 4, direct=True), 5)
                self.assertEqual(execute(g, key, "other", 4, lore=10), 4)
                self.assertEqual(execute(g, key, "scrl2d", 4, lore=10), 4)
                self.assertEqual(execute(g, key, "other", 0x3E7, lore=1), 0x3E7)

    def test_merchant_and_bag_have_different_rules(self):
        lua = runtime(LuaJIT)
        lua.execute(REGISTER)
        g = lua.globals()
        self.assertEqual(execute(g, "id_store", "other", 6), 6)
        lua.execute("id:select('one')")
        for flags in (0, 1, 4, 5, 0x3E6, 0x80000002):
            self.assertEqual(execute(g, "id_store", "other", flags), flags | 1)
            self.assertEqual(execute(g, "id_store", "scrl2d", flags | 1, True, flags), flags)
        lua.execute("id:select(nil)")
        self.assertEqual(execute(g, "id_store", "scrl2d", 1, True, 0), 1)
