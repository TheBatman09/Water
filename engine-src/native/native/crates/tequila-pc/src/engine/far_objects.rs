//! `LARP_RT_FAR_OBJECTS` (off by default; `1`: enabled): cars and people come into the ray-traced reflections from farther away.
//!
//! The engine takes a moving object into the ray-traced scene once its radius fills an angle from the camera, and all of it at once: its reflection
//! was not there, and in the next frame it is. The angle goes by the quality of the ray-tracing structures: 2 degrees at Low, 1.5
//! from Medium to Ultra. For a car that is about 75 and 100 m, where one sees it happen on a wet road. (A large truck fills the angle much farther
//! away.) The engine has a fifth level with 1 degree, which is about 150 m for a car; none of its settings leads there.
//!
//! Here every quality has that fifth level's angle for moving objects, and nothing else of it: the angles for all that stands still, the distances,
//! the counts and the size of the pool stay as the quality says. More objects are in the scene for it, at most as many as the pool has places.
//!
//! The table is one of 15 angles, one for each kind of object, in the scene at [`TABLE`]; two of them are the moving objects' ([`MOVING`]). The
//! function that fills it ([`FILL`]) is reached by one jump, at the start and whenever the player changes the quality. Scenes with numbers of their
//! own (cutscenes, the photo mode) are filled elsewhere and stay as they are.
//!
//! Water: `LARP_PT_SMALL_SHADOWS` (on with 10 GiB of card memory; `0`: off, `1`: on with any card). Path Tracing Full asks the ray-traced scene alone what
//! stands in the sun's way, so a dustbin or a hydrant lost its shadow some 20 m away, where the bin itself was still in plain sight. While it traces the
//! sun all 15 angles are half as large ([`SMALLER`]), and a thing is in the scene from twice as far. [`turn`] looks once a second whether it does, and
//! gives the engine's own numbers back when it does not. A table with other numbers than those of either is a cutscene's, and is left alone.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

use super::image;

/// The jump to what fills the table, and that function: `(tier)`.
const JUMP: usize = 0x5C1_364D;
const JUMP_CODE: [u8; 5] = [0xe9, 0x5e, 0x01, 0x00, 0x00];
const FILL: usize = 0x5C1_37B0;
const _: () = assert!(JUMP + 5 + 0x15e == FILL);
/// Where the engine keeps the address of its scene, and the table in it.
const SCENE: usize = 0x852_7DC8;
const TABLE: usize = 0x140;
/// The moving objects' two in the table: those the engine marks as near and the others.
const MOVING: [usize; 2] = [9, 10];
/// The fifth level's, in degrees.
const ANGLE: f32 = 1.0;
const KINDS: usize = 15;
/// So much of each angle while Path Tracing traces the sun.
const SMALLER: f32 = 0.5;
/// With less than this the larger scene is only there when it is asked for.
const ROOMY_CARD: u64 = 10 << 30;

/// What must be there as well: the function's start, the one that says where the table is, and the two places that read ours of the scene's copy.
const GUARDS: &[(usize, &[u8])] = &[
    (JUMP, &JUMP_CODE),
    (
        FILL,
        &[
            0x56, 0x57, 0x48, 0x83, 0xec, 0x38, 0xc5, 0xf8, 0x29, 0x74, 0x24, 0x20,
        ],
    ),
    (
        0x07B_5750,
        &[0x48, 0x8d, 0x81, 0x40, 0x01, 0x00, 0x00, 0xc3],
    ),
    (
        0x326_208E,
        &[0xc5, 0x7a, 0x10, 0x86, 0xd4, 0x02, 0x00, 0x00],
    ),
    (
        0x326_2126,
        &[0xc5, 0xfa, 0x10, 0x86, 0xd8, 0x02, 0x00, 0x00],
    ),
];

static BASE: AtomicUsize = AtomicUsize::new(0);
/// Cars and people from farther away (`LARP_RT_FAR_OBJECTS`), and small things for the sun's rays (`LARP_PT_SMALL_SHADOWS`).
static MOVING_FARTHER: AtomicBool = AtomicBool::new(false);
static FOR_THE_SUN: AtomicBool = AtomicBool::new(false);
/// The table as it is without the sun's rays: the engine's, and [`MOVING_FARTHER`].
static OWN: Mutex<Option<[f32; KINDS]>> = Mutex::new(None);

/// Whether small things come in from farther away for the sun's rays: what is said of it, else on a card with room.
fn for_the_sun(said: Option<&str>, card: u64) -> bool {
    match said.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true" | "yes") => true,
        Some("0" | "off" | "false" | "no") => false,
        _ => card >= ROOMY_CARD,
    }
}

fn smaller(own: [f32; KINDS]) -> [f32; KINDS] {
    own.map(|angle| angle * SMALLER)
}

/// What is to be in the table that has `now`. None: it is right, or somebody else's.
fn change(now: [f32; KINDS], own: [f32; KINDS], sun: bool) -> Option<[f32; KINDS]> {
    let same = |a: [f32; KINDS], b: [f32; KINDS]| a.map(f32::to_bits) == b.map(f32::to_bits);
    let (from, to) = if sun { (own, smaller(own)) } else { (smaller(own), own) };
    (same(now, from) && !same(from, to)).then_some(to)
}

/// The engine's table, while there is a scene.
///
/// # Safety
/// The program of this build is mapped at `base`. Its scene is made once and stays.
unsafe fn table(base: usize) -> Option<&'static [AtomicU32; KINDS]> {
    // SAFETY: by contract; 15 aligned numbers the engine reads one by one.
    unsafe {
        let scene = (*((base + SCENE) as *const AtomicUsize)).load(Acquire);
        (scene != 0).then(|| &*((scene + TABLE) as *const [AtomicU32; KINDS]))
    }
}

/// # Safety
/// As [`table`].
unsafe fn sees_to_it(base: usize, sun: bool) -> bool {
    // (Held while the engine fills the table too: the two do not mix.)
    let own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: by contract.
    let (Some(own), Some(table)) = (*own, unsafe { table(base) }) else { return false };
    let Some(to) = change(table.each_ref().map(|angle| f32::from_bits(angle.load(Relaxed))), own, sun) else { return false };
    table.iter().zip(to).for_each(|(at, angle)| at.store(angle.to_bits(), Relaxed));
    true
}

/// Once a second, on a thread of ours.
pub(crate) fn turn() {
    let base = BASE.load(Acquire);
    if base == 0 || !FOR_THE_SUN.load(Relaxed) {
        return;
    }
    let sun = crate::render::pt::sun::needed();
    // SAFETY: [`install`] has seen that the program is this one.
    if unsafe { sees_to_it(base, sun) } {
        tracing::info!("ray tracing: {}", if sun { "small things are in the scene from twice as far, for the sun's traced shadows (LARP_PT_SMALL_SHADOWS=0: not)" } else { "things are in the scene as the engine has it again" });
    }
}

/// The angle in the place of the engine's: never a larger one, and nothing that is no angle is touched.
fn farther(own: f32) -> f32 {
    if own > ANGLE { ANGLE } else { own }
}

unsafe extern "system" fn fill(tier: u32) {
    let base = BASE.load(Acquire);
    // SAFETY: the function the jump went to, with its argument; then two numbers of the table it has just filled, on its own thread. Without a scene
    // it fills nothing.
    unsafe {
        let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
        let original: unsafe extern "system" fn(u32) = std::mem::transmute(base + FILL);
        original(tier);
        let Some(table) = table(base) else { return };
        if MOVING_FARTHER.load(Relaxed) {
            for kind in MOVING {
                table[kind].store(farther(f32::from_bits(table[kind].load(Relaxed))).to_bits(), Relaxed);
            }
        }
        // (The sun's rays get theirs at the next turn.)
        *own = Some(table.each_ref().map(|angle| f32::from_bits(angle.load(Relaxed))));
    }
}

/// # Safety
/// The program of this build is mapped at `base` and nothing of it runs yet.
pub(super) unsafe fn install(hash: &str, base: usize, card: u64) {
    let moving = larp_core::switch::on("LARP_RT_FAR_OBJECTS");
    let sun = for_the_sun(std::env::var("LARP_PT_SMALL_SHADOWS").ok().as_deref(), card);
    // SAFETY: by contract.
    unsafe { put(hash, base, moving, sun) }
}

/// # Safety
/// As [`install`].
unsafe fn put(hash: &str, base: usize, moving: bool, sun: bool) {
    if hash != image::BUILD || !(moving || sun) {
        return;
    }
    if let Some((rva, _)) = GUARDS
        .iter()
        .find(|(rva, code)| !image::matches(base, *rva, code))
    {
        tracing::warn!(
            "ray tracing: objects keep the engine's distance, other code at title+{rva:#x}"
        );
        return;
    }
    MOVING_FARTHER.store(moving, Relaxed);
    FOR_THE_SUN.store(sun, Relaxed);
    BASE.store(base, Release);
    // SAFETY: by contract; a tail jump, and `fill` takes what the function it named takes.
    match unsafe { larp_loader::jmp_site(base + JUMP, &JUMP_CODE, fill as *const () as usize) } {
        Ok(()) if moving => tracing::info!("ray tracing: moving objects are taken in from {ANGLE} degree on, at every quality"),
        Ok(()) => {}
        Err(why) => tracing::warn!("ray tracing: objects keep the engine's distance: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_nearer_than_the_engine_has_it() {
        assert_eq!(
            [2.0, 1.5, 1.0, 0.5, 0.0].map(farther),
            [1.0, 1.0, 1.0, 0.5, 0.0]
        );
        assert!(farther(f32::NAN).is_nan());
    }

    /// The engine's own function fills a scene of ours, with and without the change: two numbers differ, at the four qualities, and none at the fifth
    /// level.
    #[test]
    #[ignore = "needs the game's program (TEQUILA_TEST_PROGRAM)"]
    fn only_the_moving_objects_angles_change() {
        const WORDS: usize = 0x460 / 4;
        let base = super::super::program_tests::lay_out().base;
        // (The table is written with aligned stores of 16 bytes.)
        #[repr(align(64))]
        struct Scene([u32; WORDS]);
        let run = |tier: u32, call: unsafe extern "system" fn(u32)| {
            let mut scene = Box::new(Scene([0; WORDS]));
            // SAFETY: the test's own image, and a scene as large as the engine's.
            unsafe {
                ((base + SCENE) as *mut usize).write(&raw mut *scene as usize);
                call(tier);
                ((base + SCENE) as *mut usize).write(0);
            }
            scene.0
        };
        // SAFETY: the engine's function, with its argument.
        let own: unsafe extern "system" fn(u32) = unsafe { std::mem::transmute(base + FILL) };
        // SAFETY: nothing of the image runs.
        unsafe { put("another build", base, true, true) };
        assert!(image::matches(base, JUMP, &JUMP_CODE));
        // SAFETY: the same.
        unsafe { put(image::BUILD, base, true, true) };
        assert!(!image::matches(base, JUMP, &JUMP_CODE));
        // SAFETY: what the jump goes to now.
        let ours: unsafe extern "system" fn(u32) = unsafe {
            let to = ((base + JUMP + 1) as *const i32).read_unaligned();
            std::mem::transmute((base + JUMP + 5).wrapping_add_signed(to as isize))
        };
        for (tier, angle) in [(0, 2.0f32), (1, 1.5), (2, 1.5), (3, 1.5), (4, ANGLE)] {
            let (was, now) = (run(tier, own), run(tier, ours));
            println!("tier {tier}: {:?}", &was[TABLE / 4..TABLE / 4 + KINDS].iter().map(|&w| f32::from_bits(w)).collect::<Vec<_>>());
            for (i, (&was, &now)) in was.iter().zip(&now).enumerate() {
                if MOVING.contains(&i.wrapping_sub(TABLE / 4)) {
                    assert_eq!(
                        (f32::from_bits(was), f32::from_bits(now)),
                        (angle, ANGLE),
                        "tier {tier}"
                    );
                } else {
                    assert_eq!(was, now, "tier {tier}, word {i:#x}");
                }
            }
        }
        // The sun's rays come and go; a cutscene's own numbers stay.
        let mut scene = Box::new(Scene([0; WORDS]));
        // SAFETY: as in `run`.
        unsafe {
            ((base + SCENE) as *mut usize).write(&raw mut *scene as usize);
            ours(2);
            let read = || table(base).unwrap().each_ref().map(|a| f32::from_bits(a.load(Relaxed)));
            let first = read();
            assert!(!sees_to_it(base, false) && sees_to_it(base, true) && !sees_to_it(base, true));
            assert_eq!(read(), first.map(|a| a * SMALLER));
            ours(0);
            assert!(sees_to_it(base, true) && sees_to_it(base, false));
            table(base).unwrap()[3].store(7f32.to_bits(), Relaxed);
            assert!(!sees_to_it(base, true) && !sees_to_it(base, false));
            ((base + SCENE) as *mut usize).write(0);
            assert!(!sees_to_it(base, true));
        }
        // SAFETY: there is no scene.
        unsafe { ours(0) };
    }

    #[test]
    fn the_suns_rays_have_half_the_angles_and_give_them_back() {
        let own: [f32; KINDS] = std::array::from_fn(|i| 0.5 + i as f32);
        let half = own.map(|a| a / 2.0);
        assert_eq!([change(own, own, true), change(half, own, false)], [Some(half), Some(own)]);
        assert_eq!([change(own, own, false), change(half, own, true)], [None; 2]);
        let mut others = own;
        others[14] = 9.0;
        assert_eq!([change(others, own, true), change(others, own, false)], [None; 2]);
        // (A table of noughts has nothing to halve.)
        assert_eq!(change([0.0; KINDS], [0.0; KINDS], true), None);
    }

    #[test]
    fn small_cards_have_it_only_when_it_is_asked_for() {
        let on = |said, gib: u64| for_the_sun(said, gib << 30);
        assert_eq!([on(None, 0), on(None, 8), on(None, 12), on(Some("what"), 12)], [false, false, true, true]);
        assert_eq!([on(Some("1"), 6), on(Some(" ON "), 0), on(Some("0"), 24), on(Some("off"), 12)], [true, true, false, false]);
    }
}
