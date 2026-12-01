use macroquad::audio::{load_sound_from_bytes, play_sound, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::f32::consts::{PI, TAU};

const BEST_FILE: &str = "neon-survivor-best.txt";

const UPGRADES: [(&str, &str); 7] = [
    ("Скорострельность", "стреляешь на 25% чаще"),
    ("Урон", "+1 к урону"),
    ("Мультивыстрел", "+1 пуля за залп"),
    ("Пробивание", "пули проходят сквозь +1 врага"),
    ("Двигатель", "+20% к скорости"),
    ("Ремонт", "+1 макс. HP и полное лечение"),
    ("Магнит", "звёзды летят издалека"),
];

const SHIP_NAMES: [&str; 4] = ["Синий", "Зелёный", "Оранжевый", "Красный"];
const SHIP_COLORS: [Color; 4] = [
    Color::new(0.35, 0.75, 1.0, 1.0),
    Color::new(0.45, 1.0, 0.45, 1.0),
    Color::new(1.0, 0.65, 0.25, 1.0),
    Color::new(1.0, 0.35, 0.35, 1.0),
];

// One wave lasts WAVE_TIME, then a short warning and the boss: one boss a minute.
const WAVE_TIME: f32 = 52.0;
const WARNING_TIME: f32 = 3.0;
const CLEAR_TIME: f32 = 4.0;

const BOSS_NAMES: [&str; 3] = ["СТРАЖ", "ТАРАН", "УЛЕЙ"];
const BOSS_HINTS: [&str; 3] = [
    "стреляет кольцами — ищи просвет",
    "разгоняется по линии — уходи вбок",
    "крутит спираль и выпускает рой",
];
const BOSS_COLORS: [Color; 3] = [
    Color::new(0.75, 0.45, 1.0, 1.0),
    Color::new(0.4, 1.0, 0.55, 1.0),
    Color::new(1.0, 0.6, 0.2, 1.0),
];

// The arena is this many screens wide; the camera zooms out to show all of it.
const ARENA_SCALE: f32 = 1.8;
// Hard cap on live enemies, for performance on phones.
const MAX_ENEMIES: usize = 420;

// Virtual height: the shorter screen side is always 720 units.
const VIRTUAL: f32 = 720.0;

struct Assets {
    ships: [Texture2D; 4],
    enemies: [Texture2D; 3],
    laser: Texture2D,
    star: Texture2D,
    bg: Texture2D,
    flame: Texture2D,
    font: Font,
    music: Option<Sound>,
    lobby_music: Option<Sound>,
    snd_shoot: Option<Sound>,
    snd_kill: Option<Sound>,
    snd_hurt: Option<Sound>,
    snd_pickup: Option<Sound>,
    snd_level: Option<Sound>,
    snd_boss: Option<Sound>,
}

fn tex(bytes: &[u8]) -> Texture2D {
    let t = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
    t.set_filter(FilterMode::Linear);
    t
}

async fn snd(bytes: &[u8]) -> Option<Sound> {
    load_sound_from_bytes(bytes).await.ok()
}

impl Assets {
    async fn load() -> Self {
        Assets {
            ships: [
                tex(include_bytes!("../assets/ship0.png")),
                tex(include_bytes!("../assets/ship1.png")),
                tex(include_bytes!("../assets/ship2.png")),
                tex(include_bytes!("../assets/ship3.png")),
            ],
            enemies: [
                tex(include_bytes!("../assets/enemy0.png")),
                tex(include_bytes!("../assets/enemy1.png")),
                tex(include_bytes!("../assets/enemy2.png")),
            ],
            laser: tex(include_bytes!("../assets/laser.png")),
            star: tex(include_bytes!("../assets/star.png")),
            bg: tex(include_bytes!("../assets/bg.png")),
            flame: tex(include_bytes!("../assets/flame.png")),
            font: load_ttf_font_from_bytes(include_bytes!("../assets/font.ttf")).unwrap(),
            music: snd(include_bytes!("../assets/music.ogg")).await,
            lobby_music: snd(include_bytes!("../assets/music2.ogg")).await,
            snd_shoot: snd(include_bytes!("../assets/shoot.ogg")).await,
            snd_kill: snd(include_bytes!("../assets/sfx6.ogg")).await,
            snd_hurt: snd(include_bytes!("../assets/zap.ogg")).await,
            snd_pickup: snd(include_bytes!("../assets/twobop.ogg")).await,
            snd_level: snd(include_bytes!("../assets/twotone.ogg")).await,
            snd_boss: snd(include_bytes!("../assets/sfx7.ogg")).await,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Sfx {
    Shoot,
    Kill,
    Hurt,
    Pickup,
    Level,
    Boss,
}

/// Maps virtual coordinates to the screen.
#[derive(Clone, Copy)]
struct View {
    k: f32,
    w: f32,
    h: f32,
}

impl View {
    fn current() -> Self {
        let (sw, sh) = (screen_width(), screen_height());
        let k = sw.min(sh) / VIRTUAL;
        View { k, w: sw / k, h: sh / k }
    }
    fn mouse(&self) -> Vec2 {
        let (x, y) = mouse_position();
        vec2(x, y) / self.k
    }
}

/// Draws in world units: screen = (world - off) * s.
struct Draw<'a> {
    v: View,
    a: &'a Assets,
    s: f32,
    off: Vec2,
}

impl<'a> Draw<'a> {
    /// Screen-space drawing in virtual units (HUD, menus).
    fn hud(v: View, a: &'a Assets) -> Self {
        Draw { v, a, s: v.k, off: Vec2::ZERO }
    }
    fn p(&self, pos: Vec2) -> Vec2 {
        (pos - self.off) * self.s
    }
    fn sprite(&self, t: &Texture2D, pos: Vec2, size: Vec2, rot: f32, color: Color) {
        let p = self.p(pos - size / 2.0);
        draw_texture_ex(
            t,
            p.x,
            p.y,
            color,
            DrawTextureParams {
                dest_size: Some(size * self.s),
                rotation: rot,
                ..Default::default()
            },
        );
    }
    fn circle(&self, pos: Vec2, r: f32, color: Color) {
        let p = self.p(pos);
        draw_circle(p.x, p.y, r * self.s, color);
    }
    fn ring(&self, pos: Vec2, r: f32, thick: f32, color: Color) {
        let p = self.p(pos);
        draw_circle_lines(p.x, p.y, r * self.s, thick * self.s, color);
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let p = self.p(vec2(x, y));
        draw_rectangle(p.x, p.y, w * self.s, h * self.s, color);
    }
    fn rect_lines(&self, x: f32, y: f32, w: f32, h: f32, thick: f32, color: Color) {
        let p = self.p(vec2(x, y));
        draw_rectangle_lines(p.x, p.y, w * self.s, h * self.s, thick * self.s, color);
    }
    fn line(&self, a: Vec2, b: Vec2, thick: f32, color: Color) {
        let (a, b) = (self.p(a), self.p(b));
        draw_line(a.x, a.y, b.x, b.y, thick * self.s, color);
    }
    fn text_width(&self, s: &str, size: f32) -> f32 {
        let fs = (size * self.s).round().max(1.0) as u16;
        measure_text(s, Some(&self.a.font), fs, 1.0).width / self.s
    }
    /// align: 0 = left, 1 = center, 2 = right. `y` is the baseline.
    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color, align: u8) {
        let w = self.text_width(s, size);
        let x = match align {
            1 => x - w / 2.0,
            2 => x - w,
            _ => x,
        };
        let fs = (size * self.s).round().max(1.0) as u16;
        let p = self.p(vec2(x, y));
        draw_text_ex(
            s,
            p.x,
            p.y,
            TextParams {
                font: Some(&self.a.font),
                font_size: fs,
                color,
                ..Default::default()
            },
        );
    }
    /// Text with a soft neon halo.
    fn glow_text(&self, s: &str, x: f32, y: f32, size: f32, color: Color, align: u8) {
        let halo = Color::new(color.r, color.g, color.b, 0.18 * color.a);
        let o = size * 0.06;
        for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o)] {
            self.text(s, x + dx, y + dy, size, halo, align);
        }
        self.text(s, x, y, size, color, align);
    }
    fn button(&self, r: Rect, label: &str, hot: bool, color: Color) {
        let fill = Color::new(color.r * 0.25, color.g * 0.25, color.b * 0.25, if hot { 0.95 } else { 0.8 });
        self.rect(r.x, r.y, r.w, r.h, fill);
        self.rect_lines(r.x, r.y, r.w, r.h, if hot { 4.0 } else { 2.5 }, color);
        self.glow_text(label, r.x + r.w / 2.0, r.y + r.h / 2.0 + r.h * 0.17, r.h * 0.45, WHITE, 1);
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn fmt_time(t: f32) -> String {
    let s = t.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

// ------------------------------------------------------------------ entities

struct Enemy {
    id: u32,
    kind: usize,
    pos: Vec2,
    vel: Vec2,
    hp: f32,
    r: f32,
    speed: f32,
    flash: f32,
}

struct Shot {
    pos: Vec2,
    vel: Vec2,
    dmg: f32,
    pierce: i32,
    hits: Vec<u32>,
    life: f32,
}

struct Star {
    pos: Vec2,
    value: u32,
    spin: f32,
    pulled: bool,
}

struct Hostile {
    pos: Vec2,
    vel: Vec2,
    r: f32,
    life: f32,
    color: Color,
}

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max: f32,
    size: f32,
    color: Color,
}

struct Banner {
    title: String,
    sub: String,
    color: Color,
    t: f32,
    dur: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Wave,
    Warning,
    Boss,
    Clear,
}

struct Boss {
    kind: usize,
    n: u32,
    pos: Vec2,
    vel: Vec2,
    hp: f32,
    max_hp: f32,
    r: f32,
    entering: bool,
    state: u8,
    timer: f32,
    aux: f32,
    count: u32,
    aim: Vec2,
    spin: f32,
    orbit: f32,
    flash: f32,
    rot: f32,
}

const BOSS_ID: u32 = u32::MAX;

impl Boss {
    fn new(n: u32, pos: Vec2) -> Self {
        let kind = (n % 3) as usize;
        let nf = n as f32;
        let max_hp = 70.0 + 70.0 * nf + 30.0 * nf * nf;
        Boss {
            kind,
            n,
            pos,
            vel: Vec2::ZERO,
            hp: max_hp,
            max_hp,
            r: 62.0,
            entering: true,
            state: 0,
            timer: 1.0,
            aux: 0.0,
            count: 0,
            aim: vec2(0.0, 1.0),
            spin: 0.0,
            orbit: -PI / 2.0,
            flash: 0.0,
            rot: 0.0,
        }
    }
    fn enraged(&self) -> bool {
        self.hp < self.max_hp * 0.5
    }
    /// Later loops of the same boss (4th boss onwards) fight harder.
    fn tier(&self) -> u32 {
        self.n / 3
    }
}

// ------------------------------------------------------------------ run

struct Run {
    ship: usize,
    pos: Vec2,
    aim: Vec2,
    hp: i32,
    max_hp: i32,
    invuln: f32,
    fire_cd: f32,
    fire_rate: f32,
    dmg: f32,
    multishot: i32,
    pierce: i32,
    speed: f32,
    magnet: f32,
    level: u32,
    xp: u32,
    xp_need: u32,
    pending_levels: u32,
    score: u64,
    time: f32,
    kills: u32,

    wave: u32,
    phase: Phase,
    phase_t: f32,
    spawn_acc: f32,
    swarms: u32,
    bosses: u32,

    enemies: Vec<Enemy>,
    shots: Vec<Shot>,
    stars: Vec<Star>,
    hostile: Vec<Hostile>,
    parts: Vec<Particle>,
    boss: Option<Boss>,
    banner: Option<Banner>,
    shake: f32,
    next_id: u32,
    events: Vec<Sfx>,

    arena: Vec2,
    base: Vec2,
    cam: Vec2,
    zoom: f32,
}

impl Run {
    fn new(ship: usize, v: View) -> Self {
        let base = vec2(v.w, v.h);
        let arena = base * ARENA_SCALE;
        let mut r = Run {
            ship,
            pos: arena / 2.0,
            aim: vec2(0.0, -1.0),
            hp: 5,
            max_hp: 5,
            invuln: 0.0,
            fire_cd: 0.5,
            fire_rate: 1.0,
            dmg: 1.0,
            multishot: 1,
            pierce: 0,
            speed: 260.0,
            magnet: 110.0,
            level: 1,
            xp: 0,
            xp_need: 5,
            pending_levels: 0,
            score: 0,
            time: 0.0,
            kills: 0,
            wave: 1,
            phase: Phase::Wave,
            phase_t: 0.0,
            spawn_acc: 0.0,
            swarms: 0,
            bosses: 0,
            enemies: vec![],
            shots: vec![],
            stars: vec![],
            hostile: vec![],
            parts: vec![],
            boss: None,
            banner: None,
            shake: 0.0,
            next_id: 1,
            events: vec![],
            arena,
            base,
            cam: arena / 2.0,
            zoom: 1.0,
        };
        r.start_wave();
        r
    }

    fn view_size(&self) -> Vec2 {
        self.base / self.zoom
    }

    fn view_tl(&self) -> Vec2 {
        self.cam - self.view_size() / 2.0
    }

    fn in_view(&self, p: Vec2, margin: f32) -> bool {
        let tl = self.view_tl() - Vec2::splat(margin);
        let br = self.view_tl() + self.view_size() + Vec2::splat(margin);
        p.x > tl.x && p.x < br.x && p.y > tl.y && p.y < br.y
    }

    /// The arena as a View, for bounds checks in world units.
    fn arena_view(&self) -> View {
        View { k: 1.0, w: self.arena.x, h: self.arena.y }
    }

    fn min_zoom(&self) -> f32 {
        (self.base.x / self.arena.x).max(self.base.y / self.arena.y).min(1.0)
    }

    /// Zoom out smoothly when the screen gets crowded, back in when it clears.
    fn update_camera(&mut self, dt: f32) {
        let crowd = self.enemies.len() as f32 + self.hostile.len() as f32 * 0.25;
        let t = ((crowd - 25.0) / 110.0).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let zmin = self.min_zoom();
        let mut target = 1.0 - (1.0 - zmin) * t;
        if self.boss.is_some() || self.phase == Phase::Warning {
            target = target.min(1.0 - (1.0 - zmin) * 0.6);
        }
        // Zooming out reacts faster than zooming back in.
        let rate = if target < self.zoom { 0.9 } else { 0.4 };
        self.zoom += (target - self.zoom) * (1.0 - (-dt * rate).exp());
        self.zoom = self.zoom.clamp(zmin, 1.0);
        let half = self.view_size() / 2.0;
        let want = self.pos;
        let follow = 1.0 - (-dt * 6.0).exp();
        self.cam += (want - self.cam) * follow;
        for i in 0..2 {
            let (lo, hi) = (half[i], self.arena[i] - half[i]);
            self.cam[i] = if lo > hi { self.arena[i] / 2.0 } else { self.cam[i].clamp(lo, hi) };
        }
    }

    fn banner(&mut self, title: &str, sub: &str, color: Color, dur: f32) {
        self.banner = Some(Banner { title: title.into(), sub: sub.into(), color, t: 0.0, dur });
    }

    fn start_wave(&mut self) {
        self.phase = Phase::Wave;
        self.phase_t = 0.0;
        self.swarms = 0;
        let sub = match self.wave {
            1 => "продержись до босса".to_string(),
            2 => "новые враги: быстрые перехватчики".to_string(),
            3 => "новые враги: бронированные танки".to_string(),
            _ => format!("враги крепче на {}%", (self.wave - 1) * 35),
        };
        let title = format!("ВОЛНА {}", self.wave);
        self.banner(&title, &sub, SHIP_COLORS[self.ship], 2.6);
        // Every wave opens with a ring closing in on the player.
        let count = 18 + self.wave as usize * 5;
        let vs = self.view_size();
        let radius = vs.x.max(vs.y) * 0.6;
        for i in 0..count {
            let a = i as f32 / count as f32 * TAU;
            let p = self.pos + vec2(a.cos(), a.sin()) * radius;
            let k = if i % 3 == 2 { self.random_kind() } else { 0 };
            self.spawn_enemy(k, p);
        }
    }

    fn hp_mult(&self) -> f32 {
        1.0 + 0.35 * (self.wave as f32 - 1.0)
    }

    fn spawn_enemy(&mut self, kind: usize, pos: Vec2) {
        if self.enemies.len() >= MAX_ENEMIES {
            return;
        }
        let (hp, r, speed) = match kind {
            0 => (2.0, 22.0, 85.0),
            1 => (1.0, 20.0, 150.0),
            _ => (7.0, 30.0, 52.0),
        };
        let hp = (hp * self.hp_mult()).round();
        let speed = speed * (1.0 + 0.04 * (self.wave as f32 - 1.0)).min(1.5);
        self.enemies.push(Enemy {
            id: self.next_id,
            kind,
            pos,
            vel: Vec2::ZERO,
            hp,
            r,
            speed: speed * gen_range(0.9, 1.1),
            flash: 0.0,
        });
        self.next_id += 1;
    }

    /// A point just outside the visible area.
    fn edge_point(&self) -> Vec2 {
        let m = 50.0;
        let tl = self.view_tl();
        let (w, h) = (self.view_size().x, self.view_size().y);
        tl + match gen_range(0, 4) {
            0 => vec2(gen_range(-m, w + m), -m),
            1 => vec2(gen_range(-m, w + m), h + m),
            2 => vec2(-m, gen_range(-m, h + m)),
            _ => vec2(w + m, gen_range(-m, h + m)),
        }
    }

    fn random_kind(&self) -> usize {
        let roll = gen_range(0.0, 1.0);
        if self.wave >= 2 && roll < 0.08 + 0.04 * self.wave.min(5) as f32 {
            2
        } else if roll < 0.3 + 0.05 * self.wave.min(4) as f32 {
            1
        } else {
            0
        }
    }

    fn update_director(&mut self, dt: f32) {
        self.phase_t += dt;
        match self.phase {
            Phase::Wave => {
                // Density grows inside a wave and from wave to wave.
                let base = 3.0 + 1.6 * (self.wave as f32 - 1.0);
                let ramp = 0.7 + 1.0 * (self.phase_t / WAVE_TIME);
                self.spawn_acc += base * ramp * dt;
                while self.spawn_acc >= 1.0 {
                    self.spawn_acc -= 1.0;
                    let k = self.random_kind();
                    let p = self.edge_point();
                    self.spawn_enemy(k, p);
                }
                // Swarms sweep in from one side at a third and two thirds of the wave.
                const SWARMS: [f32; 2] = [0.33, 0.66];
                if (self.swarms as usize) < SWARMS.len() && self.phase_t > WAVE_TIME * SWARMS[self.swarms as usize] {
                    self.swarms += 1;
                    let n = 16 + self.wave as usize * 6;
                    let side = gen_range(0, 4);
                    let kind = 1;
                    let tl = self.view_tl();
                    let (w, h) = (self.view_size().x, self.view_size().y);
                    for i in 0..n {
                        let t = (i as f32 + 0.5) / n as f32;
                        let row = (i % 3) as f32 * 45.0;
                        let p = tl + match side {
                            0 => vec2(w * t, -40.0 - row),
                            1 => vec2(w * t, h + 40.0 + row),
                            2 => vec2(-40.0 - row, h * t),
                            _ => vec2(w + 40.0 + row, h * t),
                        };
                        self.spawn_enemy(kind, p);
                    }
                    self.banner("РОЙ!", "", Color::new(1.0, 0.85, 0.3, 1.0), 1.4);
                }
                if self.phase_t >= WAVE_TIME {
                    self.phase = Phase::Warning;
                    self.phase_t = 0.0;
                    let kind = (self.bosses % 3) as usize;
                    self.banner("ВНИМАНИЕ: БОСС", BOSS_NAMES[kind], Color::new(1.0, 0.25, 0.35, 1.0), WARNING_TIME);
                    self.events.push(Sfx::Boss);
                }
            }
            Phase::Warning => {
                if self.phase_t >= WARNING_TIME {
                    self.phase = Phase::Boss;
                    self.phase_t = 0.0;
                    let pos = vec2(self.cam.x, self.view_tl().y - 120.0);
                    let b = Boss::new(self.bosses, pos);
                    let hint = BOSS_HINTS[b.kind];
                    let name = BOSS_NAMES[b.kind];
                    self.banner(name, hint, BOSS_COLORS[b.kind], 2.4);
                    self.boss = Some(b);
                    self.shake = 0.5;
                }
            }
            Phase::Boss => {
                // A light trickle keeps the stars flowing during the fight.
                let rate = 1.0 + 0.5 * self.wave as f32;
                self.spawn_acc += rate * dt;
                while self.spawn_acc >= 1.0 {
                    self.spawn_acc -= 1.0;
                    let k = self.random_kind();
                    let p = self.edge_point();
                    self.spawn_enemy(k, p);
                }
            }
            Phase::Clear => {
                if self.phase_t >= CLEAR_TIME {
                    self.wave += 1;
                    self.start_wave();
                }
            }
        }
    }

    fn burst(&mut self, pos: Vec2, color: Color, n: usize, speed: f32, size: f32) {
        for _ in 0..n {
            let a = gen_range(0.0, TAU);
            let s = gen_range(0.3, 1.0) * speed;
            let life = gen_range(0.35, 0.8);
            self.parts.push(Particle {
                pos,
                vel: vec2(a.cos(), a.sin()) * s,
                life,
                max: life,
                size: size * gen_range(0.6, 1.2),
                color,
            });
        }
    }

    fn hurt(&mut self) {
        if self.invuln > 0.0 {
            return;
        }
        self.hp -= 1;
        self.invuln = 1.2;
        self.shake = self.shake.max(0.35);
        self.events.push(Sfx::Hurt);
        let p = self.pos;
        self.burst(p, Color::new(1.0, 0.3, 0.3, 1.0), 18, 260.0, 5.0);
    }

    fn fire_ring(&mut self, pos: Vec2, count: u32, speed: f32, offset: f32, color: Color) {
        for i in 0..count {
            let a = offset + i as f32 / count as f32 * TAU;
            self.hostile.push(Hostile {
                pos,
                vel: vec2(a.cos(), a.sin()) * speed,
                r: 9.0,
                life: 9.0,
                color,
            });
        }
    }

    fn update_boss(&mut self, b: &mut Boss, dt: f32, v: View) {
        b.flash = (b.flash - dt).max(0.0);
        let color = BOSS_COLORS[b.kind];
        let tier = b.tier() as f32;

        if b.entering {
            let m = b.r + 10.0;
            let target = vec2(self.cam.x, self.view_tl().y + self.view_size().y * 0.25).clamp(vec2(m, m), vec2(v.w - m, v.h - m));
            let d = target - b.pos;
            if d.length() < 4.0 {
                b.entering = false;
                b.timer = 1.0;
            } else {
                b.pos += d.clamp_length_max(160.0 * dt);
            }
            return;
        }

        match b.kind {
            // Guardian: keeps its distance and fires rings with gaps.
            0 => {
                let away = (b.pos - self.pos).normalize_or(vec2(0.0, -1.0));
                let want = self.pos + away * 280.0;
                b.pos += (want - b.pos).clamp_length_max(80.0 * dt);
                b.rot += dt * 0.6;
                b.timer -= dt;
                if b.timer <= 0.0 {
                    let count = 14 + 2 * b.n.min(6) + 4 * b.tier();
                    let speed = 165.0 + 15.0 * tier;
                    self.fire_ring(b.pos, count, speed, b.spin, color);
                    b.spin += PI / count as f32;
                    b.timer = if b.enraged() { 1.5 } else { 2.2 };
                    if b.enraged() {
                        b.aux = 0.35;
                        b.count = count;
                    }
                    self.events.push(Sfx::Boss);
                }
                if b.aux > 0.0 {
                    b.aux -= dt;
                    if b.aux <= 0.0 {
                        let count = b.count;
                        self.fire_ring(b.pos, count, 120.0 + 15.0 * tier, b.spin, color);
                    }
                }
            }
            // Charger: telegraphs a line, dashes along it, shockwave on stop.
            1 => match b.state {
                0 => {
                    let d = self.pos - b.pos;
                    b.pos += d.clamp_length_max(90.0 * dt);
                    b.rot = d.y.atan2(d.x) - PI / 2.0;
                    b.timer -= dt;
                    if b.timer <= 0.0 {
                        b.state = 1;
                        b.timer = 0.85 - 0.1 * tier.min(3.0);
                        b.aim = (self.pos - b.pos).normalize_or(vec2(0.0, 1.0));
                        b.rot = b.aim.y.atan2(b.aim.x) - PI / 2.0;
                        self.events.push(Sfx::Boss);
                    }
                }
                1 => {
                    b.timer -= dt;
                    if b.timer <= 0.0 {
                        b.state = 2;
                        b.timer = 0.9;
                        b.vel = b.aim * (900.0 + 80.0 * tier);
                    }
                }
                2 => {
                    b.pos += b.vel * dt;
                    b.timer -= dt;
                    let m = b.r * 0.6;
                    let hit_wall = b.pos.x < m || b.pos.x > v.w - m || b.pos.y < m || b.pos.y > v.h - m;
                    if hit_wall || b.timer <= 0.0 {
                        b.pos = b.pos.clamp(vec2(m, m), vec2(v.w - m, v.h - m));
                        let n = 10 + b.n.min(6) + 3 * b.tier();
                        self.fire_ring(b.pos, n, 150.0 + 10.0 * tier, gen_range(0.0, TAU), color);
                        self.shake = self.shake.max(0.3);
                        let p = b.pos;
                        self.burst(p, color, 20, 300.0, 6.0);
                        b.count += 1;
                        if b.enraged() && b.count % 2 == 1 {
                            // Enraged: a second dash right away.
                            b.state = 1;
                            b.timer = 0.5;
                            b.aim = (self.pos - b.pos).normalize_or(vec2(0.0, 1.0));
                            b.rot = b.aim.y.atan2(b.aim.x) - PI / 2.0;
                        } else {
                            b.state = 3;
                            b.timer = 1.0;
                        }
                    }
                }
                _ => {
                    b.timer -= dt;
                    if b.timer <= 0.0 {
                        b.state = 0;
                        b.timer = 1.3;
                    }
                }
            },
            // Hive: circles the player, spins a bullet spiral, releases a swarm.
            _ => {
                b.orbit += dt * 0.35;
                let want = self.pos + vec2(b.orbit.cos(), b.orbit.sin()) * 300.0;
                let want = want.clamp(vec2(80.0, 80.0), vec2(v.w - 80.0, v.h - 80.0));
                b.pos += (want - b.pos).clamp_length_max(110.0 * dt);
                b.rot += dt * 1.2;
                b.timer -= dt;
                if b.state == 0 {
                    b.aux -= dt;
                    if b.aux <= 0.0 {
                        b.aux = if b.enraged() { 0.075 } else { 0.1 };
                        let arms = 2 + b.tier().min(2) + if b.enraged() { 1 } else { 0 };
                        for i in 0..arms {
                            let a = b.spin + i as f32 / arms as f32 * TAU;
                            self.hostile.push(Hostile {
                                pos: b.pos,
                                vel: vec2(a.cos(), a.sin()) * (150.0 + 10.0 * tier),
                                r: 8.0,
                                life: 9.0,
                                color,
                            });
                        }
                        b.spin += 0.27;
                    }
                    if b.timer <= 0.0 {
                        b.state = 1;
                        b.timer = 1.8;
                        let n = 4 + b.n.min(8);
                        for i in 0..n {
                            let a = i as f32 / n as f32 * TAU;
                            let p = b.pos + vec2(a.cos(), a.sin()) * (b.r + 20.0);
                            self.spawn_enemy(1, p);
                        }
                        self.events.push(Sfx::Boss);
                    }
                } else if b.timer <= 0.0 {
                    b.state = 0;
                    b.timer = 3.5;
                }
            }
        }
        // Keep hovering bosses clear of the HUD at the top.
        if !(b.kind == 1 && b.state == 2) {
            let m = b.r + 10.0;
            b.pos = b.pos.clamp(vec2(m, m), vec2(v.w - m, v.h - m));
        }
    }

    fn kill_boss(&mut self, b: &Boss, v: View) {
        self.bosses += 1;
        self.score += 500 * (b.n as u64 + 1);
        self.shake = 0.8;
        self.events.push(Sfx::Kill);
        self.events.push(Sfx::Level);
        let color = BOSS_COLORS[b.kind];
        self.burst(b.pos, color, 70, 520.0, 8.0);
        self.burst(b.pos, WHITE, 30, 300.0, 5.0);
        let stars = 12 + 3 * b.n;
        for i in 0..stars {
            let a = i as f32 / stars as f32 * TAU;
            let d = gen_range(20.0, 90.0);
            let p = (b.pos + vec2(a.cos(), a.sin()) * d).clamp(vec2(20.0, 20.0), vec2(v.w - 20.0, v.h - 20.0));
            self.stars.push(Star { pos: p, value: 2, spin: a, pulled: false });
        }
        self.hostile.clear();
        self.hp = (self.hp + 1).min(self.max_hp);
        self.phase = Phase::Clear;
        self.phase_t = 0.0;
        let title = format!("ВОЛНА {} ПРОЙДЕНА", self.wave);
        let sub = format!("{} повержен · +1 HP", BOSS_NAMES[b.kind]);
        self.banner(&title, &sub, color, CLEAR_TIME);
    }

    fn update(&mut self, dt: f32, v: View, target: Option<Vec2>, keys: Vec2) {
        self.time += dt;
        self.invuln = (self.invuln - dt).max(0.0);
        self.shake = (self.shake - dt).max(0.0);
        if let Some(b) = &mut self.banner {
            b.t += dt;
            if b.t > b.dur {
                self.banner = None;
            }
        }

        // Movement: keyboard, or fly towards the pointer (given in screen units).
        self.base = vec2(v.w, v.h);
        if keys != Vec2::ZERO {
            self.pos += keys.normalize() * self.speed * dt;
        } else if let Some(t) = target {
            let t = self.view_tl() + t / self.zoom;
            let d = t - self.pos;
            self.pos += d.clamp_length_max(self.speed * dt);
        }
        // From here on, bounds are the arena's.
        let v = self.arena_view();
        self.pos = self.pos.clamp(vec2(20.0, 20.0), vec2(v.w - 20.0, v.h - 20.0));
        self.update_camera(dt);

        self.update_director(dt);

        // Enemies chase and ram.
        let player = self.pos;
        let mut rammed = 0;
        for e in &mut self.enemies {
            let d = (player - e.pos).normalize_or_zero();
            e.vel = e.vel.lerp(d * e.speed, (dt * 4.0).min(1.0));
            e.pos += e.vel * dt;
            e.flash = (e.flash - dt).max(0.0);
            if e.pos.distance(player) < e.r + 16.0 {
                e.hp = -999.0;
                rammed += 1;
            }
        }
        for _ in 0..rammed {
            self.hurt();
        }

        if let Some(mut b) = self.boss.take() {
            self.update_boss(&mut b, dt, v);
            if !b.entering && b.pos.distance(self.pos) < b.r * 0.8 + 16.0 {
                self.hurt();
            }
            self.boss = Some(b);
        }

        // Auto-fire at the nearest target.
        self.fire_cd -= dt;
        let mut nearest: Option<(f32, Vec2)> = None;
        for e in &self.enemies {
            let d = e.pos.distance_squared(player);
            if self.in_view(e.pos, 10.0) && nearest.map_or(true, |n| d < n.0) {
                nearest = Some((d, e.pos));
            }
        }
        if let Some(b) = &self.boss {
            if self.in_view(b.pos, 0.0) {
                let d = b.pos.distance_squared(player) * 0.6;
                if nearest.map_or(true, |n| d < n.0) {
                    nearest = Some((d, b.pos));
                }
            }
        }
        if let Some((_, tp)) = nearest {
            self.aim = (tp - player).normalize_or(self.aim);
            if self.fire_cd <= 0.0 {
                self.fire_cd = 0.42 / self.fire_rate;
                let base = self.aim.y.atan2(self.aim.x);
                let n = self.multishot;
                for i in 0..n {
                    let off = (i as f32 - (n - 1) as f32 / 2.0) * 0.14;
                    let a = base + off;
                    self.shots.push(Shot {
                        pos: player + self.aim * 22.0,
                        vel: vec2(a.cos(), a.sin()) * 720.0,
                        dmg: self.dmg,
                        pierce: self.pierce,
                        hits: vec![],
                        life: 1.6,
                    });
                }
                self.events.push(Sfx::Shoot);
            }
        }

        // Shots.
        let mut boss_hit = 0.0;
        for s in &mut self.shots {
            s.pos += s.vel * dt;
            s.life -= dt;
            for e in &mut self.enemies {
                if s.pierce < 0 || e.hp <= 0.0 || s.hits.contains(&e.id) {
                    continue;
                }
                if s.pos.distance(e.pos) < e.r + 5.0 {
                    e.hp -= s.dmg;
                    e.flash = 0.1;
                    s.hits.push(e.id);
                    s.pierce -= 1;
                }
            }
            if let Some(b) = &mut self.boss {
                if s.pierce >= 0 && !s.hits.contains(&BOSS_ID) && s.pos.distance(b.pos) < b.r + 5.0 {
                    b.hp -= s.dmg;
                    b.flash = 0.08;
                    boss_hit += 1.0;
                    s.hits.push(BOSS_ID);
                    s.pierce -= 1;
                }
            }
        }
        if boss_hit > 0.0 {
            if let Some(b) = &self.boss {
                let p = b.pos;
                let c = BOSS_COLORS[b.kind];
                self.burst(p, c, 2, 160.0, 3.0);
            }
        }
        self.shots.retain(|s| s.life > 0.0 && s.pierce >= 0);

        // Dead enemies drop stars.
        let mut dead = vec![];
        self.enemies.retain(|e| {
            if e.hp <= 0.0 {
                dead.push((e.pos, e.kind, e.hp > -900.0));
                false
            } else {
                e.pos.distance(player) < 3000.0
            }
        });
        for (pos, kind, killed) in dead {
            let c = [Color::new(1.0, 0.55, 0.2, 1.0), Color::new(0.4, 1.0, 0.4, 1.0), Color::new(0.75, 0.6, 1.0, 1.0)][kind];
            self.burst(pos, c, 12, 220.0, 4.0);
            if killed {
                self.kills += 1;
                self.score += [10, 15, 30][kind];
                self.stars.push(Star { pos, value: if kind == 2 { 3 } else { 1 }, spin: gen_range(0.0, TAU), pulled: false });
                self.events.push(Sfx::Kill);
            }
        }

        if self.boss.as_ref().map_or(false, |b| b.hp <= 0.0) {
            let b = self.boss.take().unwrap();
            self.kill_boss(&b, v);
        }

        // Boss bullets.
        let mut hit = false;
        for h in &mut self.hostile {
            h.pos += h.vel * dt;
            h.life -= dt;
            if h.pos.distance(player) < h.r + 12.0 {
                h.life = 0.0;
                hit = true;
            }
        }
        if hit {
            self.hurt();
        }
        self.hostile.retain(|h| h.life > 0.0 && h.pos.x > -50.0 && h.pos.x < v.w + 50.0 && h.pos.y > -50.0 && h.pos.y < v.h + 50.0);

        // Stars.
        let mut gained = 0;
        for s in &mut self.stars {
            s.spin += dt * 2.0;
            let d = s.pos.distance(player);
            if d < self.magnet || s.pulled || self.phase == Phase::Clear {
                s.pulled = true;
                s.pos += (player - s.pos).normalize_or_zero() * 520.0 * dt;
            }
            if d < 24.0 {
                gained += s.value;
                s.value = 0;
            }
        }
        if gained > 0 {
            self.stars.retain(|s| s.value > 0);
            self.xp += gained;
            self.events.push(Sfx::Pickup);
            while self.xp >= self.xp_need {
                self.xp -= self.xp_need;
                self.level += 1;
                self.xp_need = 5 + self.level * 5;
                self.pending_levels += 1;
            }
        }

        for p in &mut self.parts {
            p.pos += p.vel * dt;
            p.vel *= 1.0 - (dt * 3.0).min(1.0);
            p.life -= dt;
        }
        self.parts.retain(|p| p.life > 0.0);
    }

    fn apply_upgrade(&mut self, u: usize) {
        match u {
            0 => self.fire_rate *= 1.25,
            1 => self.dmg += 1.0,
            2 => self.multishot += 1,
            3 => self.pierce += 1,
            4 => self.speed *= 1.2,
            5 => {
                self.max_hp += 1;
                self.hp = self.max_hp;
            }
            _ => self.magnet += 80.0,
        }
    }

    fn time_to_boss(&self) -> f32 {
        match self.phase {
            Phase::Wave => WAVE_TIME - self.phase_t + WARNING_TIME,
            Phase::Warning => WARNING_TIME - self.phase_t,
            _ => 0.0,
        }
    }
}

// ------------------------------------------------------------------ drawing the run

fn draw_background(d: &Draw, scroll: f32) {
    let size = 256.0;
    let vis = vec2(screen_width(), screen_height()) / d.s;
    let x0 = (d.off.x / size).floor() * size;
    let y0 = ((d.off.y - scroll) / size).floor() * size + scroll;
    let mut y = y0;
    while y < d.off.y + vis.y {
        let mut x = x0;
        while x < d.off.x + vis.x {
            d.sprite(&d.a.bg, vec2(x, y) + Vec2::splat(size / 2.0), Vec2::splat(size + 0.5), 0.0, WHITE);
            x += size;
        }
        y += size;
    }
}

fn draw_run(v: View, a: &Assets, r: &Run, t: f32) {
    let shake = if r.shake > 0.0 { vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)) * r.shake * 14.0 } else { Vec2::ZERO };
    let d = &Draw { v, a, s: v.k * r.zoom, off: r.view_tl() + shake };

    draw_background(d, t * 20.0);
    // Arena edge.
    let sc = SHIP_COLORS[r.ship];
    d.rect_lines(0.0, 0.0, r.arena.x, r.arena.y, 6.0, with_alpha(sc, 0.15));
    d.rect_lines(0.0, 0.0, r.arena.x, r.arena.y, 2.0, with_alpha(sc, 0.5));

    for s in &r.stars {
        let pulse = 1.0 + (s.spin * 2.0).sin() * 0.08;
        d.circle(s.pos, 16.0, Color::new(1.0, 0.85, 0.2, 0.15));
        d.sprite(&a.star, s.pos, vec2(22.0, 22.0) * pulse, s.spin * 0.3, WHITE);
    }

    for e in &r.enemies {
        let size = e.r * 2.3;
        let tex = &a.enemies[e.kind];
        let rot = if e.vel.length_squared() > 1.0 { e.vel.y.atan2(e.vel.x) - PI / 2.0 } else { 0.0 };
        let c = if e.flash > 0.0 { Color::new(1.0, 0.6, 0.6, 1.0) } else { WHITE };
        let h = size * tex.height() / tex.width();
        d.sprite(tex, e.pos, vec2(size, h), rot, c);
    }

    if let Some(b) = &r.boss {
        let c = BOSS_COLORS[b.kind];
        if b.kind == 1 && b.state == 1 {
            let blink = 0.35 + 0.35 * (t * 30.0).sin().abs();
            d.line(b.pos, b.pos + b.aim * 2000.0, b.r * 1.2, with_alpha(Color::new(1.0, 0.2, 0.3, 1.0), blink * 0.35));
            d.line(b.pos, b.pos + b.aim * 2000.0, 3.0, with_alpha(Color::new(1.0, 0.3, 0.4, 1.0), blink + 0.2));
        }
        let pulse = 1.0 + (t * 4.0).sin() * 0.05;
        d.circle(b.pos, b.r * 1.35 * pulse, with_alpha(c, 0.12));
        d.ring(b.pos, b.r * 1.15, 3.0, with_alpha(c, 0.6));
        if b.enraged() {
            d.ring(b.pos, b.r * 1.3 + (t * 6.0).sin() * 4.0, 2.0, Color::new(1.0, 0.2, 0.2, 0.7));
        }
        let tex = &a.enemies[[2, 1, 0][b.kind]];
        let size = b.r * 2.4;
        let h = size * tex.height() / tex.width();
        let tint = if b.flash > 0.0 { Color::new(1.0, 0.7, 0.7, 1.0) } else { Color::new(0.75 + c.r * 0.25, 0.75 + c.g * 0.25, 0.75 + c.b * 0.25, 1.0) };
        let rot = if b.kind == 1 { b.rot } else { b.rot.sin() * 0.25 };
        d.sprite(tex, b.pos, vec2(size, h), rot, tint);
    }

    for s in &r.shots {
        let rot = s.vel.y.atan2(s.vel.x) + PI / 2.0;
        d.sprite(&a.laser, s.pos, vec2(7.0, 30.0), rot, sc);
    }

    // Player ship with engine flame.
    let visible = r.invuln <= 0.0 || (t * 20.0).sin() > 0.0;
    if visible {
        let rot = r.aim.y.atan2(r.aim.x) + PI / 2.0;
        let back = -r.aim;
        let flicker = 1.0 + (t * 40.0).sin() * 0.15;
        d.sprite(&a.flame, r.pos + back * 30.0, vec2(12.0, 30.0 * flicker), rot, WHITE);
        d.circle(r.pos, 30.0, with_alpha(sc, 0.12));
        d.sprite(&a.ships[r.ship], r.pos, vec2(50.0, 38.0), rot, WHITE);
    }

    for h in &r.hostile {
        d.circle(h.pos, h.r * 1.9, with_alpha(h.color, 0.22));
        d.circle(h.pos, h.r, Color::new(1.0, 0.25, 0.45, 1.0));
        d.circle(h.pos, h.r * 0.5, WHITE);
    }

    for p in &r.parts {
        let f = p.life / p.max;
        d.circle(p.pos, p.size * f, with_alpha(p.color, f));
    }
}

fn draw_hud(d: &Draw, r: &Run, best: u64, t: f32) {
    let v = d.v;
    let sc = SHIP_COLORS[r.ship];
    // XP bar along the top edge.
    d.rect(0.0, 0.0, v.w, 8.0, Color::new(0.0, 0.0, 0.0, 0.5));
    d.rect(0.0, 0.0, v.w * r.xp as f32 / r.xp_need as f32, 8.0, Color::new(1.0, 0.85, 0.2, 1.0));

    for i in 0..r.max_hp {
        let p = vec2(28.0 + i as f32 * 30.0, 34.0);
        if i < r.hp {
            d.circle(p, 11.0, Color::new(1.0, 0.25, 0.35, 0.3));
            d.circle(p, 8.0, Color::new(1.0, 0.3, 0.4, 1.0));
        } else {
            d.ring(p, 8.0, 2.0, Color::new(1.0, 0.3, 0.4, 0.5));
        }
    }
    let line = format!("Очки: {}   Ур. {}   {}", r.score, r.level, fmt_time(r.time));
    d.text(&line, 18.0, 74.0, 22.0, WHITE, 0);
    if best > 0 {
        d.text(&format!("Рекорд: {}", best), 18.0, 100.0, 17.0, Color::new(1.0, 1.0, 1.0, 0.6), 0);
    }

    // Wave and boss timer on the right.
    d.glow_text(&format!("ВОЛНА {}", r.wave), v.w - 18.0, 40.0, 26.0, sc, 2);
    match r.phase {
        Phase::Wave | Phase::Warning => {
            let left = r.time_to_boss();
            let urgent = left < 10.0;
            let c = if urgent && (t * 6.0).sin() > 0.0 { Color::new(1.0, 0.3, 0.35, 1.0) } else { Color::new(1.0, 1.0, 1.0, 0.8) };
            d.text(&format!("Босс через {}", fmt_time(left.ceil())), v.w - 18.0, 68.0, 19.0, c, 2);
            // Wave progress.
            let w = 170.0;
            let p = if r.phase == Phase::Wave { r.phase_t / WAVE_TIME } else { 1.0 };
            d.rect(v.w - 18.0 - w, 78.0, w, 5.0, Color::new(1.0, 1.0, 1.0, 0.15));
            d.rect(v.w - 18.0 - w, 78.0, w * p, 5.0, Color::new(1.0, 0.35, 0.4, 0.9));
        }
        _ => {}
    }

    if let Some(b) = &r.boss {
        let c = BOSS_COLORS[b.kind];
        let w = (v.w * 0.5).min(560.0);
        let x = v.w / 2.0 - w / 2.0;
        let y = 30.0;
        d.glow_text(BOSS_NAMES[b.kind], v.w / 2.0, y, 22.0, c, 1);
        d.rect(x, y + 8.0, w, 14.0, Color::new(0.0, 0.0, 0.0, 0.6));
        d.rect(x, y + 8.0, w * (b.hp / b.max_hp).max(0.0), 14.0, c);
        d.rect_lines(x, y + 8.0, w, 14.0, 2.0, with_alpha(c, 0.8));
        d.rect(x + w * 0.5 - 1.0, y + 8.0, 2.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.5));
    }

    if let Some(b) = &r.banner {
        let fade_in = (b.t / 0.25).min(1.0);
        let fade_out = ((b.dur - b.t) / 0.5).clamp(0.0, 1.0);
        let al = fade_in * fade_out;
        let scale = 1.0 + (1.0 - fade_in) * 0.3;
        let y = v.h * 0.36;
        d.rect(0.0, y - 62.0 * scale, v.w, if b.sub.is_empty() { 82.0 } else { 118.0 } * scale, Color::new(0.0, 0.0, 0.0, 0.35 * al));
        d.glow_text(&b.title, v.w / 2.0, y, 54.0 * scale, with_alpha(b.color, al), 1);
        if !b.sub.is_empty() {
            d.text(&b.sub, v.w / 2.0, y + 40.0, 22.0, Color::new(1.0, 1.0, 1.0, 0.85 * al), 1);
        }
    }
}

// ------------------------------------------------------------------ app

#[derive(PartialEq)]
enum Screen {
    Lobby,
    Play,
    LevelUp,
    Over,
}

struct App {
    a: Assets,
    screen: Screen,
    ship: usize,
    sound: bool,
    best: u64,
    run: Option<Run>,
    choices: Vec<usize>,
    choose_delay: f32,
    t: f32,
    mouse_last: Vec2,
    use_mouse: bool,
    new_best: bool,
    playing: Option<bool>, // Some(true) = game music, Some(false) = lobby music
}

fn load_best() -> u64 {
    std::fs::read_to_string(BEST_FILE).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

fn save_best(b: u64) {
    let _ = std::fs::write(BEST_FILE, b.to_string());
}

fn pressed_at(v: View) -> Option<Vec2> {
    if is_mouse_button_pressed(MouseButton::Left) {
        return Some(v.mouse());
    }
    None
}

impl App {
    fn sfx(&self, e: Sfx) {
        if !self.sound {
            return;
        }
        let (s, vol) = match e {
            Sfx::Shoot => (&self.a.snd_shoot, 0.12),
            Sfx::Kill => (&self.a.snd_kill, 0.35),
            Sfx::Hurt => (&self.a.snd_hurt, 0.6),
            Sfx::Pickup => (&self.a.snd_pickup, 0.25),
            Sfx::Level => (&self.a.snd_level, 0.6),
            Sfx::Boss => (&self.a.snd_boss, 0.7),
        };
        if let Some(s) = s {
            play_sound(s, PlaySoundParams { looped: false, volume: vol });
        }
    }

    fn set_music(&mut self, game: bool) {
        let want = if self.sound { Some(game) } else { None };
        if want == self.playing {
            return;
        }
        for s in [&self.a.music, &self.a.lobby_music].into_iter().flatten() {
            stop_sound(s);
        }
        if let Some(g) = want {
            let s = if g { &self.a.music } else { &self.a.lobby_music };
            if let Some(s) = s {
                play_sound(s, PlaySoundParams { looped: true, volume: 0.45 });
            }
        }
        self.playing = want;
    }

    fn start(&mut self, v: View) {
        self.run = Some(Run::new(self.ship, v));
        self.screen = Screen::Play;
        self.new_best = false;
    }

    fn roll_choices(&mut self) {
        let mut pool: Vec<usize> = (0..UPGRADES.len()).collect();
        self.choices.clear();
        for _ in 0..3 {
            let i = gen_range(0, pool.len());
            self.choices.push(pool.remove(i));
        }
        self.choose_delay = 0.35;
    }

    fn lobby_layout(v: View) -> (Rect, Rect, Rect, Rect) {
        let cx = v.w / 2.0;
        let play = Rect::new(cx - 130.0, v.h * 0.72, 260.0, 64.0);
        let sound = Rect::new(cx - 100.0, v.h * 0.72 + 80.0, 200.0, 44.0);
        let left = Rect::new(cx - 210.0, v.h * 0.47 - 40.0, 70.0, 80.0);
        let right = Rect::new(cx + 140.0, v.h * 0.47 - 40.0, 70.0, 80.0);
        (play, sound, left, right)
    }

    fn update_lobby(&mut self, v: View) {
        self.set_music(false);
        let (play, sound, left, right) = Self::lobby_layout(v);
        if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
            self.ship = (self.ship + 3) % 4;
        }
        if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
            self.ship = (self.ship + 1) % 4;
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            self.start(v);
            return;
        }
        if let Some(p) = pressed_at(v) {
            if play.contains(p) {
                self.start(v);
            } else if sound.contains(p) {
                self.sound = !self.sound;
            } else if left.contains(p) {
                self.ship = (self.ship + 3) % 4;
            } else if right.contains(p) {
                self.ship = (self.ship + 1) % 4;
            }
        }
    }

    fn draw_lobby(&self, d: &Draw) {
        let v = d.v;
        draw_background(d, self.t * 20.0);
        let cx = v.w / 2.0;
        let sc = SHIP_COLORS[self.ship];
        let hue = Color::new(0.4 + 0.3 * (self.t * 1.3).sin().abs(), 0.9, 1.0, 1.0);
        d.glow_text("NEON SURVIVOR", cx, v.h * 0.2, 72.0, hue, 1);
        d.text("Веди корабль мышкой, пальцем или WASD — он стреляет сам", cx, v.h * 0.2 + 44.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.75), 1);
        d.text("Каждую минуту — босс. Переживи волну и победи его.", cx, v.h * 0.2 + 72.0, 18.0, Color::new(1.0, 0.6, 0.65, 0.85), 1);

        let (play, sound, left, right) = Self::lobby_layout(v);
        let shipy = v.h * 0.47;
        d.text("КОРАБЛЬ", cx, shipy - 70.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.6), 1);
        let bob = (self.t * 2.0).sin() * 6.0;
        d.circle(vec2(cx, shipy + bob), 60.0, with_alpha(sc, 0.15));
        d.sprite(&d.a.ships[self.ship], vec2(cx, shipy + bob), vec2(110.0, 83.0), 0.0, WHITE);
        d.glow_text(SHIP_NAMES[self.ship], cx, shipy + 86.0, 26.0, sc, 1);
        for (r, dir) in [(left, -1.0), (right, 1.0)] {
            let c = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
            let k = v.k;
            draw_triangle(
                vec2(c.x + dir * 18.0, c.y) * k,
                vec2(c.x - dir * 14.0, c.y - 22.0) * k,
                vec2(c.x - dir * 14.0, c.y + 22.0) * k,
                with_alpha(sc, 0.9),
            );
        }
        let m = v.mouse();
        d.button(play, "Играть", play.contains(m), sc);
        d.button(sound, if self.sound { "Звук: вкл" } else { "Звук: выкл" }, sound.contains(m), Color::new(0.7, 0.7, 0.8, 1.0));
        if self.best > 0 {
            d.text(&format!("Рекорд: {}", self.best), cx, v.h - 20.0, 20.0, Color::new(1.0, 0.85, 0.3, 0.9), 1);
        }
    }

    fn update_play(&mut self, v: View, dt: f32) {
        self.set_music(true);
        let mut keys = Vec2::ZERO;
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            keys.y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            keys.y += 1.0;
        }
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
            keys.x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
            keys.x += 1.0;
        }
        let touches = touches();
        let target = if let Some(t) = touches.first() {
            self.use_mouse = false;
            Some(t.position / v.k)
        } else {
            let m = v.mouse();
            if m.distance(self.mouse_last) > 0.5 && !is_mouse_button_down(MouseButton::Left) || is_mouse_button_down(MouseButton::Left) {
                self.use_mouse = true;
            }
            self.mouse_last = m;
            if self.use_mouse && cfg!(not(target_os = "android")) {
                Some(m)
            } else {
                None
            }
        };
        if keys != Vec2::ZERO {
            self.use_mouse = false;
        }

        let run = self.run.as_mut().unwrap();
        run.update(dt.min(1.0 / 30.0), v, target, keys);
        let events: Vec<Sfx> = run.events.drain(..).collect();
        let mut shots = 0;
        for e in events {
            if e == Sfx::Shoot {
                shots += 1;
                if shots > 1 {
                    continue;
                }
            }
            self.sfx(e);
        }
        let run = self.run.as_ref().unwrap();
        if run.hp <= 0 {
            if run.score > self.best {
                self.best = run.score;
                self.new_best = true;
                save_best(self.best);
            }
            self.screen = Screen::Over;
            self.choose_delay = 0.8;
        } else if run.pending_levels > 0 {
            self.screen = Screen::LevelUp;
            self.roll_choices();
            self.sfx(Sfx::Level);
        }
    }

    fn levelup_cards(v: View) -> Vec<Rect> {
        let w = ((v.w - 80.0) / 3.0).min(280.0);
        let h = 220.0;
        let total = w * 3.0 + 40.0;
        (0..3).map(|i| Rect::new(v.w / 2.0 - total / 2.0 + i as f32 * (w + 20.0), v.h / 2.0 - h / 2.0 + 30.0, w, h)).collect()
    }

    fn update_levelup(&mut self, v: View, dt: f32) {
        self.choose_delay -= dt;
        if self.choose_delay > 0.0 {
            return;
        }
        let cards = Self::levelup_cards(v);
        let mut pick = None;
        for (i, key) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3].iter().enumerate() {
            if is_key_pressed(*key) {
                pick = Some(i);
            }
        }
        if let Some(p) = pressed_at(v) {
            pick = cards.iter().position(|c| c.contains(p));
        }
        if let Some(i) = pick {
            let u = self.choices[i];
            let run = self.run.as_mut().unwrap();
            run.apply_upgrade(u);
            run.pending_levels -= 1;
            if run.pending_levels > 0 {
                self.roll_choices();
            } else {
                self.screen = Screen::Play;
            }
        }
    }

    fn draw_levelup(&self, d: &Draw) {
        let v = d.v;
        d.rect(0.0, 0.0, v.w, v.h, Color::new(0.02, 0.0, 0.08, 0.7));
        let sc = SHIP_COLORS[self.ship];
        d.glow_text("Новый уровень!", v.w / 2.0, v.h / 2.0 - 120.0, 48.0, Color::new(1.0, 0.85, 0.3, 1.0), 1);
        let m = v.mouse();
        for (i, (c, &u)) in Self::levelup_cards(v).iter().zip(&self.choices).enumerate() {
            let hot = c.contains(m);
            d.rect(c.x, c.y, c.w, c.h, Color::new(0.06, 0.04, 0.16, 0.95));
            d.rect_lines(c.x, c.y, c.w, c.h, if hot { 4.0 } else { 2.0 }, sc);
            let (name, desc) = UPGRADES[u];
            let fs = if d.text_width(name, 24.0) > c.w - 20.0 { 24.0 * (c.w - 20.0) / d.text_width(name, 24.0) } else { 24.0 };
            d.glow_text(name, c.x + c.w / 2.0, c.y + 70.0, fs, sc, 1);
            // Wrap the description into lines that fit the card.
            let mut lines: Vec<String> = vec![];
            let mut cur = String::new();
            for word in desc.split(' ') {
                let test = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
                if d.text_width(&test, 18.0) > c.w - 24.0 && !cur.is_empty() {
                    lines.push(cur);
                    cur = word.to_string();
                } else {
                    cur = test;
                }
            }
            lines.push(cur);
            for (j, l) in lines.iter().enumerate() {
                d.text(l, c.x + c.w / 2.0, c.y + 115.0 + j as f32 * 24.0, 18.0, Color::new(1.0, 1.0, 1.0, 0.85), 1);
            }
            d.text(&format!("[{}]", i + 1), c.x + c.w / 2.0, c.y + c.h - 18.0, 16.0, Color::new(1.0, 1.0, 1.0, 0.4), 1);
        }
    }

    fn over_buttons(v: View) -> (Rect, Rect) {
        let cx = v.w / 2.0;
        (Rect::new(cx - 130.0, v.h * 0.72, 260.0, 60.0), Rect::new(cx - 90.0, v.h * 0.72 + 74.0, 180.0, 42.0))
    }

    fn update_over(&mut self, v: View, dt: f32) {
        self.set_music(false);
        self.choose_delay -= dt;
        if self.choose_delay > 0.0 {
            return;
        }
        let (again, menu) = Self::over_buttons(v);
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            self.start(v);
            return;
        }
        if is_key_pressed(KeyCode::Escape) {
            self.screen = Screen::Lobby;
            return;
        }
        if let Some(p) = pressed_at(v) {
            if again.contains(p) {
                self.start(v);
            } else if menu.contains(p) {
                self.screen = Screen::Lobby;
            }
        }
    }

    fn draw_over(&self, d: &Draw) {
        let v = d.v;
        let r = self.run.as_ref().unwrap();
        d.rect(0.0, 0.0, v.w, v.h, Color::new(0.05, 0.0, 0.05, 0.75));
        let cx = v.w / 2.0;
        d.glow_text("GAME OVER", cx, v.h * 0.25, 72.0, Color::new(1.0, 0.3, 0.4, 1.0), 1);
        let lines = [
            format!("Очки: {}", r.score),
            format!("Время: {}   Уровень: {}", fmt_time(r.time), r.level),
            format!("Волна: {}   Боссов побеждено: {}", r.wave, r.bosses),
        ];
        for (i, l) in lines.iter().enumerate() {
            d.text(l, cx, v.h * 0.25 + 60.0 + i as f32 * 34.0, 24.0, WHITE, 1);
        }
        let rec = if self.new_best { format!("Новый рекорд: {}!", self.best) } else { format!("Рекорд: {}", self.best) };
        d.glow_text(&rec, cx, v.h * 0.25 + 175.0, 26.0, Color::new(1.0, 0.85, 0.3, 1.0), 1);
        let (again, menu) = Self::over_buttons(v);
        let m = v.mouse();
        d.button(again, "Ещё раз", again.contains(m), SHIP_COLORS[self.ship]);
        d.button(menu, "В ангар", menu.contains(m), Color::new(0.7, 0.7, 0.8, 1.0));
    }
}

fn conf() -> Conf {
    Conf {
        window_title: "Neon Survivor".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64);
    clear_background(BLACK);
    next_frame().await;
    let a = Assets::load().await;
    let mut app = App {
        a,
        screen: Screen::Lobby,
        ship: 0,
        sound: true,
        best: load_best(),
        run: None,
        choices: vec![],
        choose_delay: 0.0,
        t: 0.0,
        mouse_last: Vec2::ZERO,
        use_mouse: false,
        new_best: false,
        playing: None,
    };
    // Debug hook for screenshots: NEON_DEBUG_BOSS=<n> starts a run right before boss n.
    let debug_boss: Option<u32> = std::env::var("NEON_DEBUG_BOSS").ok().and_then(|s| s.parse().ok());
    // NEON_DEBUG_WAVE=<n> starts a run in the middle of wave n.
    let debug_wave: Option<u32> = std::env::var("NEON_DEBUG_WAVE").ok().and_then(|s| s.parse().ok());

    loop {
        let dt = get_frame_time();
        app.t += dt;
        let v = View::current();
        clear_background(Color::new(0.08, 0.06, 0.12, 1.0));

        match app.screen {
            Screen::Lobby => {
                if let Some(n) = debug_boss {
                    app.start(v);
                    let r = app.run.as_mut().unwrap();
                    r.bosses = n;
                    r.wave = n + 1;
                    r.phase_t = WAVE_TIME - 1.0;
                    r.invuln = 1e9;
                } else if let Some(n) = debug_wave {
                    app.start(v);
                    let r = app.run.as_mut().unwrap();
                    r.wave = n;
                    r.bosses = n - 1;
                    r.phase_t = WAVE_TIME * 0.3;
                    r.invuln = 1e9;
                } else {
                    app.update_lobby(v);
                }
            }
            Screen::Play => app.update_play(v, dt),
            Screen::LevelUp => app.update_levelup(v, dt),
            Screen::Over => app.update_over(v, dt),
        }

        let d = Draw::hud(v, &app.a);
        match app.screen {
            Screen::Lobby => app.draw_lobby(&d),
            _ => {
                let r = app.run.as_ref().unwrap();
                draw_run(v, &app.a, r, app.t);
                draw_hud(&d, r, app.best, app.t);
                if app.screen == Screen::LevelUp {
                    app.draw_levelup(&d);
                } else if app.screen == Screen::Over {
                    app.draw_over(&d);
                }
            }
        }
        next_frame().await;
    }
}
