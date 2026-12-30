//! "Report a problem": one zip with the diagnostics, the logs and the settings, copied as a file, ready to be pasted into a chat. It is made in the
//! launcher's own folder and stays there: nothing is sent. Every line of every file goes through [`Redactor`]; no save, no memory dump, no picture and
//! nothing made from the game's files goes in.
//!
//! After Tequila's `report.rs` (GPL-3.0-or-later): the list of other programs' logs and the way the file gets on the clipboard are from there.
use super::*;
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Seek, SeekFrom, Write as _},
    path::PathBuf,
    time::SystemTime,
};

/// The end of a log is what counts: so much of Water's own, and of another program's.
const OWN_LOG: u64 = 4 << 20;
/// Of a log that a newer one has taken the place of (`launcher.log.1`).
const OLD_LOG: u64 = 1 << 20;
const OTHER_LOG: u64 = 512 << 10;
/// So many reports are kept.
const KEPT: usize = 10;
const TITLE: &str = "7952987A";
/// Logs and settings of what players use beside Water.
const OTHERS: &[&str] = &[
    "optiscaler.log", "optiscaler.ini", "dlssg_to_xefg.log", "dlssg_to_fsr3.log", "nvngx.log", "fakenvapi.log", "fakenvapi.ini", "mfg-unlocker.log",
    "mfgunlocker.log", "rtxmfg-universal.log", "rtxmfg-universal.json", "rtx40mfg-ui.ini", "xemfg.log", "sl.log", "streamline.log", "dlssg_sm86.log",
    "dlssg_sm86.ini", "nvngx_dlss.log", "vise.log", "vise.ini", "vicehook.log", "dinput8.log", "winmm.log", "reshade.log", "dynamicweatherseasons.log",
    "rain-fix.log", "variableweather.log", "truekeys.log",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bundle {
    name: String,
    /// On the clipboard, as a file.
    copied: bool,
}

/// The files of `folder` with their names, in the names' order.
fn files_in(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut all: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .collect();
    all.sort();
    all
}

/// The last `most` bytes of a text, from the beginning of a line on.
fn tail(path: &Path, most: u64) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(most))).ok()?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    if size <= most {
        return Some(text.into_owned());
    }
    let whole = text.split_once('\n').map_or("", |(_, rest)| rest);
    Some(format!("(the last {} of {} KiB)\n{whole}", most >> 10, size >> 10))
}

struct Pages<'a> {
    scrub: &'a Redactor,
    list: Vec<(String, Vec<u8>)>,
}

impl Pages<'_> {
    fn text(&mut self, name: &str, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        // (Some thousand long lines and two dozen patterns: on a few threads, or the player waits.)
        let lines: Vec<&str> = text.lines().collect();
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2)).clamp(1, 8);
        let clean = |part: &[&str]| part.iter().map(|line| self.scrub.line(line) + "\n").collect::<String>();
        let out = std::thread::scope(|scope| {
            let parts: Vec<_> = lines.chunks((lines.len() / threads).max(256)).map(|part| scope.spawn(move || clean(part))).collect();
            parts.into_iter().map(|part| part.join().unwrap_or_else(|_| "<PRIVATE>\n".into())).collect::<String>()
        });
        // (The name of a file can be the player's as well.)
        let name = name.split('/').map(|part| self.scrub.line(part).replace(['<', '>'], "_")).collect::<Vec<_>>().join("/");
        self.list.push((name, out.into_bytes()));
    }

    fn file(&mut self, name: &str, path: &Path, most: u64) {
        if let Some(text) = tail(path, most) {
            self.text(name, &text);
        }
    }
}

/// How much of a log of Water's own.
fn most_of(name: &str) -> u64 {
    if name.to_ascii_lowercase().ends_with(".log") { OWN_LOG } else { OLD_LOG }
}

/// What is in the folders where mods and other programs' libraries are: names and sizes, not the files.
fn beside(config: &Config) -> String {
    let Some(engine) = config.paths.larp_exe.parent().filter(|dir| dir.is_absolute()) else { return String::new() };
    let library = |name: &str| [".dll", ".asi", ".lua", ".luau"].iter().any(|end| name.to_ascii_lowercase().ends_with(end));
    let mut text = String::new();
    let own = config.paths.mods_dir.clone();
    for (place, folder) in [
        ("engine", engine.to_owned()), ("engine/native", engine.join("native")), ("engine/mods", engine.join("mods")), ("engine/plugins", engine.join("plugins")),
        ("engine/scripts", engine.join("scripts")), ("engine/native/plugins", engine.join("native").join("plugins")), ("mods", own),
    ] {
        if !folder.is_absolute() {
            continue;
        }
        for (name, path) in files_in(&folder).into_iter().filter(|(name, _)| library(name)) {
            let _ = writeln!(text, "{place}/{name}  {} bytes", fs::metadata(path).map_or(0, |meta| meta.len()));
        }
    }
    text
}

fn pages(config: &Config, base: &Path, summary: &str) -> Vec<(String, Vec<u8>)> {
    let scrub = Redactor::new(&config.paths, base);
    let mut pages = Pages { scrub: &scrub, list: Vec::new() };
    pages.text("summary.txt", summary);
    let is_log = |name: &str| name.to_ascii_lowercase().contains(".log");
    for (name, path) in files_in(&base.join("logs")).into_iter().filter(|(name, _)| is_log(name)) {
        pages.file(&format!("launcher/{name}"), &path, most_of(&name));
    }
    if config.paths.data_dir.is_absolute() {
        let title = config.paths.data_dir.join(TITLE);
        for (name, path) in files_in(&title.join("logs")).into_iter().filter(|(name, _)| is_log(name)) {
            pages.file(&format!("game/{name}"), &path, most_of(&name));
        }
        for name in ["crashes.log", "settings.ini", "vram-observed.json"] {
            pages.file(&format!("game/{name}"), &title.join(name), OWN_LOG);
        }
        pages.file("game/stalls.log", &config.paths.data_dir.join("stalls.log"), OTHER_LOG);
    }
    pages.file("launcher/water-config.json", &base.join("water-config.json"), OTHER_LOG);
    if config.paths.bindings.is_absolute() {
        pages.file("launcher/bindings.ini", &config.paths.bindings, OTHER_LOG);
    }
    pages.text("mods.txt", &beside(config));
    let engine = config.paths.larp_exe.parent().map(Path::to_owned).unwrap_or_default();
    let mut seen = HashSet::new();
    for (place, folder) in [("engine", engine.clone()), ("native", engine.join("native")), ("mfg", engine.join("mfg")), ("mods", engine.join("mods")), ("game", config.paths.game_dir.clone())] {
        if !folder.is_absolute() || !seen.insert(folder.clone()) {
            continue;
        }
        for (name, path) in files_in(&folder).into_iter().filter(|(name, _)| OTHERS.contains(&name.to_ascii_lowercase().as_str())) {
            pages.file(&format!("others/{place}/{name}"), &path, OTHER_LOG);
        }
    }
    pages.list
}

fn folder(base: &Path) -> PathBuf {
    base.join("logs").join("reports")
}

/// `water-0.5.0-report-1798618281.zip`, the seconds since 1970 behind it.
fn is_report(name: &str) -> bool {
    name.strip_prefix("water-").and_then(|rest| rest.strip_suffix(".zip")).and_then(|rest| rest.split_once("-report-")).is_some_and(|(version, time)| {
        !version.is_empty() && !version.contains("..") && version.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            && !time.is_empty() && time.bytes().all(|b| b.is_ascii_digit())
    })
}

fn make(config: &Config, base: &Path, summary: &str) -> Result<(String, PathBuf)> {
    let folder = folder(base);
    fs::create_dir_all(&folder).context("Creating the folder for reports")?;
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let name = format!("water-{}-report-{time}.zip", updater::CURRENT_VERSION);
    let mut file = tempfile::NamedTempFile::new_in(&folder).context("Creating the report")?;
    {
        let mut zip = zip::ZipWriter::new(file.as_file_mut());
        for (name, bytes) in pages(config, base, summary) {
            zip.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated))?;
            zip.write_all(&bytes)?;
        }
        zip.finish()?;
    }
    let path = folder.join(&name);
    file.persist(&path).context("Writing the report")?;
    let mut old: Vec<_> = files_in(&folder).into_iter().filter(|(name, _)| is_report(name)).collect();
    old.sort_by_key(|(_, path)| fs::metadata(path).and_then(|meta| meta.modified()).ok());
    for (_, path) in &old[..old.len().saturating_sub(KEPT)] {
        let _ = fs::remove_file(path);
    }
    Ok((name, path))
}

/// The report of that name, and no other file.
fn path_of(base: &Path, name: &str) -> Result<PathBuf> {
    ensure!(is_report(name), "This is no report");
    let path = folder(base).join(name);
    ensure!(path.is_file(), "The report is no longer there");
    Ok(path)
}

/// `DROPFILES` with this one path, as Explorer has it for a copied file.
fn dropped(path: &Path) -> Result<Vec<u8>> {
    let path = std::path::absolute(path)?;
    let text = path.to_str().context("The report's path is not Unicode")?;
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    // Where the names begin, a point (0, 0), not of a window's frame, wide characters.
    let mut bytes: Vec<u8> = [20u32, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes).collect();
    bytes.extend(text.encode_utf16().chain([0, 0]).flat_map(u16::to_le_bytes));
    Ok(bytes)
}

#[cfg(windows)]
fn copy(path: &Path) -> Result<()> {
    use windows::Win32::{
        Foundation::{GlobalFree, HANDLE},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    const CF_HDROP: u32 = 15;
    struct Closed;
    impl Drop for Closed {
        fn drop(&mut self) {
            // SAFETY: made only after the clipboard was opened on this thread.
            let _ = unsafe { CloseClipboard() };
        }
    }
    let bytes = dropped(path)?;
    // SAFETY: a block of that size, ours until the clipboard has taken it.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let give = || -> Result<()> {
            let to = GlobalLock(block);
            ensure!(!to.is_null(), "No memory for the clipboard");
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(block);
            // (Another program may have it open for a moment.)
            let opened = (0..10).any(|n| {
                if n > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                OpenClipboard(None).is_ok()
            });
            ensure!(opened, "The clipboard is in use");
            let _closed = Closed;
            EmptyClipboard()?;
            SetClipboardData(CF_HDROP, Some(HANDLE(block.0)))?;
            Ok(())
        };
        give().inspect_err(|_| _ = GlobalFree(Some(block)))
    }
}

#[cfg(not(windows))]
fn copy(_: &Path) -> Result<()> {
    anyhow::bail!("Only on Windows")
}

#[tauri::command]
pub(crate) async fn make_report(state: State<'_, Launcher>, config: Config) -> Reply<Bundle> {
    let base = state.base.clone();
    let history = state.runner.history.lock().unwrap().clone();
    async_runtime::spawn_blocking(move || {
        let summary = report(&config, &base, &history, MAX_LINES, &hardware::for_diagnostics());
        let (name, path) = make(&config, &base, &summary).map_err(|error| format!("{error:#}"))?;
        Ok(Bundle { name, copied: copy(&path).is_ok() })
    })
    .await
    .map_err(|_| "Could not create the report.".to_owned())?
}

/// Shows it in its folder, to be dragged into a chat.
#[tauri::command]
pub(crate) fn show_report(state: State<'_, Launcher>, name: String) -> Reply<()> {
    let show = || -> Result<()> {
        let path = path_of(&state.base, &name)?;
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let explorer = PathBuf::from(std::env::var_os("WINDIR").context("The Windows folder could not be located")?).join("explorer.exe");
            process::command(explorer).raw_arg(format!("/select,\"{}\"", path.display())).spawn().context("Opening the folder of the report")?;
        }
        #[cfg(not(windows))]
        let _ = path;
        Ok(())
    };
    show().map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Water's folder of a player whose name is in everything it can be in, and what must never go in.
    fn player(root: &Path) -> Config {
        let base = root.join("Users").join("Jane Doe").join("Water");
        let write = |name: &str, text: &str| {
            let path = base.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let mut config = Config::default();
        config.paths.larp_exe = base.join("engine").join("water.exe");
        config.paths.data_dir = base.join("data");
        config.paths.cache_dir = base.join("cache");
        config.paths.game_dir = base.join("game");
        config.paths.bindings = base.join("bindings.ini");
        let home = base.display().to_string();
        write("water-config.json", &serde_json::to_string_pretty(&config).unwrap());
        write("bindings.ini", "forward = W\n");
        write("logs/launcher.log", &format!("start {home}\\engine\\water.exe\nmail jane.doe@example.com from 192.168.3.4\ntoken: abc123\nframe 7 took 33 ms\n"));
        write("logs/notes.txt", "MINE");
        write("logs/reports/water-0.4.0-report-1.zip", "old");
        write("data/7952987A/logs/water-native.log", &format!("frames: 30.0 fps\nopened \"{home}\\data\\x\"\n"));
        write("data/7952987A/crashes.log", "crash at game+0x12");
        write("data/7952987A/settings.ini", "[picture]\nfine_hair = on\n");
        write("data/7952987A/saves/SGTA50000", "THE-SAVE");
        write("data/7952987A/temp/crash.dmp", "THE-DUMP");
        write("engine/vise.log", "vise is up");
        write("engine/own-secrets.txt", "THE-SECRET");
        write("engine/dinput8.dll", "MZ");
        write("engine/native/render.pack", "THE-GAME");
        config
    }

    fn read(path: &Path) -> Vec<(String, String)> {
        let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        (0..zip.len())
            .map(|i| {
                let mut file = zip.by_index(i).unwrap();
                let mut text = String::new();
                file.read_to_string(&mut text).unwrap();
                (file.name().to_owned(), text)
            })
            .collect()
    }

    #[test]
    fn a_report_has_the_logs_and_settings_and_nothing_of_the_players() {
        let root = tempfile::tempdir().unwrap();
        let config = player(root.path());
        let base = root.path().join("Users").join("Jane Doe").join("Water");
        let (name, path) = make(&config, &base, "Water diagnostics\nGPU: a card\n").unwrap();
        assert!(is_report(&name) && path_of(&base, &name).unwrap() == path);
        let files = read(&path);
        let names: Vec<_> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["summary.txt", "launcher/launcher.log", "game/water-native.log", "game/crashes.log", "game/settings.ini", "launcher/water-config.json", "launcher/bindings.ini",
            "mods.txt", "others/engine/vise.log"]);
        let all = files.iter().map(|(_, text)| text.as_str()).collect::<String>();
        for there in ["GPU: a card", "frame 7 took 33 ms", "30.0 fps", "crash at game+0x12", "fine_hair = on", "forward = W", "vise is up", "engine/dinput8.dll  2 bytes", "<LAUNCHER>"] {
            assert!(all.contains(there), "{there}\n{all}");
        }
        for never in ["Jane", "jane", "Doe", "example.com", "192.168", "abc123", "THE-", "MINE", root.path().file_name().unwrap().to_str().unwrap()] {
            assert!(!all.contains(never), "{never}\n{all}");
        }
    }

    #[test]
    fn only_reports_are_shown_and_only_the_last_are_kept() {
        let root = tempfile::tempdir().unwrap();
        let config = player(root.path());
        let base = root.path().join("Users").join("Jane Doe").join("Water");
        for n in 0..15 {
            fs::write(folder(&base).join(format!("water-0.5.0-report-{n}.zip")), "old").unwrap();
        }
        fs::write(folder(&base).join("mine.zip"), "mine").unwrap();
        let (name, _) = make(&config, &base, "x").unwrap();
        let left: Vec<_> = files_in(&folder(&base)).into_iter().map(|(name, _)| name).collect();
        assert_eq!(left.iter().filter(|name| is_report(name)).count(), KEPT);
        assert!(left.contains(&name) && left.contains(&"mine.zip".to_owned()));
        for other in ["mine.zip", "..\\..\\water-config.json", "water-0.5.0-report-.zip", "water-..-report-1.zip", "water-0.5.0-report-1.zip.exe", "water-0.5.0-report-1/..zip", ""] {
            assert!(path_of(&base, other).is_err(), "{other}");
        }
    }

    #[test]
    fn a_long_log_keeps_its_end_from_a_whole_line_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.log");
        fs::write(&path, (0..1000).map(|n| format!("line {n}\n")).collect::<String>()).unwrap();
        let end = tail(&path, 1024).unwrap();
        assert!(end.starts_with("(the last 1 of 8 KiB)\nline ") && end.ends_with("line 999\n") && end.len() < 1100, "{end}");
        assert_eq!(tail(&path, 1 << 20).unwrap().lines().count(), 1000);
    }

    #[test]
    fn the_copied_file_is_told_as_explorer_tells_it() {
        let bytes = dropped(Path::new(r"\\?\C:\W\water-0.5.0-report-1.zip")).unwrap();
        assert_eq!(bytes[..20], [20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        let text: Vec<u16> = bytes[20..].chunks(2).map(|two| u16::from_le_bytes([two[0], two[1]])).collect();
        assert_eq!(text, r"C:\W\water-0.5.0-report-1.zip".encode_utf16().chain([0, 0]).collect::<Vec<_>>());
    }

    /// `WATER_REPORT_BASE`: a real folder of Water's. Says what a report of it has and that this PC's names are in none.
    #[test]
    #[ignore]
    fn a_report_of_a_real_folder() {
        let base = PathBuf::from(std::env::var_os("WATER_REPORT_BASE").unwrap());
        let config: Config = serde_json::from_slice(&fs::read(base.join("water-config.json")).unwrap()).unwrap();
        let began = std::time::Instant::now();
        let summary = report(&config, &base, &History::default(), MAX_LINES, &hardware::for_diagnostics());
        let list = pages(&config, &base, &summary);
        let out = tempfile::tempdir().unwrap();
        println!("{} files in {:.1} s", list.len(), began.elapsed().as_secs_f32());
        for (name, bytes) in &list {
            println!("{:>8} KiB  {name}", bytes.len() >> 10);
            let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
            for key in ["USERNAME", "COMPUTERNAME"] {
                let own = std::env::var(key).unwrap().to_ascii_lowercase();
                assert!(!text.contains(&own), "{key} is in {name}");
            }
        }
        let (_, path) = make(&config, out.path(), &summary).unwrap();
        println!("the zip: {} KiB", fs::metadata(path).unwrap().len() >> 10);
        if let Some(to) = std::env::var_os("WATER_REPORT_OUT") {
            for (name, bytes) in &list {
                let path = Path::new(&to).join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, bytes).unwrap();
            }
        }
    }
}
