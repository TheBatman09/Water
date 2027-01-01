# Water's Native mode

Experimental and off by default. It makes a Windows program of the game, and the shaders for it, on the player's PC from the player's own copy, and runs that in place of the classic mode. Nothing of the game is in here or in a release.

- `native/`: the game's program (`tequila_native.dll`) and what makes it (`tequila-native.exe`). A workspace of its own.
- `apps/larp`: `water-native.exe`. It carries both, makes what is missing, starts the game and stays until it is over. `water.exe` starts it when `LARP_ENGINE=native` (`../apps/larp/src/native_mode.rs`); its exit code 111 means "start the classic mode".
- `apps/larp/src/native/engine.pipelines.gz`: the engine's 104,300 pipelines as Tequila's releases carry them (hashes of programs, and states; none of the programs). Build with `TEQUILA_NATIVE_LIST` set to it, or a first session has only those of compute before play.
- `crates/larp-pack`, `crates/larp-archive`, `crates/larp-shader`, `shaders`: the maker of `render.pack`, with Tequila's translator. Apart from Water's own, so the classic mode and its shader cache do not change.
- `crates/larp-gpu`, `crates/larp-hle`, `crates/larp-game`: only the files that the above include by path.

Both modes have the same data folder: one set of saves, one `settings.ini`. Before the first Native start the saves are copied once to `saves-before-native`.

## Where it is from

Tequila v1.0.0 (`e5ae11a5`, by Marc Mas / Ememas07, recompdev, thefrizzynero, albiiced and others), whose Native version builds on Darner and Hustler (TrustNo1, CoinTosser) and LarpSandwich Native (MochaMishu). All GPL-3.0-or-later. The full list with authors is in [ATTRIBUTION.md](ATTRIBUTION.md), the license in [LICENSE](LICENSE). Tequila's launcher, updater and classic mode are not in here.

Changed for Water:

- The starter is a program of its own, with Water's file names. The saves are copied once. Fewer workers prepare shaders where memory is short.
- F9 is Water's panel (`native/crates/tequila-overlay/src/water_perf.rs`, `WATER_PERF_PANEL=0` for Tequila's).
- From 12 GB of memory on all compute programs and all that is often drawn with (a longer list than Tequila's) are loaded ahead as far as free memory allows, and the driver's files go back to Windows first where it does not (`render/programs.rs`, `render/start.rs`, `system/trim.rs`).
- The game begins when the shaders that are loaded ahead are there, at most 75 seconds later, behind a window with "Play now" (`LARP_PC_PRELOAD_WAIT=0`: at once).
- Color filter and Beer RR of Water's `settings.ini` count here too, and the other way round (`settings/water.rs`).

- From 12 GB of memory on 12,288 pipelines may stay (`render/pipelines.rs`, `roomier`); Tequila has 8,192 below 20 GB.
- With little memory left, the driver's own files go back to Windows before pipelines that were made ahead do, those go only when it lasts, and before the world is there they are made again (`render/pipelines.rs`, `Thrift`; `LARP_PC_PSO_KEEP_AHEAD=0`: as in Tequila). What goes first are those that are only a guess: what earlier runs drew with and the compute programs stay as long as 512 MiB are free (`Made::is_likely`).
- Pictures of XeSS frame generation go past the screen's refresh like those of DLSS and FSR, unless V-Sync is on (`render/screen.rs`, `Chain::out`; `LARP_XESS_ALLOW_TEARING=0`: they wait, as in Tequila), and the log says how evenly they came (`render/xefg.rs`, `Rhythm`).
- The title may halve its sun shadow map as it does by itself (`LARP_CSM_NO_HALFRES=1`: not, as in Tequila).
- Tree quality and tree imposters above the title's own level count, live, once the trees are mended (`engine/mod.rs` calls `trees_mended`, which nobody did; `LARP_TREES_ABOVE_RETAIL=1` was needed).
- DLSS 5's preset, style and automatic mask are options of `settings.ini` as its levels are (`nr_preset`, `nr_style`, `nr_mask`), so the launcher and F10 have them beside F1; what an older `dlss5.ini` has goes over once (`panels/f1/neural.rs`, `LEVELS`).
- Neural Rendering (DLSS 5) comes back after a pause only into room for what the model really took, and on a card of 6 GB it pauses later (`render/neural.rs`, `Took`, `RAISED`).
- What costs the card work in every frame for a finer picture is off unless asked for: 16 texels for the samplers inside programs (`LARP_PC_STATIC_ANISO=1`). Players of v0.8.2-rc4 had fewer frames. (Ray Reconstruction's guides for water, the card's ray distances and reflection motion were off in Water 0.4.0, too, and are on again as in Tequila.)
- While Path Tracing Full traces the sun, things come into the ray-traced scene from twice as far, or small ones lose their shadow some 20 m away (`engine/far_objects.rs`; on with 10 GiB of card memory, `LARP_PT_SMALL_SHADOWS=1` or `0`).
- What Windows moved out of the card is not fetched back by moving all textures at once (`render/files_card.rs`, `fetches_back`, after Darner v2026.12.28.01; `LARP_PC_FETCH_BACK=1`: it is, as in Tequila).
- With Max Ray Tracing, grain in what satin surfaces mirror can be evened out with the pixels alike around it (`shaders/raw_energy.hlsl`; `LARP_RR_RAW_CALM=0` to `1`; off by default).
- `TEQUILA_TEST_WARP=1` runs the renderer's tests on Windows' software device (`render/testgpu.rs`).
- A test guards that the card's memory is looked after by default (`render/limit.rs`).

To bring in a newer Tequila: merge file by file, with the version here as the base (three ways), so that these changes stay.
