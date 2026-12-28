//! How many bytes of finer texture levels leave in one frame.
//!
//! A burst of streamed levels used to put all its uploads, and the making of
//! all its textures, on one submission: while driving, single frames spent 40
//! to 105 ms there. Past the frame's budget of upload bytes (all its drains
//! together) a drain holds back whole groups of ops nothing can read yet, for
//! a later drain, oldest first:
//!
//! - ops are grouped by every texture they name (into or from) and every
//!   handle they show: a group is held whole or sent whole, so no texture is
//!   read before its writes, written partly in one drain and partly in
//!   another, or shown before its copies, and each handle's exchanges stay
//!   in queue order;
//! - only finer levels replacing a visible mip may wait
//!   (`super::optional_upgrade`). A first texture always goes at once, and so
//!   does whatever holds a small card's scratch for detiling;
//! - a group goes at once if any texture it writes or shows has been exposed
//!   ([`Hosted::exposed`]), has had a drain, or is a loaded handle's;
//! - one group a frame may go past the budget: the oldest, if the frame has
//!   sent nothing else or an op of it has waited [`MOST_FRAMES`] frames;
//! - a held exchange's texture waits behind the handle's entry in the
//!   registry (`texevents::handle_shows`): the handle shows its last sent
//!   texture, whole, until the drain that sends the held group.
//!
//! The grouping is Tequila v0.7.1's (`mips.rs`, GPL-3.0-or-later), whose
//! budget is 48 MiB on every card. Here it follows the memory that is free
//! right now ([`Room`]): down at once when it runs short, up a step at a time
//! once there has been room for a while. `LARP_MIPS_FRAME_BUDGET_MB=<n>`
//! fixes it, `0` or `off` sends everything at once as before.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;

use super::{Op, Operations};
use crate::cardmem::Figures;
use crate::host::FastMap;
use crate::texevents::Hosted;

const MIB: u64 = 1 << 20;
/// The budgets of a frame: with room, near the target, and past it.
const STEPS: [u64; 3] = [12 * MIB, 24 * MIB, 48 * MIB];
const SHORT: usize = 0;
const NEAR: usize = 1;
const ROOMY: usize = 2;
/// The share of the target (%) in use from which memory counts as near its
/// end, and how far below it use has to fall before it does not any more.
const NEAR_USE: u64 = 92;
const GAP: u64 = 4;
/// Frames with room for the next step before it is taken.
const CALM_FRAMES: u32 = 150;
/// The frames an op is held back for before its group may go past the
/// budget, one such group a frame.
const MOST_FRAMES: u32 = 3;
/// More than this waiting: a quarter of it goes each frame, so that what
/// waits, and the memory it holds, stays bounded however fast the drive is.
const BACKLOG: u64 = 192 * MIB;
/// The longest a frame counts as one: a load may begin none.
pub(super) const PACE_FRAME_MOST: Duration = Duration::from_millis(250);

/// What a player or a test asked for; `None`: it follows the card.
fn asked() -> Option<u64> {
    static ASKED: OnceLock<Option<u64>> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let asked = asked_for(std::env::var("LARP_MIPS_FRAME_BUDGET_MB").ok().as_deref());
        tracing::info!(
            fixed_mb = asked.map(|b| b / MIB),
            "textures: finer levels are paced per frame, by the card's free memory unless fixed (LARP_MIPS_FRAME_BUDGET_MB, 0: off)"
        );
        asked
    })
}

fn asked_for(value: Option<&str>) -> Option<u64> {
    match value.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false") => Some(0),
        Some(v) => v.parse::<u64>().ok().map(|mb| mb.saturating_mul(MIB)),
        None => None,
    }
}

/// Whether anything is held back at all.
pub(super) fn on() -> bool {
    asked() != Some(0)
}

/// The step in force, and for how many frames there has been room for the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Room {
    step: usize,
    calm: u32,
}

impl Room {
    /// After one frame in which the card says `figures` and the streaming
    /// pressure is at `level` (`crate::cardmem::pressure_level`).
    fn next(self, figures: Option<Figures>, level: u32) -> Room {
        // Without figures there is nothing to follow.
        let Some(f) = figures.filter(|f| f.budget != 0) else { return Room { step: NEAR, calm: 0 } };
        let target = f.target().max(1);
        let under = |share: u64| f.used.saturating_mul(100) < target.saturating_mul(share);
        let now = if level != 0 || f.used >= target {
            SHORT
        } else if under(NEAR_USE) {
            ROOMY
        } else {
            NEAR
        };
        if now < self.step {
            return Room { step: now, calm: 0 };
        }
        // Up again only with some room to spare, and not at once.
        let limit = if self.step == SHORT { 100 - GAP } else { NEAR_USE - GAP };
        if self.step == ROOMY || now == self.step || !under(limit) {
            return Room { calm: 0, ..self };
        }
        if self.calm + 1 < CALM_FRAMES {
            return Room { calm: self.calm + 1, ..self };
        }
        Room { step: self.step + 1, calm: 0 }
    }
}

/// The frame's budget of upload bytes; 0: no pacing. Looks at the card once
/// a frame.
pub(super) fn budget(frame: u64) -> u64 {
    static ROOM: Mutex<(u64, Room)> = Mutex::new((u64::MAX, Room { step: NEAR, calm: 0 }));
    if let Some(fixed) = asked() {
        BUDGET.store(fixed, Relaxed);
        return fixed;
    }
    let mut g = ROOM.lock().unwrap_or_else(|e| e.into_inner());
    let (looked, was) = *g;
    if looked != frame {
        // (Not in tests: the process' first question to Windows can take seconds, and some of them have deadlines.)
        let figures = if cfg!(test) { None } else { crate::cardmem::figures() };
        let level = crate::cardmem::pressure_level();
        let now = was.next(figures, level);
        *g = (frame, now);
        if now.step != was.step {
            tracing::info!(
                budget_mb = STEPS[now.step] / MIB,
                before_mb = STEPS[was.step] / MIB,
                used_mb = figures.map(|f| f.used / MIB),
                target_mb = figures.map(|f| f.target() / MIB),
                level,
                "textures: the budget for finer levels follows the card's free memory"
            );
        }
        BUDGET.store(STEPS[now.step], Relaxed);
    }
    STEPS[g.1.step]
}

/// `base`, or more when so much waits that it would pile up.
fn with_backlog(base: u64, waiting: u64) -> u64 {
    if base != 0 && waiting > BACKLOG { base.max(waiting / 4) } else { base }
}

static SENT_BYTES: AtomicU64 = AtomicU64::new(0);
static HELD_BYTES: AtomicU64 = AtomicU64::new(0);
static MAKING_US: AtomicU64 = AtomicU64::new(0);
static BUDGET: AtomicU64 = AtomicU64::new(0);

/// What a long frame's line says of all this.
pub(crate) struct Sample {
    /// Upload bytes sent since the last sample.
    pub(crate) sent: u64,
    /// Upload bytes that wait now.
    pub(crate) held: u64,
    pub(crate) budget: u64,
    /// The time the drains spent on making and finding their textures.
    pub(crate) making_ms: f64,
}

/// Once a frame.
pub(crate) fn sample() -> Sample {
    Sample {
        sent: SENT_BYTES.swap(0, Relaxed),
        held: HELD_BYTES.load(Relaxed),
        budget: BUDGET.load(Relaxed),
        making_ms: MAKING_US.swap(0, Relaxed) as f64 / 1e3,
    }
}

/// A drain had its textures after so long.
pub(crate) fn made_in(time: Duration) {
    MAKING_US.fetch_add(time.as_micros() as u64, Relaxed);
}

/// What of `q` goes with this drain, in order; the rest stays in `q.held`.
pub(super) fn drain(q: &mut Operations, base: u64, frame: u64, at: Instant) -> Vec<Op> {
    let fresh = std::mem::take(&mut q.ops);
    let turned = q.turn(frame, at);
    let bytes: u64 = fresh.iter().map(upload_bytes).sum();
    if q.held.is_empty() && (base == 0 || q.spent + bytes <= base) {
        q.required.clear();
        q.spent += bytes;
        SENT_BYTES.fetch_add(bytes, Relaxed);
        HELD_BYTES.store(0, Relaxed);
        return fresh;
    }
    let prior = q.held.len();
    let held = q.held.drain(..).map(|(op, waited)| (op, waited + u32::from(turned)));
    let ops: Vec<(Op, u32)> = held.chain(fresh.into_iter().map(|op| (op, 0))).collect();
    let tight = ops.iter().any(|(op, _)| owns_gpu_scratch(op)) && crate::cardmem::tight_budget();
    // An op is late at a frame's first drain alone: one late group a frame.
    let mut paced: Vec<Paced> =
        ops.iter().map(|(op, waited)| Paced::of(op, if turned { *waited } else { 0 }, tight)).collect();
    // Only optional upgrades can have survived an earlier drain.
    for index in q.required.drain(..) {
        paced[prior + index].must = true;
    }
    let budget = with_backlog(base, paced.iter().map(|p| p.bytes).sum());
    let send = choose(&paced, budget, q.spent);
    let mut now = Vec::with_capacity(ops.len());
    let (mut sent, mut later) = (0, 0);
    for ((op, waited), (go, p)) in ops.into_iter().zip(send.into_iter().zip(&paced)) {
        if go {
            sent += p.bytes;
            now.push(op);
        } else {
            later += p.bytes;
            q.held.push((op, waited));
        }
    }
    q.spent += sent;
    SENT_BYTES.fetch_add(sent, Relaxed);
    HELD_BYTES.store(later, Relaxed);
    now
}

fn owns_gpu_scratch(op: &Op) -> bool {
    matches!(op, Op::GpuUpload { .. })
}

/// A footprint's bytes in its buffer (rows of blocks for a block-compressed
/// format).
fn footprint_bytes(f: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT) -> u64 {
    let format = f.Footprint.Format.0;
    let blocks = matches!(format, 70..=84 | 94..=99);
    let rows = if blocks { f.Footprint.Height.div_ceil(4) } else { f.Footprint.Height };
    u64::from(f.Footprint.RowPitch) * u64::from(rows) * u64::from(f.Footprint.Depth.max(1))
}

/// The bytes an op copies from upload memory (a card-to-card copy: none).
fn upload_bytes(op: &Op) -> u64 {
    match op {
        Op::Upload { copies, .. } => copies.iter().map(|(_, f)| footprint_bytes(f)).sum(),
        Op::GpuUpload { prepared, .. } => footprint_bytes(&prepared.footprint),
        Op::Copy { .. } | Op::Shows { .. } => 0,
    }
}

/// What pacing knows of an op: the textures it names (their addresses; 0:
/// none), the handle it shows (0: none), its upload bytes, whether it must
/// go with this drain, and whether it has waited its most.
#[derive(Clone, Copy, Debug, Default)]
struct Paced {
    textures: [usize; 2],
    handle: u64,
    bytes: u64,
    must: bool,
    late: bool,
}

impl Paced {
    fn of(op: &Op, waited: u32, tight: bool) -> Paced {
        // Something may read it already, or its texture is a loaded handle's.
        let must = |h: &Arc<Hosted>| h.exposed() || h.ready() || h.rest() != crate::texevents::shader_read();
        let key = |h: &Arc<Hosted>| Arc::as_ptr(h) as usize;
        let (textures, handle, must) = match op {
            Op::Upload { into, .. } | Op::GpuUpload { into, .. } => ([key(into), 0], 0, must(into)),
            Op::Copy { from, into, .. } => ([key(into), key(from)], 0, must(into)),
            Op::Shows { handle, hosted } => ([key(hosted), 0], *handle, must(hosted)),
        };
        // (A held one keeps one of the small card's few scratch arenas.)
        let must = must || tight && owns_gpu_scratch(op);
        Paced { textures, handle, bytes: upload_bytes(op), must, late: waited >= MOST_FRAMES }
    }
}

/// Which of `ops` (in queue order) go with this drain, `spent` upload bytes
/// of the frame's `budget` being gone already. Ops that name a texture or a
/// handle in common are one group, sent or held whole. Groups that must go,
/// go; then the others, oldest first, while the budget holds them (the oldest
/// even past it when the frame has sent nothing else, or when it has waited
/// its most: progress, however large); a group with no upload bytes always
/// goes. Within each part the queue's order stays.
fn choose(ops: &[Paced], budget: u64, spent: u64) -> Vec<bool> {
    if budget == 0 || spent + ops.iter().map(|p| p.bytes).sum::<u64>() <= budget {
        return vec![true; ops.len()];
    }
    // Union-find over the ops; each group's root is its first op.
    let mut parent: Vec<usize> = (0..ops.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut first: FastMap<(bool, u64), usize> = Default::default();
    for (i, p) in ops.iter().enumerate() {
        let names = p.textures.iter().filter(|&&t| t != 0).map(|&t| (false, t as u64));
        for name in names.chain((p.handle != 0).then_some((true, p.handle))) {
            let j = *first.entry(name).or_insert(i);
            let (a, b) = (root(&mut parent, i), root(&mut parent, j));
            // The earlier op stays the root.
            if a != b {
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let roots: Vec<usize> = (0..ops.len()).map(|i| root(&mut parent, i)).collect();
    let mut must = vec![false; ops.len()];
    let mut late = vec![false; ops.len()];
    let mut bytes = vec![0u64; ops.len()];
    for (i, p) in ops.iter().enumerate() {
        must[roots[i]] |= p.must;
        late[roots[i]] |= p.late;
        bytes[roots[i]] += p.bytes;
    }
    let mut go = vec![false; ops.len()];
    let mut used: u64 = spent + (0..ops.len()).filter(|&i| roots[i] == i && must[i]).map(|i| bytes[i]).sum::<u64>();
    let mut any = false;
    for i in 0..ops.len() {
        if roots[i] != i {
            continue;
        }
        if must[i] || bytes[i] == 0 {
            go[i] = true;
        } else if used + bytes[i] <= budget || (!any && (used == 0 || late[i])) {
            go[i] = true;
            used += bytes[i];
            any = true;
        }
    }
    roots.iter().map(|&r| go[r]).collect()
}

#[cfg(test)]
mod tests;
