# Loot and merchant identification

## New Game on EET (1.1.4)

Two complete EET installations on 2.7.3.0 with EEex 1.3.1 crashed during
New Game in 1.1.3, with and without Spell Revisions. While loading Eldoth,
the game processed LEAT04 and C0ARCAS1. The resref/count constructor has
two earlier branches to the instruction that sets the identified bit. The
old hook replaced that destination along with the conditional jump before
it. Both crash dumps stopped inside the replacement jump.

All three constructors now replay only the five-byte lore comparison.
The original conditional jump and direct identification entry stay intact.
Only a zero-lore, unidentified member of the current pool takes the
nonzero-lore path instead. The merchant and bag paths are unchanged.
The regression test exercises both entries and normal lore values in
addition to unknown and identified pool items.

## Current behavior (1.1.4)

The source record stays intact for assignment, suppression and receipts.
At delivery only bit 0 changes. Loot starts unknown, including quest,
treasury and corpse rewards. Merchant stock is known, even when a pre-existing
shop row was unmarked. Bags retain their stored bit. A stack has one set of
flags. A combined enemy drop starts unknown, while a player's existing stack
keeps its status.

The engine can set bit 0 again for zero-lore items in three different CItem
constructors. The area loader uses the resref/count constructor. The other
two handle item copies and records. FLPRId preserves an unset bit for resource
names in the active campaign's pool, including possible reward variants.
This also covers other copies of those names. It never clears a known item
on reload. Ordinary lore checks and identification still work. The hooks are
inactive without a selected revision. CBMID shares four display paths with
Chriz BG Modpack 630. The optional curse disguise keeps its text and gameplay
changes, while the original inventory and description artwork returns on
identification, including for previously exported campaigns.

## Isolated BG2:EE lab, 2027-01-02

BG2:EE 2.7.3.0, EEex 1.3.1, WeiDU 249. Applied the extended BG2 preset, then
used a controlled lab save seeded with the exported SoA revision (seed 7137).
The setup exercised the native delivery adapter with deterministic targets
and the ordinary save-load path, outside the character creation screen.

- An identified zero-lore scroll went onto a gibberling with bit 0 clear.
  Its death dropped the unknown scroll alongside an identified gem. A mace
  delivered to the corpse arrived unknown. A separately dropped scroll stayed
  unknown. All three remained unknown after saving and restarting the game.
- A chest received flags 3 as 2 and retained 2 after reload. A stolen robe
  arrived with 5 changed to 4. The player's zero-lore scroll stayed unknown.
- All 40 rows in one merchant were identified, including seven assignments.
  A purchased scroll stayed known. A test shop with three deliberately
  unmarked rows offered all four identified. The same rows in a bag opened
  through the inventory showed three unknown items and one known item.
- Two copies of one mace, and cursed and ordinary belts and rings, verified
  per-instance pictures. CIR was exercised alone and with component 630.
  Full EET gameplay, multiplayer and character creation were outside this run.

## Earlier behavior in 1.0.3 (historical evidence)

An item record in a CRE, ARE or STO has flags: 1 identified, 2 unstealable, 4 stolen,
8 undroppable. Mods also set other bits. Until CIR 1.0.2 a native source needed flags
0 to 3, so two rows were left out ("Native source requires an unexpired, visible
droppable item"):

- Baeloth's items (`BAELOTH.CRE`, boss loot BG1 row 6): identified and stolen (5).
- Koshi's sword `SW1H51` (`HLKOSHI.CRE`, BG2 base row 141) on Chris's test install:
  0x3E7, from a mod.

Since 1.0.3 CIR takes any flags except undroppable. The reward keeps them, as it
always kept identified and unstealable, so Baeloth's cloak arrives stolen, as it is
at Baeloth. An undroppable original stays left out: such a reward would never leave a
creature recipient. The rule is the same in the export (`native_export.py` and its
Rust port) and in the runtime (`FLPRNat.lua`, `FLPRGat.lua`).

## What the game does (EET 2.7.3.0 lab, 2026-10-24)

CIR's adapter (this change with the corpse-ground delivery) ran by hand in a BG1 area
of a lab game with CIR 1.0.2 running, with virtual sources: Baeloth's cloak `CLCK17`
with flags 5, the amulet `AMUL12` (lore 0) with 0x3E6, and 10 darts `DART11` with
flags 5.

1. **Creature.** Both reached a spawned rat through `GiveItemCreate` with their exact
   flags; the queued message already carried them. Receipts confirmed.
2. **Container.** Both reached an area container (a bag) with their exact flags;
   lootable receipts.
3. **Death drop.** Killed, the rat dropped both into a new pile. The cloak kept 5.
   The engine identified the amulet (0x3E7), as it does for every lore-0 item; its
   other bits stayed.
4. **Corpse ground.** The darts went into that pile as one entry of 10, flags 5.
   Lootable receipt.
5. **Save and load.** The container and the pile kept every flag: the cloak and the
   darts 5, the amulet 0x3E7.

A second run, from the same save, added Koshi's sword exactly as the test install's
`HLKOSHI.CRE` has it (`SW1H51`, usage counts 0/1/1, flags 0x3E7) and a lore-0
potion `POTN08` with bit 31 set (0x80000004):

6. **Creature and container.** Both reached a spawned rat and the area container
   with their exact counts and flags. The engine's item field reads bit 31 back as
   unsigned (2147483652), as CIR checks.
7. **Save and load.** The sword kept 0x3E7 in both places. The potion kept bits 31
   and 2; the engine identified it (0x80000005), as any lore-0 item.

Both times the running campaign of the lab game kept running, and the lab was
restored afterwards.

## Not covered

- What the stolen flag means in play was not tried in the lab. Going by the IESDP,
  only a shop flagged "Buy Fenced Goods" (STO flag bit 12) buys such an item.
- Shop targets were not run in the lab. A shop's new stock row gets the reward's
  flags from CIR's own hook (`FLPRShop.lua`), identified like the shop's own stock, so
  the engine does not choose them.
- EET only (its BG1 part); BG:EE and BG2:EE run the same engine version.
