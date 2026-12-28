use super::*;

const GIB: u64 = 1 << 30;

fn upload(texture: usize, mib: u64) -> Paced {
    Paced { textures: [texture, 0], bytes: mib * MIB, ..Paced::default() }
}

fn copy(from: usize, into: usize) -> Paced {
    Paced { textures: [into, from], ..Paced::default() }
}

fn shows(handle: u64, texture: usize) -> Paced {
    Paced { textures: [texture, 0], handle, ..Paced::default() }
}

fn must(p: Paced) -> Paced {
    Paced { must: true, ..p }
}

fn change(handle: u64) -> (Arc<Hosted>, Op) {
    let hosted = Hosted::for_compaction_test(0);
    (hosted.clone(), Op::Shows { handle, hosted })
}

/// A card with a budget of `budget_mib`, of which `share` percent of the
/// target are in use.
fn card(budget_mib: u64, share: u64) -> Option<Figures> {
    let f = Figures { budget: budget_mib * MIB, system: budget_mib * MIB, used: 0 };
    Some(Figures { used: f.target() / 100 * share, ..f })
}

/// The budgets, in MiB, of `frames` frames in that state.
fn run(room: &mut Room, figures: Option<Figures>, level: u32, frames: u32) -> u64 {
    for _ in 0..frames {
        *room = room.next(figures, level);
    }
    STEPS[room.step] / MIB
}

/// What Windows gives the game on cards of 6, 8, 12 and 16 GB.
const CARDS: [u64; 4] = [5152, 7168, 11060, 14900];

#[test]
fn every_card_gets_the_full_budget_with_room_and_the_least_when_full() {
    crate::cardmem::TEST_GENERATED_EACH.with(|g| g.set(Some(0)));
    for budget in CARDS {
        let mut room = Room { step: NEAR, calm: 0 };
        assert_eq!(run(&mut room, card(budget, 60), 0, CALM_FRAMES), 48, "{budget}");
        // Memory runs full during play: at the very next frame.
        assert_eq!(run(&mut room, card(budget, 95), 0, 1), 24, "{budget}");
        assert_eq!(run(&mut room, card(budget, 101), 0, 1), 12, "{budget}");
        // The streaming pressure says so before the figures do.
        let mut room = Room { step: ROOMY, calm: 0 };
        assert_eq!(run(&mut room, card(budget, 60), 1, 1), 12, "{budget}");
    }
}

#[test]
fn it_comes_back_a_step_at_a_time_and_only_after_a_calm_while() {
    crate::cardmem::TEST_GENERATED_EACH.with(|g| g.set(Some(0)));
    for budget in CARDS {
        let mut room = Room { step: SHORT, calm: 0 };
        assert_eq!(run(&mut room, card(budget, 50), 0, CALM_FRAMES - 1), 12);
        assert_eq!(run(&mut room, card(budget, 50), 0, 1), 24);
        assert_eq!(run(&mut room, card(budget, 50), 0, CALM_FRAMES - 1), 24);
        assert_eq!(run(&mut room, card(budget, 50), 0, 1), 48);
    }
}

#[test]
fn use_that_swings_about_a_limit_does_not_swing_the_budget() {
    crate::cardmem::TEST_GENERATED_EACH.with(|g| g.set(Some(0)));
    let mut room = Room { step: ROOMY, calm: 0 };
    let mut changes = 0;
    for frame in 0..6000 {
        let was = room.step;
        room = room.next(card(7168, if frame / 40 % 2 == 0 { 91 } else { 93 }), 0);
        changes += u32::from(room.step != was);
    }
    assert_eq!((changes, room.step), (1, NEAR));
    let mut room = Room { step: NEAR, calm: 0 };
    let mut changes = 0;
    for frame in 0..6000 {
        let was = room.step;
        room = room.next(card(5152, if frame / 40 % 2 == 0 { 97 } else { 103 }), 0);
        changes += u32::from(room.step != was);
    }
    assert_eq!((changes, room.step), (1, SHORT));
}

#[test]
fn a_card_that_says_nothing_gets_the_middle_budget() {
    let mut room = Room { step: ROOMY, calm: 3 };
    assert_eq!(run(&mut room, None, 0, 1), 24);
    let nothing = Figures { budget: 0, system: 0, used: GIB };
    assert_eq!(run(&mut room, Some(nothing), 0, 500), 24);
}

#[test]
fn a_figure_of_the_players_wins() {
    assert_eq!(asked_for(None), None);
    assert_eq!(asked_for(Some("")), None);
    assert_eq!(asked_for(Some("what")), None);
    assert_eq!([asked_for(Some("0")), asked_for(Some("OFF")), asked_for(Some("false"))], [Some(0); 3]);
    assert_eq!(asked_for(Some(" 32 ")), Some(32 * MIB));
}

/// A burst of 20 levels of 16 MiB, as after a turn into a new street.
#[test]
fn a_burst_is_spread_and_all_of_it_arrives() {
    for (base, most) in [(12, 80), (24, 80), (48, 80)] {
        let mut waiting: Vec<(usize, u32)> = (1..=20).map(|t| (t, 0)).collect();
        let mut frames = Vec::new();
        while !waiting.is_empty() {
            let ops: Vec<Paced> = waiting
                .iter()
                .flat_map(|&(t, waited)| {
                    let late = waited >= MOST_FRAMES;
                    [Paced { late, ..upload(t, 16) }, Paced { late, ..shows(t as u64, t) }]
                })
                .collect();
            let budget = with_backlog(base * MIB, ops.iter().map(|p| p.bytes).sum());
            let go = choose(&ops, budget, 0);
            frames.push(ops.iter().zip(&go).filter(|(_, go)| **go).map(|(p, _)| p.bytes / MIB).sum::<u64>());
            waiting = waiting.iter().zip(go.chunks(2)).filter(|(_, go)| !go[0]).map(|(&(t, w), _)| (t, w + 1)).collect();
            assert!(frames.len() < 40, "{base}: {frames:?}");
        }
        assert_eq!(frames.iter().sum::<u64>(), 320);
        assert!(frames.iter().all(|&f| f <= most), "{base}: {frames:?}");
    }
}

/// However much a fast drive brings, what waits stays bounded.
#[test]
fn a_steady_flood_does_not_pile_up() {
    let mut waiting = 0u64;
    let mut most = 0;
    for _ in 0..2000 {
        waiting += 100 * MIB;
        waiting -= with_backlog(12 * MIB, waiting).min(waiting);
        most = most.max(waiting);
    }
    assert!(most <= 400 * MIB, "{} MiB", most / MIB);
    assert_eq!(with_backlog(0, GIB), 0, "off stays off");
}

#[test]
fn under_the_budget_or_off_everything_goes() {
    let ops = [upload(1, 10), shows(100, 1), upload(2, 10), shows(200, 2)];
    assert_eq!(choose(&ops, 24 * MIB, 0), [true; 4]);
    assert_eq!(choose(&[upload(1, 100), upload(2, 100)], 0, 0), [true; 2]);
}

#[test]
fn a_spent_frame_sends_only_what_must_go_and_one_late_group() {
    let late = |t| Paced { late: true, ..upload(t, 16) };
    let spent = 48 * MIB;
    assert_eq!(choose(&[upload(1, 16), must(upload(2, 16))], spent, spent), [false, true]);
    assert_eq!(choose(&[upload(1, 16), late(2), late(3)], spent, spent), [false, true, false]);
    // A frame that has sent nothing takes its oldest group, however large.
    assert_eq!(choose(&[upload(1, 64), upload(2, 16)], spent, 0), [true, false]);
}

#[test]
fn copies_and_exchanges_stay_with_what_they_name() {
    let ops = [upload(1, 12), upload(2, 12), upload(1, 12), shows(100, 1), upload(2, 4), shows(200, 2)];
    assert_eq!(choose(&ops, 24 * MIB, 0), [true, false, true, true, false, false]);
    // 2 is made from 1's levels: 1's upload may not be held behind 2's copy.
    let ops = [upload(1, 20), shows(100, 1), upload(3, 20), copy(1, 2), upload(2, 1), shows(100, 2)];
    assert_eq!(choose(&ops, 24 * MIB, 0), [true, true, false, true, true, true]);
    // Two textures for one handle: the handle joins them.
    let ops = [upload(1, 20), shows(7, 1), upload(2, 20), shows(7, 2), upload(3, 20), shows(8, 3)];
    assert_eq!(choose(&ops, 24 * MIB, 0), [true, true, true, true, false, false]);
    // An op that must go takes its whole group with it.
    let ops = [upload(1, 20), upload(3, 20), must(shows(1, 1))];
    assert_eq!(choose(&ops, 24 * MIB, 0), [true, false, true]);
}

/// Whatever the queue, a texture's or a handle's ops are all sent or all
/// held, and every op that must go goes.
#[test]
fn groups_are_never_split() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for _ in 0..500 {
        let ops: Vec<Paced> = (0..1 + next(40))
            .map(|_| {
                let t = 1 + next(12) as usize;
                let p = match next(3) {
                    0 => upload(t, next(20)),
                    1 => copy(1 + next(12) as usize, t),
                    _ => shows(1 + next(8), t),
                };
                Paced { must: next(9) == 0, late: next(5) == 0, ..p }
            })
            .collect();
        let go = choose(&ops, 24 * MIB, next(40) * MIB);
        for (i, a) in ops.iter().enumerate() {
            assert!(go[i] || !a.must);
            for (j, b) in ops.iter().enumerate() {
                let texture = a.textures.iter().any(|t| *t != 0 && b.textures.contains(t));
                if texture || a.handle != 0 && a.handle == b.handle {
                    assert_eq!(go[i], go[j], "{i} and {j} of {ops:?}");
                }
            }
        }
    }
}

#[test]
fn a_held_change_leaves_with_a_later_drain_even_without_new_work() {
    let mut q = Operations::new();
    let (hosted, op) = change(7);
    q.held.push((op, 1));
    assert!(!hosted.exposed());
    let sent = drain(&mut q, MIB, 1, Instant::now());
    assert!(matches!(sent.as_slice(), [Op::Shows { handle: 7, .. }]));
    assert!(q.held.is_empty());
}

#[test]
fn order_is_kept_and_nothing_is_left_noted() {
    let mut q = Operations::new();
    for handle in [7, 8] {
        q.show(handle, change(handle).0, false);
    }
    q.require_from(1);
    let sent = drain(&mut q, 12 * MIB, 1, Instant::now());
    assert!(matches!(sent.as_slice(), [Op::Shows { handle: 7, .. }, Op::Shows { handle: 8, .. }]));
    assert!(q.required.is_empty() && q.held.is_empty());
}

/// A loaded texture is marked as on the card by serial: none may be while it
/// or an earlier one is held.
#[test]
fn a_held_loaded_texture_is_not_marked_as_sent() {
    let mut q = Operations::new();
    let shown = [3, 4, 5].map(|handle| {
        let hosted = change(handle).0;
        q.show(handle, hosted.clone(), true);
        hosted
    });
    q.ops.clear();
    assert_eq!(q.taken_prefix(), 3);
    q.held.push((Op::Shows { handle: 4, hosted: shown[1].clone() }, 0));
    assert_eq!(q.taken_prefix(), 1);
}

#[test]
fn a_frame_starts_a_new_budget_and_so_does_a_quarter_second_without_one() {
    let mut q = Operations::new();
    let at = Instant::now();
    let ms = Duration::from_millis;
    assert!(q.turn(7, at));
    q.spent = 5;
    assert!(!q.turn(7, at + ms(100)));
    assert_eq!(q.spent, 5);
    assert!(q.turn(8, at + ms(101)));
    assert_eq!(q.spent, 0);
    // A load begins no frame: its uploads still leave.
    assert!(!q.turn(8, at + ms(349)));
    assert!(q.turn(8, at + ms(351)));
}

#[test]
fn an_exposed_texture_never_waits() {
    let (hosted, op) = change(9);
    assert!(!Paced::of(&op, 0, false).must);
    assert!(Paced::of(&op, MOST_FRAMES, false).late);
    hosted.expose_for_test();
    assert!(Paced::of(&op, 0, false).must);
}
