use park_drive::{game::*, *};
use std::collections::HashSet;

#[test]
fn conversion_keeps_the_actual_axles_and_lock() {
    let cars = roster();
    for c in &cars {
        let v = c.vehicle();
        assert!(v.valid());
        assert!(
            c.rear_mm.is_none() || (v.rear() * 1000. - c.rear_mm.unwrap_or(0) as f64).abs() < 0.001
        );
        assert_eq!(v.base, c.wheelbase_mm as f64 / 1000.);
        if let Some(r) = c.radius_mm {
            assert_eq!(v.radius, r as f64 / 1000.);
        }
    }
    let yaw = |v: Vehicle| Pose::default().drive(v, v.max_steer(), 2.).yaw;
    assert!(
        cars.iter()
            .any(|c| (yaw(c.vehicle()) - yaw(cars[0].vehicle())).abs() > 0.02)
    );
}

#[test]
fn each_parking_stage_can_be_driven_to_a_clean_stop() {
    assert_eq!(STAGES.len(), 15);
    let mut names = HashSet::new();
    let mut layouts = HashSet::new();
    let cars = roster();
    for (i, stage) in STAGES.iter().enumerate() {
        if stage.winding {
            continue;
        } // See winding_replay in tests/dynamics.rs
        let place = stage.place();
        assert!(names.insert(stage.name));
        assert!(layouts.insert(serde_json::to_string(&place).unwrap()));
        assert!(
            cars.iter().any(|c| {
                let v = c.vehicle();
                let mut game = Run::new(i, v);
                let plan = search(&place, v, Mode::Auto).unwrap();
                if !plan.gap.clear() {
                    return false;
                }
                for pair in plan.frames.windows(2) {
                    let (a, b) = (pair[0].pose, pair[1]);
                    let theta = (b.pose.yaw - a.yaw).abs();
                    let chord = (b.pose.x - a.x).hypot(b.pose.y - a.y);
                    let arc = if theta < 1e-8 {
                        chord
                    } else {
                        chord * theta / (2. * (theta / 2.).sin())
                    };
                    game.tick(
                        arc / SPEED,
                        if b.reverse { -1 } else { 1 },
                        b.steering / v.max_steer(),
                    );
                }
                game.tick(0.01, 0, 0.);
                game.result
                    .is_some_and(|r| r.contacts == 0 && r.stars() == 3)
            }),
            "unreachable stage {} {}",
            i + 1,
            stage.name
        );
    }
}

#[test]
fn stars_include_exact_limits_and_penalize_each_factor() {
    let perfect = Record {
        millis: 30000,
        changes: 2,
        contacts: 0,
        offset_mm: 150,
        angle_tenths: 30,
    };
    assert_eq!(perfect.stars(), 3);
    for r in [
        Record {
            millis: 30001,
            ..perfect
        },
        Record {
            changes: 3,
            ..perfect
        },
        Record {
            angle_tenths: 31,
            ..perfect
        },
        Record {
            offset_mm: 151,
            ..perfect
        },
        Record {
            contacts: 1,
            ..perfect
        },
    ] {
        assert_eq!(r.stars(), 2);
    }
    let fair = Record {
        millis: 60000,
        changes: 5,
        contacts: 1,
        offset_mm: 300,
        angle_tenths: 60,
    };
    assert_eq!(fair.stars(), 2);
    for r in [
        Record {
            millis: 60001,
            ..fair
        },
        Record { changes: 6, ..fair },
        Record {
            angle_tenths: 61,
            ..fair
        },
        Record {
            offset_mm: 301,
            ..fair
        },
        Record {
            contacts: 2,
            ..fair
        },
    ] {
        assert_eq!(r.stars(), 1);
    }
    assert!(perfect.better_than(fair));
    assert!(
        Record {
            millis: 29999,
            ..perfect
        }
        .better_than(perfect)
    );
}

#[test]
fn collision_blocks_motion_and_reverse_releases_it() {
    let v = roster()[0].vehicle();
    let mut r = Run::new(0, v);
    r.tick(2., 0, 1.);
    assert_eq!(r.stats.millis, 0);
    for _ in 0..100 {
        r.tick(0.06, 1, 0.);
    }
    assert!(r.result.is_none());
    assert_eq!(r.stats.contacts, 1);
    assert!(r.place.check(v, r.frame.pose).clear());
    assert!(!r.frame.gap.clear());
    r.tick(0.05, 0, 0.);
    r.tick(0.05, -1, 0.);
    assert_eq!(r.stats.changes, 1);
    assert!(r.frame.gap.clear());
    assert!(r.stats.millis >= 6099);
}

#[test]
fn stop_inside_bay_required_and_finish_freezes_record() {
    let mut r = Run::new(0, roster()[0].vehicle());
    r.tick(0.04, 1, 0.);
    r.frame.pose = r.place.target(r.v);
    r.frame.pose.x += 0.55;
    r.tick(0.04, 0, 0.);
    assert!(r.result.is_none());
    r.frame.pose = r.place.target(r.v);
    r.frame.pose.yaw += 0.3;
    r.tick(0.04, 0, 0.);
    assert!(r.result.is_none());
    r.frame.pose = r.place.target(r.v);
    r.tick(0.04, 1, 0.);
    assert!(r.result.is_none());
    r.tick(0.04, 0, 0.);
    let score = r.result.unwrap();
    assert_eq!(score.stars(), 3);
    r.tick(0.04, -1, 1.);
    assert_eq!(r.result, Some(score));
    assert_eq!(r.stats, score);
}

#[test]
fn record_links_are_bounded_and_round_trip() {
    let cars = roster();
    let r = Record {
        millis: 54321,
        changes: 4,
        contacts: 1,
        angle_tenths: 33,
        offset_mm: 50,
    };
    let hash = r.hash(&cars[1].id, 11, 4);
    assert_eq!(decode(&hash, &cars), Some((1, 11, 4, r)));
    for bad in [
        "#game",
        "",
        "#game/bad/99",
        &(hash.clone() + "/extra"),
        &hash.replace(&cars[1].id, "unknown"),
        &hash.replace("54321", "0"),
    ] {
        assert_eq!(decode(bad, &cars), None);
    }
}

#[test]
fn changing_frame_rate_does_not_count_one_bump_twice() {
    let mut r = Run::new(0, roster()[0].vehicle());
    for _ in 0..240 {
        r.tick(0.018, 1, 0.);
    }
    for _ in 0..20 {
        r.tick(0.004, 1, 0.);
    }
    assert_eq!(r.stats.contacts, 1);
    r.tick(0.08, -1, 0.);
    for _ in 0..20 {
        r.tick(0.018, 1, 0.);
    }
    assert_eq!(r.stats.contacts, 2);
}

#[test]
fn barriers_end_at_the_play_area_and_neighbor_cars_are_solid() {
    for (i, s) in STAGES.iter().enumerate() {
        let place = s.place();
        for b in &place.blocks {
            assert!(
                b.x.abs() + b.w / 2. <= if s.winding { 21. } else { 12. },
                "{}",
                s.name
            );
        }
        if matches!(i, 0..=2) {
            assert!(
                place
                    .blocks
                    .iter()
                    .filter(|b| b.w.min(b.d) >= 1.75 && b.w.max(b.d) >= 4.)
                    .count()
                    >= 2
            );
        }
    }
}

#[test]
fn full_lock_arc_can_clear_the_basement() {
    let mut r = Run::new(1, roster()[0].vehicle());
    for (ticks, lock) in [(103, 0.), (228, 1.), (54, 0.)] {
        for _ in 0..ticks {
            r.tick(0.016, 1, lock);
        }
    }
    r.tick(0.016, 0, 0.);
    assert!(r.result.is_some_and(|s| s.stars() == 3), "{:?}", r.stats);
}

#[test]
fn all_cars_can_start_and_limits_are_enforced_before_counting_attempts() {
    let cars = roster();
    for c in &cars {
        let r = Run::new(0, c.vehicle());
        assert!(r.fits() && r.frame.gap.clear());
    }
    let mut tall = Run::new(9, cars[0].vehicle());
    tall.tick(0.04, 1, 0.);
    assert!(!tall.fits() && !tall.started());
    let mut wide = Run::new(
        9,
        cars.iter().find(|c| c.id == "model-y").unwrap().vehicle(),
    );
    wide.tick(0.04, 1, 0.);
    assert!(!wide.fits() && !wide.started());
}

#[test]
fn rule_dimensions_reach_actual_barriers() {
    for (i, width, depth) in [(12, 2.5, 5.), (13, 2.6, 5.2)] {
        let stage = &STAGES[i];
        let rule = stage.rule.as_ref().unwrap();
        assert!(rule.bay_article.contains("제3조") && rule.aisle_article.contains("제6조"));
        for src in [rule.bay_url, rule.aisle_url] {
            assert!(src.starts_with(concat!("https", "://www.law.go.kr/")));
        }
        let p = stage.place();
        assert_eq!((p.width, p.depth, rule.aisle), (width, depth, 6.));
        assert!(
            p.blocks
                .iter()
                .any(|b| b.w > 10. && (b.y + b.d / 2. + rule.aisle).abs() < 1e-9)
        );
    }
}
