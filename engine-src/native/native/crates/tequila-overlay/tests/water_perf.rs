use tequila_overlay::overlay::water_perf::sample;

/// `WATER_TEST_PICTURE=<file>`: the full panel's pixels go there, to be looked at.
#[test]
fn waters_panel_fits_common_pictures_and_is_no_empty_one() {
    for size in [[1280, 720], [1920, 1080], [2560, 1440], [3840, 2160]] {
        let ([full, small], texels) = sample(size).expect("room for it");
        assert_eq!(texels.len(), (full[0] * full[1]) as usize);
        for [w, h, inset] in [full, small] {
            assert!(w + 2 * inset <= size[0] && h + 2 * inset <= size[1], "{size:?}: {w}x{h}");
        }
        assert!(full[1] > small[1] && full[0] > small[0]);
        let colours: std::collections::HashSet<u32> = texels.iter().copied().collect();
        assert!(colours.len() > 50, "{} colours", colours.len());
        if size[0] == 2560 && let Some(to) = std::env::var_os("WATER_TEST_PICTURE") {
            let head = [full[0], full[1]].into_iter().flat_map(u32::to_le_bytes);
            std::fs::write(to, head.chain(texels.iter().flat_map(|t| t.to_le_bytes())).collect::<Vec<u8>>()).unwrap();
        }
    }
    assert!(sample([200, 100]).is_none());
}

/// `WATER_TEST_LOGO=<file>`: its pixels go there.
#[test]
fn the_heads_have_waters_drop_and_name() {
    let (w, h) = (320, 156);
    let logo = tequila_overlay::overlay::water_perf::logo(w, h);
    assert_eq!(logo.len(), (w * h) as usize);
    // Premultiplied, nothing at the corners, and something on both halves.
    assert!(logo.iter().all(|[r, g, b, a]| r.max(g).max(b) <= a));
    assert_eq!([logo[0], logo[logo.len() - 1]], [[0; 4]; 2]);
    let seen = |from: usize, to: usize| logo.iter().enumerate().filter(|(i, p)| (from..to).contains(&(i % w as usize)) && p[3] == 255).count();
    assert!(seen(0, 90) > 500 && seen(100, 320) > 1000, "{} {}", seen(0, 90), seen(100, 320));
    if let Some(to) = std::env::var_os("WATER_TEST_LOGO") {
        let head = [w, h].into_iter().flat_map(u32::to_le_bytes);
        std::fs::write(to, head.chain(logo.iter().flatten().copied()).collect::<Vec<u8>>()).unwrap();
    }
}
