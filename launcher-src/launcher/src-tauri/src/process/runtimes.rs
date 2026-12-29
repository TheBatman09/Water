use super::*;

pub fn runtime_dir(exe: &Path) -> Result<PathBuf> {
    config::validate_path("larpExe", exe)?;
    Ok(exe
        .parent()
        .context("The Water executable needs a parent directory")?
        .to_owned())
}

pub(super) fn resolve_runtime_dir(
    root: &Path,
    game_dir: &Path,
    subdir: &str,
    marker: &str,
) -> Option<PathBuf> {
    [root.join(subdir), game_dir.join("bin").join(subdir)]
        .into_iter()
        .find(|dir| dir.join(marker).is_file())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DlssFg {
    NoPlugin,
    Int8,
    Unlocker,
}

/// What this launch starts with, from its environment and the saved choices.
/// F10 can change the first two while the game runs.
#[derive(Clone, Copy)]
pub(super) struct FrameGenChoice<'a> {
    pub generator: &'a str,
    pub multiplier: &'a str,
    /// The rate Intel's swap chain starts with. It replaces every other
    /// generator, whatever `generator` says.
    pub xess: Option<u32>,
    pub neural_rendering: bool,
}

impl<'a> FrameGenChoice<'a> {
    /// Reads `inherited` the way the game does (`settings::env` in larp-hle,
    /// `xefg::asked` in larp-gpu): numbers work as well as names, and a value
    /// it cannot read leaves the saved choice in place.
    pub(super) fn resolve<'e>(
        inherited: impl Fn(&str) -> Option<&'e std::ffi::OsStr>,
        saved: &'a Values,
    ) -> Self {
        let env = |key| {
            let text = inherited(key)?.to_str()?.trim().to_ascii_lowercase();
            (!text.is_empty()).then_some(text)
        };
        let saved = |key: &str| saved.get(key).map(String::as_str);
        let generator = match env("LARP_FRAME_GENERATOR").as_deref() {
            Some("1" | "dlss") => Some("dlss"),
            Some("2" | "fsr") => Some("fsr"),
            Some("xess") => Some("xess"),
            _ => None,
        }
        .or_else(|| saved("frame_generator"))
        .unwrap_or(DEFAULT);
        let multiplier = match env("LARP_FRAME_GENERATION").as_deref() {
            Some("0" | "off") => Some("off"),
            Some("1" | "2" | "2x") => Some("2x"),
            Some("3" | "3x") => Some("3x"),
            Some("4" | "4x") => Some("4x"),
            _ => None,
        }
        .or_else(|| saved("frame_generation"))
        .unwrap_or("off");
        let rate = |text: &str| {
            let rate = text.trim_end_matches('x').parse().ok();
            rate.filter(|n| (2..=4).contains(n))
        };
        // Once set, the variable decides alone, also when it says off.
        let xess = match env("LARP_XESS_FG") {
            Some(text) => rate(&text),
            None if generator == "xess" => rate(multiplier),
            None => None,
        };
        Self {
            generator,
            multiplier,
            xess,
            neural_rendering: matches!(saved("neural_rendering"), Some("on" | "force on")),
        }
    }

    /// DLSS generates from the first frame. Auto tries DLSS on RTX.
    pub(super) fn starts_dlss(&self) -> bool {
        self.xess.is_none()
            && matches!(self.multiplier, "2x" | "3x" | "4x")
            && matches!(self.generator, DEFAULT | "dlss")
    }
}

/// What DLSS frame generation needs loaded before the game creates its
/// device. Streamline settles its support there, so RTX 20/30 get their hook
/// on every launch that may switch DLSS on in F10, also while frame
/// generation is off or FSR generates. Keep in step with launchHook in
/// runtimePlan.ts.
pub(super) fn dlss_fg_runtime(
    launch: &config::LaunchOptions,
    streamline_present: bool,
    choice: FrameGenChoice<'_>,
    nvidia_arch: impl FnOnce() -> Option<String>,
) -> DlssFg {
    let int8 = launch.dlss_int8 != "off";
    // XeSS replaces the swap chain at startup and leaves Streamline out.
    if !streamline_present || choice.xess.is_some() || !(int8 || launch.use_mfg_unlocker) {
        return DlssFg::NoPlugin;
    }
    match nvidia_arch().as_deref() {
        Some("turing" | "ampere") if int8 => DlssFg::Int8,
        // openNR pauses while the unlocker generates frames (#3790). Load it
        // for an openNR player only when they saved DLSS frame generation, so
        // Auto keeps picking FSR in F10 and neural rendering keeps running.
        Some("turing" | "ampere")
            if launch.use_mfg_unlocker && (choice.starts_dlss() || !choice.neural_rendering) =>
        {
            DlssFg::Unlocker
        }
        // Native 2x is ready without a plugin (#3798).
        Some("ada")
            if launch.use_mfg_unlocker && choice.starts_dlss() && choice.multiplier != "2x" =>
        {
            DlssFg::Unlocker
        }
        _ => DlssFg::NoPlugin,
    }
}

pub(super) fn resolve_mfg_unlocker(
    root: &Path,
    game_dir: &Path,
    launch: &config::LaunchOptions,
    runtime: DlssFg,
) -> Result<Option<PathBuf>> {
    if runtime != DlssFg::Unlocker {
        return Ok(None);
    }
    if !launch.mfg_unlocker.as_os_str().is_empty() {
        config::validate_path("mfgUnlocker", &launch.mfg_unlocker)?;
        return Ok(Some(launch.mfg_unlocker.clone()));
    }
    Ok([
        root.join("mfg").join("MFGUnlocker.dll"),
        game_dir.join("bin").join("mfg").join("MFGUnlocker.dll"),
    ]
    .into_iter()
    .find(|file| file.is_file()))
}

/// The MFG Unlocker's settings.
pub(super) const MFG_UI_INI: &str = "RTX40MFG-UI.ini";

/// What they say from our side, and whether that goes over what a player chose: its menu does not open over the game on
/// the first start (its key still opens it), and its guesses at depth and motion for games without DLSS stay out of a
/// game that hands DLSS the real ones.
const MFG_UI_WANTED: &[(&str, &str, &str, bool)] =
    &[("Overlay", "FirstLaunchMenuShown", "1", true), ("SceneFeed", "Enabled", "0", false)];

/// Where the unlocker reads them for a program in `dir`. Since 1.8 it keeps them in a folder of its own, and takes in at
/// its next start what lies beside the program, where earlier versions read them: right for both until there is a folder.
fn mfg_ui_ini(dir: &Path) -> PathBuf {
    let own = dir.join("MFG-Unlocker").join(MFG_UI_INI);
    if own.is_file() { own } else { dir.join(MFG_UI_INI) }
}

/// `text` (an `RTX40MFG-UI.ini`) with [`MFG_UI_WANTED`], or `None` when it already says so.
pub(super) fn mfg_ui_settled(text: &str) -> Option<String> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut changed = false;
    for &(section, key, value, always) in MFG_UI_WANTED {
        changed |= ini_set(&mut lines, section, key, value, always);
    }
    changed.then(|| lines.join("\r\n") + "\r\n")
}

/// Whether `lines` had to change for `key=value` in `[section]`; without `always` another value stays.
fn ini_set(lines: &mut Vec<String>, section: &str, key: &str, value: &str, always: bool) -> bool {
    let head = format!("[{section}]");
    let line = format!("{key}={value}");
    let (mut inside, mut end) = (false, None);
    for (i, old) in lines.iter_mut().enumerate() {
        let trimmed = old.trim();
        if trimmed.starts_with('[') {
            inside = trimmed.eq_ignore_ascii_case(&head);
            if inside {
                end = Some(i + 1);
            }
            continue;
        }
        if inside && !trimmed.is_empty() {
            end = Some(i + 1);
        }
        if inside
            && let Some((name, now)) = trimmed.split_once('=')
            && name.trim().eq_ignore_ascii_case(key)
        {
            if !always || now.trim() == value {
                return false;
            }
            *old = line;
            return true;
        }
    }
    if let Some(at) = end {
        lines.insert(at, line);
        return true;
    }
    if lines.last().is_some_and(|l| !l.trim().is_empty()) {
        lines.push(String::new());
    }
    lines.extend([head, line]);
    true
}

/// Settles the unlocker's settings for the program that will load it: `water.exe`, or the native version's own, which
/// lies in the folder `native`.
pub(super) fn settle_mfg_ui(dir: &Path) {
    let ini = mfg_ui_ini(dir);
    // (One that is there and cannot be read as text stays as it is.)
    let text = match fs::read_to_string(&ini) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return eprintln!("could not read {}: {error}", ini.display()),
    };
    if let Some(settled) = mfg_ui_settled(&text)
        && let Err(error) = fs::write(&ini, settled)
    {
        eprintln!("could not write {}: {error}", ini.display());
    }
}

/// The unlocker of a start that is to have XeMFG ([`crate::xemfg::wanted`]), and the folder with Intel's files for it.
pub(super) fn xemfg_parts(root: &Path, game_dir: &Path, launch: &config::LaunchOptions, settings: &Values) -> Option<(PathBuf, PathBuf)> {
    if !crate::xemfg::wanted(launch, settings) {
        return None;
    }
    let unlocker = resolve_mfg_unlocker(root, game_dir, launch, DlssFg::Unlocker).ok()?.filter(|file| file.is_file())?;
    let xess = crate::xemfg::source(&unlocker, [root.join("xess"), game_dir.join("bin").join("xess")])?;
    Some((unlocker, xess))
}

/// The names the DLSS INT8 package comes with where a player installs it by hand, as its own guide says: Windows then
/// loads it with the program in that folder.
const INT8_PROXIES: [&str; 6] = ["version.dll", "winmm.dll", "dinput8.dll", "dbghelp.dll", "dxgi.dll", "d3d12.dll"];

/// Whether a `dlssg_sm86.ini` has it make the frames: `Enabled` of `[General]`, on when it is not there. (Tequila v0.8.2-rc5.)
fn int8_ini_makes(ini: &str) -> bool {
    let mut general = false;
    for line in ini.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with('[') {
            general = line.to_ascii_lowercase().starts_with("[general]");
        } else if general
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("enabled")
        {
            return !value.trim().starts_with('0');
        }
    }
    true
}

/// Such a one in `dirs`, if its settings have it make the frames (they do unless they say `Enabled=0`). It and the MFG
/// Unlocker do not bear each other in one process: the game ends at its start.
pub(super) fn own_int8(dirs: &[PathBuf]) -> Option<PathBuf> {
    let is_one = |file: &PathBuf| {
        file.is_file() && fs::read(file).is_ok_and(|bytes| bytes.windows(16).any(|at| at == b"DlssgProxy_Name\0"))
    };
    let makes = |file: &PathBuf| {
        let ini = fs::read(file.with_file_name("dlssg_sm86.ini")).unwrap_or_default();
        int8_ini_makes(&String::from_utf8_lossy(&ini))
    };
    dirs.iter().flat_map(|dir| INT8_PROXIES.map(|name| dir.join(name))).find(|file| is_one(file) && makes(file))
}
