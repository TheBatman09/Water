# Water changelog

## 0.5.0 - Tequila 1.0.0, finer hair and a third-person field of view

You can extract it over 0.3.0, 0.3.1 or 0.4.0. **Native makes its shaders again once**, which takes as long as the first time.

### Native mode (`engine\water-native.exe`)

Now from Tequila v1.0.0 (recompdev, Marc Mas, thefrizzynero, albiiced and others; GPL-3.0-or-later). What that brings is in [Tequila's changelog](https://github.com/recompdev/tequila/blob/main/CHANGELOG.md), among it:

- Trees and objects change their detail more smoothly, and new textures fade in.
- HDR with RenoDX and its own controls in the F10 menu.
- Ultrawide: the interface, films and mini-games keep their shape. **HUD placement** puts the HUD in the middle or at the edges.
- Steadier Ray Reconstruction, shadows of leaves and fences in ray tracing, plants that sway in the shadows of Path Tracing Full.
- Better use of video memory and fewer waits for shaders where RAM is short.
- An F10 menu in 11 groups, with an optional look like the game's own menu.

Water's own:

- **Floor and wall reflections:** with Max Ray Tracing, grain in what satin surfaces mirror is evened out (`LARP_RR_RAW_CALM=0` goes back). The guides that Ray Reconstruction gets are as in Tequila again.
- **Path Tracing Full: small things keep their shadow from twice as far**, on cards with 10 GB or more (`LARP_PT_SMALL_SHADOWS=0` goes back, `1` turns it on with any card).
- **Smoother where video memory is full:** textures that Windows moved out of the card are no longer all fetched back at once (`LARP_PC_FETCH_BACK=1` goes back).
- **Driving fast:** Tequila 1.0.0 lets only few textures load in a frame, and players of it had thousands waiting and very low FPS at high speed. Water leaves that limit off (`LARP_PC_TURN_SMOOTH=1` turns it on).
- **The weather fix and the rain fix are off unless you turn them on.** The switches in the launcher did nothing in Native before: both fixes were always on there. If the weather stops changing, turn on **Dynamic weather fix** under Settings, Game, Fixes. Turn it off again if a story mission does not continue.
- **Finer hair with DLSS:** thin, clear strands and no blur over them close up, as in Darner (by MochaMishu of LarpSandwich Native and TrustNo1 of Darner; brought to Tequila by Marc Mas). On by default. F10, Upscaling, **Finer hair** switches back to the game's own hair while you play. Not with FSR, XeSS or the game's own upscaler.
- **Third-person field of view:** a slider from 70 to 120, in F10 and in the launcher, for Classic and Native. About 84 is the game's own view; higher is wider, lower is closer. Off unless you choose a value. Zoom still works, and cutscenes keep their own view. Wider costs some FPS.
- **Max Ray Tracing** says in the menu what it needs when it cannot run.

### Launcher

- **Updates:** from this version on, the launcher tells you when there is a new version of Water. **Update & Restart** downloads it from Water's GitHub page, checks it, replaces Water's own files and starts again. Saves, settings, runtimes and mods stay. To get from an older version to this one, extract it over your folder once more.
- **Report a problem:** the triangle at the top right makes a zip with the logs, the settings and what Water knows about the PC, and copies it as a file: paste it into a chat with Ctrl+V. Names, folders, mail and network addresses are taken out, saves and memory dumps never go in, and nothing is sent by itself. (After Tequila's report.)
- **DLSS 5:** the styles have names now (Standard, Natural, Cinematic, Style 3), and there are more steps of resolution. **The default is 70%, not 100%.** If you played with 100% before, choose it again; other choices stay.

### Classic engine (`engine\water.exe`)

Third-person field of view, as above. The rest of the picture is as in 0.4.0. All of Tequila 1.0.0's changes are in Native only.

### Tested

Automatic tests, and a short play in Native on one PC (RTX 4050 Laptop 6 GB, 16 GB RAM). The grain on a marble wall is confirmed as nearly gone by the player who reported it (RTX 5060 Ti, an earlier test build). Not confirmed by a player yet: less grain on floors, shadows of small things and of plants with Path Tracing Full, RenoDX HDR, the ultrawide interface, and Classic in this version.

## 0.4.0 - Tequila 0.8.2, DLSS 5 options, Mod Manager and a new look

Install into a new folder. In the new folder Native prepares its shaders again.

### Native mode (`engine\water-native.exe`)

Now from Tequila v0.8.2 (recompdev, Marc Mas, thefrizzynero, albiiced and others; GPL-3.0-or-later). What that brings is in [Tequila's changelog](https://github.com/recompdev/tequila/blob/main/CHANGELOG.md), among it:

- No more hitches of 140 to 340 ms every few seconds, smoother texture loading, less work per recorded frame, and 6 GB cards that may use up to 5.5 GB.
- Dark blocks in the sky on RTX 50 cards, night flicker of street lamps, reflections and shadows: fixed.
- A faster first load (Faster Startup by Zlizz3R; `LARP_FAST_STARTUP=0` turns it off), Exit Game in the pause menu, a map that follows your frame rate limit, trees that change over a longer distance.
- New PlayStation, keyboard and mouse pictures (drawn by Kole and AeroWeak).
- Path Tracing, experimental and off by default.

Water's own:

- **DLSS 5:** what the model really takes of the video memory counts now (about 300 MB at 1920x1080, not 25), so it no longer comes back into too little room and goes again. Each time cost a frame of 0.2 to 0.3 s. 6 GB cards pause it later. Preset, style and auto mask are normal settings and not only in the F1 menu.
- **XeSS frame generation:** its pictures are shown when they are ready, like those of DLSS and FSR. Before, they were held to the screen's fixed refresh, and G-Sync and FreeSync could not follow. With V-Sync on nothing changes. Switch: `LARP_XESS_ALLOW_TEARING=0`. The log says how evenly the frames come.
- **Shaders stay loaded:** where RAM is short, the NVIDIA driver's own files go back to Windows first, and shaders that were loaded ahead go only when that is not enough. Switch: `LARP_PC_PSO_KEEP_AHEAD=0`.
- **Tree quality** and tree imposters above the game's own level work, also while you play. They were held back although the trees are repaired at every start.
- Video memory goes back when it is not used; a test makes sure that this stays on.
- What costs the graphics card work in every frame for a finer picture is off unless you ask for it: 16x filtering inside programs (`LARP_PC_STATIC_ANISO=1`), more guides for Ray Reconstruction (`LARP_RR_WATER=1`, `LARP_RR_GPU_DISTANCE=1`, `LARP_RR_SPECULAR_MOTION=1`), and sun shadows that are never halved (`LARP_CSM_NO_HALFRES=1`).

### Launcher

- A new look: live water in the colors of your palette, glass cards, and a new font. The water only moves on the Play page. It stands still while a game runs, shaders are prepared, or the window is not in front. **Settings → Launcher → Animations:** Auto (follows Windows), On, Off.
- **Mod Manager V2** (albiiced and Marc Mas): install, switch, order, update and remove mods, with collections and undo. In English only.
- **DLSS 5:** Off, On and Force on, and nine options of its own (Native only), in all languages.
- **Experimental, off by default:** Path Tracing; XeMFG, 2x to 6x frame generation with Intel's XeSS through the MFG-Unlocker (dashdogy); XeSS as the engine of DLSS INT8 (dlssg_for_sm86 by sdli1995).
- A switch for the vibration of the triggers of Xbox controllers.
- The setting of a DLSS INT8 file that lies beside the game is read from the right section.

### Classic engine (`engine\water.exe`)

- Smaller light stars at night (`LARP_LENS_FLARES_ABOVE_RETAIL=1` goes back) and Exit Game in the pause menu. The rest is as in 0.3.1.

### Tested

Automatic tests, and several plays in Native on one PC (RTX 4050 Laptop 6 GB, 16 GB RAM), with DLSS 5 and with XeSS frame generation. The classic mode was played with an earlier build of 0.4.0. Not tested by anybody in Water yet: Path Tracing, XeMFG, XeSS with DLSS INT8, 3x and 4x on RTX 20 and 30, and the Mod Manager with mods from the internet. The XeSS change is not confirmed yet by the player who reported the problem.

## 0.3.1 - all pipelines for new Native players, false shader warning fixed

- **System, Shader replacements:** the launcher said that files differ from the bundled shader pack on every PC, since 0.2.0. One of the 212 files was missing from its list. The files were always right, and the check finds real changes again.
- **Native mode:** the full list of the engine's pipelines (104,300, from Tequila v0.8.1) is now in the program. 0.3.0 only had a short one, so a PC without earlier plays prepared the 2,682 compute pipelines before the first session and had to make the rest while playing. The first preparation takes longer now; that is right.
- Nothing else changed in the classic engine or the shaders.

## 0.3.0 - Native mode (experimental) and smoother driving

Install into a new folder. The shader translator and the shader pack of the classic mode are the same as in 0.2.0.

### Native mode (`engine\water-native.exe`), experimental and off by default

The game runs as a Windows program made on your PC from your own copy. From Tequila v0.8.1, which builds on Darner, Hustler and LarpSandwich Native (all GPL-3.0-or-later). Nothing of the game is in the release.

- Turn it on with the switch on the Play page, or under Settings → Advanced → Experimental. Where it cannot start, the classic mode does.
- It uses the same saves and `settings.ini` as classic, but only one mode at a time. The saves are copied once to `saves-before-native` before the first start.
- Water's F9 panel, name and logo. Color filter and Beer RR count in both modes.
- Fewer stutters from shaders: all 2,682 compute programs, and a longer list of what is often drawn with, are loaded before the game starts, as far as free memory allows. PCs with less memory load fewer. A window with a bar and **Play now** shows it, for at most 75 seconds. Switch: `LARP_PC_PRELOAD_WAIT=0`.
- Where memory is short, the driver's shader files are given back to Windows first, and fewer threads prepare shaders.
- **Max FPS** keeps objects and trees detailed for twice as long with Native (object distance 0.5). Classic keeps 0.25.

### Classic engine (`engine\water.exe`)

- Finer texture levels are sent at 48, 24 or 12 MiB per frame, by the card's free memory (after Tequila 0.7.1). In logs of 0.2.0, single frames spent 40 to 105 ms on them. Switch: `LARP_MIPS_FRAME_BUDGET_MB`.
- XeSS frame generation is told when a frame begins and how long it takes. Intel's warnings no longer pause it (Tequila 0.7.1).
- DLSS Super Resolution reads copies of the picture and the motion vectors without broken pixels (Tequila 0.4.3 and 0.6.0). Switch: `LARP_DLSS_SANITIZE=0`.
- Crash guards: the start waits for a frame pool that is not set up yet, a stall break is stepped over, and missing script lists are answered (Darner, by way of Tequila 0.8.1).
- The memory of the NVIDIA driver's shader files is also given back when the driver keeps them in Water's own profile folder.
- The log says how long the graphics card waits in each frame, and for what.

### Launcher

- The Native switch, on the Play page and under Advanced, in all languages. The Max FPS preset follows it.
- When a start fails, the launcher shows the reason.

### Tested

Automatic tests, and play on one PC (RTX 4050 Laptop 6 GB, 16 GB RAM). The last classic changes (crash guards and driver memory) had one short play.

## 0.2.0 - new engine base and new launcher

Shaders are prepared again once, because the shader translator and the shader pack changed. Install into a new folder.

### Engine (`engine\water.exe`)

Based on VODKA v0.8.1 (GPL-3.0-or-later). Selected changes were ported; the 0.9.x engine rewrites were not.

**Textures and streaming**
- Urgent reads go first, so road textures arrive in time when driving (Tequila 0.5.0).
- A texture whose read failed or finished only in part is found and read again. A streaming slot is not used again while DirectStorage still works on it (Tequila 0.5.0).
- Realtime streaming queues are drained in order, polled reads are served at once, and waiting reads are protected (VODKA 0.9.1). Switches: `LARP_DSTORAGE_BARRIER_PRIO=0`, `LARP_DSTORAGE_SHIELD=0`.
- The disk cache of unpacked data is not rewritten during play (VODKA 0.9.0).
- Saved draw distance applies when the world loads.

**Long sessions, RAM and VRAM**
- The texture-shape cache has a limit, evicted entries are freed outside its lock, large decompressions are counted, and a refused allocation is tried again after optional copies are freed (Tequila 0.5.2).
- Each shared texture memory tile keeps its place, so that ground does not go missing when VRAM is full (Tequila 0.5.2).
- When the PC runs low on RAM, idle buffers are given back in steps, budgets stop growing, and distant textures lose detail first (VODKA 0.9.1).
- Expired views, idle frame generation and Ray Reconstruction inputs, and DLSS-G command lists are released (VODKA 0.9.0 and 0.9.1).
- Several threads share the GPU heap pass (Tequila 0.5.1).
- Shorter stalls while driving: the game's own small textures that are filled as they are made now go into GPU memory that is already in place. Each one was brought in by itself before, and the frame waited for it. New memory for them is taken only while VRAM is under Water's target. Switch: `LARP_OBJECT_HEAPS=0`.

**Picture**
- Averaged shadow samples, for less grain on and around characters (Tequila 0.5.2), and no dark 8x8 tiles in local shadows (VODKA 0.9.1).
- No rings on concrete roads under headlights (VODKA 0.9.1).
- Fixes for flicker with frame generation or full VRAM, night glass, distant windows and hair.
- **Texture sharpness**: Sharp, Soft or Off with upscaling. A profile with its own mip bias keeps the levels of 0.1.0.
- **Beer RR** (raw reflections), a new option, off by default: sharper, fuller reflections, most of all on water. The game hands its reflections on unfiltered and DLSS Ray Reconstruction cleans them. It needs an RTX card, costs FPS and VRAM (VODKA measured 5% and about 200 MB on an RTX 3070 at 1440p, on top of Ray Reconstruction), and applies at the next start. Best up to 1440p with the Quality mode: past 2.1 million rendered pixels some reflections are left out. Switch: `LARP_RR_RAW` (VODKA 0.9.1, from larp-more-better and Beer by Foxhound).
- **Color filter** (Settings → Graphics → Effects, or F10): takes the yellow tint out of the picture, from 0% to 100%, while you play. At 0%, the default, nothing is changed and nothing extra is drawn. It leaves the brightness alone; Gamma is for that. Switch: `LARP_COLOR_FILTER` (VODKA 0.9.0, by somacoder).
- Beer RR: the denoiser is told of the water in every frame. When nothing said in what order the game's lists would run, Beer RR left the water out, in about four of five frames of two test sessions. It now takes its own copy of the water, which is filled before the denoiser runs and is empty when there is no water. The log counts these cases (`water_filled`, `glass_filled`) and says where the lists stood.
- Beer RR: fewer single frames without it. The frame that starts early no longer takes the place of the one being finished.
- With Beer RR on, the VRAM warning says to turn that off, since it keeps Ray Reconstruction on.
- **16x anisotropic filtering** and **Full-detail reflections**: new options, off by default.

- **Low VRAM (6 GB) is less soft**: DLSS Performance instead of Ultra Performance, sharpening 0.3 instead of 0.2, the game's own texture bias (it was eased by a bias of -0.5), finer textures at a distance, on vehicles and on decorations, and traced sun shadows on medium instead of low, for less grain. Saved profiles change only when the preset is chosen again.
- **Low VRAM (6 GB): sharp interface.** The game draws its map, subtitles and menus in 4K. They were scaled to 936 lines with the scene and then to the screen by Windows. The window now has the screen's size, so the interface and the F9/F10 overlay are drawn at it, and the scene is enlarged with a sharper filter. Only where the screen has at most 1.5 times the pixels of the scene, in borderless mode. Switch: `LARP_NATIVE_WINDOW=0`.
- **Low VRAM (6 GB): sharper near textures while VRAM is free.** The textures nearest the camera, such as signs, are one level below the game's choice instead of two while at least 352 MB of the budget are free. The level goes back when less than 192 MB are left. Switch: `LARP_NEAR_TEXTURES=0`.
- F9 and F10 show VRAM against the real budget (5.0 GB on a 6 GB laptop card). The mark on the bar is where Water starts to trim. The VRAM warning no longer shows while only distant textures are trimmed.
- The game's 240 tiled lighting programs are loaded at the start and waited for. The engine took them for world geometry, whose first draws may be left out while a program loads, and squares of the screen could miss their light for a moment.
- Object boxes for shadow tiles are read wherever the game puts them in its graphics heap. In the first 128 KiB they could be read as empty, which can show as square patches of wrong shadow (Tequila, PR #302).
- The log names each draw that is left out while its program is being made.
- The log says when the game restarts its picture history, and when a compute program starts to read a stand-in for a view that is not ready.
- Each long frame in the log now has a second line that splits the time by step (VODKA 0.9.0 and 0.9.1). Water adds how much of it the processor worked or waited, how much memory Windows read back in, the time spent on copy queue calls and on textures the frame waited for, how many processor threads the game used and how many were idle, and whether VRAM was being trimmed. Switch: `LARP_LOG_HITCH_DETAIL=0`.
- The F9 and F10 overlays show Water's droplet.

- **Interface with DLSS frame generation**: DLSS is told which parts of the screen the map, subtitles, menus and the F9/F10 overlay cover, so it can keep them out of the movement of the scene behind them. This is meant to stop the interface from smearing (Tequila 0.6.0). If Streamline refuses it, frame generation goes on without it. Switch: `LARP_FG_UI_ALPHA=0`.
- Object data that could not be copied in time, because upload memory was short, is copied again at the next chance. Before, objects could keep old data (Tequila 0.6.0). Switch: `LARP_HEAP_MISSED_AGAIN=0`.
- **Keep GPU awake in menus** (Settings → Advanced, or F10), off by default: the graphics card does not slow down in the pause menu and on black screens, for less stutter on the way back. It makes more heat, and stops by itself after three minutes in one menu (Tequila 0.6.0).

**Frame pacing**
- Water starts to trim VRAM later on cards with less than 10 GB: at 4991 MB instead of 4607 MB on a 6 GB laptop card with frame generation, the same as VODKA 0.8.1. The lower limit came from a frame generation reserve in VODKA 0.9.0, made for 12 GB cards. Water may now use up to 384 MB more VRAM, still inside the 5.0 GB budget. Switch: `LARP_FG_RESERVE=1` brings the reserve back.
- Small textures the game fills as it makes them keep their fast path until the budget itself is reached. Before, they lost it at the trim limit, and a frame could wait for them.
- Taken back: sending small uploads to the graphics queue by default, and the higher priority of the texture and cleanup threads. Both came with the build of December 23 and long frames got more common with it.
- **Smooth frame pacing** (VODKA 0.9.0) is on by default. Turn it off in F10, in the launcher, or with `LARP_FRAME_PACING=0`.
- Fixes for frame generation, VSync, Reflex and pacing after loading.
- The frame limiter splits its wait between the game's flip and the final present, against one deadline, so a small timer delay does not move the frames after it (VODKA 0.9.2). It matters where the PC reaches the frame limit. Frame generation keeps its own pacing. Switch: `LARP_PRESENT_GATE=0`.

**Start and input**
- The low memory the game needs is reserved before anything else is loaded. On some PCs another program's module could take it first, and the game did not start (VODKA 0.9.2).
- Copies the game reads back wait for the shader writes they follow (VODKA 0.9.2).
- Left and right click work in the radial wheel inside vehicles again (VODKA 0.9.2).
- A rare stop right after the start, before the first picture, with `0x80000003` at `+0x31f50`: the game could copy shared shader constants into memory it had not set up yet. That copy is now left out until the memory is there. Switch: `LARP_FRAME_HEAP_GUARD=0`.

**Stability and saves (Tequila 0.6.0)**
- A save whose file is held by another program for a moment, such as a virus scanner, is tried again for up to a second instead of failing.
- Neural Rendering settings can be saved while it holds its folder.
- Two fixes for freezes where the game's threads wait for each other. Switches: `LARP_NODE_LOCK_PAIR=0`, `LARP_NODE_WAIT_S=0`.
- Several known crashes in the game's own scripts, such as with the parachute, at a camera cut or at the start of some missions, are caught and the game goes on. Switches: `LARP_PARACHUTE_GUARD=0`, `LARP_SCRIPT_GUARD=0`.

**Defaults**
- `LARP_HEAP_DIRECT=0`, `LARP_DEFER_LISTS=0`, `LARP_GEOMETRY_CHUNK_MB=1` and other 6 GB switches moved out of the engine into the preset Low VRAM (6 GB).
- `LARP_HOST_OFFLOCK_PREP`, `LARP_IN_PLAY_WORKERS` and `LARP_COLD_PSO_EVICT` belong to the old engine and are gone.

### Launcher (`Water.exe`)

- New interface: a side rail with Play, Settings, Saves, Mods, System, Runtimes and Logs. Ctrl+1 to Ctrl+7 switch pages.
- Play shows the preset, the profile, what is ready, and the estimated video memory of your settings.
- After a run of a few minutes, the VRAM figure is the measured one for these settings (median to peak), not the estimate. Settings that stayed inside the budget are no longer called too much for the card.
- The VRAM estimate counts the texture pools at the size they have on your card. It took those of an 8 GB card for every smaller one, which read about 0.4 GB too high on 6 GB. It can go past your budget when settings ask for more. The engine itself still uses the same budget.
- Play shows the FPS of your last run for each set of settings, measured in the open world on your own PC and before frame generation. It needs at least a minute of play.
- Max FPS asks for fewer draws: draw distance 40%, object detail distance 0.25, crowds and traffic 25%. Pick the preset again to get this in an existing profile.
- **Presets fit your PC.** They look at the graphics card, its memory, the screen and the processor when you pick them. A profile you already have does not change until you pick a preset again.
  - Quality uses native DLSS (DLAA), Ultra Quality or Quality, whichever your card has the speed and the memory for at your resolution.
  - **Balanced has steps for each size of card**: 6, 8, 10, 12, 16 and 24 GB. From 10 GB it adds 16x anisotropic filtering, then better sun shadows, local shadows and reflections, and lighting and water. Quality is one step ahead of it. A card without speed to spare at your resolution stops at the first step. The first start after a change prepares some shaders again.
  - Quality turns on Beer RR on fast RTX 40 and 50 cards with 12 GB or more, at 1080p, on some at 1440p, and with the fastest at 4K in the Performance mode. The preset picked by itself on the first run leaves it off.
  - **Quality uses the console profile Series X** where the card has 12 GB or more and the speed for it. On a 4K screen it then goes down to Balanced or Performance upscaling if it has to, which is still a sharper picture than the 1440p of Series S. All other cards stay on Series S, and Series X can be picked by hand on any of them. Another preset goes back to Series S if Quality had changed it.
- **PS5 Pro sets the whole picture.** It changed the detail settings only, so on top of Low VRAM or Max FPS the upscaler stayed on Performance and the textures coarse. It now brings the picture of Quality with it and leaves Low VRAM behind. Frame generation stays as it is. Another preset can be picked on top, and Undo goes back whole. Low VRAM takes its place whole, and Series S or X takes back all it set and gives the preset its own detail for the card again. Series X on top of Low VRAM works the same way, with the picture of Balanced.
  - On 6 GB cards, Balanced and Quality use textures one level down and less memory for hair and ray tracing.
  - With fewer than 16 processor threads, draw distance and crowds are shorter in all presets but Max FPS and Low VRAM.
  - The lines under Max FPS and Balanced name the memory of your own card.
- Turning on Beer RR also turns on DLSS and Ray Reconstruction. Turning off one of those turns it off.
- Reflex Frame Warp cannot be turned on for now: the page its file came from was taken down.
- **Launcher shortcut** (Settings → Launcher): puts a shortcut on the desktop that opens Water. The other shortcut still starts the game directly.
- The first run picks a preset for the card: 6 GB, 8 to 11 GB, or 12 GB and more. It is applied once and never to saved settings.
- The memory estimate counts 5.0 GB as usable on a 6 GB laptop card, which is what Windows gives it. It said 4.8 GB before the first measured session. Cards with 8 GB and more keep their numbers.
- Low VRAM (6 GB) is an optional preset. A config from 0.1.0 with that tuning keeps it.
- Themes: Abyss, Lagoon, Twilight, Paper, Vice, Ocean and Leonida. Saved custom colors stay.
- A maximized window no longer covers the taskbar.
- Updates stay off. The choice of older VODKA or Tequila versions is gone.
- Shader check pinned to the 0.2.0 pack (212 files).

## 0.1.0 - first public release

First public release of Water, a custom port of Tequila 0.4.3 tuned for 6 GB NVIDIA RTX cards.

### Engine (`engine\water.exe`)

- Based on Tequila v0.4.3 (GPL-3.0-or-later, fork of VODKA). Reports version 0.4.3.
- VRAM trim and memory management work adapted from Tequila 0.5.0: background VRAM trimmer, 4 MiB copy heaps, spill recovery, no-pool attribution, idle texture heap rollback, idle copies and RT scratch release, idle RR guides, idle frame generation input copies, geometry heap slack, and smaller RT slabs on small cards.
- Stutter fixes from the 0.5.1 work: multi-threaded GPU heap pass, skipped repeated copies, earlier heap pass work, and other CPU overhead reductions.
- Road texture fix: DirectStorage urgent reads go first, repeated upload checks are skipped, and placement lists are not copied when valid.
- New default engine switches, chosen after testing on the 6 GB machine:
  - `LARP_HEAP_DIRECT=0` (parallel heap feed copies)
  - `LARP_DEFER_LISTS=0` (deferred lists off)
  - `LARP_GEOMETRY_CHUNK_MB=1`
  - `LARP_HOST_OFFLOCK_PREP=1`
  - `LARP_IN_PLAY_WORKERS=3`
  - `LARP_COLD_PSO_EVICT=0` (cold pipelines are not let go)
  Every switch can still be changed with its environment variable.

### Launcher (`Water.exe`)

- Water 0.1.0 branding and low-VRAM launch plan.
- New installs start with the tested 6 GB settings: 1664x936, Series S console, DLSS Ultra Performance with 2x frame generation, ray tracing on, 384 MB stream budget, 5300 MB card budget, 1 MB kept mips, mip bias -0.5, Ultimate Edition and Vice City Pack on, and the tested `settings.ini` (shipped as `data\7952987A\settings.ini`). Saved configs keep their own values.
- Automatic updates are off. "Check for updates" reports the current version, and no older versions are offered. Water never downloads or installs a Tequila or VODKA release over itself.
- Shader audit pinned to the 0.4.3 shader pack (211 files).

### Notes

- First start compiles shaders and pipelines once.
- No game files and no runtime DLLs are shipped. Install runtimes from the launcher's Runtimes tab.
