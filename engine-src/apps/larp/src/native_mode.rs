//! The Native mode, for the classic one: `LARP_ENGINE=native` has `water-native.exe` beside this
//! program make the game's Windows version from the player's own copy and run it (`native/` in the
//! source, from Tequila, Darner, Hustler and LarpSandwich Native). It is a program of its own, so
//! nothing here changes for a classic start. Where it cannot be, the classic mode starts, and the
//! reason stands in a line of the output.
//!
//! Both have the same data folder (`LARP_DATA_DIR`): one set of saves and one `settings.ini`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
#[cfg(windows)]
use std::{fs::File, os::windows::fs::OpenOptionsExt, sync::OnceLock, time::{Duration, Instant}};

#[cfg(windows)]
use anyhow::{Result, bail};

const ENGINE: &str = "LARP_ENGINE";
const PROGRAM: &str = "water-native.exe";
/// Its exit code for "start the classic mode"; why was said (`CLASSIC` in `native/apps/larp/src/main.rs`).
const CLASSIC: i32 = 111;

fn asked(engine: Option<&str>) -> bool {
    engine.is_some_and(|e| e.trim().eq_ignore_ascii_case("native"))
}

/// What a start was given.
pub struct Run<'a> {
    pub game: &'a Path,
    pub series_s: bool,
    /// Both in MB.
    pub stream_budget: Option<u64>,
    pub card_budget: Option<u64>,
    /// For the game itself.
    pub arguments: &'a [String],
}

impl Run<'_> {
    fn line(&self) -> Vec<OsString> {
        let mut line: Vec<OsString> = vec!["run".into(), self.game.into()];
        if self.series_s {
            line.push("--series-s".into());
        }
        for (name, mb) in [("--stream-budget", self.stream_budget), ("--card-budget", self.card_budget)] {
            if let Some(mb) = mb {
                line.extend([name.into(), mb.to_string().into()]);
            }
        }
        if !self.arguments.is_empty() {
            line.push("--".into());
            line.extend(self.arguments.iter().map(OsString::from));
        }
        line
    }
}

/// Runs the game in the Native mode if that is asked for: the exit code once it is over. `None`:
/// the classic start goes on.
pub fn run(run: &Run) -> Option<i32> {
    if !asked(std::env::var(ENGINE).ok().as_deref()) {
        return None;
    }
    // (Whatever the classic start begins anew is classic.)
    let go_on = |why: Option<String>| {
        if let Some(why) = why {
            println!("engine         native: not used: {why}");
        }
        // SAFETY: the start's first thread, before the game's.
        unsafe { std::env::set_var(ENGINE, "classic") };
        None
    };
    let program = match beside() {
        Ok(program) => program,
        Err(why) => return go_on(Some(why)),
    };
    larp_core::logging::flush();
    let mut other = match Command::new(&program).args(run.line()).spawn() {
        Ok(other) => other,
        Err(e) => return go_on(Some(format!("{}: {e}", program.display()))),
    };
    let _with_us = tie(&other);
    match other.wait() {
        Ok(ended) => match ended.code() {
            Some(CLASSIC) => go_on(None),
            code => Some(code.unwrap_or(1)),
        },
        Err(e) => {
            println!("engine         native: {e}");
            Some(1)
        }
    }
}

/// The game before this one may just be about to end.
#[cfg(windows)]
const ENDS: Duration = Duration::from_secs(16);

/// Waits until nobody else plays with the saves of the game in `folder`, in whichever mode, and
/// keeps them for this process: two would each write what they know over what the other wrote. An
/// error: somebody does. (Tequila's `native/saves.rs`; `native/`'s `system/alone.rs` holds the same file.)
#[cfg(windows)]
pub fn alone_with_the_saves(folder: &Path) -> Result<()> {
    static HELD: OnceLock<File> = OnceLock::new();
    let config = larp_core::Config::load()?;
    let manifest = std::fs::read_to_string(folder.join("MicrosoftGame.config")).unwrap_or_default();
    let title = larp_hle::runtime::Title::from_manifest(&manifest);
    if let Some(file) = held(&config.data_dir.join(format!("{:08X}", title.id)), ENDS)? {
        let _ = HELD.set(file);
    }
    Ok(())
}

#[cfg(windows)]
/// `None`: nobody can say, which has nothing to do with another game and is no reason not to play.
fn held(folder: &Path, ends: Duration) -> Result<Option<File>> {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    let began = Instant::now();
    let _ = std::fs::create_dir_all(folder);
    loop {
        let taken = File::options().write(true).create(true).truncate(true).share_mode(0).custom_flags(DELETE_ON_CLOSE).open(folder.join("playing"));
        let why = match taken {
            Ok(file) => return Ok(Some(file)),
            Err(why) => why,
        };
        // (Access is denied to one that is just going away.)
        let over = began.elapsed() >= ends;
        match why.raw_os_error() {
            Some(SHARING_VIOLATION) if over => bail!("the game is running already with the saves in {}: close it first", folder.display()),
            Some(SHARING_VIOLATION) => {}
            Some(ACCESS_DENIED) if !over => {}
            _ => {
                tracing::warn!("saves: nobody can say whether the game runs already: {}: {why}", folder.display());
                return Ok(None);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn beside() -> std::result::Result<PathBuf, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let program = own.with_file_name(PROGRAM);
    if program.is_file() { Ok(program) } else { Err(format!("there is no {PROGRAM} beside {}", own.display())) }
}

/// Has `other` end when this process does, as when the launcher stops the game. Not what `other`
/// started itself: the game hears that its starter went and ends in good order, with its saves whole.
#[cfg(windows)]
fn tie(other: &Child) -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: a job of our own with a structure of its size, and a process that lives.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let job = OwnedHandle::from_raw_handle(job.cast());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        let size = size_of_val(&limits) as u32;
        let set = SetInformationJobObject(job.as_raw_handle().cast(), JobObjectExtendedLimitInformation, (&raw const limits).cast(), size);
        (set != 0 && AssignProcessToJobObject(job.as_raw_handle().cast(), other.as_raw_handle().cast()) != 0).then_some(job)
    }
}

#[cfg(not(windows))]
fn tie(_: &Child) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_native_asks_for_it() {
        assert!(asked(Some("native")) && asked(Some(" Native ")));
        assert!([None, Some(""), Some("classic"), Some("auto"), Some("1")].into_iter().all(|e| !asked(e)));
    }

    #[cfg(windows)]
    #[test]
    fn one_game_at_a_time_has_the_saves() {
        let at = std::env::temp_dir().join(format!("water-saves-{}", std::process::id()));
        let first = held(&at, Duration::ZERO).unwrap().unwrap();
        assert!(held(&at, Duration::from_millis(250)).unwrap_err().to_string().contains("running already"));
        drop(first);
        drop(held(&at, Duration::from_secs(20)).unwrap().unwrap());
        assert_eq!(std::fs::read_dir(&at).unwrap().count(), 0);
        std::fs::remove_dir(&at).unwrap();
    }

    #[test]
    fn the_line_says_what_the_start_was_given() {
        let arguments = ["-skipToIIS".to_owned()];
        let all = Run { game: "g.exe".as_ref(), series_s: true, stream_budget: None, card_budget: Some(5000), arguments: &arguments };
        assert_eq!(all.line(), ["run", "g.exe", "--series-s", "--card-budget", "5000", "--", "-skipToIIS"]);
        let least = Run { game: "g.exe".as_ref(), series_s: false, stream_budget: None, card_budget: None, arguments: &[] };
        assert_eq!(least.line(), ["run", "g.exe"]);
    }
}
