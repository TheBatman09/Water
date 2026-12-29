# Water 0.4.0

Water is a custom port (fork) of VODKA 0.8.1 by skuza (its own page is offline now) for Windows, with selected fixes from VODKA 0.9.0 to 0.9.2 and from [Tequila](https://github.com/recompdev/tequila) 0.5.0 to 0.8.2. It is made for NVIDIA RTX cards from 6 GB to 12 GB and more. It is an unofficial community project and is not affiliated with Rockstar Games or Take-Two Interactive.

> **License and credits (GPL-3.0-or-later)**
> Water is free and open-source software licensed under the GNU General Public License v3.0 or later ([LICENSE](LICENSE)).
> Its engine is a fork of **VODKA** by **skuza**, with work from **Tequila** by **recompdev** (Xmarc). See [ATTRIBUTION.md](ATTRIBUTION.md) for all upstream projects and contributors.
> **No game files, copyrighted game assets, or proprietary NVIDIA/AMD/Intel/Microsoft runtime DLLs are distributed in this repository or its releases.**

## What is new in 0.4.0

- **Native mode is now Tequila 0.8.2.** Fewer stutters, steadier video memory on small cards (6 GB cards may use up to 5.5 GB), a faster first load, and new button pictures.
- **DLSS 5 (Neural Rendering) that stays on.** It no longer pauses too early on 6 GB cards, **Force on** never pauses it, and all of its own options are in the launcher: passes, style, strength, detail, local tone, skin detail, color, auto mask and preset. (Native only)
- **XeSS frame generation** no longer waits for the screen's refresh, so G-Sync and FreeSync can follow it.
- **Mod Manager:** install, switch, order and remove mods, with collections, updates and undo.
- **A new launcher look** with live water behind it. It stands still while you play. **Settings → Launcher → Animations** turns it off.
- **Fewer shader hitches in Native** where memory is short, and **tree quality** above the game's own level works.
- **Experimental:** Path Tracing, and XeSS as the engine for multi frame generation (XeMFG). Both are off by default, and nobody has tested them in Water yet.

The full list is in [CHANGELOG.md](CHANGELOG.md). What was left out, and why, is in [DECISIONS.md](DECISIONS.md).

## Native mode (experimental)

Turn on **Native mode** on the **Play** page, then press **Play**. The same switch is under **Settings → Advanced → Experimental**. The classic mode stays the default, and you can go back at any time.

- **The first start takes long.** Water makes the program and its shaders on your PC. This took about 15 minutes on the test PC and can take much longer on others. Later starts are short.
- **Keep about 8 GB of disk space free.** 16 GB of RAM is recommended.
- **Same saves and settings as classic.** Before the first Native start your saves are copied once to `saves-before-native`.
- **If it cannot start, the classic mode starts instead.** The reason is in the log.
- Before the game a window says that shaders are loading, for at most 75 seconds. **Play now** skips the wait, but you may see more stutters then.
- **DLSS 5** has its own options under **Settings → Graphics → Experimental** while it is on. It costs many FPS. On 6 GB cards 75% resolution is lighter than 100%, and **Force on** can overfill the video memory, which stutters.
- With the **Max FPS** preset, Native shows trees and objects in detail for twice as long as classic does.

It was only played on one PC (RTX 4050 Laptop 6 GB, 16 GB RAM). Other cards may behave differently, so please report what you see.

## Presets

On the first run Water picks a preset for your card. You can change it at any time under **Play** or **Settings → Graphics**. Saved settings are never replaced.

| Video memory | Starts on | Console quality |
|---|---|---|
| 6 GB | Max FPS, with textures two levels down | Series S |
| 8 to 11 GB | Balanced | Series S |
| 12 GB or more | Quality | Series X on fast cards, else Series S |

The presets fit your PC when you pick them. **Quality** uses native DLSS (DLAA), Ultra Quality or Quality. **Balanced** and Quality add detail in steps for 10, 12, 16 and 24 GB cards. Textures follow your video memory, and draw distance and crowds follow your processor. The card speeds behind this are estimates, so if a preset is too heavy, pick the next one down.

If a 6 GB card stutters or runs out of memory, choose **Low VRAM (6 GB)**. It is based on the setup that Water 0.1.0 used for everyone: 1664x936 with DLSS Performance, 384 MB stream budget, 5300 MB card budget, 1 MB kept mips, short draw distance, and smaller engine memory blocks. Another preset undoes all of it.

**Beer RR** (Settings → Graphics) gives sharper reflections with DLSS Ray Reconstruction. It is off until you turn it on, or until you pick Quality on a fast RTX 40 or 50 card with 12 GB or more. The weather fix and the rain fix are off until you turn them on. So is frame generation on the first run; picking a preset turns it on. 16x anisotropic filtering and full-detail reflections come on only with Balanced or Quality on fast cards with 10 GB or more. **The weather fix can block one story mission.** Turn it off if a mission does not continue.

## Known issues

- **Lights on water at night can flicker.** It comes from the game's own reflections, with and without Beer RR, and shows most at a low render resolution such as Max FPS.
- **Faint squares in the sky or on the road** can show when you drive toward a low sun. If you see them, turn **Dark screen edges** off (Settings, Graphics, Effects) and restart the game.
- **Native mode is still experimental.** It was tested on one PC only. Among tall buildings the graphics card can be the limit, and frame rates drop there.
- **DLSS 5 on small cards.** At 100% it takes about 300 MB of video memory and lowers the frame rate. With Force on, a full 6 GB card can stutter.
- **Little free RAM causes hitches in Native.** With 16 GB, close the browser and other large programs before you play.
- **XeSS frame generation can show tearing lines** on screens without G-Sync or FreeSync. Turn V-Sync on then.
- **The Mod Manager's page is in English only.**
- **Beer RR needs video memory.** On a 6 GB card it goes over the budget, which can cost FPS.
- Presets leave the settings under **Advanced** as they are. Use the reset button there to undo your own changes.

## Requirements

| | |
|---|---|
| **OS** | Windows 10 or 11, 64-bit |
| **GPU** | NVIDIA RTX, 6 GB VRAM or more |
| **CPU** | x86-64-v3 with AVX2, 6 cores / 12 threads |
| **RAM** | 16 GB |
| **Game** | Your own unpacked Xbox Series copy of the game (the folder with `game_scarlett_master.exe`) |

AMD and Intel cards are not supported or tested, also not with the Native mode.

## Install

1. Extract the whole `water-win64.zip` into a new folder. Do not extract it over an older version.
2. Run `Water.exe`. The first run asks for your game folder, shows the preset it picked, and lets you bring your saves.
3. Water installs the runtime files that your card needs from their official sources. You can see and repair them under **Runtimes**.
4. Choose **Prepare shaders**, or press **Play**. Shaders are made once after each engine update.

### Update from an older Water

Install into a new folder. Bring your saves over with **Saves → Import from another install**, which makes a backup first. Do not copy the `cache` folder, and if you copy `water-config.json`, change the paths inside it when it has full ones.

## Files in the release

- `Water.exe` - the launcher
- `engine\water.exe` - the engine
- `engine\water-native.exe` - makes and starts the Native mode. It contains no game files.
- `engine\shader-replace\` - the shader pack (212 files). It must match the engine, so do not mix it with another version.
- `README.md`, `CHANGELOG.md`, `DECISIONS.md`, `ATTRIBUTION.md`, `LICENSE`, `licenses\`

Automatic updates are off. Water never downloads or installs a VODKA or Tequila release over itself.

## Repository layout

- `engine-src\` - engine source tree (a fork of VODKA v0.8.1). Upstream documents inside it still use the VODKA name.
- `engine-src\native\` - source of the Native mode, from Tequila v0.8.2, with workspaces of its own.
- `launcher-src\` - launcher source tree. Its build also reads `crates\larp-game`, `native\crates\larp-modman` and `shaders\replace` beside it.

## Build from source

Engine (from `engine-src\`):

```powershell
$env:DXC = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo build --release --locked -p larp --bin vodka
```

Copy `target\release\vodka.exe` to `engine\water.exe` next to `Water.exe`. The shader pack is written to `target\shader-replace`; `scripts\build-release.ps1` shows which files belong in a release.

Native mode (from `engine-src\native\`, three steps in this order; the last program carries the first two):

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target"
$env:TEQUILA_NATIVE_DIR = "$PWD\target\x86_64-pc-windows-msvc\release"
$env:TEQUILA_NATIVE_LIST = "$PWD\apps\larp\src\native\engine.pipelines.gz"
cd native
cargo build --release --locked -p tequila-game --lib --target x86_64-pc-windows-msvc
cargo build --release --locked -p tequila-game --bin tequila-native --target x86_64-pc-windows-msvc
cd ..
cargo build --release --locked -p water-native --target x86_64-pc-windows-msvc
```

Copy `target\x86_64-pc-windows-msvc\release\water-native.exe` to `engine\` next to `water.exe`. Set `TEQUILA_BUILD_ID` to one value for all three steps.

Launcher (from `launcher-src\launcher\`):

```powershell
npm install
npm run build
cd src-tauri
cargo build --release
```

Copy `src-tauri\target\release\water-launcher.exe` to `Water.exe` next to `engine\`. Set the same `VODKA_BUILD_ID` for both builds, so that the launcher knows they belong together.

Build tools: Rust 1.98.1 (`x86_64-pc-windows-msvc`), LLVM/Clang, Windows SDK 10.0.26100 with `dxc.exe`, and Node.js 22 or newer.

## Credits and license

All upstream credits and license notes are in [ATTRIBUTION.md](ATTRIBUTION.md). Water is licensed under GPL-3.0-or-later; see [LICENSE](LICENSE).
