# Chriz Item Randomiser (CIR)

> By Christopher Hermann, built on [Item Randomiser](https://github.com/FredrikLindgren/randomiser)
> by Fredrik Lindgren (Wisp)

Chriz Item Randomiser shuffles where items are found across **Baldur's Gate**, anew for every
adventure you start. Install it once, tune your pools and presets in the browser configurator,
and each new game generates a fresh layout through EEex while existing saves keep the
randomisation they started with.

**[Guide & Presets on bg.chrizfader.org/randomiser](https://bg.chrizfader.org/randomiser)** ·
**[Latest Release](https://github.com/Chrizhermann/chriz-item-randomiser/releases/latest)**

---

## Part 1: For Players

CIR builds on Wisp's Item Randomiser and reuses its item/location lists, item files, and texts.
It cannot be combined with Item Randomiser's own Mode 1 or Mode 2 randomisation. It also ships
Wisp's optional components under their original numbers (which work on BG2:EE without EET or
EEex):

- `9000`: Cespenar can forge SoA items
- `10100` / `10200`: Fewer Protection from Undead scrolls in stores
- `10210`: Duergar merchant's two stores
- `10300`: Watcher's Keep statues that stay

![CIR browser configurator showing preset options and scanned library](docs/images/cir-configurator.png)

### Identifying loot

In a randomised campaign, loot placed on enemies, in containers and on the
ground starts unidentified. Merchants sell identified items. Bags keep each
item's status. A mace looks like a plain mace until identified, and a cursed
belt uses the same picture as any other unknown belt. Identifying one copy
restores its own artwork. Miscellaneous and unknown types use a closed pouch.

CIR supplies this display automatically. Chriz BG Modpack component 630
extends it to other games. Existing identified items stay identified.

### Requirements

- **BG:EE**, **BG2:EE**, or **EET** (`2.7.3.0` or `2.6.6.0`; merge Siege of Dragonspear DLC
  first, e.g. with DLC Merger)
- **EEex** with its **LuaJIT** component; always launch the game via `InfinityLoader.exe`

### Simple Install & Configurator Quick Start

1. Download `cir-v1.1.4-windows.zip` (or the latest `cir-v<version>-windows.zip`) from
   **[Latest Release](https://github.com/Chrizhermann/chriz-item-randomiser/releases/latest)**
   (do not use GitHub's `Code -> Download ZIP` source archive; Item Randomiser `8.x` stays on the
   `item-randomiser-8.x` branch, and for the mod-only archive `cir-v<version>.zip` supply WeiDU as
   `setup-cir`).
2. Extract the archive into your game folder (the folder containing `Baldur.exe` and `chitin.key`,
   keeping the `cir/` subfolder intact), then run `setup-cir.exe` **after** mods that modify
   `UI.MENU` or `BALDUR.GAM`.
3. Installing writes no randomisation until configured: close the game after your full mod
   stack is installed and double-click `cir/cir-configurator.exe` (needs no Python).
4. Click **Start from a preset** (`(1)`) in the top toolbar:

   ![Open preset dialog](docs/images/quickstart-1-open-preset.png)

5. Choose your **Game preset** (`(1)`, for example **BG1: Boss Loot by aShuN** for a
   standalone BG1:EE run, or Item Randomiser's original lists), select `Original` or
   `Extended` for **Item pool** and **Recipient pool** (`(2)`) along with options such as
   **Include spell scrolls** and **ToTSC tome variant**, then click **Create preset draft**
   (`(3)`):

   ![Select preset and pools](docs/images/quickstart-2-select-preset.png)

6. Click **Check configuration** (`(1)`) to verify the draft against your installed mods,
   then click **Apply for next game** (`(2)`). Close the configurator and start the game via
   `InfinityLoader.exe` to begin a new randomised adventure. See
   [readme-cir.html](readme-cir.html) for full player notes.

   ![Check and apply](docs/images/quickstart-3-check-apply.png)

---

## Part 2: For Developers, Licence & Credits

### Architecture & Configurator

- **Post-install configurator:** Scans the installed game and compiles mode-1/mode-2
  configurations ([docs/post-install-configurator.md](docs/post-install-configurator.md)).
  Players run the Rust binary `cir-configurator.exe` ([configurator/README.md](configurator/README.md));
  the Python reference lives in `tools/flir_config` (Python 3.10+).
- **Packaging contract:** [docs/plans/2026-10-14-mode1-packaging.md](docs/plans/2026-10-14-mode1-packaging.md)
  and [tools/release-package.json](tools/release-package.json). Release ZIPs build strictly from
  commits (`core.autocrlf=true` checkout rules, reproducible per zlib version):

```powershell
python tools/build_release.py --commit HEAD --out <directory>
python tools/build_release.py --commit <commit> --verify <zip>
python tools/build_standalone.py --commit HEAD --weidu <weidu.exe> --out <directory>
python tools/build_standalone.py --commit <commit> --weidu <weidu.exe> --verify <windows zip>
```

### Engine Patterns & Tests

- Check engine hook sites against a game executable (e.g. a new game patch):

```powershell
python tools/engine_patterns.py <Baldur.exe>
```

- Run standalone synthetic tests and WeiDU installer checks in disposable fixtures only — see
  [tests/README.md](tests/README.md).

### Licence & Credits

- **CIR code & texts:** Licensed under the [MIT Licence](LICENSE).
- **Wisp's Item Randomiser:** Item/source/location lists (`lists/`), item files/images
  (`copy/`), translations (`languages/`), `lib/fl#bg1pal.tpa`, and optional component dialogues/scripts
  (`d/`, `baf/`) come from Fredrik Lindgren (Wisp)'s
  [Item Randomiser](https://github.com/FredrikLindgren/randomiser)
  ([Gibberlings Three](http://www.gibberlings3.net/item_rand/)) and remain Wisp's work, included
  with credit as detailed in [LICENSE](LICENSE).
- **Boss Loot presets & libiconv:** Boss Loot lists ([lists/presets/boss-loot](lists/presets/boss-loot/README.md))
  are by aShuN; GNU `libiconv` in `languages/iconv/` is under the LGPL with source included
  (see [LICENSE](LICENSE)).
