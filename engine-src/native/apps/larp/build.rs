//! The build name, and the parts of the Native mode the starter carries. From Tequila v0.7.2 (`apps/larp/build.rs`, GPL-3.0-or-later).
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=TEQUILA_BUILD_ID");
    let id = std::env::var("TEQUILA_BUILD_ID").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "dev".into());
    println!("cargo:rustc-env=TEQUILA_BUILD_ID={id}");
    bundle_native();
}

/// `TEQUILA_NATIVE_DIR=<folder>`: `tequila_native.dll` and `tequila-native.exe`, built from
/// `native/`, go into the program deflated, with their BLAKE3; a native start writes them to
/// `native\` beside itself (`src/native/parts.rs`). Without the variable none are carried; with
/// it, one that is missing fails the build. `TEQUILA_NATIVE_LIST=<file>`: the same for a list of
/// the engine's pipelines that `tequila pipeline-list --carry` made (Water's: `src/native/engine.pipelines.gz`,
/// the one of Tequila's releases, from its v0.8.1); those met since, in
/// `src/native/more.pipelines`, go with it. `TEQUILA_NATIVE_D3D12=<file>`:
/// the same for Microsoft's `D3D12Core.dll`, for an install whose own is missing. From Darner's `build.rs`
/// (GPL-3.0-or-later).
fn bundle_native() {
    println!("cargo:rerun-if-env-changed=TEQUILA_NATIVE_DIR");
    println!("cargo:rerun-if-env-changed=TEQUILA_NATIVE_LIST");
    println!("cargo:rerun-if-env-changed=TEQUILA_NATIVE_D3D12");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let named = |variable: &str| std::env::var_os(variable).filter(|v| !v.is_empty()).map(PathBuf::from);
    let part = |file: &Path, name: &str| {
        use std::io::Write;
        println!("cargo:rerun-if-changed={}", file.display());
        let mut bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        if file.extension().is_some_and(|e| e == "gz") {
            let mut plain = Vec::new();
            std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&bytes[..]), &mut plain).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            bytes = plain;
        }
        if name == "render.pipelines" {
            println!("cargo:rerun-if-changed={MORE}");
            let more = std::fs::read(MORE).unwrap_or_else(|e| panic!("{MORE}: {e}"));
            bytes = one_list(&[(&file.display().to_string(), &bytes), (MORE, &more)]);
        }
        let mut packed = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(&bytes).expect("deflate");
        let to = out.join(format!("{name}.z"));
        std::fs::write(&to, packed.finish().expect("deflate")).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
        format!("Part {{ name: {name:?}, hash: \"{}\", packed: include_bytes!({to:?}) }}", blake3::hash(&bytes))
    };
    let parts: Vec<String> = named("TEQUILA_NATIVE_DIR")
        .iter()
        .flat_map(|dir| ["tequila_native.dll", "tequila-native.exe"].map(|name| part(&dir.join(name), name)))
        .collect();
    let one = |variable: &str, name: &str| named(variable).map_or("None".to_owned(), |file| format!("Some({})", part(&file, name)));
    let given = one("TEQUILA_NATIVE_LIST", "render.pipelines");
    let core = one("TEQUILA_NATIVE_D3D12", "D3D12Core.dll");
    let text = format!(
        "pub(super) static PARTS: &[Part] = &[{}];\npub(super) static GIVEN: Option<Part> = {given};\nstatic CORE: Option<Part> = {core};\n",
        parts.join(", ")
    );
    std::fs::write(out.join("bundled_native.rs"), text).expect("writing bundled_native.rs");
}

/// Pipelines the engine was seen to create that the list of the releases lacks, made with `tequila pipeline-list --carry`
/// as well. One that no list has is compiled in the middle of play, once on every player's PC.
const MORE: &str = "src/native/more.pipelines";

/// Lists of pipelines as one: each once, in the order of its bytes, as `tequila pipeline-list --carry` has them.
fn one_list(lists: &[(&str, &[u8])]) -> Vec<u8> {
    const TAG: &[u8] = b"VICPSOS1";
    let mut all = std::collections::BTreeSet::new();
    for (name, list) in lists {
        let mut rest = list.strip_prefix(TAG).unwrap_or_else(|| panic!("{name} is no list of pipelines"));
        while let Some((len, behind)) = rest.split_first_chunk::<4>() {
            let (one, more) = behind.split_at_checked(u32::from_le_bytes(*len) as usize).unwrap_or_else(|| panic!("{name} is cut short"));
            all.insert(one);
            rest = more;
        }
        assert!(rest.is_empty(), "{name} is cut short");
    }
    all.iter().fold(TAG.to_vec(), |mut bytes, one| {
        bytes.extend((one.len() as u32).to_le_bytes());
        bytes.extend(*one);
        bytes
    })
}
