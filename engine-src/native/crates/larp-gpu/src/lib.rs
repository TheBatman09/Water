//! What the starter asks of a card and its system. From Tequila v0.7.2 (`crates/larp-gpu/src/host.rs`, GPL-3.0-or-later).

use std::sync::OnceLock;

#[path = "retired_shaders.rs"]
#[allow(dead_code)]
mod retired_shaders;

static WINE: OnceLock<bool> = OnceLock::new();

/// Whether this runs under Wine.
pub fn on_wine() -> bool {
    *WINE.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
        // SAFETY: plain lookups in ntdll, always loaded.
        unsafe {
            let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
            !ntdll.is_null() && GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_some()
        }
    })
}

/// Whether a card with this name is of the Blackwell family.
pub fn is_blackwell_adapter(nvidia: bool, name: &str) -> bool {
    if !nvidia {
        return false;
    }
    let name = name.to_ascii_uppercase();
    let mut words = name.split_ascii_whitespace();
    words.clone().any(|word| word == "BLACKWELL")
        || (!words.clone().any(|word| matches!(word, "ADA" | "QUADRO"))
            && words.any(|word| word == "RTX")
            && words.next().is_some_and(|model| {
                let digits = model.strip_suffix("TI").or_else(|| model.strip_suffix('D')).unwrap_or(model);
                matches!(digits.as_bytes(), [b'5', b'0', b'1'..=b'9', b'0'..=b'9'])
            }))
}
