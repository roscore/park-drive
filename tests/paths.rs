use park_drive::*;
use std::f64::consts::FRAC_PI_2;

#[test]
fn steering_matches_outer_front_radius_and_quarter_arc() {
    let v = Vehicle::preset(1);
    let r = v.rear_radius();
    assert!(((r + v.width / 2. - 0.08).hypot(v.base) - v.radius).abs() < 1e-10);
    let p = Pose::default().drive(v, v.max_steer(), r * FRAC_PI_2);
    assert!((p.x - r).abs() + (p.y - r).abs() + (p.yaw - FRAC_PI_2).abs() < 1e-9);
    let q = p.drive(v, v.max_steer(), -r * FRAC_PI_2);
    assert!(q.x.hypot(q.y) < 1e-9);
}
#[test]
fn inner_and_outer_front_wheels_share_a_turn_center() {
    let v = Vehicle::preset(3);
    let half_track = v.width / 2. - 0.08;
    let inner = v.wheel_angle(v.max_steer(), half_track);
    let outer = v.wheel_angle(v.max_steer(), -half_track);
    assert!(inner > outer);
    assert!((v.base / outer.tan() - v.base / inner.tan() - 2. * half_track).abs() < 1e-9);
}
#[test]
fn touching_is_not_clear() {
    let v = Vehicle::preset(1);
    let mut p = Place::preset(Kind::Ramp);
    p.blocks = vec![Block::new(false, -v.rear() - 0.5, 0., 1., 4.)];
    let g = p.check(v, Pose::default());
    assert_eq!(g.value, 0.);
    assert!(!g.clear());
    p.blocks[0].x -= 0.001;
    assert!(p.check(v, Pose::default()).clear());
}
#[test]
fn mirror_clips_post_outside_body() {
    let v = Vehicle::preset(2);
    let mut p = Place::preset(Kind::Ramp);
    p.blocks = vec![Block::new(
        true,
        v.base - 0.36,
        v.width / 2. + 0.10,
        0.1,
        0.1,
    )];
    let gap = p.check(v, Pose::default());
    assert_eq!(gap.cause, Cause::Obstacle(0, true));
    assert!(!gap.clear());
}
#[test]
fn thin_wall_across_body_detected_without_corner_inside() {
    let v = Vehicle::preset(3);
    let mut p = Place::preset(Kind::Ramp);
    p.blocks = vec![Block::new(false, 0., 0., 0.05, 8.)];
    assert!(
        !p.check(
            v,
            Pose {
                yaw: 0.72,
                ..Pose::default()
            }
        )
        .clear()
    );
}
#[test]
fn pallet_roof_and_length_limits() {
    let mut p = Place::preset(Kind::Pallet);
    let v = Vehicle::preset(5);
    let plan = search(&p, v, Mode::Auto).unwrap();
    assert_eq!(plan.gap.cause, Cause::Height);
    assert_eq!(plan.verdict(), "안 됨");
    p.height = 2.2;
    assert_eq!(search(&p, v, Mode::Auto).unwrap().gap.cause, Cause::Depth);
}
#[test]
fn multi_point_search_avoids_composed_pillar() {
    let p = Place::example();
    let v = Vehicle::preset(1);
    assert!(!search(&p, v, Mode::Direct).unwrap().gap.clear());
    let plan = search(&p, v, Mode::Auto).unwrap();
    assert_eq!(plan.verdict(), "꺾어서 됨 (3번)");
    assert!(plan.frames.iter().all(|f| f.gap.clear()));
    assert!(plan.frames.iter().any(|f| f.reverse));
}
#[test]
fn simple_route_preferred() {
    let p = Place::preset(Kind::Ramp);
    assert_eq!(
        search(&p, Vehicle::preset(1), Mode::Auto)
            .unwrap()
            .verdict(),
        "한 번에 됨"
    );
}
#[test]
fn rejects_invalid_data_without_panics() {
    for bad in [
        "",
        "{}",
        "null",
        "[",
        r#"{"kind":"Alley","width":1e999,"depth":5,"height":2,"blocks":[]}"#,
    ] {
        assert!(Place::parse(bad).is_none());
    }
    let mut p = Place::example();
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.] {
        let mut v = Vehicle::preset(1);
        v.radius = x;
        assert!(search(&p, v, Mode::Auto).is_none());
        p.blocks[0].w = x;
        assert!(search(&p, Vehicle::preset(1), Mode::Auto).is_none());
    }
    assert!(Place::parse(&" ".repeat(32769)).is_none());
}
#[test]
fn round_trip_preserves_geometry() {
    let p = Place::example();
    let data = serde_json::to_string(&p).unwrap();
    let q = Place::parse(&data).unwrap();
    assert_eq!(q.blocks, p.blocks);
    assert_eq!(q.width, p.width);
}
#[test]
fn catalog_reaches_target_including_reverse_parallel() {
    for p in KINDS
        .map(Place::preset)
        .into_iter()
        .chain([Place::example()])
    {
        for i in 0..6 {
            let v = Vehicle::preset(i);
            let plan = search(&p, v, Mode::Auto).unwrap();
            let end = plan.frames.last().unwrap().pose;
            let t = p.target(v);
            assert!((end.x - t.x).hypot(end.y - t.y) < 1e-6);
            assert!((end.yaw - t.yaw).abs() < 1e-6);
            if p.kind == Kind::Parallel {
                assert!(plan.frames[1].reverse);
            }
        }
    }
}
