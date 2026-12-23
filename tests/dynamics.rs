use park_drive::{Pose, dynamics::*, game::*};

#[test]
fn outer_front_circle() {
    for c in roster() {
        let Some(target) = c.radius_mm else {
            println!("{} unknown", c.id);
            continue;
        };
        let mut p = Pose::default();
        let mut m = Motion::default();
        let v = c.vehicle();
        let half = v.width * 0.5 - 0.08;
        let start = p.point(v.base, -half);
        for _ in 0..2500 {
            if p.yaw >= std::f64::consts::PI {
                break;
            }
            p = m.advance(
                p,
                v,
                c.performance,
                Controls {
                    throttle: 1.,
                    steer: 1.,
                    ..Default::default()
                },
                1.5,
            );
            assert!(p.x.is_finite());
        }
        assert!(p.yaw >= std::f64::consts::PI);
        let [x, y] = p.point(v.base, -half);
        let measured = (x - start[0]).hypot(y - start[1]) * 0.5;
        let error = measured * 1000. / target as f64 - 1.;
        println!("{} {} {}%", c.id, measured, error * 100.);
        assert!(error.abs() <= 0.03);
    }
}
#[test]
fn throttle_corner() {
    let c = roster().pop().unwrap();
    let run = |drive, differential| {
        let mut m = Motion::default();
        m.speed = 16.;
        let mut p = Pose::default();
        let mut spin = 0.;
        for _ in 0..180 {
            p = m.advance(
                p,
                c.vehicle(),
                Performance {
                    drive,
                    differential: Some(differential),
                    ..c.performance
                },
                Controls {
                    steer: 0.112,
                    throttle: 1.0,
                    ..Default::default()
                },
                36.,
            );
            spin += m.spin[0] * DT;
        }
        println!(
            "{drive:?} {differential:?} yaw {} spin {} exit {} y {}",
            m.yaw_rate, spin, m.speed, p.y
        );
        (m.yaw_rate, spin, m.speed)
    };
    let (ff, open, u) = run(Drive::FF, Diff::Open);
    let (fr, _, _) = run(Drive::FR, Diff::Open);
    let (awd, _, _) = run(Drive::AWD, Diff::Open);
    let (_, lsd, v) = run(Drive::FF, Diff::Electronic);
    assert!(ff < awd && awd < fr);
    assert!((0.09..0.14).contains(&ff));
    assert!((0.20..0.28).contains(&awd));
    assert!((0.80..1.05).contains(&fr));
    assert!(open > 0. && lsd < open * 0.5 && v > u);
}
#[test]
fn winding_replay() {
    let car = roster().pop().unwrap();
    let mut run = Run::new(WINDING, car.vehicle());
    let mut peak: f64 = 0.;
    for _ in 0..4800 {
        let p = run.frame.pose;
        let u = run.motion.speed;
        peak = peak.max(u);
        let ahead = 6. + u * 0.36;
        let desired = (p.x - road(p.y + ahead)).atan2(ahead) + std::f64::consts::FRAC_PI_2;
        let steer = (2. * run.v.base * (desired - p.yaw).sin() / ahead).atan() / run.v.max_steer();
        let stop = run.place.target(run.v).y - p.y;
        let target = (stop.max(0.) * 10.).sqrt().min(14.);
        run.step(
            car.performance,
            Controls {
                steer,
                throttle: ((target - u) * 0.6).clamp(0., 1.),
                brake: if stop < 0.3 {
                    1.
                } else {
                    ((u - target) * 0.8).clamp(0., 1.)
                },
                reverse: false,
            },
        );
        if run.result.is_some() || run.stats.contacts > 0 {
            break;
        }
    }
    println!("winding {:?} {:?}, peak {peak}", run.stats, run.frame.pose);
    assert!(peak > 13. && run.result.is_some() && run.stats.contacts == 0);
}

// Walk each planned arc with pedals and steering at the game timestep.
// Brake before direction changes. Never reset the pose to a waypoint.
#[test]
fn parking_replay_with_pedals() {
    use park_drive::{Mode, search};
    let cars = roster();
    for (i, stage) in STAGES.iter().enumerate().filter(|(_, s)| !s.winding) {
        let place = stage.place();
        let clear = cars.iter().any(|car| {
            let v = car.vehicle();
            let mut run = Run::new(i, v);
            if !run.fits() || !run.frame.gap.clear() {
                return false;
            }
            let plan = search(&place, v, Mode::Auto).unwrap();
            if !plan.gap.clear() {
                return false;
            }
            let mut covered = 0.;
            let mut target = 0.;
            for (j, pair) in plan.frames.windows(2).enumerate() {
                let (a, b) = (pair[0].pose, pair[1]);
                let mut control = Controls {
                    reverse: b.reverse,
                    steer: b.steering / v.max_steer(),
                    ..Default::default()
                };
                target += (b.pose.x - a.x).hypot(b.pose.y - a.y);
                let stopping = plan
                    .frames
                    .get(j + 2)
                    .is_none_or(|n| n.reverse != b.reverse);
                for _ in 0..120 {
                    let speed = run.motion.speed.abs();
                    if covered >= target && (!stopping || speed == 0.) {
                        break;
                    }
                    let end = plan.frames[j + 1..]
                        .iter()
                        .take_while(|f| f.reverse == b.reverse)
                        .last()
                        .unwrap()
                        .pose;
                    let remaining = (end.x - run.frame.pose.x).hypot(end.y - run.frame.pose.y);
                    let brake = remaining < speed * speed / 20. || covered >= target;
                    control.throttle = if brake { 0. } else { 1. };
                    control.brake = if brake { 1. } else { 0. };
                    run.step(car.performance, control);
                    covered += run.motion.speed.abs() * DT;
                    if run.stats.contacts > 0 {
                        return false;
                    }
                    if run.result.is_some() {
                        break;
                    }
                }
                if run.result.is_some() {
                    break;
                }
            }
            if run.result.is_some() {
                println!("stage {} {} {:?}", i + 1, car.id, run.stats);
                return true;
            }
            false
        });
        assert!(clear, "{} {}", i + 1, stage.name);
    }
}
