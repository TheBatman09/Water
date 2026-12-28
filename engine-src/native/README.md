# Water's Native mode

Experimental and off by default. It makes a Windows program of the game, and the shaders for it, on the player's PC from the player's own copy, and runs that in place of the classic mode. Nothing of the game is in here or in a release.

- `native/`: the game's program (`tequila_native.dll`) and what makes it (`tequila-native.exe`). A workspace of its own.
- `apps/larp`: `water-native.exe`. It carries both, makes what is missing, starts the game and stays until it is over. `water.exe` starts it when `LARP_ENGINE=native` (`../apps/larp/src/native_mode.rs`); its exit code 111 means "start the classic mode".
- `apps/larp/src/native/engine.pipelines.gz`: the engine's 104,300 pipelines as Tequila's releases carry them (hashes of programs, and states; none of the programs). Build with `TEQUILA_NATIVE_LIST` set to it, or a first session has only those of compute before play.
- `crates/larp-pack`, `crates/larp-archive`, `crates/larp-shader`, `shaders`: the maker of `render.pack`, with Tequila's translator. Apart from Water's own, so the classic mode and its shader cache do not change.
- `crates/larp-gpu`, `crates/larp-hle`, `crates/larp-game`: only the files that the above include by path.

Both modes have the same data folder: one set of saves, one `settings.ini`. Before the first Native start the saves are copied once to `saves-before-native`.

## Where it is from

Tequila v0.8.1 (`7a1051a2`, by recompdev, Ememas07 and others), whose Native version builds on Darner and Hustler (TrustNo1, CoinTosser) and LarpSandwich Native (MochaMishu). All GPL-3.0-or-later. The full list with authors is in [ATTRIBUTION.md](ATTRIBUTION.md), the license in [LICENSE](LICENSE). Tequila's launcher, updater and classic mode are not in here.

Changed for Water:

- The starter is a program of its own, with Water's file names. The saves are copied once. Fewer workers prepare shaders where memory is short.
- F9 is Water's panel (`native/crates/tequila-overlay/src/water_perf.rs`, `WATER_PERF_PANEL=0` for Tequila's).
- From 12 GB of memory on all compute programs and all that is often drawn with (a longer list than Tequila's) are loaded ahead as far as free memory allows, and the driver's files go back to Windows first where it does not (`render/programs.rs`, `render/start.rs`, `system/trim.rs`).
- The game begins when the shaders that are loaded ahead are there, at most 75 seconds later, behind a window with "Play now" (`LARP_PC_PRELOAD_WAIT=0`: at once).
- Color filter and Beer RR of Water's `settings.ini` count here too, and the other way round (`settings/water.rs`).

To bring in a newer Tequila: replace the files that come from it, then apply these changes again.
