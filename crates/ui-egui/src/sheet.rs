//! The shape the launcher's large dialogs (Settings, release notes) share, so they sit
//! beside the app page as one family: a card that nearly fills the window, a header with a wash of
//! the brand colour under a 2 px rule, a body that scrolls (the bar in the brand colour), and
//! sections laid out in two columns once there is room.
//!
//! Invariants: every colour comes from [`Tokens`]; nothing here owns state; the card is never
//! larger than the window, and a window too narrow for two columns gets one.

use egui::{Color32, Context, CornerRadius, Frame, ImageSource, Margin, Ui, Vec2, vec2};

use crate::theme::{self, Tokens, tint};
use crate::widgets;

/// The size of a large dialog: the window less a margin all round, no larger than `max`.
pub(crate) fn size(ctx: &Context, max: Vec2) -> Vec2 {
    let screen = ctx.content_rect();
    vec2(axis(screen.width() - 64.0, max.x), axis(screen.height() - 48.0, max.y))
}

/// One dialog axis: `available` (the window less its margin), at least a point and no more
/// than `max`. A nonsense cap never panics (`clamp` would, on a cap under the floor or a NaN):
/// a cap at or below the floor still leaves the one-point minimum every tiny window gets, and
/// a NaN cap is no cap at all, so the window's own size decides.
fn axis(available: f32, max: f32) -> f32 {
    let cap = if max.is_nan() { f32::INFINITY } else { max.max(1.0) };
    if available.is_nan() { 1.0 } else { available.clamp(1.0, cap) }
}

/// The modal's frame: no inner margin, so the header can run to the edges.
pub(crate) fn frame(t: &Tokens) -> Frame {
    Frame::new().fill(t.bg).stroke(egui::Stroke::new(1.0, t.line_strong)).shadow(crate::theme::shadow(t)).inner_margin(0)
}

/// The header: an icon, the title and a small caption, with whatever `right` puts at the right
/// edge. Returns its height.
pub(crate) fn hero(ui: &mut Ui, icon: Option<ImageSource<'static>>, title: &str, caption: &str, right: impl FnOnce(&mut Ui)) -> f32 {
    let t = Tokens::get(ui.ctx());
    let top = ui.cursor().top();
    let shown =
        Frame::new().fill(tint(t.accent, if t.dark { 0.09 } else { 0.07 })).inner_margin(Margin::symmetric(theme::PAD as i8, 18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(icon) = icon {
                    ui.add(egui::Image::new(icon).fit_to_exact_size(vec2(44.0, 44.0)));
                    ui.add_space(6.0);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(widgets::heading(title, theme::SHEET_TITLE, t.ink_strong));
                    if !caption.is_empty() {
                        widgets::hud(ui, caption, t.faint);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
            });
        });
    let r = shown.response.rect;
    ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width(), 2.0)), CornerRadius::ZERO, t.accent);
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, t.hairline());
    ui.cursor().top() - top
}

/// A solid scroll bar in `bar` (the brand colour, or an app's on its page) on a tint of it, so it
/// stands out from the page; egui's floating one is invisible until the pointer is over it.
/// Returns the visuals to put back inside the scroll area's contents (the bar's colours are for the
/// bar alone).
pub(crate) fn accent_scroll(ui: &mut Ui, t: &Tokens, bar: Color32) -> egui::Visuals {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    ui.spacing_mut().scroll.bar_width = 10.0;
    let page = ui.visuals().clone();
    let v = ui.visuals_mut();
    v.extreme_bg_color = t.bg.blend(tint(bar, if t.dark { 0.14 } else { 0.10 }));
    v.widgets.inactive.bg_fill = bar.gamma_multiply(0.8);
    v.widgets.hovered.bg_fill = bar;
    v.widgets.active.bg_fill = bar;
    page
}

/// Two columns of equal width a `gap` apart when `wide`; otherwise `left` then `right`, stacked.
pub(crate) fn columns(ui: &mut Ui, wide: bool, gap: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    if !wide {
        left(ui);
        right(ui);
        return;
    }
    // A nonsense gap (negative, NaN, infinite) is no gap, and a gap wider than the row leaves
    // two empty columns rather than a negative width for each.
    let gap = if gap.is_finite() { gap.clamp(0.0, ui.available_width().max(0.0)) } else { 0.0 };
    let w = ((ui.available_width() - gap) / 2.0).floor().max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(w);
            left(ui);
        });
        ui.vertical(|ui| {
            ui.set_width(w);
            right(ui);
        });
    });
}

/// A titled box: a hairline frame with a small caps heading, for one group of settings.
pub(crate) fn panel(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let t = Tokens::get(ui.ctx());
    Frame::new().stroke(t.hairline()).inner_margin(theme::BOX_MARGIN).show(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::hud(ui, title, t.faint);
        ui.add_space(8.0);
        body(ui);
    });
    ui.add_space(14.0);
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// One frame in a window of `w` x `h`, returning what `f` made of its `Ui`. The launcher's
    /// font families (display, mono) are installed first and bind from the next frame on, so
    /// the frame that draws is the second one.
    fn in_window<T>(w: f32, h: f32, f: impl FnOnce(&mut Ui) -> T) -> T {
        let ctx = Context::default();
        theme::install_fonts(&ctx, None);
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h))), ..Default::default() };
        ctx.run_ui(raw.clone(), |_| {}).drop_without_applying_deltas();
        let seen = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&seen);
        let mut f = Some(f);
        ctx.run_ui(raw, |ui| {
            if let Some(f) = f.take() {
                *slot.borrow_mut() = Some(f(ui));
            }
        })
        .drop_without_applying_deltas();
        seen.borrow_mut().take().expect("one frame ran")
    }

    #[test]
    fn size_is_the_window_less_a_margin_and_never_over_the_max() {
        // Room to spare: the dialog stops at its max, not at the window.
        assert_eq!(in_window(2000.0, 1200.0, |ui| size(ui.ctx(), vec2(1100.0, 760.0))), vec2(1100.0, 760.0));
        // A smaller window: 64 off the width, 48 off the height.
        assert_eq!(in_window(800.0, 600.0, |ui| size(ui.ctx(), vec2(1100.0, 760.0))), vec2(736.0, 552.0));
        // Exactly the margins, and below them: still a positive size, never zero or negative.
        assert_eq!(in_window(64.0, 48.0, |ui| size(ui.ctx(), vec2(1100.0, 760.0))), vec2(1.0, 1.0));
        assert_eq!(in_window(50.0, 40.0, |ui| size(ui.ctx(), vec2(1100.0, 760.0))), vec2(1.0, 1.0));
        // The max binds per axis: a wide but short window keeps the full width allowance.
        assert_eq!(in_window(2000.0, 600.0, |ui| size(ui.ctx(), vec2(1100.0, 760.0))), vec2(1100.0, 552.0));
        // A cap under the one-point floor (or negative) still leaves that minimum instead of
        // panicking in `clamp`, whose bounds would be inverted.
        assert_eq!(in_window(800.0, 600.0, |ui| size(ui.ctx(), vec2(0.0, -5.0))), vec2(1.0, 1.0));
        assert_eq!(in_window(800.0, 600.0, |ui| size(ui.ctx(), vec2(0.5, 50.0))), vec2(1.0, 50.0));
        // A NaN cap is no cap: the window less its margin decides, per axis.
        assert_eq!(in_window(800.0, 600.0, |ui| size(ui.ctx(), vec2(f32::NAN, 50.0))), vec2(736.0, 50.0));
        assert_eq!(in_window(800.0, 600.0, |ui| size(ui.ctx(), vec2(f32::INFINITY, f32::NAN))), vec2(736.0, 552.0));
    }

    #[test]
    fn frame_is_the_page_surface_with_a_strong_rule_and_no_inner_margin() {
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let f = frame(&t);
            assert_eq!(f.fill, t.bg);
            assert_eq!((f.stroke.width, f.stroke.color), (1.0, t.line_strong));
            // No inner margin, so the header wash runs to the card's edges.
            assert_eq!((f.inner_margin.left, f.inner_margin.right, f.inner_margin.top, f.inner_margin.bottom), (0, 0, 0, 0));
            let shadow = theme::shadow(&t);
            assert_eq!((f.shadow.offset, f.shadow.blur, f.shadow.spread, f.shadow.color), (shadow.offset, shadow.blur, shadow.spread, shadow.color));
        }
    }

    #[test]
    fn columns_are_equal_halves_when_wide_and_stacked_when_not() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (a, b) = (Rc::clone(&seen), Rc::clone(&seen));
        in_window(800.0, 600.0, move |ui| {
            columns(
                ui,
                true,
                20.0,
                |ui| a.borrow_mut().push(("left", ui.available_width(), ui.cursor().top())),
                |ui| b.borrow_mut().push(("right", ui.available_width(), ui.cursor().top())),
            );
        });
        let seen = seen.borrow();
        assert_eq!(seen.len(), 2);
        assert_eq!((seen[0].0, seen[1].0), ("left", "right"));
        // (800 - 20 gap) / 2 each, on the same row.
        assert_eq!((seen[0].1, seen[1].1), (390.0, 390.0));
        assert_eq!(seen[0].2, seen[1].2);
        drop(seen);

        let seen = Rc::new(RefCell::new(Vec::new()));
        let (a, b) = (Rc::clone(&seen), Rc::clone(&seen));
        in_window(800.0, 600.0, move |ui| {
            columns(
                ui,
                false,
                20.0,
                |ui| {
                    a.borrow_mut().push(("left", ui.available_width(), ui.cursor().top()));
                    ui.label("left body");
                },
                |ui| b.borrow_mut().push(("right", ui.available_width(), ui.cursor().top())),
            );
        });
        let seen = seen.borrow();
        assert_eq!((seen[0].0, seen[1].0), ("left", "right"));
        // Stacked: each gets the full width, the second below the first.
        assert_eq!((seen[0].1, seen[1].1), (800.0, 800.0));
        assert!(seen[1].2 > seen[0].2, "{seen:?}");
    }

    #[test]
    fn columns_survive_a_nonsense_gap() {
        // The widths the two columns are given, in an 800-wide window.
        fn widths(gap: f32) -> Vec<f32> {
            let seen = Rc::new(RefCell::new(Vec::new()));
            let (a, b) = (Rc::clone(&seen), Rc::clone(&seen));
            in_window(800.0, 600.0, move |ui| {
                columns(ui, true, gap, |ui| a.borrow_mut().push(ui.available_width()), |ui| b.borrow_mut().push(ui.available_width()));
            });
            seen.borrow().clone()
        }
        // An odd remainder stays unspent: (800 - 21) / 2 floors to 389 a side.
        assert_eq!(widths(21.0), [389.0, 389.0]);
        // A negative, NaN or infinite gap is no gap, never wider-than-half columns.
        assert_eq!(widths(-20.0), [400.0, 400.0]);
        assert_eq!(widths(f32::NAN), [400.0, 400.0]);
        assert_eq!(widths(f32::INFINITY), [400.0, 400.0]);
        // A gap at or past the whole row leaves empty columns, never a negative width.
        assert_eq!(widths(800.0), [0.0, 0.0]);
        assert_eq!(widths(900.0), [0.0, 0.0]);
    }

    #[test]
    fn accent_scroll_paints_the_bar_and_hands_back_the_page_visuals() {
        let bar = Color32::from_rgb(0x2d, 0x81, 0xff);
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let (page, now, bar_width) = in_window(800.0, 600.0, |ui| {
                let before = ui.visuals().extreme_bg_color;
                let page = accent_scroll(ui, &t, bar);
                assert_eq!(page.extreme_bg_color, before, "the returned visuals are the page's own");
                (page, ui.visuals().clone(), ui.spacing().scroll.bar_width)
            });
            assert_eq!(bar_width, 10.0);
            assert_ne!(now.extreme_bg_color, page.extreme_bg_color);
            assert_eq!(now.widgets.inactive.bg_fill, bar.gamma_multiply(0.8));
            assert_eq!(now.widgets.hovered.bg_fill, bar);
            assert_eq!(now.widgets.active.bg_fill, bar);
        }
    }

    #[test]
    fn hero_returns_its_height_and_runs_the_right_side() {
        use std::cell::Cell;
        let ran = Rc::new(Cell::new(false));
        let flag = Rc::clone(&ran);
        let with_caption = in_window(800.0, 600.0, move |ui| {
            hero(ui, None, "Título", "legenda", |ui| {
                flag.set(true);
                ui.label("lado direito");
            })
        });
        assert!(ran.get(), "the right side is drawn");
        assert!(with_caption > 36.0, "margins plus title: {with_caption}");

        // No caption, no caption line: the header is shorter, never taller.
        let bare = in_window(800.0, 600.0, |ui| hero(ui, None, "Título", "", |_| {}));
        assert!(bare > 36.0 && bare < with_caption, "{bare} vs {with_caption}");
    }

    #[test]
    fn panel_runs_its_body_inside_the_box_and_leaves_a_gap() {
        use std::cell::Cell;
        let seen = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&seen);
        let ran = Rc::new(Cell::new(false));
        let flag = Rc::clone(&ran);
        let after = in_window(800.0, 600.0, move |ui| {
            let top = ui.cursor().top();
            panel(ui, "Seção", |ui| {
                flag.set(true);
                *slot.borrow_mut() = Some((ui.available_width(), ui.cursor().top()));
                ui.label("corpo");
            });
            ui.cursor().top() - top
        });
        assert!(ran.get(), "the body is drawn");
        let (body_width, body_top) = seen.borrow().expect("body ran");
        // Inside the hairline box: the full width less the box margins (14 a side) and the
        // 1 px stroke on each side.
        assert_eq!(body_width, 800.0 - 30.0);
        assert!(body_top > 12.0, "below the box top margin and heading: {body_top}");
        // The panel leaves its 14 px gap after the box, so the next section does not touch it.
        assert!(after > body_top + 14.0, "{after} vs body at {body_top}");
    }
}
