use park_drive::{Pose, dynamics::*, game::roster};
fn main() {
    let c = roster().pop().unwrap();
    println!("drive,t,x,y,yaw,rate,speed,spin");
    for drive in [Drive::FF, Drive::FR, Drive::AWD] {
        let spec = Performance {
            drive,
            differential: Some(Diff::Open),
            ..c.performance
        };
        let mut p = Pose::default();
        let mut m = Motion::default();
        m.speed = 16.;
        for i in 0..=480 {
            if i % 6 == 0 {
                println!(
                    "{drive:?},{:.2},{:.4},{:.4},{:.5},{:.5},{:.4},{:.4}",
                    i as f64 * DT,
                    p.x,
                    p.y,
                    p.yaw,
                    m.yaw_rate,
                    m.speed,
                    m.spin[0]
                );
            }
            p = m.advance(
                p,
                c.vehicle(),
                spec,
                Controls {
                    steer: 0.112,
                    throttle: 1.0,
                    ..Default::default()
                },
                36.,
            );
        }
    }
}
