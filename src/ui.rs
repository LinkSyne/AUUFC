use crate::{
    accounts::{self, Profile},
    codex::{self, Limit, Stats},
};
use chrono::{Datelike, Local, TimeZone};
use eframe::egui::*;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::Duration,
};

const TEXT: Color32 = Color32::from_rgb(247, 247, 249);
const DIM: Color32 = Color32::from_rgb(167, 166, 174);
const ACCENT: Color32 = Color32::from_rgb(104, 178, 255);
const LINE: Color32 = Color32::from_rgb(48, 48, 53);
const SURFACE: Color32 = Color32::from_rgb(34, 34, 37);

struct PanelTexture {
    radius: usize,
    handle: TextureHandle,
}

fn corner_image(radius: usize) -> ColorImage {
    let side = radius * 2 + 1;
    let mut image = ColorImage::new([side, side], Color32::TRANSPARENT);
    let bg = Color32::from_rgb(14, 14, 16);
    let edge = Color32::from_rgb(51, 51, 56);
    for y in 0..=radius {
        for x in 0..=radius {
            let dx = radius as f32 - x as f32 - 0.5;
            let dy = radius as f32 - y as f32 - 0.5;
            let depth = radius as f32 - dx.max(0.).hypot(dy.max(0.));
            let color = if depth >= 1.5 {
                bg
            } else {
                let coverage = (depth + 0.5).clamp(0., 1.);
                let fill = (depth - 0.5).clamp(0., 1.);
                let mix =
                    |a: u8, b: u8| (a as f32 * (coverage - fill) + b as f32 * fill).round() as u8;
                Color32::from_rgba_premultiplied(
                    mix(edge.r(), bg.r()),
                    mix(edge.g(), bg.g()),
                    mix(edge.b(), bg.b()),
                    (255. * coverage).round() as u8,
                )
            };
            for i in [x, side - 1 - x] {
                for j in [y, side - 1 - y] {
                    image[(i, j)] = color;
                }
            }
        }
    }
    image
}

fn paint_panel(ui: &Ui, cache: &mut Option<PanelTexture>) {
    let scale = ui.ctx().pixels_per_point();
    let r = ui.max_rect();
    let radius = (24. * scale)
        .round()
        .min((r.width().min(r.height()) * scale * 0.5).floor()) as usize;
    if radius == 0 {
        return;
    }
    if cache.as_ref().map(|p| p.radius) != Some(radius) {
        let handle = ui.ctx().load_texture(
            "AUUFC corners",
            corner_image(radius),
            TextureOptions::NEAREST,
        );
        *cache = Some(PanelTexture { radius, handle });
    }
    let Some(texture) = cache else { return };
    let offset = radius as f32 / scale;
    let u = radius as f32 / (radius * 2 + 1) as f32;
    let uv = [0., u, 1. - u, 1.];
    let xs = [r.left(), r.left() + offset, r.right() - offset, r.right()];
    let ys = [r.top(), r.top() + offset, r.bottom() - offset, r.bottom()];
    let mut mesh = Mesh::with_texture(texture.handle.id());
    for y in 0..3 {
        for x in 0..3 {
            let dest = Rect::from_min_max(pos2(xs[x], ys[y]), pos2(xs[x + 1], ys[y + 1]));
            let src = Rect::from_min_max(pos2(uv[x], uv[y]), pos2(uv[x + 1], uv[y + 1]));
            mesh.add_rect_with_uv(dest, src, Color32::WHITE);
        }
    }
    ui.painter().add(mesh);
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn font(size: f32, strong: bool) -> FontId {
    if strong {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}
fn txt(ui: &Ui, x: f32, y: f32, a: Align2, s: &str, sz: f32, b: bool, c: Color32) {
    ui.painter().text(pos2(x, y), a, s, font(sz, b), c);
}
fn mid(ui: &Ui, y: f32, s: &str, sz: f32, b: bool, c: Color32) {
    txt(ui, 256., y, Align2::CENTER_CENTER, s, sz, b, c)
}
fn left(ui: &Ui, x: f32, y: f32, s: &str, sz: f32, b: bool, c: Color32) {
    txt(ui, x, y, Align2::LEFT_CENTER, s, sz, b, c)
}
fn right(ui: &Ui, x: f32, y: f32, s: &str, sz: f32, b: bool, c: Color32) {
    txt(ui, x, y, Align2::RIGHT_CENTER, s, sz, b, c)
}
fn line(ui: &Ui, x: f32, x2: f32, y: f32) {
    ui.painter()
        .line_segment([pos2(x, y), pos2(x2, y)], Stroke::new(1.0f32, LINE));
}
fn hit(ui: &mut Ui, r: Rect, id: &str) -> Response {
    ui.interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn arrow(ui: &Ui, center: Pos2, dir: f32, c: Color32) {
    ui.painter().add(Shape::line(
        vec![
            center + vec2(-3. * dir, -6.),
            center + vec2(3. * dir, 0.),
            center + vec2(-3. * dir, 6.),
        ],
        Stroke::new(1.70f32, c),
    ));
}
fn blue(t: f32, light: bool) -> Color32 {
    let (a, b) = if light {
        ([90., 201., 255.], [105., 134., 255.])
    } else {
        ([18., 112., 236.], [57., 65., 215.])
    };
    let mix = |i: usize| (a[i] + (b[i] - a[i]) * t.clamp(0., 1.)) as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}
fn blue_text(ui: &Ui, right: f32, y: f32, s: &str, size: f32) {
    let mut galley = ui
        .painter()
        .layout_no_wrap(s.into(), font(size, true), TEXT);
    let width = galley.size().x.max(1.);
    for row in &mut Arc::make_mut(&mut galley).rows {
        for v in &mut row.visuals.mesh.vertices {
            v.color = blue(v.pos.x / width, true);
        }
    }
    let at = pos2(right - width, y - galley.size().y * 0.5);
    ui.painter().galley(at, galley, ACCENT);
}
fn blue_pill(ui: &Ui, r: Rect, hover: f32) {
    let mut mesh = Mesh::default();
    let radius = r.height() * 0.5;
    let c = r.center();
    let color = |x: f32| blue((x - r.left()) / r.width(), false).gamma_multiply(1. + 0.15 * hover);
    mesh.colored_vertex(c, color(c.x));
    for side in [1., -1.] {
        for step in 0..=48 {
            let a = std::f32::consts::PI * (step as f32 / 48. - 0.5);
            let dir = vec2(a.cos(), a.sin()) * side;
            let origin = c + vec2(side * (r.width() * 0.5 - radius), 0.);
            let point = origin + dir * (radius - 0.6);
            mesh.colored_vertex(point, color(point.x));
            mesh.colored_vertex(point + dir, Color32::TRANSPARENT);
        }
    }
    for i in 0..98 {
        let a = i * 2 + 1;
        let b = ((i + 1) % 98) * 2 + 1;
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, b, b + 1);
        mesh.add_triangle(a, b + 1, a + 1);
    }
    ui.painter().add(mesh);
}
fn pill(ui: &mut Ui, r: Rect, s: &str, accent: bool) -> bool {
    let response = hit(ui, r, s);
    let k = ui
        .ctx()
        .animate_bool(response.id, response.hovered() || response.has_focus());
    if accent {
        blue_pill(ui, r, k)
    } else {
        ui.painter().rect(
            r,
            r.height() / 2.,
            SURFACE.gamma_multiply(1. + k * 0.22),
            Stroke::new(1.0f32, LINE),
        );
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(r, r.height() / 2., Stroke::new(1.0f32, ACCENT));
    }
    mid_at(ui, r.center().x, r.center().y - 1., s, 16., true, TEXT);
    response.clicked()
}
fn action(ui: &mut Ui, y: f32, title: &str, graph: bool) -> bool {
    let r = rect(32., y, 448., 72.);
    let res = hit(ui, r, title);
    let t = ui
        .ctx()
        .animate_bool(res.id, res.hovered() || res.has_focus());
    let p = ui.painter();
    p.rect(
        r,
        36.,
        SURFACE.gamma_multiply(1. + 0.3 * t),
        Stroke::new(
            1.0f32,
            if res.has_focus() {
                ACCENT
            } else {
                LINE.gamma_multiply(1. + 0.5 * t)
            },
        ),
    );
    let center = pos2(69., y + 36.);
    p.circle_filled(center, 23., Color32::from_rgb(25, 45, 77));
    let stroke = Stroke::new(1.80f32, ACCENT);
    if graph {
        for (x, h) in [(-7., 9.), (0., 18.), (7., 13.)] {
            p.rect_filled(
                Rect::from_min_size(center + vec2(x - 1.9, 9. - h), vec2(3.8, h)),
                2.,
                ACCENT,
            );
        }
    } else {
        let pt = |x, y| center + vec2(x, y);
        p.circle_stroke(pt(-3., -5.), 4.1, stroke);
        p.add(Shape::line(
            vec![
                pt(-11., 9.),
                pt(-10., 5.5),
                pt(-7., 3.),
                pt(-3., 2.4),
                pt(1., 3.),
                pt(4., 5.5),
                pt(5., 9.),
            ],
            stroke,
        ));
        p.add(Shape::line(
            vec![
                pt(4., -9.),
                pt(7., -7.5),
                pt(8., -5.),
                pt(7., -2.),
                pt(4., -1.),
            ],
            stroke,
        ));
        p.add(Shape::line(
            vec![pt(7., 2.5), pt(10., 4.5), pt(11., 8.)],
            stroke,
        ));
    }
    left(ui, 108., y + 35., title, 17., true, TEXT);
    arrow(ui, pos2(450. + 3. * t, y + 36.), 1., TEXT);
    res.clicked()
}
fn number(v: Option<u64>) -> String {
    let Some(n) = v else {
        return "Нет данных".into();
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ')
        }
        out.push(ch)
    }
    out
}
fn countdown(seconds: i64) -> String {
    if seconds <= 0 {
        return "Ожидаем сброс".into();
    }
    let clock = format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    );
    if seconds >= 86400 {
        format!("{} д {clock}", seconds / 86400)
    } else {
        clock
    }
}

fn limit(ui: &Ui, y: f32, title: &str, w: &Option<Limit>) {
    left(ui, 40., y, title, 18., true, TEXT);
    let Some(w) = w else {
        right(ui, 472., y, "Нет данных", 16., false, DIM);
        return;
    };
    blue_text(ui, 472., y - 3., &format!("{:.0}%", w.left), 32.);
    let Some(time) = w.reset.and_then(|ts| Local.timestamp_opt(ts, 0).single()) else {
        left(ui, 40., y + 35., "Время сброса неизвестно", 15., false, DIM);
        return;
    };
    let month = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ][time.month0() as usize];
    let date = format!("Сброс {} {} в {}", time.day(), month, time.format("%H:%M"));
    left(ui, 40., y + 35., &date, 15., false, DIM);
    right(
        ui,
        472.,
        y + 35.,
        &countdown(time.timestamp() - Local::now().timestamp()),
        15.,
        false,
        DIM,
    );
}
#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Usage,
    Accounts,
    Name(bool),
}

struct Task {
    rx: Receiver<accounts::Result<Stats>>,
    cancel: Arc<AtomicBool>,
    new: Option<Profile>,
    login: bool,
    continuous: bool,
}

pub struct App {
    page: Page,
    logo: TextureHandle,
    profiles: Vec<Profile>,
    selected: usize,
    offset: usize,
    task: Option<Task>,
    stats: Option<Stats>,
    status: &'static str,
    entry: String,
    panel: Option<PanelTexture>,
    writable: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, icon: IconData) -> Self {
        let ctx = &cc.egui_ctx;
        let mut f = FontDefinitions::default();
        let dir =
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
                .join("Fonts");
        for (key, file) in [("ui", "segoeui.ttf"), ("strong", "segoeuib.ttf")] {
            if let Ok(data) = std::fs::read(dir.join(file)) {
                f.font_data.insert(key.into(), FontData::from_owned(data));
            }
        }
        let reg = FontFamily::Proportional;
        if f.font_data.contains_key("ui") {
            f.families.get_mut(&reg).unwrap().insert(0, "ui".into())
        }
        let mut bold = f.families[&reg].clone();
        if f.font_data.contains_key("strong") {
            bold.insert(0, "strong".into())
        }
        f.families.insert(FontFamily::Name("bold".into()), bold);
        ctx.set_fonts(f);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let logo = ctx.load_texture(
            "A",
            ColorImage::from_rgba_unmultiplied([256, 256], &icon.rgba),
            TextureOptions::LINEAR,
        );
        let profiles = accounts::load();
        let writable = profiles.is_ok();
        Self {
            page: Page::Home,
            logo,
            profiles: profiles.unwrap_or_else(|_| vec![Profile::primary()]),
            selected: 0,
            offset: 0,
            task: None,
            stats: None,
            status: "",
            entry: String::new(),
            panel: None,
            writable,
        }
    }
    fn refresh(&mut self, ctx: &Context, new: Option<Profile>, login: bool) {
        if let Some(t) = self.task.take() {
            t.cancel.store(true, Ordering::Relaxed)
        }
        let (tx, rx) = mpsc::channel();
        let p = new
            .clone()
            .unwrap_or_else(|| self.profiles[self.selected].clone());
        let cancel = Arc::<AtomicBool>::default();
        let continuous = self.page == Page::Usage && !login;
        self.task = Some(Task {
            rx,
            cancel: cancel.clone(),
            new,
            login,
            continuous,
        });
        self.status = "";
        let ctx = ctx.clone();
        thread::spawn(move || {
            let publish = |result| {
                if tx.send(result).is_err() {
                    return false;
                }
                ctx.request_repaint();
                true
            };
            if continuous {
                codex::monitor(&p, cancel, publish)
            } else {
                publish(codex::fetch(&p, login, cancel));
            }
        });
    }
    fn poll(&mut self) {
        let Some(task) = &self.task else { return };
        let result = match task.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            _ => {
                self.task = None;
                self.status = "Codex прервал соединение";
                return;
            }
        };
        if task.continuous {
            match result {
                Ok(stats) => {
                    self.stats = Some(stats);
                    self.status = "";
                }
                Err(e) => self.status = e,
            }
            return;
        }
        let task = self.task.take().unwrap();
        if task.cancel.load(Ordering::Relaxed) {
            return;
        }
        match result {
            Err(e) => self.status = e,
            Ok(stats) => {
                if let Some(new) = task.new {
                    let mut next = self.profiles.clone();
                    next.push(new);
                    if let Err(e) = accounts::save(&next) {
                        self.status = e;
                        return;
                    }
                    self.selected = next.len() - 1;
                    self.offset = self.selected / 4 * 4;
                    self.profiles = next;
                    self.page = Page::Accounts;
                }
                self.stats = Some(stats);
                if task.login {
                    self.activate()
                }
            }
        }
    }
    fn activate(&mut self) {
        self.status = self.profiles[self.selected]
            .activate(&self.profiles)
            .unwrap_or_else(|e| e);
    }
    fn home(&mut self, ui: &mut Ui) {
        left(ui, 24., 27., crate::RELEASE, 12., true, DIM);
        let logo = rect(213., 50., 86., 86.);
        ui.put(
            logo,
            Image::new((self.logo.id(), logo.size())).rounding(24.),
        );
        ui.painter().rect_stroke(
            logo,
            24.,
            Stroke::new(1.0f32, Color32::from_rgb(85, 49, 56)),
        );
        mid(
            ui,
            164.,
            "A useful utility for Codex (AUUFC)",
            15.,
            true,
            Color32::from_gray(201),
        );
        mid(ui, 211., "Добро пожаловать!", 31., true, TEXT);
        mid(ui, 249., "Выберите, что вам нужно", 17., false, DIM);
        if action(ui, 296., "Посмотреть информацию о токенах", true) {
            self.page = Page::Usage;
            self.refresh(ui.ctx(), None, false);
        }
        line(ui, 33., 222., 393.);
        line(ui, 290., 479., 393.);
        mid(ui, 392., "ИЛИ", 12., true, DIM);
        if action(ui, 418., "Переключиться на другой аккаунт", false) {
            self.page = Page::Accounts;
            self.refresh(ui.ctx(), None, false);
        }
    }
    fn usage(&mut self, ui: &mut Ui) {
        mid(ui, 67., "Токены и лимиты", 26., true, TEXT);
        if let Some(s) = self.stats.as_ref() {
            let name = if s.email.is_empty() {
                &self.profiles[self.selected].label
            } else {
                &s.email
            };
            left(ui, 40., 129., &shorten(name, 27), 16., true, TEXT);
            blue_text(ui, 472., 129., &shorten(&s.plan, 16), 18.);
            limit(ui, 204., "Осталось за 5 часов", &s.short);
            limit(ui, 303., "Осталось за неделю", &s.week);
            for (y, key, val) in [
                (
                    406.,
                    "Кредиты",
                    s.credits.clone().unwrap_or("Нет данных".into()),
                ),
                (447., "Всего токенов", number(s.total)),
                (488., "Максимум за день", number(s.peak)),
            ] {
                left(ui, 40., y, key, 16., false, DIM);
                right(ui, 472., y, &val, 17., true, TEXT);
            }
            if self.status.is_empty() && !s.note.is_empty() {
                mid(ui, 532., s.note, 14., false, DIM)
            }
        } else if self.status.is_empty() {
            mid(ui, 267., "Получаем данные Codex", 17., false, DIM);
        }
        if !self.status.is_empty() {
            mid(
                ui,
                if self.stats.is_some() { 532. } else { 267. },
                self.status,
                15.,
                false,
                ACCENT,
            )
        }
        let wait = 1000 - Local::now().timestamp_subsec_millis();
        ui.ctx()
            .request_repaint_after(Duration::from_millis(wait as u64));
    }

    fn accounts(&mut self, ui: &mut Ui) {
        mid(ui, 66., "Аккаунты", 26., true, TEXT);
        mid(
            ui,
            103.,
            "Выберите профиль, чтобы открыть его окно Codex",
            15.,
            false,
            DIM,
        );
        if self.task.as_ref().is_some_and(|t| t.login) {
            mid(ui, 245., "Завершите вход в браузере", 19., true, TEXT);
            if pill(ui, rect(40., 340., 432., 48.), "Отменить вход", false) {
                self.cancel()
            }
            return;
        }
        for i in self.offset..(self.offset + 4).min(self.profiles.len()) {
            let y = 132. + (i - self.offset) as f32 * 62.;
            let r = rect(36., y, 440., 55.);
            let res = hit(ui, r, &self.profiles[i].id);
            let chosen = i == self.selected;
            ui.painter().rect(
                r,
                27.,
                if res.hovered() { LINE } else { SURFACE },
                Stroke::new(
                    1.0f32,
                    if chosen || res.has_focus() {
                        ACCENT
                    } else {
                        LINE
                    },
                ),
            );
            ui.painter()
                .circle_filled(pos2(65., y + 27.5), 18., Color32::from_rgb(25, 45, 77));
            mid_at(
                ui,
                65.,
                y + 26.,
                &self.profiles[i]
                    .label
                    .chars()
                    .next()
                    .unwrap()
                    .to_uppercase()
                    .to_string(),
                16.,
                true,
                ACCENT,
            );
            left(
                ui,
                96.,
                y + 26.,
                &shorten(&self.profiles[i].label, 22),
                16.,
                true,
                TEXT,
            );
            if chosen {
                right(ui, 426., y + 26., "Выбран", 13., false, ACCENT)
            }
            arrow(ui, pos2(450., y + 27.), 1., DIM);
            if res.clicked() {
                self.selected = i;
                self.stats = None;
                self.refresh(ui.ctx(), None, false);
                self.activate();
            }
        }
        if self.offset > 0 && pill(ui, rect(37., 382., 95., 33.), "Ранее", false) {
            self.offset -= 4
        }
        if self.offset + 4 < self.profiles.len()
            && pill(ui, rect(380., 382., 95., 33.), "Далее", false)
        {
            self.offset += 4
        }
        if self.writable && pill(ui, rect(156., 382., 200., 33.), "Переименовать", false)
        {
            self.entry = self.profiles[self.selected].label.clone();
            self.page = Page::Name(false);
            self.status = "";
        }
        if !self.writable {
            mid(ui, 446., "Список в реестре недоступен", 14., false, ACCENT);
            return;
        }
        if !self.status.is_empty() {
            mid(ui, 446., self.status, 14., false, ACCENT)
        } else if let Some(s) = &self.stats {
            let email = if s.email.is_empty() {
                s.plan.clone()
            } else {
                format!("{}    {}", shorten(&s.email, 32), s.plan)
            };
            mid(ui, 446., &email, 15., false, DIM);
        }
        if self.stats.as_ref().is_some_and(|s| !s.signed_in) {
            if pill(ui, rect(36., 487., 209., 49.), "Войти в профиль", true) {
                self.refresh(ui.ctx(), None, true)
            }
            if pill(ui, rect(255., 487., 221., 49.), "Добавить аккаунт", false) {
                self.add()
            }
        } else if pill(ui, rect(36., 487., 440., 49.), "Добавить аккаунт", true) {
            self.add()
        }
    }
    fn add(&mut self) {
        self.cancel();
        self.entry.clear();
        self.status = "";
        self.page = Page::Name(true)
    }
    fn cancel(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel.store(true, Ordering::Relaxed)
        }
    }
    fn name(&mut self, ui: &mut Ui, add: bool) {
        if add {
            mid(ui, 198., "Добавление аккаунта Codex", 26., true, TEXT);
            let plain = "Имя никому не видно";
            let link = "Подробнее на GitHub";
            let width = |s: &str| {
                ui.painter()
                    .layout_no_wrap(s.into(), font(15., false), DIM)
                    .size()
                    .x
            };
            let (a, b) = (width(plain), width(link));
            let start = (512. - a - b - 10.) / 2.;
            left(ui, start, 246., plain, 15., false, DIM);
            let x = start + a + 10.;
            let more = hit(ui, rect(x - 3., 231., b + 6., 31.), "github");
            left(
                ui,
                x,
                246.,
                link,
                15.,
                false,
                if more.hovered() { TEXT } else { ACCENT },
            );
            if more.clicked() {
                if let Err(e) = accounts::github() {
                    self.status = e
                }
            }
            let r = rect(45., 319., 422., 53.);
            if self.task.as_ref().is_some_and(|t| t.login) {
                if pill(ui, r, "Отменить вход", false) {
                    self.cancel()
                }
            } else if pill(ui, r, "Войти через браузер", true) {
                let mut n = self.profiles.len() + 1;
                while self
                    .profiles
                    .iter()
                    .any(|p| p.label.eq_ignore_ascii_case(&format!("Аккаунт {n}")))
                {
                    n += 1
                }
                match Profile::new(&format!("Аккаунт {n}")) {
                    Ok(p) => self.refresh(ui.ctx(), Some(p), true),
                    Err(e) => self.status = e,
                }
            }
            if !self.status.is_empty() {
                mid(ui, 408., self.status, 14., false, ACCENT)
            }
            return;
        }
        mid(ui, 158., "Имя профиля", 26., true, TEXT);
        ui.painter().rect(
            rect(45., 216., 422., 62.),
            18.,
            SURFACE,
            Stroke::new(1.0f32, LINE),
        );
        let res = ui.put(
            rect(62., 231., 390., 34.),
            TextEdit::singleline(&mut self.entry)
                .font(font(19., false))
                .text_color(TEXT)
                .char_limit(24)
                .frame(false)
                .desired_width(390.),
        );
        if !self.status.is_empty() {
            mid(ui, 311., self.status, 14., false, ACCENT)
        }
        if pill(ui, rect(45., 352., 422., 53.), "Сохранить", true)
            || (res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            let label = self.entry.trim().to_owned();
            if !accounts::valid_label(&label) {
                self.status = "Введите имя профиля";
                return;
            }
            if self
                .profiles
                .iter()
                .enumerate()
                .any(|(i, p)| i != self.selected && p.label.to_lowercase() == label.to_lowercase())
            {
                self.status = "Это имя уже используется";
                return;
            }
            let mut next = self.profiles.clone();
            next[self.selected].label = label;
            match accounts::save(&next) {
                Ok(()) => {
                    self.profiles = next;
                    self.status = "";
                    self.page = Page::Accounts;
                }
                Err(e) => self.status = e,
            }
        }
    }
    fn top(&mut self, ui: &mut Ui) {
        let drag = ui.interact(rect(50., 0., 360., 48.), Id::new("drag"), Sense::drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
        }
        for (x, id) in [(444., "min"), (481., "close")] {
            let res = hit(ui, rect(x - 16., 11., 32., 32.), id);
            let p = ui.painter();
            if res.hovered() || res.has_focus() {
                p.circle_filled(
                    pos2(x, 27.),
                    15.,
                    if id == "min" {
                        LINE
                    } else {
                        Color32::from_rgb(145, 47, 54)
                    },
                );
            }
            let stroke = Stroke::new(1.60f32, if res.hovered() { TEXT } else { DIM });
            if id == "min" {
                p.line_segment([pos2(x - 6., 27.), pos2(x + 6., 27.)], stroke);
            } else {
                for d in [-5., 5.] {
                    p.line_segment([pos2(x - 5., 27. + d), pos2(x + 5., 27. - d)], stroke);
                }
            }
            if res.clicked() {
                ui.ctx().send_viewport_cmd(if id == "min" {
                    ViewportCommand::Minimized(true)
                } else {
                    ViewportCommand::Close
                })
            }
        }
        if self.page != Page::Home {
            let back = hit(ui, rect(12., 9., 38., 36.), "back");
            arrow(
                ui,
                pos2(30., 27.),
                -1.,
                if back.hovered() { TEXT } else { DIM },
            );
            if back.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.cancel();
                self.status = "";
                self.page = if matches!(self.page, Page::Name(_)) {
                    Page::Accounts
                } else {
                    Page::Home
                };
            }
        }
    }
}

fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        s.chars().take(n).collect()
    }
}
fn mid_at(ui: &Ui, x: f32, y: f32, s: &str, sz: f32, b: bool, c: Color32) {
    txt(ui, x, y, Align2::CENTER_CENTER, s, sz, b, c)
}

impl Drop for App {
    fn drop(&mut self) {
        self.cancel()
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if unsafe { crate::stopping(0) } != 0 {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        self.poll();
        CentralPanel::default()
            .frame(Frame::none())
            .show(ctx, |ui| {
                paint_panel(ui, &mut self.panel);
                self.top(ui);
                match self.page {
                    Page::Home => self.home(ui),
                    Page::Usage => self.usage(ui),
                    Page::Accounts => self.accounts(ui),
                    Page::Name(add) => self.name(ui, add),
                }
            });
        ctx.request_repaint_after(Duration::from_millis(600));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corner_symmetry() {
        for scale in [1.0_f32, 1.25, 1.5, 1.75, 2., 2.25, 2.5, 3., 4.] {
            let r = (24. * scale).round() as usize;
            let img = corner_image(r);
            assert_eq!(img[(0, 0)].a(), 0);
            assert_eq!(img[(r, 0)].a(), 255);
            assert_eq!(img[(r, r)], Color32::from_rgb(14, 14, 16));
            let mut partial = 0;
            for y in 0..=r {
                for x in 0..=r {
                    let v = img[(x, y)];
                    assert_eq!(v, img[(2 * r - x, y)]);
                    assert_eq!(v, img[(x, 2 * r - y)]);
                    assert_eq!(v, img[(2 * r - x, 2 * r - y)]);
                    if x > 0 {
                        assert!(v.a() >= img[(x - 1, y)].a());
                    }
                    if v.a() != 0 && v.a() != 255 {
                        partial += 1;
                    }
                }
            }
            assert!(partial >= r / 2);
        }
    }
    #[test]
    fn formatting() {
        assert_eq!(number(Some(12345678)), "12 345 678");
        assert_eq!(number(None), "Нет данных");
        assert_eq!(number(Some(0)), "0");
        assert_eq!(shorten("Андрей", 4), "Андр");
        assert_eq!(countdown(90061), "1 д 01:01:01");
        assert_eq!(countdown(59), "00:00:59");
        assert_eq!(countdown(0), "Ожидаем сброс");
    }
}
