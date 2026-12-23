use super::*;
use glam::{Mat4, Vec3, Vec4};
use web_sys::{CanvasRenderingContext2d, WebGl2RenderingContext as Gl, WebGlProgram};

pub struct Renderer {
    gl: Option<(Gl, WebGlProgram)>,
    flat: Option<CanvasRenderingContext2d>,
}
const VERT: &str = r#"#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in vec4 color;
uniform mat4 matrix;
out vec4 tint;
out vec3 world;
void main(){world=position; tint=color; gl_Position=matrix*vec4(position,1.);}
"#;
const FRAG: &str = r#"#version 300 es
precision highp float;
in vec4 tint;
in vec3 world;
out vec4 pixel;
void main(){
 vec3 rgb=tint.rgb;
 if(world.z < -0.005 && world.z > -0.02){
    vec2 grid=abs(fract(world.xy - 0.5)-0.5)/max(fwidth(world.xy),vec2(.001));
    float line=1.-min(min(grid.x,grid.y),1.);
    float d=distance(world.xy,vec2(-1.,-1.));
    rgb=mix(vec3(.195,.235,.285),vec3(.077,.098,.136),smoothstep(1.,14.,d));
    rgb+=line*.072;
 }
 pixel=vec4(rgb,tint.a);
}
"#;
fn setup(canvas: &HtmlCanvasElement) -> Option<(Gl, WebGlProgram)> {
    let g: Gl = canvas.get_context("webgl2").ok()??.dyn_into().ok()?;
    let program = g.create_program()?;
    for (kind, src) in [(Gl::VERTEX_SHADER, VERT), (Gl::FRAGMENT_SHADER, FRAG)] {
        let sh = g.create_shader(kind)?;
        g.shader_source(&sh, src);
        g.compile_shader(&sh);
        if !g.get_shader_parameter(&sh, Gl::COMPILE_STATUS).as_bool()? {
            return None;
        }
        g.attach_shader(&program, &sh);
    }
    g.link_program(&program);
    if !g
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()?
    {
        return None;
    }
    g.use_program(Some(&program));
    let buf = g.create_buffer()?;
    g.bind_buffer(Gl::ARRAY_BUFFER, Some(&buf));
    for (i, size, offset) in [(0, 3, 0), (1, 4, 12)] {
        g.enable_vertex_attrib_array(i);
        g.vertex_attrib_pointer_with_i32(i, size, Gl::FLOAT, false, 28, offset);
    }
    g.enable(Gl::DEPTH_TEST);
    g.enable(Gl::BLEND);
    g.blend_func_separate(
        Gl::SRC_ALPHA,
        Gl::ONE_MINUS_SRC_ALPHA,
        Gl::ONE,
        Gl::ONE_MINUS_SRC_ALPHA,
    );
    Some((g, program))
}
impl Renderer {
    pub fn new(canvas: &HtmlCanvasElement) -> Self {
        let gl = setup(canvas);
        let flat = if gl.is_none() {
            canvas
                .get_context("2d")
                .ok()
                .flatten()
                .and_then(|c| c.dyn_into().ok())
        } else {
            None
        };
        Self { gl, flat }
    }
    pub fn draw(&self, app: &App) {
        let canvas = &app.canvas;
        let dpr = window().device_pixel_ratio().min(2.);
        let w = (f64::from(canvas.client_width()) * dpr).max(1.) as u32;
        let h = (f64::from(canvas.client_height()) * dpr).max(1.) as u32;
        if (w, h) != (canvas.width(), canvas.height()) {
            canvas.set_width(w);
            canvas.set_height(h);
        }
        let m = camera(app, w as f32 / h as f32);
        let mut mesh = Mesh(Vec::new());
        scene(&mut mesh, app, self.gl.is_none());
        if let Some((g, program)) = &self.gl {
            g.viewport(0, 0, w as i32, h as i32);
            g.clear_color(0., 0., 0., 0.);
            g.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
            g.uniform_matrix4fv_with_f32_array(
                g.get_uniform_location(program, "matrix").as_ref(),
                false,
                &m.to_cols_array(),
            );
            let arr = js_sys::Float32Array::from(mesh.0.as_slice());
            g.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &arr, Gl::DYNAMIC_DRAW);
            g.draw_arrays(Gl::TRIANGLES, 0, (mesh.0.len() / 7) as i32);
        } else if let Some(ctx) = &self.flat {
            paint(ctx, m, &mesh, w, h);
        }
    }
}
fn camera(a: &App, aspect: f32) -> Mat4 {
    let v = a.run.v;
    let ortho = |center: Vec3, eye: Vec3, up: Vec3, size: f32| {
        let h = size / 2.;
        let w = aspect * h;
        Mat4::orthographic_rh_gl(-w, w, -h, h, 0.05, 150.) * Mat4::look_at_rh(eye, center, up)
    };
    if !a.playing {
        let center = Vec3::new(0., 0., v.height as f32 * 0.52);
        let (s, c) = (a.angle as f32).sin_cos();
        return ortho(
            center,
            center + Vec3::new(c * 10., s * 10., 3.25),
            Vec3::Z,
            (6.55 / aspect).max(5.0),
        );
    }
    let pose = a.run.frame.pose;
    let (s, c) = (pose.yaw as f32).sin_cos();
    let dir = Vec3::new(c, s, 0.);
    let p = |x, y, z| {
        let [u, w] = pose.point(x, y);
        Vec3::new(u as f32, w as f32, z)
    };
    let center = p(v.center(), 0., 0.38);
    if a.view == 2 {
        let eye = p(v.base * 0.56, v.width * 0.22, (v.height * 0.78) as f32);
        return Mat4::perspective_rh_gl((1.3 / aspect).clamp(1.1, 1.75), aspect, 0.05, 210.)
            * Mat4::look_at_rh(eye, eye + dir - Vec3::Z * 0.19, Vec3::Z);
    }
    if a.view == 0 {
        let eye = center - dir * 5.8 + Vec3::Z * if a.run.winding { 3.5 } else { 5.4 };
        return Mat4::perspective_rh_gl((1.2 / aspect).clamp(1.04, 1.62), aspect, 0.1, 220.)
            * Mat4::look_at_rh(
                eye,
                center + dir * if a.run.winding { 5. } else { 2.1 },
                Vec3::Z,
            );
    }
    if a.run.winding {
        let target = center + dir * 6.;
        return ortho(target, target + Vec3::Z * 40., dir, (19. / aspect).max(32.));
    }
    let (x, y, w, h) = match a.run.place.kind {
        Kind::Pallet => (0., 0., 11., 16.8),
        Kind::Ramp => (-2.2, 0., 15., 17.),
        Kind::Alley => (-1.75, 0.6, 16.5, 15.),
        Kind::Parallel => (1.4, -1., 22., 12.),
    };
    let target = Vec3::new(
        x,
        y + if aspect < 0.9 && a.run.place.kind == Kind::Pallet {
            0.88
        } else {
            0.
        },
        0.,
    );
    let rotate = aspect < 0.9 && a.run.place.kind == Kind::Parallel;
    ortho(
        target,
        target + Vec3::Z * 35.,
        if rotate { Vec3::X } else { Vec3::Y },
        if rotate {
            (h / aspect).max(w * 1.3)
        } else {
            (w / aspect).max(h)
        },
    )
}
// A software depth buffer keeps thin lines and nearby walls in the correct
// order in Canvas2D, even where two projected triangles intersect.
fn paint(ctx: &CanvasRenderingContext2d, m: Mat4, mesh: &Mesh, w: u32, h: u32) {
    let count = (w * h) as usize;
    let mut pixels = [0u8; 4].repeat(count);
    let mut depth = vec![1.0f32; count];
    for data in mesh.0.as_chunks::<21>().0 {
        let mut points = [Vec3::ZERO; 3];
        let mut visible = true;
        for (out, p) in points.iter_mut().zip(data.as_chunks::<7>().0) {
            let q = m * Vec4::new(p[0], p[1], p[2], 1.);
            if q.w <= 0.01 {
                visible = false;
                break;
            }
            *out = Vec3::new(
                (1. + q.x / q.w) * w as f32 / 2.,
                (1. - q.y / q.w) * h as f32 / 2.,
                q.z / q.w,
            );
        }
        if !visible {
            continue;
        }
        let [a, b, c] = points;
        let low = a.min(b).min(c).max(Vec3::ZERO);
        let high = a
            .max(b)
            .max(c)
            .ceil()
            .min(Vec3::new(w as f32, h as f32, 1.));
        let (u, v) = (b - a, c - a);
        let area = u.x * v.y - u.y * v.x;
        if area.abs() < 0.00001 {
            continue;
        }
        let color = &data[3..6];
        let alpha = data[6];
        for y in low.y as u32..high.y as u32 {
            for x in low.x as u32..high.x as u32 {
                let dx = x as f32 + 0.5 - a.x;
                let dy = y as f32 + 0.5 - a.y;
                let s = (dx * v.y - dy * v.x) / area;
                let t = (dy * u.x - dx * u.y) / area;
                if s < 0. || t < 0. || s + t > 1. {
                    continue;
                }
                let z = a.z + u.z * s + v.z * t;
                let i = (y * w + x) as usize;
                if z >= depth[i] {
                    continue;
                }
                depth[i] = z;
                pixels[i * 4 + 3] = 255;
                for (dst, src) in pixels[4 * i..4 * i + 3].iter_mut().zip(color) {
                    *dst = (alpha * src * 255. + (1. - alpha) * f32::from(*dst)) as u8;
                }
            }
        }
    }
    if let Ok(img) =
        web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(&pixels), w, h)
    {
        let _ = ctx.put_image_data(&img, 0., 0.);
    }
}
type Point = [f64; 3];
struct Mesh(Vec<f32>);
fn pt(p: [f64; 2], z: f64) -> Point {
    [p[0], p[1], z]
}
const MINT: u32 = 0x4ceac3;
const RED: u32 = 0xff5267;
fn shade(col: u32, k: f64) -> u32 {
    let ch = |n: u32| (((col >> n & 255) as f64 * k).min(255.) as u32) << n;
    ch(0) + ch(8) + ch(16)
}
impl Mesh {
    fn quad(&mut self, p: [Point; 4], color: u32, opacity: f32) {
        let rgb = [
            (color >> 16) as f32 / 255.,
            ((color >> 8) & 255) as f32 / 255.,
            (color & 255) as f32 / 255.,
        ];
        for i in [0, 1, 2, 0, 2, 3] {
            let [x, y, z] = p[i];
            self.0.extend([
                x as f32, y as f32, z as f32, rgb[0], rgb[1], rgb[2], opacity,
            ]);
        }
    }
    fn line(&mut self, a: [f64; 2], b: [f64; 2], z: f64, width: f64, color: u32) {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let f = width / 2. / dx.hypot(dy).max(1e-8);
        let p = |[x, y]: [f64; 2], s: f64| [x - dy * f * s, y + dx * f * s, z];
        self.quad([p(a, 1.), p(a, -1.), p(b, -1.), p(b, 1.)], color, 1.);
    }
    fn rect(&mut self, b: Block, z: f64, col: u32, alpha: f32) {
        let (x, y, w, d) = (b.x, b.y, b.w / 2., b.d / 2.);
        self.quad(
            [
                [x - w, y - d, z],
                [x + w, y - d, z],
                [x + w, y + d, z],
                [x - w, y + d, z],
            ],
            col,
            alpha,
        );
    }
    fn solid(&mut self, b: Block, z: f64, h: f64, col: u32) {
        let ring = |t: f64| {
            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(x, y)| [b.x + x * b.w / 2., b.y + y * b.d / 2., t])
        };
        let low = ring(z);
        let high = ring(z + h);
        for (i, k) in [0.65, 0.46, 0.58, 0.78].iter().enumerate() {
            let j = (i + 1) % 4;
            self.quad([low[i], low[j], high[j], high[i]], shade(col, *k), 1.);
        }
        self.quad(high, col, 1.);
    }
}
fn scene(m: &mut Mesh, a: &App, flat: bool) {
    let r = &a.run;
    let (place, v, f, view) = (&r.place, r.v, r.frame, a.view);
    let car = &a.cars[a.car];
    let paint = u32::from_str_radix(&car.colors[a.paint].rgb, 16).unwrap();
    let block = |x, y, w, d| Block::new(false, x, y, w, d);
    if !a.playing {
        // Turntable with radial index marks and a recessed centre.
        for i in 0..144 {
            let point = |n: i32, r: f64, z: f64| {
                let t = n as f64 * std::f64::consts::TAU / 144.;
                [r * t.cos(), r * t.sin(), z]
            };
            for (ri, ro, z, col) in [
                (0., 2.84, 0., 0x39465b),
                (2.84, 2.86, 0., 0x8397ac),
                (2.86, 3.15, 0., 0x2a3446),
                (3.15, 3.17, 0., 0x718096),
            ] {
                m.quad(
                    [
                        point(i, ri, z),
                        point(i, ro, z),
                        point(i + 1, ro, z),
                        point(i + 1, ri, z),
                    ],
                    col,
                    1.,
                );
            }
            m.quad(
                [
                    point(i, 3.17, 0.),
                    point(i + 1, 3.17, 0.),
                    point(i + 1, 3.17, -0.15),
                    point(i, 3.17, -0.15),
                ],
                0x141b29,
                1.,
            );
            if i % 3 == 0 {
                let p = point(i, 2.92, 0.005);
                let q = point(i, 3.07, 0.005);
                m.line(
                    [p[0], p[1]],
                    [q[0], q[1]],
                    0.005,
                    0.024,
                    if i % 18 == 0 { 0xcaff68 } else { 0x78869b },
                );
            }
        }
        let mut frame = f;
        frame.pose = Pose {
            x: -v.center(),
            ..Default::default()
        };
        frame.steering = 0.12;
        vehicle(m, v, frame, &car.profile, paint, [0.; 4]);
        return;
    }
    if r.winding {
        scenery(m, f.pose);
        for i in -275_i32..=16 {
            let y = i as f64;
            if (y - f.pose.y).abs() > 110. {
                continue;
            }
            m.rect(block(road(y), y, 12., 1.01), -0.01, 0x283344, 1.);
            for side in [-1., 1.] {
                for (x, w, col) in [
                    (
                        5.4,
                        0.42,
                        if i.rem_euclid(6) < 3 {
                            0xef664c
                        } else {
                            0xeeeeee
                        },
                    ),
                    (4.98, 0.12, 0xffffff),
                ] {
                    m.line(
                        [road(y) + side * x, y],
                        [road(y + 1.) + side * x, y + 1.],
                        0.013,
                        w,
                        col,
                    );
                }
            }
            if i % 6 == 0 && i < -4 {
                m.line([road(y), y], [road(y + 3.), y + 3.], 0.01, 0.13, 0xffda78);
            }
        }
    } else if flat {
        for i in -20..=20 {
            let t = i as f64;
            m.line([-20., t], [20., t], 0., 0.015, 0x364352);
            m.line([t, -20.], [t, 20.], 0., 0.015, 0x364352);
        }
    } else {
        for i in -20..20 {
            m.rect(block(0., i as f64, 60., 1.), -0.01, 0x202734, 1.);
        }
    }
    let d = place.depth;
    let w = place.width;
    let parallel = place.kind == Kind::Parallel;
    let target = if parallel {
        block(0., w / 2., d, w)
    } else {
        block(0., d / 2., w, d)
    };
    m.rect(target, 0.002, MINT, 0.13);
    if place.kind == Kind::Ramp {
        for i in [-1.5, -0.5, 0.5, 1.5] {
            let x = w * i;
            m.line([x, 0.], [x, d - 0.2], 0.004, 0.085, 0xbac6cf);
            m.line([x - 0.16, 0.], [x + 0.16, 0.], 0.005, 0.085, 0xbac6cf);
        }
        m.line(
            [-w * 1.5, d - 0.2],
            [w * 1.5, d - 0.2],
            0.004,
            0.08,
            0xbac6cf,
        );
        for i in -11..=3 {
            let x = f64::from(i) * 0.85;
            m.line([x, -5.83], [x + 0.4, -5.83], 0.004, 0.06, 0xeabe65);
        }
        for i in 0..5 {
            let x = -8.9 + f64::from(i) * 0.5;
            m.line([x, -5.55], [x, -1.3], 0.004, 0.13, 0x4b5767);
        }
    }
    let (x, y) = (target.x, target.y);
    let (hw, hd) = (target.w / 2., target.d / 2.);
    let boundary = [
        [x - hw, y - hd],
        [x + hw, y - hd],
        [x + hw, y + hd],
        [x - hw, y + hd],
    ];
    for i in 0..4 {
        m.line(boundary[i], boundary[(i + 1) % 4], 0.009, 0.075, MINT);
    }
    let yp = if parallel { y } else { d - 1.04 };
    for (p, q) in [
        ([-0.27, -0.48], [-0.27, 0.48]),
        ([-0.27, 0.44], [0.18, 0.44]),
        ([0.18, 0.44], [0.33, 0.29]),
        ([0.33, 0.29], [0.33, 0.09]),
        ([0.33, 0.09], [0.18, -0.06]),
        ([0.18, -0.06], [-0.27, -0.06]),
    ] {
        m.line(
            [x + p[0], yp + p[1]],
            [x + q[0], yp + q[1]],
            0.012,
            0.14,
            MINT,
        );
    }
    if !r.winding {
        // Project both wheel paths at the current steering lock, stopping at first contact.
        if r.fits() {
            let mut pose = f.pose;
            let reverse = a.reverse;
            let step = if reverse { -0.12 } else { 0.12 };
            for i in 0..30 {
                let next = pose.drive(v, f.steering, step);
                let hit = !place.check(v, next).clear();
                let u = if reverse { -v.rear() } else { v.base + v.front };
                for side in [-0.5, 0.5] {
                    let y = side * v.width;
                    if i % 4 != 3 || hit {
                        m.line(
                            pose.point(u, y),
                            next.point(u, y),
                            0.025,
                            0.056,
                            if hit { RED } else { 0xffd575 },
                        );
                    }
                }
                if hit {
                    break;
                }
                pose = next;
            }
        }
        if place.kind == Kind::Pallet {
            for side in [-1., 1.] {
                for i in 0..6 {
                    let x = side * (w / 2. + 0.45 + i as f64 * 0.38);
                    m.line([x, 0.], [x + side * 0.85, 0.85], 0.012, 0.12, 0x68778a);
                }
                for i in 0..6 {
                    let y = -5.8 + i as f64;
                    m.line(
                        [side * 1.6, y],
                        [side * 1.6, y + 0.5],
                        0.013,
                        0.07,
                        0xdbbe76,
                    );
                }
            }
        }
    }
    for (i, &b) in place.blocks.iter().enumerate() {
        if r.winding && (b.y - f.pose.y).abs() > 95. {
            continue;
        }
        let danger = matches!(f.gap.cause,Cause::Obstacle(j,_) if j==i) && !f.gap.clear();
        if b.w.min(b.d) >= 1.75 && b.w.max(b.d) >= 4. {
            // A parked car is a fixed obstacle. Its rectangle includes both mirrors.
            let length = b.w.max(b.d);
            let parked = Vehicle {
                width: b.w.min(b.d) - 2. * MIRROR,
                length,
                ..Vehicle::preset(1)
            };
            let yaw = if b.w > b.d {
                0.
            } else if b.x < 0. {
                -RIGHT
            } else {
                RIGHT
            };
            let [x, y] = Pose {
                x: b.x,
                y: b.y,
                yaw,
            }
            .point(-parked.center(), 0.);
            let frame = Frame {
                pose: Pose { x, y, yaw },
                gap: Gap {
                    value: if danger { 0. } else { 1. },
                    cause: Cause::Route,
                },
                steering: 0.,
                reverse: false,
            };
            vehicle(
                m,
                parked,
                frame,
                &a.cars[4].profile,
                if b.x < 0. { 0x5982a8 } else { 0xb57754 },
                [0.; 4],
            );
            continue;
        }
        let col = if danger {
            RED
        } else if r.winding {
            if i % 12 < 6 { 0xe7ecf2 } else { 0x435168 }
        } else if b.pillar {
            0xc1cad4
        } else {
            0x8795a7
        };
        let height = if b.pillar {
            2.05
        } else if view == 2 {
            1.6
        } else {
            0.56
        };
        for j in 1..=4 {
            let e = 0.11 * f64::from(j);
            m.rect(
                block(b.x - e / 2., b.y + e / 2., b.w + e, b.d + e),
                0.03 - 0.001 * f64::from(j),
                0x080e18,
                0.17,
            );
        }
        m.solid(b, 0.035, height, col);
        if b.pillar {
            for j in 0..5 {
                m.solid(
                    block(b.x, b.y, b.w + 0.018, b.d + 0.018),
                    0.05 + 0.16 * f64::from(j),
                    0.16,
                    if j % 2 == 0 { 0x252c36 } else { 0xffc243 },
                );
            }
        } else {
            let (nx, ny) = if b.w > b.d { (0., 0.012) } else { (0.012, 0.) };
            m.solid(
                block(b.x, b.y, b.w + nx, b.d + ny),
                height * 0.62,
                0.045,
                0xb6c2ce,
            );
        }
    }
    if view != 2 {
        vehicle(m, v, f, &car.profile, paint, r.motion.roll);
    } else {
        let p = f.pose;
        // Visible edge of the hood and dash, in the driver's reference frame.
        let cockpit =
            |x: f64, y: f64, z: f64| pt(p.point(v.base * 0.56 + x, y), v.height * 0.78 + z);
        m.quad(
            [(-1., 0.48), (1., 0.48), (1., 0.95), (-1., 0.95)]
                .map(|(side, x)| cockpit(x, side * v.width * 0.49, -0.40)),
            if f.gap.clear() { paint } else { RED },
            1.,
        );
        for (z, col) in [(-0.285, 0x47576a), (-0.30, 0x1c2635), (-0.34, 0x101721)] {
            m.quad(
                [(-1., z), (1., z), (1., -1.), (-1., -1.)]
                    .map(|(side, h)| cockpit(0.44 + (z + 0.285) * 0.3, side * v.width, h)),
                col,
                1.,
            );
        }
        let hub = 0.22 * v.width;
        let (sin, cos) = (f.steering / v.max_steer() * 2.18).sin_cos();
        let spoke = |x, y: f64, z: f64| {
            let dz = z + 0.335;
            cockpit(x, hub + y * cos + dz * sin, -0.335 + dz * cos - y * sin)
        };
        for side in [-1., 1.] {
            m.quad(
                [
                    (0.025, -0.32),
                    (0.13, -0.274),
                    (0.13, -0.296),
                    (0.025, -0.36),
                ]
                .map(|(y, z)| spoke(0.352, y * side, z)),
                0x0b121e,
                1.,
            );
        }
        m.quad(
            [
                (-0.057, -0.31),
                (0.057, -0.31),
                (0.045, -0.40),
                (-0.045, -0.40),
            ]
            .map(|(y, z)| spoke(0.349, y, z)),
            0x202b3c,
            1.,
        );
        for i in 0..72 {
            let rim = |n: i32, r: f64| {
                let a = f64::from(n) * std::f64::consts::PI / 36.;
                spoke(0.35, a.cos() * r, -0.335 + a.sin() * r)
            };
            m.quad(
                [
                    rim(i, 0.124),
                    rim(i + 1, 0.124),
                    rim(i + 1, 0.146),
                    rim(i, 0.146),
                ],
                if (17..19).contains(&i) {
                    0xcbfa62
                } else {
                    0x080f18
                },
                1.,
            );
            m.quad(
                [
                    rim(i, 0.146),
                    rim(i + 1, 0.146),
                    rim(i + 1, 0.15),
                    rim(i, 0.15),
                ],
                0x536278,
                1.,
            );
        }
    }
}
// Fixed world geometry makes the speed and direction of each bend readable.
fn scenery(m: &mut Mesh, pose: Pose) {
    for i in -40_i32..=6 {
        let y = i as f64 * 8.;
        if (pose.y - y).abs() > 155. {
            continue;
        }
        m.rect(Block::new(false, 0., y, 300., 8.02), -0.04, 0x415e5d, 1.);
        for dir in [-1., 1.] {
            let x = road(y) + dir * 10.;
            let noise = (y * 5. + dir).sin();
            let height = 3.4 + noise;
            if i % 4 == 0 {
                let pole = road(y) + dir * 6.7;
                m.solid(Block::new(false, pole, y, 0.14, 0.14), 0., 4., 0x9eaab4);
                m.solid(
                    Block::new(false, pole - dir * 0.75, y, 1.65, 0.22),
                    4.,
                    0.14,
                    0xd5edff,
                );
            }
            for n in 0..3 {
                let cx = x + dir * (noise + f64::from(n) * 6.);
                let cy = y + f64::from(n) * 2.;
                m.solid(Block::new(false, cx, cy, 0.38, 0.38), 0., 1.6, 0x41382f);
                for t in 0..5 {
                    let p = |k: i32| {
                        let a = k as f64 * std::f64::consts::TAU / 5.;
                        [cx + 2.1 * a.cos(), cy + 2.1 * a.sin(), 1.]
                    };
                    let apex = [cx, cy, height + f64::from(n)];
                    m.quad(
                        [p(t), p(t + 1), apex, apex],
                        shade(0x367762, 0.68 + 0.16 * f64::from(t)),
                        1.,
                    );
                }
            }
        }
    }
    for i in 0..48 {
        let ridge = |j: i32, z: f64| {
            let a = f64::from(j) * std::f64::consts::TAU / 48.;
            [
                pose.x + 125. * a.cos(),
                pose.y + 125. * a.sin(),
                z * (14. + (a * 13.).cos() * 6. + (a * 5.).sin() * 4.),
            ]
        };
        m.quad(
            [
                ridge(i, 0.),
                ridge(i + 1, 0.),
                ridge(i + 1, 1.),
                ridge(i, 1.),
            ],
            0x57738b,
            1.,
        );
    }
}
fn vehicle(m: &mut Mesh, v: Vehicle, f: Frame, profile: &Profile, paint: u32, roll: [f64; 4]) {
    let p = f.pose;
    let (rear, front, half, h) = (-v.rear(), v.base + v.front, v.width / 2., v.height);
    let local = |x, y, z| pt(p.point(x, y), z);
    let pct = |x| rear + v.length * x / 100.;
    let r = profile.wheel_cm / 200.;
    let belt = h * profile.nose / 100.;
    let glass_top = profile.body == "fastback";
    let suv = matches!(profile.body.as_str(), "suv" | "minivan");
    let accent = if profile.wing { 0xff4541 } else { 0x343b46 };
    let body = if f.gap.clear() { paint } else { 0xff6764 };
    let ring = |a: f64, b: f64, w: f64, z: f64, cut: f64| {
        [
            (a + cut, -w),
            (b - cut, -w),
            (b, -w + cut),
            (b, w - cut),
            (b - cut, w),
            (a + cut, w),
            (a, w - cut),
            (a, -w + cut),
        ]
        .map(|(x, y)| local(x, y, z))
    };
    for i in 0..7 {
        let d = i as f64 * 0.055;
        let shadow = ring(
            rear - d + 0.14,
            front + d - 0.14,
            half + d - 0.06,
            0.019 + d * 0.015,
            0.38,
        );
        for j in 1..7 {
            m.quad(
                [shadow[0], shadow[j], shadow[j + 1], shadow[0]],
                0x020713,
                0.29,
            );
        }
    }
    let back = pct(profile.rear_deck);
    let nose = pct(100. - profile.hood);
    let low = ring(rear + 0.06, front - 0.04, half - 0.03, 0.14, 0.18);
    let skirt = ring(rear, front, half, 0.24, 0.16);
    let sill = ring(rear, front, half, 0.28, 0.16);
    let crease = ring(rear + 0.015, front - 0.015, half - 0.02, belt * 0.76, 0.16);
    let shoulder = ring(rear + 0.032, front - 0.05, half, belt * 0.90, 0.18);
    let deck = ring(rear + 0.08, front - 0.13, half - 0.055, belt, 0.21);
    let base = ring(back, nose, half - 0.07, belt + 0.027, 0.14);
    let roof = ring(
        pct(profile.roof_rear),
        pct(profile.roof_front),
        half - 0.21,
        h * 0.95,
        0.14,
    );
    let cap = ring(
        pct(profile.roof_rear) + if glass_top { 0.32 } else { 0.12 },
        pct(profile.roof_front) - if glass_top { 0.31 } else { 0.12 },
        half - 0.32,
        h,
        0.12,
    );
    let band = |m: &mut Mesh, a: [Point; 8], b: [Point; 8], col: u32, k: f64| {
        for (i, light) in [0.91, 1., 0.77, 0.67, 0.72, 0.81, 0.77, 0.83]
            .iter()
            .enumerate()
        {
            let j = (i + 1) % 8;
            m.quad([a[i], a[j], b[j], b[i]], shade(col, light * k), 1.);
        }
    };
    band(m, low, skirt, 0x192231, 1.);
    band(m, skirt, sill, accent, 1.);
    band(m, sill, crease, body, 0.82);
    band(m, crease, shoulder, body, 1.);
    band(m, shoulder, deck, body, 1.17);
    band(m, deck, base, body, 1.24);
    let lerp = |a: Point, b: Point, t: f64| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    for i in 0..8 {
        let j = (i + 1) % 8;
        let glass = |z: f64| [lerp(base[i], roof[i], z), lerp(base[j], roof[j], z)];
        for (lo, hi, col) in [
            (0., 0.07, 0x121b28),
            (0.07, 0.59, 0x192839),
            (0.59, 0.91, 0x2c4259),
            (0.91, 1., 0x111a29),
        ] {
            let [a, b] = glass(lo);
            let [c, d] = glass(hi);
            m.quad(
                [a, b, d, c],
                if i % 2 == 1 {
                    shade(body, 0.88)
                } else if i == 2 {
                    shade(col, 1.38)
                } else {
                    col
                },
                1.,
            );
        }
    }
    band(m, roof, cap, if glass_top { 0x263951 } else { body }, 1.1);
    for i in 1..7 {
        m.quad(
            [cap[0], cap[i], cap[i + 1], cap[i + 1]],
            if glass_top {
                0x3b5169
            } else {
                shade(body, 1.24)
            },
            1.,
        );
    }
    for sign in [-1., 1.] {
        let side = |x: f64, w: f64, z: f64| local(x, w * sign, z);
        let window = |x, t| {
            side(
                x,
                half - 0.066 - 0.14 * t,
                belt + 0.027 + (h * 0.95 - belt - 0.027) * t,
            )
        };
        if profile.rails {
            let a = pct(profile.roof_rear) + 0.17;
            let b = pct(profile.roof_front) - 0.22;
            for w in [half - 0.32, half - 0.36] {
                m.quad(
                    [
                        side(a, w, h - 0.02),
                        side(a + 0.14, w, h + 0.042),
                        side(b - 0.1, w, h + 0.042),
                        side(b, w, h - 0.02),
                    ],
                    0x1f2935,
                    1.,
                );
            }
            m.quad(
                [
                    side(a + 0.14, half - 0.32, h + 0.042),
                    side(a + 0.14, half - 0.36, h + 0.042),
                    side(b - 0.1, half - 0.36, h + 0.042),
                    side(b - 0.1, half - 0.32, h + 0.042),
                ],
                0x768397,
                1.,
            );
        }
        if profile.intake != "smooth" {
            m.quad(
                [
                    side(front - 0.18, half * 0.53, belt + 0.006),
                    side(front - 0.18, half * 0.58, belt + 0.006),
                    side(nose, half * 0.78, belt + 0.032),
                    side(nose, half * 0.76, belt + 0.032),
                ],
                shade(body, 0.97),
                1.,
            );
        }
        let mid = pct(46.);
        for (x, w) in [
            (mid, 0.115),
            (
                back + 0.15 + (nose - back) * 0.18,
                if suv { 0.085 } else { 0. },
            ),
        ] {
            if w > 0. {
                m.quad(
                    [
                        window(x, 0.),
                        window(x + w, 0.),
                        window(x + w - 0.08, 1.),
                        window(x - 0.08, 1.),
                    ],
                    0x101821,
                    1.,
                );
            }
        }
        let c = profile.pillar * 0.009;
        m.quad(
            [
                window(back + 0.12, 0.),
                window(back + 0.12 + c, 0.),
                window(pct(profile.roof_rear) + 0.15 + c * 0.55, 1.),
                window(pct(profile.roof_rear) + 0.12, 1.),
            ],
            shade(body, 0.86),
            1.,
        );
        for x in [mid - 0.8, mid + 0.18] {
            m.quad(
                [(x, 0.), (x + 0.17, 0.), (x + 0.17, 0.033), (x, 0.033)]
                    .map(|(x, z)| side(x, half + 0.002, belt * 0.82 + z)),
                0x354052,
                1.,
            );
        }
        for x in [mid, mid + 0.008] {
            m.quad(
                [
                    side(x, half + 0.002, 0.29),
                    side(x + 0.008, half + 0.002, 0.29),
                    side(x + 0.008, half + 0.002, belt),
                    side(x, half + 0.002, belt),
                ],
                shade(body, 0.58),
                1.,
            );
        }
        let mx = v.base - 0.36;
        for (z, w, col) in [(belt, 0.13, 0x101923), (belt + 0.055, 0.105, body)] {
            let a = |x, y, h| side(mx + x, half + y, z + h);
            m.quad(
                [
                    a(-0.075, -w, 0.),
                    a(0.075, -w, 0.),
                    a(0.075, w, 0.),
                    a(-0.075, w, 0.),
                ],
                col,
                1.,
            );
            m.quad(
                [
                    a(-0.075, w, 0.),
                    a(0.075, w, 0.),
                    a(0.055, w, 0.055),
                    a(-0.055, w, 0.055),
                ],
                col,
                1.,
            );
            m.quad(
                [
                    a(0.075, -w, 0.),
                    a(0.075, w, 0.),
                    a(0.055, w, 0.055),
                    a(0.055, -w, 0.055),
                ],
                shade(col, 0.75),
                1.,
            );
        }
        for (is_front, style, col) in [
            (true, profile.head.as_str(), 0xdafaff),
            (false, profile.tail.as_str(), 0xff3546),
        ] {
            let x = if is_front { front } else { rear };
            let out = if is_front { 1. } else { -1. };
            let lens = |y: f64, z: f64, d: f64| {
                side(x + out * (d - (y - (half - 0.17)).max(0.)), y, z * belt)
            };
            let mut strip = |a: f64, b: f64, z: f64, w: f64, slope: f64, d: f64, col| {
                m.quad(
                    [
                        lens(a, z, d),
                        lens(b, z + slope, d),
                        lens(b, z + w + slope, d),
                        lens(a, z + w, d),
                    ],
                    col,
                    1.,
                );
            };
            let edge = half - 0.17;
            strip(0.28, edge, 0.681, 0.193, 0.045, 0.003, 0x111e2a);
            let start = if matches!(style, "h" | "bar") {
                0.
            } else {
                0.32
            };
            strip(
                start,
                edge,
                0.79,
                if style == "round" { 0.084 } else { 0.044 },
                if style == "blade" { 0.082 } else { 0.027 },
                0.012,
                col,
            );
            match style {
                "fork" | "hook" | "stack" | "h" => strip(
                    half - 0.23,
                    half - 0.17,
                    if style == "hook" { 0.64 } else { 0.51 },
                    0.31,
                    0.,
                    0.016,
                    col,
                ),
                "twin" => strip(0.34, edge, 0.704, 0.044, 0.045, 0.013, col),
                "round" => strip(0.43, 0.56, 0.70, 0.10, 0., 0.014, col),
                _ => {}
            }
            if style == "fork" {
                strip(half - 0.34, half - 0.22, 0.58, 0.04, 0.15, 0.013, col);
            }
            m.quad(
                [(0., 0.8), (0.24, 0.87), (0.31, 0.89), (0.025, 0.86)]
                    .map(|(d, z)| side(x - out * (0.17 + d), half + 0.002, z * belt)),
                col,
                1.,
            );
        }
        for (axle, x) in [v.base, 0.].into_iter().enumerate() {
            let offset = sign * (half - 0.08);
            let steering = if axle == 0 {
                v.wheel_angle(f.steering, offset)
            } else {
                0.
            };
            let (s, c) = steering.sin_cos();
            let spin = roll[axle * 2 + usize::from(sign < 0.)] / r;
            let wheel = |i: i32, rad: f64, t: f64, phase: f64| {
                let theta = i as f64 * std::f64::consts::TAU / 24. - phase;
                let u = r * rad * theta.cos();
                local(
                    x + u * c - t * sign * s,
                    offset + u * s + t * sign * c,
                    r + r * rad * theta.sin(),
                )
            };
            for i in 0..24 {
                let j = i + 1;
                if i < 12 {
                    let arch = |n: i32, k: f64| {
                        side(
                            x + k * r * (n as f64 * std::f64::consts::PI / 12.).cos(),
                            half + 0.004,
                            r + k * r * (n as f64 * std::f64::consts::PI / 12.).sin(),
                        )
                    };
                    m.quad(
                        [arch(i, 0.01), arch(i, 1.10), arch(j, 1.10), arch(j, 0.01)],
                        0x0d131e,
                        1.,
                    );
                    m.quad(
                        [arch(i, 1.10), arch(i, 1.16), arch(j, 1.16), arch(j, 1.10)],
                        if suv { 0x1c2532 } else { shade(body, 1.1) },
                        1.,
                    );
                }
                m.quad(
                    [
                        wheel(i, 1., -0.1, 0.),
                        wheel(j, 1., -0.1, 0.),
                        wheel(j, 1., 0.11, 0.),
                        wheel(i, 1., 0.11, 0.),
                    ],
                    if i % 2 == 0 { 0x171c25 } else { 0x212632 },
                    1.,
                );
                for (inner, outer, t, col) in [
                    (0., 1., 0.111, 0x0b1019),
                    (0.7, 0.78, 0.114, 0x758598),
                    (
                        0.27,
                        0.7,
                        0.116,
                        if i % (24 / profile.spokes) == 0 {
                            0xd1dbe5
                        } else if i % (24 / profile.spokes) == 1 {
                            0x414a59
                        } else {
                            0x1b2230
                        },
                    ),
                    (0., 0.27, 0.118, 0x232b38),
                    (0.13, 0.18, 0.119, 0xb7c6d3),
                ] {
                    m.quad(
                        [
                            wheel(i, inner, t, spin),
                            wheel(i, outer, t, spin),
                            wheel(j, outer, t, spin),
                            wheel(j, inner, t, spin),
                        ],
                        col,
                        1.,
                    );
                }
            }
        }
        if profile.wing {
            m.quad(
                [
                    side(rear + 0.08, 0.52, belt),
                    side(rear + 0.21, 0.52, belt),
                    side(rear + 0.08, 0.52, belt + 0.22),
                    side(rear, 0.52, belt + 0.22),
                ],
                0x192432,
                1.,
            );
            m.quad(
                [
                    side(rear, 0.0, belt + 0.22),
                    side(rear + 0.17, 0., belt + 0.24),
                    side(rear + 0.17, 0.78, belt + 0.24),
                    side(rear, 0.78, belt + 0.22),
                ],
                0x131e2c,
                1.,
            );
        }
    }
    // Different intake proportions, depth and slat direction per fascia.
    let (bottom, top, low, high, slats) = match profile.intake.as_str() {
        "wide" => (0.66, 0.72, 0.36, 0.73, 5),
        "deep" => (0.49, 0.43, 0.32, 0.77, 8),
        "mesh" => (0.39, 0.72, 0.31, 0.65, 7),
        "oval" => (0.44, 0.51, 0.40, 0.75, 2),
        "smooth" => (0.51, 0.46, 0.32, 0.43, 0),
        "box" => (0.69, 0.69, 0.44, 0.76, 6),
        "slim" => (0.69, 0.69, 0.35, 0.56, 2),
        "slot" => (0.31, 0.33, 0.32, 0.47, 0),
        _ => (0.7, 0.48, 0.33, 0.67, 3),
    };
    let face = |y, z, d| local(front + d, y, z * belt);
    m.quad(
        [
            face(-bottom, low, 0.004),
            face(bottom, low, 0.004),
            face(top, high, 0.004),
            face(-top, high, 0.004),
        ],
        0x101a25,
        1.,
    );
    for i in 1..=slats {
        let t = f64::from(i) / f64::from(slats + 1);
        let w = bottom + (top - bottom) * t - 0.04;
        let z = low + (high - low) * t;
        let quad = if profile.intake == "deep" || profile.intake == "mesh" {
            let a = (2. * t - 1.) * bottom;
            let b = (2. * t - 1.) * top;
            [(a, low), (a + 0.018, low), (b + 0.018, high), (b, high)]
        } else {
            [(-w, z), (w, z), (w, z + 0.018), (-w, z + 0.018)]
        };
        m.quad(quad.map(|(y, z)| face(y, z, 0.01)), 0x475360, 1.);
    }
}
