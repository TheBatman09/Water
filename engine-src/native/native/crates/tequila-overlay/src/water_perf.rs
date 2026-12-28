//! Water's F9 panel over the Native mode: the very one of the classic mode (`crates/larp-overlay` of Water), filled with the figures the renderer here has
//! ([`PerfSnapshot`]). Its size in the picture is reckoned as there (`crates/larp-gpu/src/overlay/fit.rs`).

use std::sync::OnceLock;

use larp_overlay::perf::{Cpu, FrameGeneration, FrameWarp, Full, Lows, Pipelines};
use larp_overlay::{Limiter, PerfView, Pool, Size, Theme, Vram, count};

use super::advisor::{Diagnosis, GpuFix, VramFix};
use super::tequila_perf::{FrameWarpInfo, HudMode, PerfSnapshot, VramInfo};
use super::{CornerOutput, Image, Prepared};

/// Beside "Water" in the panel's first line.
const VERSION: &str = "Native";

/// Whether F9 is Water's.
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WATER_PERF_PANEL").map_or(true, |v| v.trim() != "0"))
}

pub(super) fn prepare(snapshot: &PerfSnapshot, diagnosis: Option<Diagnosis>, output: CornerOutput) -> Option<Prepared> {
    static THEME: OnceLock<Theme> = OnceLock::new();
    let theme = THEME.get_or_init(|| Theme::parse(&std::env::var("LARP_OVERLAY_THEME").unwrap_or_default()));
    let view = view(snapshot, diagnosis, physical_ram());
    let (scale, inset) = fit([output.width, output.height], view.size(), output.panel_percent.unwrap_or(100))?;
    let picture = view.draw_with_opacity(theme, scale, (super::panel_opacity() * 100.0).round() as u32);
    let rgba: Vec<[u8; 4]> = picture.pixels.iter().zip(&picture.alpha).map(|(&[r, g, b], &a)| [r, g, b, a]).collect();
    Some(Image::of(picture.width, picture.height, &rgba, inset))
}

/// Water's drop and name on nothing, `width` x `height` pixels, for the menu's and the other panels' heads.
pub(super) fn logo_pixels(width: u32, height: u32) -> Vec<[u8; 4]> {
    use larp_overlay::text::{Face, TextStyle, baseline, measure};
    use larp_overlay::{Canvas, Point, Rgb, widgets};
    let (w, h) = (width as f32, height as f32);
    let drop = h * 0.52;
    let mut style = TextStyle::new(Face::ItalicBlack, h * 0.5);
    let room = w - drop - 16.0;
    let wide = measure("Water", style);
    if wide > room {
        style = TextStyle::new(Face::ItalicBlack, style.size * room / wide);
    }
    // (A canvas always has a ground. What differs between a black and a white one is what shows through.)
    let [black, white] = [0, 0xffffff].map(|ground| {
        let mut canvas = Canvas::new(Size::new(w, h), 1.0, Rgb::hex(ground));
        widgets::logo(&mut canvas, Point::new(4.0, (h - drop) / 2.0), drop);
        canvas.text(Point::new(drop + 8.0, baseline(h / 2.0, style)), "Water", style, Rgb::hex(0xe6f7ff));
        canvas.finish(0.0).pixels
    });
    let one = |(&on_black, on_white): (&[u8; 3], &[u8; 3])| {
        let through = (0..3).map(|i| on_white[i].saturating_sub(on_black[i])).max().unwrap_or(0);
        let alpha = 255 - through;
        let [r, g, b] = on_black.map(|v| v.min(alpha));
        [r, g, b, alpha]
    };
    black.iter().zip(&white).map(one).collect()
}

/// For `tests/`: [`logo_pixels`].
#[doc(hidden)]
pub fn logo(width: u32, height: u32) -> Vec<[u8; 4]> {
    logo_pixels(width, height)
}

/// How large the panel is drawn, and how far from the picture's edges. `None`: there is no room.
fn fit([width, height]: [u32; 2], size: Size, percent: u32) -> Option<(f32, u32)> {
    const HUD_SCALE: f32 = 0.64;
    const LEAST_TEXT: f32 = 11.0 / 13.5;
    if width == 0 || height == 0 || size.width <= 0.0 || size.height <= 0.0 {
        return None;
    }
    let unit = height as f32 / 720.0;
    let inset = (11.0 * unit).round() as u32;
    let scale = (HUD_SCALE * unit * percent as f32 / 100.0)
        .max(LEAST_TEXT)
        .min(width.checked_sub(2 * inset)? as f32 / size.width)
        .min(height.checked_sub(2 * inset)? as f32 / size.height);
    (scale >= 0.5).then_some((scale, inset))
}

fn view(of: &PerfSnapshot, diagnosis: Option<Diagnosis>, ram_total: u64) -> PerfView {
    let full = of.mode == HudMode::Full;
    PerfView {
        version: VERSION.into(),
        fps: of.fps,
        frame_ms: of.frame_ms,
        frames_ms: of.frame_times_ms.clone(),
        frame_generation: of.fg_shown_fps.zip(of.fg_multiplier).map(|(fps, ratio)| FrameGeneration {
            backend: of.fg_backend.clone().unwrap_or_else(|| "FG".into()),
            ratio,
            fps,
        }),
        render: of.render_size.zip(of.output_size).map(|((rw, rh), (ow, oh))| ([rw, rh], [ow, oh])),
        lows: match (of.low_1pct_ms, of.low_01pct_ms, of.longest_ms) {
            (Some(one_percent_ms), Some(tenth_percent_ms), Some(longest_ms)) => Some(Lows { one_percent_ms, tenth_percent_ms, longest_ms }),
            _ => None,
        },
        limiter: diagnosis.filter(|d| full || d.is_memory()).and_then(limiter),
        full: full.then(|| Box::new(everything(of, ram_total))),
    }
}

fn everything(of: &PerfSnapshot, ram_total: u64) -> Full {
    Full {
        gpu_percent: of.gpu_busy_pct,
        copied_mb: of.gpu_copied_mb.filter(|mb| mb.is_finite()),
        cpu: of.cpu_game_pct.zip(of.cpu_pc_pct).map(|(own, pc)| Cpu { own, pc, busiest_thread: of.cpu_busiest_pct }),
        ram: of.ram_used_gb.map_or(0, |gb| (f64::from(gb) * f64::from(1u32 << 30)) as u64),
        ram_total,
        vram: of.vram.as_ref().map(vram),
        shared: of.vram.as_ref().filter(|v| v.shared_used_bytes >= 1 << 29).map(|v| (v.shared_used_bytes, v.shared_budget_bytes)),
        frame_warp: of.framewarp.as_ref().map(warp),
        pipelines: Pipelines { ready: of.pipelines_total, making: of.pipelines_making, queued: of.pipelines_queued },
    }
}

/// The card's memory by what it is for: six kinds at the most, and what is left as one.
fn vram(of: &VramInfo) -> Vram {
    const MOST: usize = 6;
    const LEAST: u64 = (1u64 << 30).div_ceil(10);
    let name = |short: &str| match short {
        "RayTracing" => "Ray tracing".to_owned(),
        "Bind" => "Bindings".to_owned(),
        "FrameGen" => "Frame generation".to_owned(),
        "Sharpen" => "Sharpening".to_owned(),
        "RayRecon" => "Ray Reconstruction".to_owned(),
        "ReadBack" => "Readback".to_owned(),
        other => other.to_owned(),
    };
    let mut pools: Vec<Pool> =
        of.pools.iter().filter(|p| p.bytes >= LEAST && !matches!(p.name, "Other" | "Heap Free")).map(|p| Pool { name: name(p.name), bytes: p.bytes }).collect();
    pools.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    pools.truncate(MOST);
    let other = of.used_bytes.saturating_sub(pools.iter().map(|p| p.bytes).sum());
    // (Where nothing is known of it, one bar says it all.)
    if !pools.is_empty() && other > 0 {
        let at = pools.partition_point(|p| p.bytes >= other);
        pools.insert(at, Pool { name: "Other".into(), bytes: other });
    }
    Vram { used: of.used_bytes, target: of.target_bytes, budget: of.budget_bytes, pools }
}

fn warp(of: &FrameWarpInfo) -> FrameWarp {
    let text = of.detail.clone().filter(|_| of.active).unwrap_or_else(|| of.status_label.into());
    FrameWarp::Note { text, problem: !of.ok }
}

/// What holds the frames back, in the classic mode's words.
fn limiter(of: Diagnosis) -> Option<Limiter> {
    let gb = |bytes: u64| bytes as f64 / f64::from(1u32 << 30);
    let (headline, figure, tip) = match of {
        Diagnosis::Measuring | Diagnosis::Fine { .. } => return None,
        Diagnosis::VramFull { usage, fix } => {
            let tip = match fix {
                VramFix::NeuralRendering => "Turn off Neural Rendering or lower Texture detail",
                VramFix::RayReconstruction => "Lower Texture detail or turn off Ray Reconstruction",
                VramFix::TextureDetail => "Lower Texture detail or the upscaling mode",
            };
            ("VRAM is full".to_owned(), Some(format!("{:.1} of {:.1} GB", gb(usage.used), gb(usage.budget))), tip)
        }
        Diagnosis::LowMemory { left, shared } => {
            let what = if shared { "Shared GPU memory is low" } else { "System memory is low" };
            (what.to_owned(), Some(format!("{:.1} GB left", gb(left))), "Close background apps")
        }
        Diagnosis::CompilingShaders { left } => {
            ("Preparing shaders".to_owned(), Some(format!("{} left", count(left))), "Stutters should ease when this finishes")
        }
        Diagnosis::FrameCap { cap } => (format!("Capped at {cap} FPS"), None, "The frame rate limit is in the settings"),
        Diagnosis::GpuBound { busy, fix } => {
            let tip = match fix {
                GpuFix::NeuralRendering => "Turn off Neural Rendering or lower the upscaling mode",
                GpuFix::FrameGeneration => "Turn on frame generation or lower the upscaling mode",
                GpuFix::Resolution => "Lower the upscaling mode",
            };
            ("GPU is the limit".to_owned(), Some(format!("{busy:.0}% busy")), tip)
        }
        Diagnosis::CpuBound { busy, frame_generation } => {
            let tip = if frame_generation { "Close background apps. Lower graphics won't help" } else { "Turn on frame generation. Lower graphics won't help" };
            ("CPU is the limit".to_owned(), Some(format!("GPU {busy:.0}% busy")), tip)
        }
    };
    Some(Limiter { headline, figure, tip: Some(tip.into()), urgent: of.is_memory() })
}

fn physical_ram() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut all = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: a structure of plain numbers that says its size.
    if unsafe { GlobalMemoryStatusEx(&mut all) } != 0 { all.ullTotalPhys } else { 0 }
}

/// For `tests/`: the panel of a full set of figures and of a small one, in a picture of this size: `[width, height, inset]` of each, and the full one's
/// pixels.
#[doc(hidden)]
pub fn sample(size: [u32; 2]) -> Option<([[u32; 3]; 2], Vec<u32>)> {
    let small = PerfSnapshot {
        fps: Some(30.0),
        frame_ms: Some(33.3),
        fg_shown_fps: Some(60.0),
        fg_multiplier: Some(2.0),
        fg_backend: Some("DLSS".into()),
        frame_times_ms: (0..120).map(|n| if n == 90 { 86.6 } else { 33.3 }).collect(),
        low_1pct_ms: Some(51.7),
        low_01pct_ms: Some(86.6),
        longest_ms: Some(213.5),
        render_size: Some((960, 544)),
        output_size: Some((1920, 1080)),
        ..Default::default()
    };
    let pool = |name, bytes| super::tequila_perf::VramPoolEntry { name, bytes, color: [0; 3], is_no_pool: false };
    let full = PerfSnapshot {
        mode: HudMode::Full,
        gpu_busy_pct: Some(72.0),
        gpu_copied_mb: Some(4.2),
        cpu_game_pct: Some(61.0),
        cpu_pc_pct: Some(83.0),
        cpu_busiest_pct: Some(92.0),
        ram_used_gb: Some(7.4),
        pipelines_total: 4017,
        vram: Some(VramInfo {
            used_bytes: 4415 << 20,
            target_bytes: Some(4900 << 20),
            budget_bytes: 5152 << 20,
            shared_used_bytes: 1846 << 20,
            shared_budget_bytes: 7700 << 20,
            no_pool_bytes: 0,
            pools: [pool("Heap Free", 300 << 20), pool("RayTracing", 700 << 20), pool("Streamed", 1900 << 20), pool("Bind", 20 << 20)].into_iter().collect(),
            bar_segments: Default::default(),
            budget_mark_frac: None,
            target_mark_frac: None,
        }),
        ..small.clone()
    };
    let output = CornerOutput { width: size[0], height: size[1], panel_percent: None };
    let cpu = Some(Diagnosis::CpuBound { busy: 72.0, frame_generation: true });
    let [full, small] = [prepare(&full, cpu, output)?, prepare(&small, cpu, output)?];
    let of = |i: &Prepared| [i.size[0], i.size[1], i.inset];
    Some(([of(&full), of(&small)], full.texels.clone()))
}
