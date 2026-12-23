use super::*;
use web_sys::{Gamepad, GamepadButton};

#[derive(Serialize, Deserialize, Default)]
struct Progress {
    best: Option<Record>,
    attempts: u32,
}

#[derive(Default)]
struct Pad {
    steer: f64,
    gas: f64,
    brake: f64,
    forward: bool,
    reverse: bool,
    camera: bool,
}
fn gamepad() -> Pad {
    let Ok(pads) = window().navigator().get_gamepads() else {
        return Pad::default();
    };
    for value in pads.iter() {
        let Ok(p) = value.dyn_into::<Gamepad>() else {
            continue;
        };
        let buttons = p.buttons();
        let val = |i| {
            buttons
                .get(i)
                .dyn_into::<GamepadButton>()
                .map_or(0., |b| b.value())
        };
        let axis = p.axes().get(0).as_f64().unwrap_or(0.);
        return Pad {
            steer: if axis.abs() > 0.09 { -axis } else { 0. },
            gas: val(7),
            brake: val(6),
            forward: val(0) > 0.5,
            reverse: val(1) > 0.5,
            camera: val(3) > 0.5,
        };
    }
    Pad::default()
}
struct WheelDrag {
    pointer: i32,
    center: [f64; 2],
    last_angle: Option<f64>,
    x: f64,
}
pub(super) struct App {
    pub canvas: HtmlCanvasElement,
    renderer: render::Renderer,
    pub cars: Vec<Car>,
    pub car: usize,
    pub stage: usize,
    pub paint: usize,
    pub angle: f64,
    pub playing: bool,
    pub view: usize,
    pub run: Run,
    pub reverse: bool,
    keys: [bool; 4],
    pedals: [Option<i32>; 2],
    wheel: Option<WheelDrag>,
    orbit: Option<(i32, f64, f64)>,
    held: f64,
    steer: f64,
    sense: f64,
    pad_camera: bool,
    last: f64,
    acc: f64,
    dirty: bool,
    progress: Progress,
}
fn pressed(id: &str, on: bool) {
    let _ = el(id).set_attribute("aria-pressed", if on { "true" } else { "false" });
}
fn score(r: Record) -> String {
    format!(
        "{}  {:.2} s",
        "★".repeat(r.stars() as usize),
        r.millis as f64 / 1000.
    )
}
fn key(id: &str, stage: usize) -> String {
    format!("park-drive.03.{id}.{stage}")
}
fn progress(id: &str, stage: usize) -> Progress {
    window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(&key(id, stage)).ok().flatten())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
impl App {
    fn garage(&mut self, reset: bool) {
        self.release();
        self.playing = false;
        doc().body().unwrap().set_class_name("");
        el("console").set_hidden(true);
        el("hint")
            .parent_element()
            .unwrap()
            .set_attribute("hidden", "")
            .unwrap();
        text("mode", "GARAGE");
        let c = &self.cars[self.car];
        let s = &STAGES[self.stage];
        self.run = Run::new(self.stage, c.vehicle());
        self.progress = progress(&c.id, self.stage);
        if reset {
            self.paint = 0;
            self.angle = -0.96;
        }
        select("car").set_selected_index(self.car as i32);
        select("stage").set_selected_index(self.stage as i32);
        text(
            "brand",
            &format!("{}  /  {}", c.brand, c.profile.body.to_uppercase()),
        );
        text("model", &c.name);
        text(
            "count",
            &format!("{:02} / {}", self.car + 1, self.cars.len()),
        );
        text("trim", &c.trim);
        let spec = c.performance;
        text(
            "drive",
            &format!(
                "{:?} · {}",
                spec.drive,
                if spec.differential == Some(dynamics::Diff::Electronic) {
                    "e-LSD"
                } else {
                    "오픈 설정"
                }
            ),
        );
        let container = el("specs");
        container.set_text_content(None);
        for (label, value) in [
            ("공차중량", format!("{} kg", spec.curb_kg)),
            ("출력", format!("{:.0} kW", spec.power_kw)),
            (
                "회전반경",
                c.radius_mm
                    .map_or("미확인".into(), |r| format!("{:.2} m", r as f64 / 1000.)),
            ),
        ] {
            let span = doc().create_element("span").unwrap();
            let top = doc().create_element("small").unwrap();
            top.set_text_content(Some(label));
            span.set_text_content(Some(&value));
            span.prepend_with_node_1(&top).unwrap();
            container.append_child(&span).unwrap();
        }
        text(
            "stageNo",
            &format!("{:02} / {}", self.stage + 1, STAGES.len()),
        );
        let p = &self.run.place;
        let message = if !self.run.fits() {
            "차량 크기가 주차 공간을 초과합니다. 다른 차량이나 코스를 선택하세요.".into()
        } else if s.winding {
            "아반떼 N 추천 · S자 코너를 통과한 뒤 마지막 민트색 구역 안에 정차하세요.".into()
        } else {
            format!(
                "{} × {} m · {}",
                p.width,
                p.depth,
                if s.rule.is_some() {
                    "차로 폭 6 m · 주차장법 시행규칙 제3·6조"
                } else if p.kind == Kind::Parallel {
                    "후진으로 진입해 평행 주차하세요."
                } else {
                    "민트색 구역 안에 차를 반듯하게 세우세요."
                }
            )
        };
        text("brief", &message);
        text(
            "best",
            &self.progress.best.map_or("기록 없음".into(), score),
        );
        let _ = el("start").toggle_attribute_with_force("disabled", !self.run.fits());
        let chips = el("swatches");
        chips.set_text_content(None);
        for (i, col) in c.colors.iter().enumerate() {
            let b = doc()
                .create_element("button")
                .unwrap()
                .unchecked_into::<HtmlElement>();
            b.set_id(&format!("color{i}"));
            b.set_title(&col.name);
            b.set_attribute("aria-label", &col.name).unwrap();
            b.style()
                .set_property("background-color", &format!("#{}", col.rgb))
                .unwrap();
            chips.append_child(&b).unwrap();
        }
        self.color(self.paint);
    }
    fn color(&mut self, index: usize) {
        self.paint = index;
        self.dirty = true;
        let colors = &self.cars[self.car].colors;
        for i in 0..colors.len() {
            pressed(&format!("color{i}"), i == index)
        }
        text("paint", &colors[index].name);
    }
    fn gear(&mut self, reverse: bool) {
        if self.run.motion.speed.abs() > 0.15 {
            return;
        }
        self.reverse = reverse;
        pressed("reverse", reverse);
        pressed("forward", !reverse);
        text("gear", if reverse { "R" } else { "D" });
        self.dirty = true;
    }
    fn camera(&mut self, view: usize) {
        self.view = view % 3;
        text("view", ["추적 시점", "탑 뷰", "운전석"][self.view]);
        self.dirty = true;
    }
    fn start(&mut self) {
        self.release();
        self.playing = true;
        doc().body().unwrap().set_class_name("play");
        el("console").set_hidden(false);
        el("hint")
            .parent_element()
            .unwrap()
            .remove_attribute("hidden")
            .unwrap();
        text(
            "mode",
            &format!("{:02}  /  {}", self.stage + 1, STAGES[self.stage].name),
        );
        self.run = Run::new(self.stage, self.cars[self.car].vehicle());
        self.gear(self.run.place.kind == Kind::Parallel);
        self.camera(if self.run.winding { 0 } else { 1 });
        self.acc = 0.;
        self.last = now();
    }
    fn release(&mut self) {
        self.keys = [false; 4];
        self.wheel = None;
        self.pedals = [None; 2];
        self.orbit = None;
        self.steer = 0.;
        self.held = 0.;
        self.dirty = true;
    }
    fn save(&self) {
        if let Ok(Some(storage)) = window().local_storage() {
            let _ = storage.set_item(
                &key(&self.cars[self.car].id, self.stage),
                &serde_json::to_string(&self.progress).unwrap(),
            );
        }
    }
    fn result(&self, r: Record, tries: u32) {
        text(
            "result-title",
            &format!(
                "{}  /  {}",
                self.cars[self.car].name, STAGES[self.stage].name
            ),
        );
        text("stars", &score(r));
        text(
            "summary",
            &format!(
                "{}회 도전 · 접촉 {}회 · 변속 {}회 · 중심 오차 {} mm · 각도 {:.1}°",
                tries,
                r.contacts,
                r.changes,
                r.offset_mm,
                r.angle_tenths as f64 / 10.
            ),
        );
        let loc = window().location();
        let base = loc.href().unwrap_or_default();
        let base = base.split('#').next().unwrap_or_default();
        input("link").set_value(&format!(
            "{base}{}",
            r.hash(&self.cars[self.car].id, self.stage, tries)
        ));
        let _ = modal("finish").show_modal();
    }
    fn drive(&mut self, dt: f64) {
        let pad = gamepad();
        if pad.forward || pad.reverse {
            self.gear(pad.reverse);
        }
        if pad.camera && !self.pad_camera {
            self.camera(self.view + 1);
        }
        self.pad_camera = pad.camera;
        self.acc += dt;
        let dir = (self.keys[0] as i32 - self.keys[1] as i32) as f64;
        let was_started = self.run.started();
        let old = self.steer;
        while self.acc >= DT {
            self.acc -= DT;
            if self.wheel.is_none() {
                if pad.steer != 0. {
                    self.steer = (pad.steer * self.sense).clamp(-1., 1.);
                } else if dir != 0. {
                    if self.held.signum() != dir {
                        self.held = 0.;
                    }
                    self.held += DT * dir;
                    self.steer = (self.steer
                        + dir * DT * (1.1 + 3.8 * self.held.abs().min(0.8)) * self.sense)
                        .clamp(-1., 1.);
                } else {
                    self.held = 0.;
                    self.steer -= self.steer.clamp(-2.9 * DT, 2.9 * DT);
                }
            }
            let control = Controls {
                steer: self.steer
                    / (1. + 0.012 * (self.run.motion.speed.abs() - 2.).max(0.).powi(2)),
                throttle: if self.keys[2] || self.pedals[0].is_some() {
                    1.
                } else {
                    pad.gas
                },
                brake: if self.keys[3] || self.pedals[1].is_some() {
                    1.
                } else {
                    pad.brake
                },
                reverse: self.reverse,
            };
            self.run.step(self.cars[self.car].performance, control);
        }
        if !was_started && self.run.started() {
            self.progress.attempts = self.progress.attempts.saturating_add(1);
            self.save();
        }
        self.dirty |= old != self.steer || self.run.started();
        if self.dirty {
            let r = &self.run;
            let _ = el("wheel")
                .style()
                .set_property("transform", &format!("rotate({}deg)", -self.steer * 125.));
            text("timer", &format!("{:.1} s", r.stats.millis as f64 / 1000.));
            text("hits", &format!("접촉 {}", r.stats.contacts));
            text("speed", &format!("{:.0}", r.motion.speed.abs() * 3.6));
            let hint = if !r.frame.gap.clear() {
                "접촉 · 반대 방향으로 이동하세요".into()
            } else if r.parked() {
                "제동하여 주차 완료".into()
            } else if r.winding && r.frame.pose.y < -30. {
                format!("S 코스   ·   남은 거리 {:.0} m", -r.frame.pose.y)
            } else if r.winding {
                "감속 후 민트색 구역에 정차".into()
            } else if !r.started() {
                "민트색 구역에 정차하세요".into()
            } else {
                format!(
                    "중심 {:.2} m  ·  각도 {:.1}°",
                    r.stats.offset_mm as f64 / 1000.,
                    r.stats.angle_tenths as f64 / 10.
                )
            };
            text("hint", &hint);
        }
        if let Some(r) = self.run.result {
            if self.progress.best.is_none_or(|b| r.better_than(b)) {
                self.progress.best = Some(r);
                self.save();
            }
            self.result(r, self.progress.attempts);
        }
    }
    fn tick(&mut self) {
        let t = now();
        let dt = ((t - self.last) / 1000.).clamp(0., 0.1);
        self.last = t;
        if self.playing && !modal("manual").open() && !modal("finish").open() && !doc().hidden() {
            self.drive(dt);
        }
        if self.dirty {
            self.renderer.draw(self);
            self.dirty = false;
        }
    }
}
type Shared = Rc<RefCell<App>>;
fn events(state: &Shared) {
    let a = state.clone();
    listen(&doc(), "click", move |e| {
        let mut app = a.borrow_mut();
        let id = e
            .target()
            .unwrap()
            .unchecked_into::<web_sys::Element>()
            .closest("button")
            .ok()
            .flatten()
            .map(|b| b.id())
            .unwrap_or_default();
        match id.as_str() {
            "prev" | "next" => {
                let n = app.cars.len();
                app.car = (app.car + if id == "prev" { n - 1 } else { 1 }) % n;
                app.garage(true);
            }
            "turn" => {
                app.angle += std::f64::consts::FRAC_PI_4;
                app.dirty = true;
            }
            "start" | "restart" | "again" => {
                modal("finish").close();
                app.start();
            }
            "back" | "garage" => {
                modal("finish").close();
                app.garage(false);
            }
            "view" => {
                let v = app.view;
                app.camera(v + 1);
            }
            "forward" | "reverse" => app.gear(id == "reverse"),
            "help" => {
                app.release();
                text(
                    "notes",
                    "미확인 차동장치는 오픈으로 설정합니다. 그랜저와 레이는 회전반경을 추정합니다. 레이의 앞뒤 돌출 길이는 동일하게 가정합니다.",
                );
                let _ = modal("manual").show_modal();
            }
            "close" => modal("manual").close(),
            _ => {
                if let Some(i) = id.strip_prefix("color").and_then(|s| s.parse().ok()) {
                    app.color(i)
                }
            }
        }
    });
    for id in ["car", "stage", "sense"] {
        let a = state.clone();
        listen(&el(id), "input", move |_| {
            let mut s = a.borrow_mut();
            if id == "sense" {
                s.sense = input(id).value_as_number() / 100.;
                text("level", &format!("{}%", input(id).value()));
                return;
            }
            s.car = select("car").selected_index() as usize;
            s.stage = select("stage").selected_index() as usize;
            s.garage(id == "car");
        });
    }
    for down in [false, true] {
        let a = state.clone();
        listen(
            &window(),
            if down { "keydown" } else { "keyup" },
            move |e| {
                let k = e.unchecked_into::<KeyboardEvent>();
                let mut s = a.borrow_mut();
                if !s.playing || modal("manual").open() || modal("finish").open() {
                    return;
                }
                match k.code().as_str() {
                    "ArrowLeft" => s.keys[0] = down,
                    "ArrowRight" => s.keys[1] = down,
                    "ArrowUp" => s.keys[2] = down,
                    "ArrowDown" | "Space" => s.keys[3] = down,
                    "KeyR" | "KeyD" if down => s.gear(k.code() == "KeyR"),
                    "KeyC" if down && !k.repeat() => {
                        let v = s.view;
                        s.camera(v + 1);
                    }
                    _ => return,
                }
                k.prevent_default();
            },
        );
    }
    for id in ["world", "wheel", "gas", "brake"] {
        for event in [
            "pointerdown",
            "pointermove",
            "lostpointercapture",
            "pointercancel",
            "pointerup",
        ] {
            let a = state.clone();
            listen(&el(id), event, move |e| {
                let p = e.unchecked_into::<PointerEvent>();
                let mut s = a.borrow_mut();
                let n = p.pointer_id();
                let x = p.client_x() as f64;
                let y = p.client_y() as f64;
                if event == "pointerdown" {
                    let _ = el(id).set_pointer_capture(n);
                    match id {
                        "world" if !s.playing => s.orbit = Some((n, x, s.angle)),
                        "wheel" => {
                            let rect = el("wheel").get_bounding_client_rect();
                            let cx = rect.x() + rect.width() / 2.;
                            let cy = rect.y() + rect.height() / 2.;
                            let angle =
                                ((x - cx).hypot(y - cy) > 22.).then_some((y - cy).atan2(x - cx));
                            s.wheel = Some(WheelDrag {
                                pointer: n,
                                center: [cx, cy],
                                last_angle: angle,
                                x,
                            });
                        }
                        "gas" => s.pedals[0] = Some(n),
                        "brake" => s.pedals[1] = Some(n),
                        _ => {}
                    }
                } else if event == "pointermove" {
                    if let Some(drag) = s.wheel.as_mut()
                        && drag.pointer == n
                    {
                        let delta = if let Some(last) = drag.last_angle {
                            let angle = (y - drag.center[1]).atan2(x - drag.center[0]);
                            drag.last_angle = Some(angle);
                            let d = last - angle;
                            d.sin().atan2(d.cos()) / 125_f64.to_radians()
                        } else {
                            let delta = (drag.x - x) / 75.;
                            drag.x = x;
                            delta
                        };
                        s.steer = (s.steer + delta * s.sense).clamp(-1., 1.);
                        s.dirty = true;
                    }
                    if let Some((pid, origin, start)) = s.orbit
                        && pid == n
                    {
                        s.angle = start + (origin - x) * 0.012;
                        s.dirty = true;
                    }
                } else {
                    if s.wheel.as_ref().is_some_and(|v| v.pointer == n) {
                        s.wheel = None;
                    }
                    if s.orbit.is_some_and(|v| v.0 == n) {
                        s.orbit = None;
                    }
                    for pedal in &mut s.pedals {
                        if *pedal == Some(n) {
                            *pedal = None;
                        }
                    }
                }
            });
        }
    }
    let a = state.clone();
    listen(&window(), "blur", move |_| a.borrow_mut().release());
    let a = state.clone();
    listen(&window(), "resize", move |_| a.borrow_mut().dirty = true);
    let a = state.clone();
    listen(&el("finish"), "cancel", move |e| {
        e.prevent_default();
        modal("finish").close();
        a.borrow_mut().garage(false);
    });
}
pub(super) fn launch() {
    let canvas = el("world").unchecked_into::<HtmlCanvasElement>();
    let renderer = render::Renderer::new(&canvas);
    let cars = roster();
    let names: Vec<_> = cars
        .iter()
        .map(|c| format!("{} {}", c.brand, c.name))
        .collect();
    options("car", &names.iter().map(String::as_str).collect::<Vec<_>>());
    let stages: Vec<_> = STAGES
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{:02}   {}", i + 1, s.name))
        .collect();
    options(
        "stage",
        &stages.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let link = decode(&window().location().hash().unwrap_or_default(), &cars);
    let (car, stage) = link.map_or((cars.len() - 1, 0), |(c, s, _, _)| (c, s));
    let run = Run::new(stage, cars[car].vehicle());
    let mut app = App {
        canvas,
        renderer,
        cars,
        car,
        stage,
        run,
        playing: false,
        paint: 0,
        angle: 0.,
        reverse: false,
        view: 1,
        keys: [false; 4],
        wheel: None,
        pedals: [None; 2],
        orbit: None,
        sense: 1.,
        held: 0.,
        steer: 0.,
        pad_camera: false,
        last: now(),
        acc: 0.,
        dirty: true,
        progress: Progress::default(),
    };
    app.garage(true);
    if let Some((_, _, tries, r)) = link {
        app.result(r, tries);
    }
    let state = Rc::new(RefCell::new(app));
    events(&state);
    type Callback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;
    let cb: Callback = Rc::default();
    let next = cb.clone();
    *cb.borrow_mut() = Some(Closure::new(move || {
        state.borrow_mut().tick();
        let _ = window()
            .request_animation_frame(next.borrow().as_ref().unwrap().as_ref().unchecked_ref());
    }));
    let _ =
        window().request_animation_frame(cb.borrow().as_ref().unwrap().as_ref().unchecked_ref());
}
