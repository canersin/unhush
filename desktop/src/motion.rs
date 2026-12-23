//! Hareketler. Yayli kayma ve yumusak yavaslama Lapse'dan (ayni yazarin uygulamasi, GPL-3.0) gelir.
use eframe::egui::{self, emath::TSTransform, pos2, vec2, Id, Rect, Ui};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub const FAST: f32 = 0.12;
pub const MEDIUM: f32 = 0.22;
/// Sayfa acilirken kartlarin arka arkaya belirmesi
const STAGGER: f64 = 0.045;
const RISE: f64 = 0.32;

/// Ayarlardan kapatilabilir: hareket rahatsiz edebilir.
static ON: AtomicBool = AtomicBool::new(true);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// 0..1, yumusak yavaslayan gecis
pub fn fade(ui: &Ui, id: Id, on: bool, seconds: f32) -> f32 {
    ease_out(ui.ctx().animate_bool_with_time(id, on, seconds))
}

/// Yay: hedefi biraz asar, sonra oturur. `ratio` kuculdukce daha cok sallanir.
fn spring_step(x: &mut f32, v: &mut f32, goal: f32, stiffness: f32, ratio: f32, dt: f32) {
    let accel = stiffness * (goal - *x) - 2.0 * ratio * stiffness.sqrt() * *v;
    *v += accel * dt;
    *x += *v * dt;
}

fn frame_time(ctx: &egui::Context) -> f32 {
    ctx.input(|i| i.stable_dt).clamp(0.0, 1.0 / 30.0)
}

/// Tek sayi icin yay (olcek, aciklik)
pub fn spring(ctx: &egui::Context, id: Id, goal: f32, ratio: f32) -> f32 {
    if !on() {
        return ctx.animate_value_with_time(id.with("plain"), goal, MEDIUM);
    }
    let (mut x, mut v) = ctx.data(|d| d.get_temp::<(f32, f32)>(id)).unwrap_or((goal, 0.0));
    spring_step(&mut x, &mut v, goal, 320.0, ratio, frame_time(ctx));
    if (x - goal).abs() < 0.002 && v.abs() < 0.02 {
        (x, v) = (goal, 0.0);
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, (x, v)));
    x
}

/// Yeni gelen sey kucukten buyuyerek yerine oturur; `key` degisince yeniden baslar.
pub fn pop(ctx: &egui::Context, id: Id, key: u32) -> f32 {
    let last = ctx.data_mut(|d| d.get_temp_mut_or(id, key).to_owned());
    let spring_id = id.with("spring");
    if last != key {
        ctx.data_mut(|d| {
            d.insert_temp(id, key);
            d.insert_temp(spring_id, (0.4_f32, 0.0_f32));
        });
    }
    if on() {
        spring(ctx, spring_id, 1.0, 0.5)
    } else {
        1.0
    }
}

/// Secim vurgusu `target`a yaylanarak gider: ondeki kenar daha sert oldugu icin yolda uzar. `inside`dan tasmaz,
/// kenarda ezilir. Yer `inside`a goredir; kaydirma ve pencere boyu onu oynatmaz.
pub fn slide(ctx: &egui::Context, id: Id, target: Rect, inside: Rect) -> Rect {
    let origin = inside.min.to_vec2();
    let goal = target.translate(-origin);
    let goals = [goal.left(), goal.top(), goal.right(), goal.bottom()];
    if !on() {
        let [l, t, r, b] = [0, 1, 2, 3].map(|i| ctx.animate_value_with_time(id.with(i), goals[i], MEDIUM));
        return Rect::from_min_max(pos2(l, t), pos2(r, b)).translate(origin);
    }
    type Edges = ([f32; 4], [f32; 4]);
    let (mut x, mut v) = ctx.data(|d| d.get_temp::<Edges>(id)).unwrap_or((goals, [0.0; 4]));
    let dt = frame_time(ctx);
    for axis in 0..2 {
        let (near, far) = (axis, axis + 2);
        let ahead = (goals[near] + goals[far] - x[near] - x[far]) / 2.0;
        let (k_near, k_far) = if ahead > 0.5 {
            (230.0, 420.0)
        } else if ahead < -0.5 {
            (420.0, 230.0)
        } else {
            (300.0, 300.0)
        };
        spring_step(&mut x[near], &mut v[near], goals[near], k_near, 0.6, dt);
        spring_step(&mut x[far], &mut v[far], goals[far], k_far, 0.6, dt);
    }
    if (0..4).all(|i| (x[i] - goals[i]).abs() < 0.3 && v[i].abs() < 1.0) {
        (x, v) = (goals, [0.0; 4]);
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, (x, v)));
    let moved = Rect::from_min_max(pos2(x[0].min(x[2]), x[1].min(x[3])), pos2(x[0].max(x[2]), x[1].max(x[3])));
    let moved = moved.translate(origin).intersect(inside);
    if moved.is_positive() {
        moved
    } else {
        target
    }
}

/// 0..1 nabiz. Pencere ondeyken akici, arkadayken neredeyse bedava.
pub fn pulse(ui: &Ui, seconds: f32) -> f32 {
    if !on() {
        return 0.5;
    }
    let (t, focused) = ui.input(|i| (i.time as f32, i.focused));
    ui.ctx().request_repaint_after(Duration::from_millis(if focused { 33 } else { 1000 }));
    0.5 + 0.5 * (t * std::f32::consts::TAU / seconds).sin()
}

/// Sayfa acilisi: ne zaman basladi, hangi yandan geliyor, sirada kacinci kart var
#[derive(Clone, Copy)]
struct Entrance {
    start: f64,
    from: f32,
    next: u32,
}

fn entrance() -> Id {
    Id::unique("entrance")
}

/// `from`: -1 soldan, 1 sagdan, 0 asagidan
pub fn page_changed(ctx: &egui::Context, from: f32) {
    let start = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(entrance(), Entrance { start, from, next: 0 }));
}

/// Her cizimin basinda: kartlar yeniden sayilsin
pub fn begin(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        if let Some(mut e) = d.get_temp::<Entrance>(entrance()) {
            e.next = 0;
            d.insert_temp(entrance(), e);
        }
    });
}

/// Icerigi, sirasi gelince kayarak ve belirerek getirir. Yerlesimi degistirmez, yalniz cizimi oynatir.
pub fn appear<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let found = ui.ctx().data_mut(|d| {
        let mut e = d.get_temp::<Entrance>(entrance())?;
        let mine = e;
        e.next += 1;
        d.insert_temp(entrance(), e);
        Some(mine)
    });
    // Hareket bitince de ayni kapta cizilir; yoksa icindekilerin kimligi degisip odak ve basma kaybolur
    let Some(e) = found.filter(|_| on()) else { return ui.scope(add).inner };
    let age = ui.input(|i| i.time) - e.start - f64::from(e.next.min(8)) * STAGGER;
    if age >= RISE {
        return ui.scope(add).inner;
    }
    ui.ctx().request_repaint();
    let t = ease_out((age / RISE) as f32);
    let shift = if e.from == 0.0 { vec2(0.0, 18.0) } else { vec2(36.0 * e.from, 0.0) };
    ui.scope(|ui| {
        ui.multiply_opacity(t);
        ui.with_visual_transform(TSTransform::from_translation(shift * (1.0 - t)), add).inner
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_overshoots_stays_inside_and_settles() {
        let (ctx, id) = (egui::Context::default(), Id::unique("pill"));
        let bar = Rect::from_min_size(pos2(50.0, 0.0), vec2(700.0, 30.0));
        let at = |x: f32| Rect::from_min_size(pos2(50.0 + x, 0.0), vec2(100.0, 30.0));
        assert_eq!(slide(&ctx, id, at(0.0), bar), at(0.0));
        let (mut far, mut widest, mut r) = (0.0_f32, 0.0_f32, at(0.0));
        for _ in 0..240 {
            r = slide(&ctx, id, at(400.0), bar);
            assert!(bar.contains_rect(r), "{r:?}");
            far = far.max(r.right());
            widest = widest.max(r.width());
        }
        assert!(far > at(400.0).right() + 5.0 && widest > 110.0, "{far} {widest}");
        assert_eq!(r, at(400.0));
    }
}
