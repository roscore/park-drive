//! SI units. Body axes +x forward, +y left. Wheel order FL, FR, RL, RR.
use crate::{Pose, Vehicle};
use serde::Deserialize;

pub const DT: f64 = 1. / 120.;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Drive {
    FF,
    FR,
    AWD,
    RR,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Diff {
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "e-LSD")]
    Electronic,
    #[serde(rename = "mechanical LSD")]
    Mechanical,
    #[serde(rename = "torque-vectoring")]
    Vectoring,
}
#[derive(Clone, Copy, Deserialize)]
pub struct Performance {
    pub drive: Drive,
    pub differential: Option<Diff>,
    pub curb_kg: f64,
    pub power_kw: f64,
    pub torque_nm: f64,
    pub tire_mm: f64,
}
#[derive(Default, Clone, Copy)]
pub struct Controls {
    pub throttle: f64,
    pub brake: f64,
    pub reverse: bool,
    /// Signed fraction of steering lock.
    pub steer: f64,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Motion {
    pub speed: f64,
    pub lateral: f64,
    pub yaw_rate: f64,
    pub steer: f64,
    pub spin: [f64; 4],
    pub roll: [f64; 4],
    pub loads: [f64; 4],
    ax: f64,
    ay: f64,
}

impl Motion {
    pub fn halt(&mut self) {
        *self = Self {
            roll: self.roll,
            steer: self.steer,
            ..Self::default()
        };
    }
    pub fn advance(
        &mut self,
        pose: Pose,
        v: Vehicle,
        spec: Performance,
        input: Controls,
        limit: f64,
    ) -> Pose {
        let mass = spec.curb_kg;
        let speed = self.speed;
        let u = speed.abs();
        let sign = if input.reverse { -1. } else { 1. };
        let throttle = input.throttle.clamp(0., 1.) * (1. - input.brake.clamp(0., 1.));
        let governor = if limit <= 2. {
            (limit - u).clamp(0., 1.).max(0.05)
        } else {
            1.
        };
        let demand = governor
            * sign
            * throttle
            * (spec.torque_nm * 11. / 0.33).min(spec.power_kw * 890. / u.max(1.));
        let brake = input.brake.clamp(0., 1.) * mass * 9.;
        let share = match spec.drive {
            Drive::FF => 1.,
            Drive::AWD => 0.48,
            _ => 0.,
        };
        let front = match spec.drive {
            Drive::FF => 0.61,
            Drive::RR => 0.44,
            Drive::FR => 0.51,
            Drive::AWD => 0.54,
        };
        let rear_arm = v.base * front;
        let half = v.width * 0.5 - 0.08;
        let height = v.height * 0.34;
        let weight = mass * 9.81;
        let front_load =
            (weight * front - mass * self.ax * height / v.base).clamp(0.18 * weight, 0.82 * weight);
        let transfer = (self.ay * height / (half * 2. * 9.81)).clamp(-0.43, 0.43);
        let mu = (0.98 + 0.00065 * (spec.tire_mm - 205.)).clamp(0.88, 1.08);
        let lock = v.max_steer() * input.steer.clamp(-1., 1.);
        // Slight steering pull from unequal front traction under power.
        self.steer = lock
            + if spec.drive == Drive::FF {
                throttle * (0.001 + 0.00045 * self.ay) * ((u - 2.) / 4.).clamp(0., 1.)
            } else {
                0.
            };
        let (mut fx, mut fy, mut moment) = (0., 0., 0.);
        for axle in 0..2 {
            let front_axle = axle == 0;
            let x = if front_axle {
                v.base - rear_arm
            } else {
                -rear_arm
            };
            let load = if front_axle {
                front_load
            } else {
                weight - front_load
            };
            let torque_force = demand * if front_axle { share } else { 1. - share };
            let normal = [load * (0.5 - transfer), load * (0.5 + transfer)];
            let cap = normal.map(|n| mu * n);
            // Equal shaft torque on an open axle, limited by the light wheel.
            // A clutch can divert the unused request to the loaded side.
            let equal = torque_force.abs() / 2.;
            let weak = cap[0].min(cap[1]);
            let excess = (equal - weak).max(0.);
            let bias = match spec.differential.unwrap_or(Diff::Open) {
                Diff::Open => 0.,
                Diff::Mechanical => 0.65,
                Diff::Electronic => 0.9,
                Diff::Vectoring => 1.,
            };
            for side in 0..2 {
                let i = axle * 2 + side;
                let y = if side == 0 { half } else { -half };
                let steer = if front_axle {
                    v.wheel_angle(self.steer, y)
                } else {
                    0.
                };
                let (s, c) = steer.sin_cos();
                let vx = speed - y * self.yaw_rate;
                let vy = self.lateral + x * self.yaw_rate;
                let rolling = vx * c + vy * s;
                let slip = (vy * c - vx * s).atan2(rolling.abs().max(2.8));
                let light = cap[side] <= weak;
                let redirect = if light { 0. } else { 2. * excess * bias };
                let drive = torque_force.signum() * (equal.min(weak) + redirect).min(cap[side]);
                let spin_force = if light { excess * (1. - bias) } else { 0. };
                self.spin[i] += (spin_force / mass * 7. - self.spin[i]) * (DT * 16.);
                self.roll[i] += DT * (rolling + sign * self.spin[i]);
                self.loads[i] = normal[side];
                let long = (drive - speed.signum() * brake * normal[side] / weight)
                    .clamp(-cap[side], cap[side]);
                // Smooth brush saturation and combined-slip friction circle.
                let available = (cap[side].powi(2) - long.powi(2)).max(0.).sqrt();
                let lat = -available * (10. * slip).tanh();
                let (a, b) = (long * c - lat * s, long * s + lat * c);
                fx += a;
                fy += b;
                moment += x * b - y * a;
            }
        }
        let coast = if throttle == 0. && limit <= 2. {
            4.5
        } else {
            0.17 + 0.00045 * u * u
        };
        let longitudinal = fx / mass + self.yaw_rate * self.lateral;
        let raw = speed + longitudinal * DT;
        self.speed = if (brake > 0. || sign * speed < 0.) && speed * raw <= 0. {
            0.
        } else {
            raw.signum() * (raw.abs() - coast * DT).max(0.).min(limit)
        };
        self.ax += 0.12 * (fx / mass - self.ax);
        self.ay += 0.12 * (fy / mass - self.ay);
        // Regularise the singular slip angle at walking speed with exact no-slip geometry.
        let blend = if limit <= 2. {
            0.
        } else {
            ((u.hypot(self.lateral) - 2.) / 2.).clamp(0., 1.)
        };
        let kin = self.speed * self.steer.tan() / v.base;
        let dynamic = self.yaw_rate + moment / (mass * (v.base * 0.51).powi(2)) * DT;
        self.yaw_rate = kin + (dynamic - kin) * blend;
        let lateral = self.lateral + (fy / mass - speed * self.yaw_rate) * DT;
        self.lateral = kin * rear_arm + (lateral - kin * rear_arm) * blend;
        if blend == 0. {
            return pose.drive(v, self.steer, self.speed * DT);
        }
        let yaw = pose.yaw + self.yaw_rate * DT;
        let mid = Pose {
            yaw: (yaw + pose.yaw) * 0.5,
            ..pose
        };
        let [x, y] = mid.point(
            self.speed * DT,
            (self.lateral - rear_arm * self.yaw_rate) * DT,
        );
        Pose { x, y, yaw }
    }
}
