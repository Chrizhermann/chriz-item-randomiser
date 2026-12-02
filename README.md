# Chriz Item Randomiser (CIR)

> By Christopher Hermann, built on [Item Randomiser](https://github.com/FredrikLindgren/randomiser)
> by Fredrik Lindgren (Wisp)

Chriz Item Randomiser shuffles where items are found in Baldur's Gate, anew for each
adventure you start. It works while you play, through EEex: install it once, choose your
settings in the configurator, and every new game gets its own randomisation. Saves keep
the randomisation they started with.

CIR is a new mod built on Wisp's Item Randomiser and reuses its item and location lists,
item files and texts. It cannot be combined with Item Randomiser's own randomisation
(Mode 1 or Mode 2). It also carries the optional components of Item Randomiser that
players use, under their original numbers: Cespenar can forge SoA items (9000), fewer
Protection from Undead scrolls in stores (10100, 10200), the Duergar merchant's two
stores (10210) and Watcher's Keep statues that stay (10300). These need neither EET nor
EEex and also install on BG2:EE.

Download the [latest release](https://github.com/Chrizhermann/chriz-item-randomiser/releases/latest):
players take `cir-v1.0.5-windows.zip` (or the latest `cir-v<version>-windows.zip`). Item
Randomiser 8.x, which this repository maintained before, stays on the
`item-randomiser-8.x` branch and its releases.

## Requirements

- Baldur's Gate: Enhanced Edition, Baldur's Gate II: Enhanced Edition, or the Enhanced
  Edition Trilogy (EET). Siege of Dragonspear, where a store installed it as a DLC
  archive (`sod-dlc.zip`), must be merged into the game first (for example with DLC
  Merger).
- Game version 2.7.3.0 or 2.6.6.0, supported by EEex.
- EEex with its LuaJIT component; start the game with `InfinityLoader.exe`.

## Installation & Quick Start (Windows)

1. Extract `cir-v1.0.5-windows.zip` into your game folder so the `cir` directory is
   beside `chitin.key`, then run `setup-cir.exe`. Install CIR **after** every mod
   that changes the UI or new-game template (`UI.MENU`, `BALDUR.GAM`).
2. Installing alone changes nothing in play yet. Close the game and double-click
   `cir\cir-configurator.exe` — it scans your installed mods and opens the configurator
   in your browser (no Python required).
3. Click **Start from a preset** (`(1)`) in the top toolbar:

   ![Open preset dialog](docs/images/quickstart-1-open-preset.png)

4. Choose your **Game preset** (`(1)`, for example **BG1: Boss Loot by aShuN** for a
   standalone BG1:EE run, or Item Randomiser's original lists), select `Original` or
   `Extended` for **Item pool** and **Recipient pool** (`(2)`) along with options
   such as **Include spell scrolls** and **ToTSC tome variant**, then click **Create
   preset draft** (`(3)`):

   ![Select preset and pools](docs/images/quickstart-2-select-preset.png)

5. Click **Check configuration** (`(1)`) to verify the draft against your installed
   mods, then click **Apply for next game** (`(2)`). Close the configurator and start
   the game via `InfinityLoader.exe` to begin a new randomised adventure:

   ![Check and apply](docs/images/quickstart-3-check-apply.png)

With the mod-only archive (`cir-v<version>.zip`), supply a current WeiDU executable for
your platform as `setup-cir`. See the [readme](readme-cir.html) for full details.

## Development

The [post-install configurator](docs/post-install-configurator.md) scans the installed
game and applies configurations. Players use `cir-configurator.exe`, its Rust build in
[configurator](configurator/README.md); the Python reference in `tools/flir_config`
needs Python 3.10 or later. The
[packaging plan](docs/plans/2026-10-14-mode1-packaging.md) describes the installer's
contract.

Release packages are built from a commit, never the working tree, and are
byte-reproducible with the same zlib version. `tools/release-package.json` lists
the published files. `build_release.py` writes the mod archive; `build_standalone.py`
writes it together with the Windows package (WeiDU as `setup-cir.exe` and the
configurator):

```powershell
python tools/build_release.py --commit HEAD --out <directory>
python tools/build_release.py --commit <commit> --verify <zip>
python tools/build_standalone.py --commit HEAD --weidu <weidu.exe> --out <directory>
python tools/build_standalone.py --commit <commit> --weidu <weidu.exe> --verify <windows zip>
```

`python tools/engine_patterns.py <Baldur.exe>` checks whether the runtime finds all
its engine hook locations in a game executable, for example a new game version.

Use a disposable game installation (EET, BG:EE or BG2:EE) with its own profile for game tests. Tests should
cover mod behaviour and reproduced bugs. See [tests/README.md](tests/README.md) for
the test commands.

## Licence and credits

CIR would not be possible without Wisp's groundwork. The code and texts written for CIR
are under the [MIT licence](LICENSE). The material from Wisp's Item Randomiser (lists,
item files, texts, the optional components' dialogue and script changes) remains his
work and is included with credit; [LICENSE](LICENSE) lists it. The Boss Loot preset
lists in [lists/presets/boss-loot](lists/presets/boss-loot/README.md) are aShuN's work,
also included with credit.

- [Item Randomiser source](https://github.com/FredrikLindgren/randomiser)
- [Item Randomiser on Gibberlings Three](http://www.gibberlings3.net/item_rand/)
