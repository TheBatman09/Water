//! `water-native.exe run <the game's exe> [--series-s] [--stream-budget <MB>] [--card-budget <MB>] [-- <for the game>]`: Water's Native mode.
//! `water.exe` starts it beside itself and waits. It makes what is missing, runs the game's Windows program ([`native`], Tequila's) and stays until
//! the game is over. [`CLASSIC`] as its exit code says that the classic mode is to start instead; why was said on the output.
//!
//! The game's data folder is `LARP_DATA_DIR`, the very one the classic mode has: one set of saves, one `settings.ini`.

use std::path::{Path, PathBuf};

#[allow(dead_code, reason = "Tequila's program has commands that this one lacks")]
mod native;

/// "Start the classic mode." (`apps/larp/src/native_mode.rs` of Water knows it by this number.)
const CLASSIC: i32 = 111;

/// What `native` asks of the part of Tequila's program that is not here.
mod translate {
    use std::path::{Path, PathBuf};

    /// `settings.ini` of the game in the first of `folders`: beside its saves.
    pub(crate) fn settings_path(config: &larp_core::Config, folders: &[PathBuf]) -> PathBuf {
        let folder = folders.first().filter(|f| f.is_dir()).or(config.game_dir.as_ref());
        let manifest = folder.and_then(|f| std::fs::read_to_string(f.join("MicrosoftGame.config")).ok()).unwrap_or_default();
        settings_in(&config.data_dir, title_id(&manifest))
    }

    pub(super) fn settings_in(data: &Path, title: u32) -> PathBuf {
        data.join(format!("{title:08X}")).join("settings.ini")
    }

    /// The number the game's manifest gives it, in the way the classic mode reads it (0: none).
    pub(super) fn title_id(manifest: &str) -> u32 {
        let id = manifest.split_once("<TitleId>").and_then(|(_, rest)| rest.split_once('<')).map(|(id, _)| id.trim());
        id.and_then(|id| u32::from_str_radix(id, 16).ok()).unwrap_or(0)
    }
}

/// What the command line asks for.
#[derive(Debug, Default, PartialEq)]
struct Asked {
    game: PathBuf,
    series_s: bool,
    stream_budget: Option<u64>,
    card_budget: Option<u64>,
    arguments: Vec<String>,
}

fn read(mut given: impl Iterator<Item = String>) -> Option<Asked> {
    if given.next()? != "run" {
        return None;
    }
    let mut asked = Asked { game: given.next()?.into(), ..Asked::default() };
    while let Some(word) = given.next() {
        match &*word {
            "--series-s" => asked.series_s = true,
            "--stream-budget" => asked.stream_budget = Some(given.next()?.parse().ok()?),
            "--card-budget" => asked.card_budget = Some(given.next()?.parse().ok()?),
            "--" => {
                asked.arguments = given.by_ref().collect();
            }
            _ => return None,
        }
    }
    Some(asked)
}

fn folder_of(game: &Path) -> Vec<PathBuf> {
    game.parent().map(Path::to_owned).into_iter().collect()
}

/// Before the first Native start: a copy of `saves` beside it, `saves-before-native`. Made whole or not at all, and never written again.
fn keep_saves(settings: &Path) -> anyhow::Result<()> {
    let [from, to, part] = ["saves", "saves-before-native", "saves-before-native.part"].map(|name| settings.with_file_name(name));
    if !from.is_dir() || to.exists() {
        return Ok(());
    }
    if part.exists() {
        std::fs::remove_dir_all(&part)?;
    }
    copy(&from, &part)?;
    std::fs::rename(&part, &to)?;
    println!("native         a copy of the saves is in {}", to.display());
    Ok(())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() { copy(&entry.path(), &to)? } else { std::fs::copy(entry.path(), &to).map(drop)? }
    }
    Ok(())
}

fn main() {
    // Steps of a start in processes of their own.
    if let Some(code) = native::helper() {
        std::process::exit(code);
    }
    // (The game, left for the classic mode, starts this program once more. The one that waits for that game goes on with it.)
    if native::arguments().is_none() {
        return;
    }
    larp_core::logging::init();
    let given = std::env::args_os().skip(1).map(|a| a.into_string());
    let asked = given.collect::<Result<Vec<_>, _>>().ok().and_then(|given| read(given.into_iter()));
    let Some(asked) = asked else {
        eprintln!("water-native run <the game's exe> [--series-s] [--stream-budget <MB>] [--card-budget <MB>] [-- <for the game>]");
        std::process::exit(2);
    };
    let run = native::Run {
        game: &asked.game,
        series_s: asked.series_s,
        stream_budget: asked.stream_budget,
        card_budget: asked.card_budget,
        arguments: &asked.arguments,
    };
    // (The two modes are to share the saves. Until that has proved itself, what the classic one wrote is kept as it was.)
    if let Err(why) = larp_core::Config::load().and_then(|config| keep_saves(&translate::settings_path(&config, &folder_of(&asked.game)))) {
        println!("engine         native: not used: the saves could not be copied first: {why:#}");
        larp_core::logging::flush();
        std::process::exit(CLASSIC);
    }
    let code = match native::start(&run) {
        native::Start::Over(code) => code,
        native::Start::Classic => CLASSIC,
    };
    larp_core::logging::flush();
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_save_folder_is_the_classic_modes() {
        let manifest = "<Game>\n  <TitleId> 7952987A </TitleId>\n</Game>";
        assert_eq!(translate::title_id(manifest), 0x7952_987a);
        let settings = translate::settings_in("d".as_ref(), 0x7952_987a);
        assert_eq!(settings, std::path::Path::new("d").join("7952987A").join("settings.ini"));
        assert_eq!([translate::title_id(""), translate::title_id("<TitleId>x</TitleId>")], [0; 2]);
    }

    #[test]
    fn the_saves_are_copied_once_and_left_alone() {
        let at = std::env::temp_dir().join(format!("water-native-saves-{}", std::process::id()));
        let settings = at.join("settings.ini");
        keep_saves(&settings).unwrap();
        assert!(!at.exists());
        std::fs::create_dir_all(at.join("saves/a/b")).unwrap();
        std::fs::create_dir_all(at.join("saves-before-native.part/half")).unwrap();
        std::fs::write(at.join("saves/a/b/one"), b"first").unwrap();
        keep_saves(&settings).unwrap();
        std::fs::write(at.join("saves/a/b/one"), b"second").unwrap();
        keep_saves(&settings).unwrap();
        let read = |name: &str| std::fs::read(at.join(name).join("a/b/one")).unwrap();
        assert_eq!((read("saves"), read("saves-before-native")), (b"second".to_vec(), b"first".to_vec()));
        assert!(!at.join("saves-before-native.part").exists() && !at.join("saves-before-native/half").exists());
        std::fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn the_command_line_is_read_whole_or_not_at_all() {
        let read = |line: &str| read(line.split(' ').map(str::to_owned));
        let all = read("run g.exe --series-s --card-budget 5000 -- -skipToIIS --x").expect("a command line");
        assert_eq!((all.series_s, all.card_budget, all.stream_budget), (true, Some(5000), None));
        assert_eq!(all.arguments, ["-skipToIIS", "--x"]);
        assert_eq!(read("run g.exe").expect("a command line").arguments, [""; 0]);
        for wrong in ["", "play g.exe", "run", "run g.exe --card-budget", "run g.exe --card-budget x", "run g.exe --what"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
