//! Motion helpers: eased, retargetable animations stored in egui's temp memory.
//! egui's built-in `animate_*` helpers are linear; everything here uses easing curves and continues smoothly
//! from the current value when the target changes mid-animation.
use eframe::egui::{Context, Id};

#[derive(Clone, Copy)]
struct State { from: f32, to: f32, t0: f64, cur: f32 }

pub fn out_cubic(t: f32) -> f32 { 1.0 - (1.0 - t).powi(3) }
pub fn out_quart(t: f32) -> f32 { 1.0 - (1.0 - t).powi(4) }
pub fn in_out(t: f32) -> f32 { if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 } }
/// Ease-out with a small overshoot (used for toasts and selectors).
pub fn out_back(t: f32) -> f32 { let c1 = 1.25f32; let c3 = c1 + 1.0; 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2) }

/// Animates a value towards `target` over `dur` seconds with the easing curve `ease`.
pub fn to(ctx: &Context, id: Id, target: f32, dur: f32, ease: fn(f32) -> f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let mut st: State = ctx.data(|d| d.get_temp(id)).unwrap_or(State { from: target, to: target, t0: now, cur: target });
    if (st.to - target).abs() > 1e-4 { st.from = st.cur; st.to = target; st.t0 = now; }
    let t = (((now - st.t0) as f32) / dur.max(0.001)).clamp(0.0, 1.0);
    st.cur = st.from + (st.to - st.from) * ease(t);
    if t < 1.0 { ctx.request_repaint(); } else { st.cur = st.to; }
    ctx.data_mut(|d| d.insert_temp(id, st));
    st.cur
}

pub fn flag(ctx: &Context, id: Id, on: bool, dur: f32, ease: fn(f32) -> f32) -> f32 { to(ctx, id, if on { 1.0 } else { 0.0 }, dur, ease) }

/// Entrance progress 0..1 that starts `delay` seconds after the id is first seen (used for staggered lists).
pub fn enter(ctx: &Context, id: Id, delay: f32, dur: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let first: f64 = match ctx.data(|d| d.get_temp::<f64>(id)) { Some(t) => t, None => { ctx.data_mut(|d| d.insert_temp(id, now)); now } };
    let t = (((now - first) as f32 - delay) / dur.max(0.001)).clamp(0.0, 1.0);
    if t < 1.0 { ctx.request_repaint(); }
    out_cubic(t)
}

/// Forget stored entrance times (call when a page is re-entered so its list animates in again).
pub fn reset_enter(ctx: &Context) { ctx.data_mut(|d| d.remove_by_type::<f64>()); }
