use super::*;
use crate::dynamics::{Controls, DT, Motion, Performance};

#[derive(Deserialize)]
pub struct Paint {
    pub name: String,
    pub rgb: String,
}

#[derive(Deserialize)]
pub struct Profile {
    pub body: String,
    pub hood: f64,
    pub roof_front: f64,
    pub roof_rear: f64,
    pub pillar: f64,
    pub rear_deck: f64,
    pub nose: f64,
    pub wheel_cm: f64,
    pub head: String,
    pub tail: String,
    pub wing: bool,
    pub intake: String,
    pub rails: bool,
    pub spokes: i32,
}

#[derive(Deserialize)]
pub struct Car {
    pub id: String,
    pub name: String,
    pub brand: String,
    pub trim: String,
    pub market: String,
    #[serde(flatten)]
    pub listing: Listing,
    pub spec_url: String,
    pub radius_url: Option<String>,
    pub colors_url: String,
    pub colors: Vec<Paint>,
    pub profile: Profile,
    pub performance: Performance,
    pub length_mm: u16,
    pub width_mm: u16,
    pub height_mm: u16,
    pub wheelbase_mm: u16,
    pub radius_mm: Option<u16>,
    pub front_mm: Option<u16>,
    pub rear_mm: Option<u16>,
}

// The flattened variant validates all remaining keys, including unexpected sales fields.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Listing {
    Ranked {
        rank: u8,
        count: u32,
        period: String,
        sales_url: String,
    },
    Special {
        #[serde(deserialize_with = "require_true")]
        special: (),
    },
}

fn require_true<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    if bool::deserialize(d)? {
        Ok(())
    } else {
        Err(serde::de::Error::custom("expected special: true"))
    }
}

pub fn roster() -> Vec<Car> {
    serde_json::from_str(include_str!("../data/cars/park-drive.json"))
        .expect("validated car catalogue")
}
impl Car {
    pub fn vehicle(&self) -> Vehicle {
        let m = |mm| f64::from(mm) / 1000.;
        Vehicle {
            length: m(self.length_mm),
            width: m(self.width_mm),
            height: m(self.height_mm),
            base: m(self.wheelbase_mm),
            // Unmeasured cars use a gameplay lock of 34 degrees and symmetric
            // overhangs. These are never exported as measured dimensions.
            radius: self.radius_mm.map(m).unwrap_or_else(|| {
                let b = m(self.wheelbase_mm);
                b.hypot(b / 34_f64.to_radians().tan() + m(self.width_mm) / 2. - 0.08)
            }),
            front: self
                .front_mm
                .map(m)
                .unwrap_or((m(self.length_mm) - m(self.wheelbase_mm)) / 2.),
        }
    }
}

pub struct Rule {
    pub bay_article: &'static str,
    pub bay_url: &'static str,
    pub aisle_article: &'static str,
    pub aisle_url: &'static str,
    pub aisle: f64,
}
const RULE: Rule = Rule {
    bay_article: "주차장법 시행규칙 제3조 제1항 제2호",
    bay_url: "https://www.law.go.kr/LSW/lsLinkCommonInfo.do?chrClsCd=010202&lsJoLnkSeq=1025436739",
    aisle_article: "주차장법 시행규칙 제6조 제1항 제3호 나목",
    aisle_url: "https://www.law.go.kr/LSW/lsLinkCommonInfo.do?chrClsCd=010202&lsJoLnkSeq=1034130491",
    aisle: 6.,
};
pub const WINDING: usize = 14;
pub const START: f64 = -264.;
pub fn road(y: f64) -> f64 {
    let phase = ((y + 244.) / 218.).clamp(0., 1.) * std::f64::consts::TAU;
    14. * phase.sin().powi(3)
}
pub struct Stage {
    pub rule: Option<Rule>,
    pub winding: bool,
    junction: bool,
    pub name: &'static str,
    kind: Kind,
    width: f64,
    depth: f64,
    height: f64,
    extra: &'static [(f64, f64, f64, f64)],
}
const fn stage(
    name: &'static str,
    kind: Kind,
    width: f64,
    depth: f64,
    height: f64,
    extra: &'static [(f64, f64, f64, f64)],
) -> Stage {
    Stage {
        junction: false,
        rule: None,
        winding: false,
        name,
        kind,
        width,
        depth,
        height,
        extra,
    }
}
use Kind::*;
pub const STAGES: [Stage; 15] = [
    stage(
        "마트 지상 주차장",
        Pallet,
        3.0,
        6.,
        2.5,
        &[(-2., -0.3, 0.48, 0.48), (2., -0.3, 0.48, 0.48)],
    ),
    stage("아파트 지하 직각", Ramp, 2.95, 5.8, 2.3, &[]),
    stage("상가 앞 평행", Parallel, 2.8, 8., 2.6, &[]),
    Stage {
        junction: true,
        ..stage("골목 T자 교차로", Alley, 5., 6., 3., &[])
    },
    stage(
        "기계식 주차 타워",
        Pallet,
        2.34,
        5.3,
        1.8,
        &[(-1.4, -1., 0.4, 0.4), (1.4, -1., 0.4, 0.4)],
    ),
    stage(
        "오피스 기둥 옆",
        Ramp,
        2.75,
        5.5,
        2.1,
        &[(2., 0.4, 0.5, 0.5)],
    ),
    stage(
        "아파트 지하 평행",
        Parallel,
        2.6,
        7.35,
        2.1,
        &[(0., -4.1, 0.6, 0.6)],
    ),
    stage(
        "좁은 지하 램프",
        Ramp,
        2.65,
        5.45,
        2.1,
        &[(-6.9, -1.9, 4.3, 0.3), (-6.9, -5.95, 4.3, 0.3)],
    ),
    stage(
        "주택가 막다른 길",
        Alley,
        4.45,
        5.8,
        2.4,
        &[(-5., -4.15, 0.5, 0.5)],
    ),
    stage(
        "호텔 기계식 리프트",
        Pallet,
        2.18,
        5.1,
        1.65,
        &[(-1.25, -1.3, 0.3, 2.6), (1.25, -1.3, 0.3, 2.6)],
    ),
    stage(
        "시장 골목 평행",
        Parallel,
        2.48,
        6.65,
        2.3,
        &[(3., -4.1, 0.5, 0.5), (-3., -4.1, 0.5, 0.5)],
    ),
    stage(
        "구축 아파트 끝자리",
        Ramp,
        2.45,
        5.25,
        2.,
        &[(2.05, 0.35, 0.5, 0.5), (3.5, 1., 2., 0.25)],
    ),
    Stage {
        rule: Some(RULE),
        ..stage("법규 · 일반형 직각", Ramp, 2.5, 5., 2.3, &[])
    },
    Stage {
        rule: Some(RULE),
        ..stage("법규 · 확장형 직각", Ramp, 2.6, 5.2, 2.3, &[])
    },
    Stage {
        winding: true,
        ..stage("아반떼 N · S 와인딩", Pallet, 5., 12., 4., &[])
    },
];
impl Stage {
    pub fn place(&self) -> Place {
        let mut p = Place::preset(self.kind);
        p.resize(self.width, self.depth);
        p.height = self.height;
        if self.winding {
            // Pairs of overlapping concrete barriers define the two S bends.
            for i in -274..=12 {
                let y = f64::from(i);
                for side in [-1., 1.] {
                    p.blocks
                        .push(Block::new(false, road(y) + side * 6., y, 0.5, 1.1));
                }
            }
            p.blocks.push(Block::new(false, 0., -274., 12., 0.4));
            return p;
        }
        if let Some(rule) = &self.rule {
            p.blocks[2].y = -rule.aisle - p.blocks[2].d / 2.;
            p.blocks.remove(5);
        }
        if self.junction {
            // Open a right branch in the alley.
            let right = &mut p.blocks[2];
            right.d = p.depth;
            right.y = p.depth / 2.;
            p.blocks[3].w = 16.;
            p.blocks[3].x = -2.;
            p.blocks.push(Block::new(false, 4.25, 0.15, 3.5, 0.3));
        }
        for &(x, y, w, d) in self.extra {
            p.blocks.push(Block::new(w == d, x, y, w, d));
        }
        // Close the playable perimeter so reversing always brings the car back into view.
        let (left, right, bottom, top) = match p.kind {
            Pallet => (-5., 5., -6.5, p.depth + 0.3),
            Ramp => (
                -9.25,
                4.9,
                self.rule.as_ref().map_or(-6.6, |r| -r.aisle - 0.1),
                p.depth + 0.3,
            ),
            Parallel => (-9., 11.8, -4.85, p.width + 0.3),
            Alley => (-9.5, 6., -p.width - 0.3, p.depth),
        };
        if p.kind == Alley {
            let width = -left - p.width / 2.;
            p.blocks[1] = Block::new(false, left + width / 2., 0.15, width, 0.3);
            p.blocks.remove(3);
        }
        if p.kind == Parallel {
            p.blocks[1].d = 2.04;
            p.blocks[2].d = 2.04;
        }
        if p.kind == Ramp || (p.kind == Pallet && p.width >= 3.) {
            for side in [-1., 1.] {
                let x = if p.kind == Ramp { p.width + 0.20 } else { 3.18 };
                p.blocks
                    .push(Block::new(false, side * x, p.depth - 2.55, 2.02, 4.55));
            }
        }
        for x in [left, right] {
            p.blocks
                .push(Block::new(false, x, (top + bottom) / 2., 0.2, top - bottom));
        }
        for y in [bottom, top] {
            p.blocks
                .push(Block::new(false, (left + right) / 2., y, right - left, 0.2));
        }
        p
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub millis: u32,
    pub changes: u32,
    pub contacts: u32,
    pub angle_tenths: u16,
    pub offset_mm: u16,
}
impl Record {
    pub fn stars(self) -> u8 {
        let within = |time, changes, hits, angle, offset| {
            self.millis <= time
                && self.changes <= changes
                && self.contacts <= hits
                && self.angle_tenths <= angle
                && self.offset_mm <= offset
        };
        if within(30000, 2, 0, 30, 150) {
            3
        } else if within(60000, 5, 1, 60, 300) {
            2
        } else {
            1
        }
    }
    pub fn better_than(self, other: Self) -> bool {
        let key = |r: Self| {
            (
                3 - r.stars(),
                r.contacts,
                r.changes,
                r.millis,
                r.offset_mm,
                r.angle_tenths,
            )
        };
        key(self) < key(other)
    }
    pub fn hash(self, id: &str, index: usize, attempts: u32) -> String {
        format!(
            "#game/{id}/{}/{attempts}/{}/{}/{}/{}/{}",
            index + 1,
            self.millis,
            self.changes,
            self.contacts,
            self.angle_tenths,
            self.offset_mm
        )
    }
}
pub fn decode(hash: &str, cars: &[Car]) -> Option<(usize, usize, u32, Record)> {
    if hash.len() > 128 {
        return None;
    }
    let mut parts = hash.strip_prefix("#game/")?.split('/');
    let id = parts.next()?;
    let car = cars.iter().position(|c| c.id == id)?;
    let stage = parts.next()?.parse::<usize>().ok()?.checked_sub(1)?;
    let tries = parts.next()?.parse().ok()?;
    let r = Record {
        millis: parts.next()?.parse().ok()?,
        changes: parts.next()?.parse().ok()?,
        contacts: parts.next()?.parse().ok()?,
        angle_tenths: parts.next()?.parse().ok()?,
        offset_mm: parts.next()?.parse().ok()?,
    };
    (parts.next().is_none()
        && stage < STAGES.len()
        && tries > 0
        && r.millis > 0
        && r.angle_tenths <= 100
        && r.offset_mm <= 3000)
        .then_some((car, stage, tries, r))
}

pub const SPEED: f64 = 1.8;
pub struct Run {
    pub motion: Motion,
    pub winding: bool,
    pub place: Place,
    pub v: Vehicle,
    pub frame: Frame,
    pub stats: Record,
    pub result: Option<Record>,
    elapsed: f64,
    direction: i8,
    touching: bool,
}
impl Run {
    pub fn new(i: usize, v: Vehicle) -> Self {
        let place = STAGES[i].place();
        let winding = STAGES[i].winding;
        let mut pose = place.start();
        if winding {
            pose.y = START;
        }
        let frame = Frame {
            pose,
            gap: place.check(v, pose),
            steering: 0.,
            reverse: false,
        };
        Self {
            v,
            winding,
            motion: Motion::default(),
            place,
            frame,
            stats: Record::default(),
            result: None,
            elapsed: 0.,
            direction: 0,
            touching: false,
        }
    }
    pub fn fits(&self) -> bool {
        self.place.width - self.v.width - 2. * MIRROR > 1e-9
            && self.v.length < self.place.depth
            && self.v.height < self.place.height
    }
    pub fn started(&self) -> bool {
        self.direction != 0
    }
    /// Fixed-step game entry point. Parking has a walking-speed governor.
    pub fn step(&mut self, spec: Performance, input: Controls) {
        if self.result.is_some() || !self.fits() {
            return;
        }
        let limit = if self.winding && !input.reverse {
            36.
        } else {
            SPEED
        };
        let next = self
            .motion
            .advance(self.frame.pose, self.v, spec, input, limit);
        self.frame.steering = self.motion.steer;
        self.frame.reverse = input.reverse;
        let dir = if self.motion.speed.abs() < 1e-6 {
            0
        } else if self.motion.speed < 0. {
            -1
        } else {
            1
        };
        if self.clock(DT, dir) && !self.accept(next) {
            self.motion.halt();
        }
    }
    /// Distance-controlled replay of planner arcs for geometric feasibility tests.
    pub fn tick(&mut self, dt: f64, dir: i8, lock: f64) {
        if self.result.is_some() || !self.fits() {
            return;
        }
        self.frame.steering = self.v.max_steer() * lock.clamp(-1., 1.);
        if !self.clock(dt, dir) {
            return;
        }
        self.frame.reverse = dir < 0;
        let distance = dt * SPEED * f64::from(dir);
        let steps = ((distance.abs() / 0.035).ceil() as usize).max(1);
        for _ in 0..steps {
            let next = self
                .frame
                .pose
                .drive(self.v, self.frame.steering, distance / steps as f64);
            if !self.accept(next) {
                break;
            }
        }
    }
    fn clock(&mut self, dt: f64, dir: i8) -> bool {
        if !self.started() && dir == 0 {
            return false;
        }
        self.elapsed += dt;
        self.stats.millis = (self.elapsed * 1000.).round() as u32;
        if dir == 0 {
            if self.parked() {
                self.result = Some(self.stats);
            }
            return false;
        }
        if self.started() && self.direction != dir {
            self.stats.changes += 1;
        }
        self.direction = dir;
        true
    }
    fn accept(&mut self, next: Pose) -> bool {
        self.frame.gap = self.place.check(self.v, next);
        if !self.frame.gap.clear() {
            if !self.touching {
                self.stats.contacts += 1;
            }
            self.touching = true;
            return false;
        }
        // Smaller time steps can creep closer after the first blocked sample.
        // Rearm only after the car has actually backed away from the obstacle.
        if self.frame.gap.value > 0.035 || self.frame.gap.cause == Cause::Height {
            self.touching = false;
        }
        self.frame.pose = next;
        let target = self.place.target(self.v);
        let p = self.frame.pose;
        let [x, y] = p.point(self.v.center(), 0.);
        let [tx, ty] = target.point(self.v.center(), 0.);
        self.stats.offset_mm = ((x - tx).hypot(y - ty) * 1000.).round() as u16;
        self.stats.angle_tenths =
            ((p.yaw - target.yaw).sin().abs().asin().to_degrees() * 10.).round() as u16;
        true
    }
    pub fn parked(&self) -> bool {
        if !self.started() || !self.frame.gap.clear() || self.stats.angle_tenths > 100 {
            return false;
        }
        let p = &self.place;
        let t = p.target(self.v);
        let [cx, cy] = t.point(self.v.center(), 0.);
        let (s, c) = t.yaw.sin_cos();
        self.frame.pose.traces(self.v).iter().all(|[x, y]| {
            ((x - cx) * c + (y - cy) * s).abs() < p.depth / 2.
                && ((y - cy) * c - (x - cx) * s).abs() < p.width / 2.
        })
    }
}
