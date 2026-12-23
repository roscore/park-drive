//! All distances are metres. The rear axle is the pose origin. +Y is left.
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2 as RIGHT;

#[cfg(target_arch = "wasm32")]
mod browser;
pub mod dynamics;
pub mod game;

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub length: f64,
    pub width: f64,
    pub base: f64,
    pub front: f64,
    pub height: f64,
    /// Radius of the outside front wheel, assuming a 16 cm track inset overall.
    pub radius: f64,
}
pub const CLASSES: [&str; 6] = [
    "경차",
    "준중형 세단",
    "중형 SUV",
    "대형 SUV",
    "대형 전기 SUV",
    "1톤 트럭",
];
pub const MIRROR: f64 = 0.13;
impl Vehicle {
    pub fn preset(index: usize) -> Self {
        let [length, width, base, front, height, radius] = match index {
            0 => [3.60, 1.60, 2.40, 0.68, 1.52, 4.5],
            2 => [4.76, 1.90, 2.77, 0.94, 1.70, 5.7],
            3 => [5.00, 1.98, 2.90, 0.98, 1.81, 5.95],
            4 => [5.10, 2.00, 3.10, 0.95, 1.78, 6.2],
            5 => [5.15, 1.75, 2.64, 1.18, 1.99, 5.3],
            _ => [4.65, 1.80, 2.70, 0.91, 1.44, 5.4],
        };
        Self {
            length,
            width,
            base,
            front,
            height,
            radius,
        }
    }
    pub fn rear(self) -> f64 {
        self.length - self.base - self.front
    }
    pub fn center(self) -> f64 {
        self.length / 2. - self.rear()
    }
    pub fn rear_radius(self) -> f64 {
        (self.radius.powi(2) - self.base.powi(2)).sqrt() - self.width / 2. + 0.08
    }
    pub fn max_steer(self) -> f64 {
        (self.base / self.rear_radius()).atan()
    }
    /// Ackermann steering at a wheel with a signed leftward track offset.
    pub fn wheel_angle(self, steer: f64, offset: f64) -> f64 {
        let t = steer.tan();
        (self.base * t).atan2(self.base - offset * t)
    }
    pub fn valid(self) -> bool {
        (2.0..=8.).contains(&self.length)
            && (1.0..=3.).contains(&self.width)
            && (1.2..=5.).contains(&self.base)
            && (0.1..=2.).contains(&self.front)
            && self.rear() >= 0.1
            && (0.8..=4.).contains(&self.height)
            && (2.0..=12.).contains(&self.radius)
            && self.rear_radius() >= 1.0_f64.max(self.width / 2.)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub yaw: f64,
}
impl Pose {
    pub fn point(self, u: f64, v: f64) -> [f64; 2] {
        let (s, c) = self.yaw.sin_cos();
        [self.x + c * u - s * v, self.y + s * u + c * v]
    }
    /// Integrate a constant-curvature arc with signed rear-wheel travel.
    pub fn drive(self, v: Vehicle, steer: f64, distance: f64) -> Self {
        if !v.valid() || !steer.is_finite() || !distance.is_finite() {
            return self;
        }
        let k = steer.clamp(-v.max_steer(), v.max_steer()).tan() / v.base;
        let angle = k * distance;
        let (u, w) = if k.abs() < 1e-10 {
            (distance, 0.)
        } else {
            (angle.sin() / k, (1. - angle.cos()) / k)
        };
        let [x, y] = self.point(u, w);
        Self {
            x,
            y,
            yaw: self.yaw + angle,
        }
    }
    pub fn traces(self, v: Vehicle) -> [[f64; 2]; 6] {
        let half = v.width / 2.;
        let front = v.base + v.front;
        [
            self.point(front, half),
            self.point(front, -half),
            self.point(-v.rear(), half),
            self.point(-v.rear(), -half),
            self.point(v.base - 0.36, half + MIRROR),
            self.point(v.base - 0.36, -half - MIRROR),
        ]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Ramp,
    Pallet,
    Alley,
    Parallel,
}
pub const KINDS: [Kind; 4] = [Kind::Ramp, Kind::Pallet, Kind::Alley, Kind::Parallel];
pub const PLACES: [&str; 4] = [
    "지하 램프 · 직각 주차",
    "기계식 팔레트",
    "좁은 골목 직각 진입",
    "평행 주차",
];
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub pillar: bool,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub d: f64,
}
impl Block {
    pub fn new(pillar: bool, x: f64, y: f64, w: f64, d: f64) -> Self {
        Self { pillar, x, y, w, d }
    }
    pub fn valid(self) -> bool {
        self.x.abs() <= 25.
            && self.y.abs() <= 25.
            && (0.05..=40.).contains(&self.w)
            && (0.05..=40.).contains(&self.d)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub kind: Kind,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub blocks: Vec<Block>,
}
impl Place {
    pub fn preset(kind: Kind) -> Self {
        let (width, depth, height) = match kind {
            Kind::Ramp => (2.65, 5.4, 2.3),
            Kind::Pallet => (2.16, 5.05, 1.55),
            Kind::Alley => (3.8, 6., 3.0),
            Kind::Parallel => (2.5, 6.6, 2.6),
        };
        let mut p = Self {
            kind,
            width,
            depth,
            height,
            blocks: Vec::new(),
        };
        p.blocks = p.boundaries();
        p
    }
    fn boundaries(&self) -> Vec<Block> {
        let w = self.width / 2.;
        let d = self.depth;
        let wall = |x, y, a, b| Block::new(false, x, y, a, b);
        let post = |x, y| Block::new(true, x, y, 0.5, 0.5);
        match self.kind {
            Kind::Ramp => vec![
                wall(-2., d + 0.15, 14., 0.3),
                wall(-6.6, 0.15, 5., 0.3),
                wall(-3., -6.45, 13., 0.3),
                post(-w - 0.32, 0.35),
                post(w + 0.32, 3.85),
                post(-8.95, -6.05),
                post(4.18, 0.35),
            ],
            Kind::Pallet => vec![
                wall(-w - 0.14, d / 2., 0.28, d),
                wall(w + 0.14, d / 2., 0.28, d),
                wall(0., d + 0.14, self.width, 0.28),
            ],
            Kind::Alley => vec![
                wall(-w - 0.15, d / 2., 0.3, d),
                wall(-5. - w, 0.15, 10., 0.3),
                wall(w + 0.15, (d - self.width) / 2., 0.3, d + self.width),
                wall(-5. + w, -self.width - 0.15, 10., 0.3),
            ],
            Kind::Parallel => vec![
                wall(0., self.width + 0.15, 18., 0.3),
                wall(-d / 2. - 2.3, w, 4.6, self.width - 0.2),
                wall(d / 2. + 2.3, w, 4.6, self.width - 0.2),
                wall(0., -4.7, 18., 0.3),
            ],
        }
    }
    pub fn resize(&mut self, width: f64, depth: f64) {
        let old = self.boundaries();
        self.width = width;
        self.depth = depth;
        let new = self.boundaries();
        for block in &mut self.blocks {
            if let Some(i) = old.iter().position(|b| b == block) {
                *block = new[i];
            }
        }
    }
    pub fn example() -> Self {
        let mut p = Self::preset(Kind::Ramp);
        p.resize(2.45, 5.25);
        p.blocks.push(Block::new(true, 2.05, 0.35, 0.5, 0.5));
        p.blocks.push(Block::new(false, 3.5, 1., 2.0, 0.25));
        p
    }
    pub fn parse(data: &str) -> Option<Self> {
        if data.len() > 32768 {
            return None;
        }
        let p: Self = serde_json::from_str(data).ok()?;
        p.valid().then_some(p)
    }
    pub fn valid(&self) -> bool {
        (1.5..=7.).contains(&self.width)
            && (3.0..=12.).contains(&self.depth)
            && (1.0..=6.).contains(&self.height)
            && self.blocks.len() <= 48
            && self.blocks.iter().all(|b| b.valid())
    }
    pub fn start(&self) -> Pose {
        let (x, y, yaw) = match self.kind {
            Kind::Ramp => (-7.15, -4.15, 0.),
            Kind::Alley => (-7.5, -self.width / 2., 0.),
            Kind::Pallet => (0., -4.5, RIGHT),
            Kind::Parallel => (7.0, -1.85, 0.),
        };
        Pose { x, y, yaw }
    }
    pub fn target(&self, v: Vehicle) -> Pose {
        let offset = self.depth / 2. - v.center();
        if self.kind == Kind::Parallel {
            Pose {
                x: offset - self.depth / 2.,
                y: self.width / 2.,
                yaw: 0.,
            }
        } else {
            Pose {
                x: 0.,
                y: offset,
                yaw: RIGHT,
            }
        }
    }
    pub fn check(&self, v: Vehicle, p: Pose) -> Gap {
        let mut best = Gap {
            value: self.height - v.height,
            cause: Cause::Height,
        };
        let (s, c) = p.yaw.sin_cos();
        let shapes = [
            (v.center(), 0., v.length / 2., v.width / 2.),
            (v.base - 0.36, 0., 0.066, v.width / 2. + MIRROR),
        ];
        for (i, b) in self.blocks.iter().enumerate() {
            let dx = b.x - p.x;
            let dy = b.y - p.y;
            let (a, h) = (b.w / 2., b.d / 2.);
            // Project onto both world axes and both car axes (SAT).
            for (n, (u, t, l, r)) in shapes.iter().copied().enumerate() {
                let gap = ((dx - c * u + s * t).abs() - a - c.abs() * l - s.abs() * r)
                    .max((dy - s * u - c * t).abs() - h - s.abs() * l - c.abs() * r)
                    .max((dx * c + dy * s - u).abs() - l - a * c.abs() - h * s.abs())
                    .max((dy * c - dx * s - t).abs() - r - a * s.abs() - h * c.abs());
                best.include(gap, Cause::Obstacle(i, n == 1));
            }
        }
        best
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Height,
    Width,
    Depth,
    Obstacle(usize, bool),
    Route,
}
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub value: f64,
    pub cause: Cause,
}
impl Gap {
    fn include(&mut self, d: f64, cause: Cause) {
        let d = if d.abs() < 1e-9 { 0. } else { d };
        if d < self.value {
            *self = Self { value: d, cause };
        }
    }
    pub fn clear(self) -> bool {
        self.value > 1e-9
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub pose: Pose,
    pub steering: f64,
    pub reverse: bool,
    pub gap: Gap,
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub frames: Vec<Frame>,
    pub gap: Gap,
    pub turns: usize,
}
impl Plan {
    pub fn verdict(&self) -> String {
        if !self.gap.clear() {
            "안 됨".into()
        } else if self.turns == 1 {
            "한 번에 됨".into()
        } else {
            format!("꺾어서 됨 ({}번)", self.turns)
        }
    }
    fn run(place: &Place, v: Vehicle, segments: &[(f64, f64)]) -> Self {
        let mut p = place.start();
        let mut gap = place.check(v, p);
        gap.include((place.width - v.width) / 2. - MIRROR, Cause::Width);
        gap.include((place.depth - v.length) / 2., Cause::Depth);
        let mut frames = vec![Frame {
            pose: p,
            steering: 0.,
            reverse: false,
            gap: place.check(v, p),
        }];
        let mut last = None;
        let mut turns = 0;
        for &(distance, k) in segments {
            if distance.abs() < 1e-7 {
                continue;
            }
            let reverse = distance < 0.;
            if last != Some(reverse) {
                turns += 1;
                last = Some(reverse);
            }
            let steering = (v.base * k).atan();
            let steps = (distance.abs() / 0.035).ceil() as usize;
            for _ in 0..steps {
                p = p.drive(v, steering, distance / steps as f64);
                let now = place.check(v, p);
                gap.include(now.value, now.cause);
                frames.push(Frame {
                    pose: p,
                    steering,
                    reverse,
                    gap: now,
                });
            }
        }
        // The stall dimensions constrain the final pose, independently of walls.
        if matches!(gap.cause, Cause::Depth | Cause::Width)
            && let Some(last) = frames.last_mut()
        {
            last.gap = gap;
        }
        Self { frames, gap, turns }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Auto,
    Direct,
    Three,
}
/// Solve the lead-in and run-out straights exactly for each candidate arc set.
pub fn search(place: &Place, v: Vehicle, mode: Mode) -> Option<Plan> {
    if !v.valid() || !place.valid() {
        return None;
    }
    let a = place.start();
    let b = place.target(v);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let mut best: Option<Plan> = None;
    let consider = |best: &mut Option<Plan>, segments: &[(f64, f64)]| {
        let plan = Plan::run(place, v, segments);
        if best
            .as_ref()
            .is_none_or(|prev| plan.gap.value > prev.gap.value + 1e-8)
        {
            *best = Some(plan);
        }
    };
    let r = v.rear_radius();
    if place.kind == Kind::Pallet {
        consider(&mut best, &[(dy, 0.)]);
    } else if place.kind == Kind::Parallel {
        for three in [false, true] {
            if (mode == Mode::Direct && three) || (mode == Mode::Three && !three) {
                continue;
            }
            for step in 0..=18 {
                let radius = r.max(dy / 2.) + f64::from(step) * 0.18;
                let angle = (1. - dy / (2. * radius)).clamp(-1., 1.).acos();
                let lead = dx + 2. * radius * angle.sin();
                if lead <= 0. && !three {
                    consider(
                        &mut best,
                        &[
                            (lead, 0.),
                            (-radius * angle, 1. / radius),
                            (-radius * angle, -1. / radius),
                        ],
                    );
                }
                if three {
                    for shift in [0.3, 0.6, 0.9, 1.2] {
                        if lead - shift <= 0. {
                            consider(
                                &mut best,
                                &[
                                    (lead - shift, 0.),
                                    (-radius * angle, 1. / radius),
                                    (-radius * angle, -1. / radius),
                                    (shift + 0.35, 0.),
                                    (-0.35, 0.),
                                ],
                            );
                        }
                    }
                }
            }
            if !three && best.as_ref().is_some_and(|p| p.gap.clear()) {
                return best;
            }
        }
    } else {
        for three in [false, true] {
            if (mode == Mode::Direct && three) || (mode == Mode::Three && !three) {
                continue;
            }
            for i in 0..=10 {
                let radius = r + f64::from(i) * 0.15;
                let k = 1. / radius;
                for &(first, back) in if three {
                    &[
                        (15., 15.),
                        (25., 20.),
                        (35., 25.),
                        (45., 15.),
                        (45., 30.),
                        (55., 20.),
                        (65., 15.),
                        (30., 40.),
                        (20., 50.),
                    ][..]
                } else {
                    &[(90., 0.)][..]
                } {
                    let first: f64 = first;
                    let back: f64 = back;
                    let f = first.to_radians();
                    let mid = f + back.to_radians();
                    let lead = dx - radius * (1. - 2. * (mid.sin() - f.sin()));
                    let tail = dy - radius * (1. - 2. * (f.cos() - mid.cos()));
                    if lead >= 0. && tail >= 0. {
                        consider(
                            &mut best,
                            &[
                                (lead, 0.),
                                (radius * f, k),
                                (-radius * (mid - f), -k),
                                (radius * (RIGHT - mid), k),
                                (tail, 0.),
                            ],
                        );
                    }
                }
            }
            if !three && best.as_ref().is_some_and(|p| p.gap.clear()) {
                return best;
            }
        }
    }
    best.or_else(|| {
        let mut plan = Plan::run(place, v, &[]);
        plan.gap = Gap {
            value: -r,
            cause: Cause::Route,
        };
        Some(plan)
    })
}
