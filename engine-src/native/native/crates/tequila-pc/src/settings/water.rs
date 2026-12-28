//! Water's: options that the classic mode's `settings.ini`, which is the same file, has under another name or the other way round. What is set in Water's launcher
//! counts here, and what is chosen in the menu here counts there.

/// Of the classic mode, ours.
const NAMES: [(&str, &str); 2] = [("color_filter", "yellow_filter"), ("raw_reflections", "beer_rr")];

fn percent(value: &str) -> Option<u32> {
    value.trim().strip_suffix('%')?.trim().parse().ok().filter(|&p| p <= 100)
}

fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let lines = text.lines().filter(|l| !matches!(l.trim_start().chars().next(), Some(';' | '#')));
    lines.filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == key).last().map(|(_, v)| v.trim())
}

/// The file as it is to be read here: behind it lines for what only the classic mode's names say. (The file itself stays.)
pub(super) fn read_as(text: &str) -> String {
    let mut text = text.trim_start_matches('\u{feff}').to_owned();
    for (theirs, ours) in NAMES {
        let Some(said) = value(&text, theirs) else { continue };
        let line = match ours {
            "yellow_filter" => {
                // (How much is taken away, and how much stays. Theirs has steps of 25: a finer value of ours that was put there with it counts.)
                let Some(stays) = percent(said).map(|p| 100 - p) else { continue };
                if value(&text, ours).and_then(percent).is_some_and(|own| own.abs_diff(stays) <= 13) {
                    continue;
                }
                format!("{ours} = {stays}%")
            }
            _ if matches!(said, "on" | "off") => format!("{ours} = {said}"),
            _ => continue,
        };
        // (In front, as a key outside any section.)
        let own = |l: &&str| l.split_once('=').is_none_or(|(k, _)| k.trim() != ours);
        text = std::iter::once(line.as_str()).chain(text.lines().filter(own)).map(|l| format!("{l}\n")).collect();
    }
    text
}

/// What has to stand in the file for the classic mode when `key` gets `value` here.
pub(super) fn also(key: &str, value: &str) -> Option<(&'static str, String)> {
    let (theirs, ours) = NAMES.into_iter().find(|(_, ours)| *ours == key)?;
    let said = match (ours, percent(value)) {
        ("yellow_filter", Some(stays)) => format!("{}%", (100 - stays + 12) / 25 * 25),
        _ => value.to_owned(),
    };
    Some((theirs, said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_modes_names_count_and_come_back() {
        let of = |text: &str, key: &str| value(&read_as(text), key).map(str::to_owned);
        assert_eq!(of("[picture]\ncolor_filter = 75%\nhdr = on\n", "yellow_filter").as_deref(), Some("25%"));
        assert_eq!(of("color_filter = 0%\n", "yellow_filter").as_deref(), Some("100%"));
        assert_eq!(of("raw_reflections = on\n", "beer_rr").as_deref(), Some("on"));
        // Nothing said, nothing changed; a comment is nothing said.
        for text in ["", "hdr = on\n", "; color_filter = 50%\n", "color_filter = default\n", "raw_reflections = default\nbeer_rr = on\n"] {
            assert_eq!(read_as(text), text);
        }
        // Ours is finer, as long as both say the same; the launcher's last word counts.
        assert_eq!(of("color_filter = 50%\nyellow_filter = 45%\n", "yellow_filter").as_deref(), Some("45%"));
        assert_eq!(of("color_filter = 100%\nyellow_filter = 45%\n", "yellow_filter").as_deref(), Some("0%"));
        assert_eq!(of("[picture]\nraw_reflections = off\nbeer_rr = on\n", "beer_rr").as_deref(), Some("off"));
        for stays in (0..=100).step_by(5) {
            let (theirs, said) = also("yellow_filter", &format!("{stays}%")).unwrap();
            assert!(["0%", "25%", "50%", "75%", "100%"].contains(&&*said), "{said}");
            assert_eq!(of(&format!("{theirs} = {said}\nyellow_filter = {stays}%\n"), "yellow_filter"), Some(format!("{stays}%")));
        }
        assert_eq!(also("beer_rr", "on"), Some(("raw_reflections", "on".into())));
        assert_eq!((also("hdr", "on"), also("yellow_filter", "default")), (None, Some(("color_filter", "default".into()))));
    }
}
