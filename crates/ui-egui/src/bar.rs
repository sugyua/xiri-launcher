//! Controls for the toolbar row: the grid/table switch drawn as two icons, and the refresh button.
//!
//! Invariants: every colour comes from [`Tokens`]; the icons are drawn with the painter, so no
//! font or image has to carry them; nothing here owns state, the caller passes the value in.

use egui::{CornerRadius, Rect, Sense, Ui, vec2};

use crate::settings::ViewMode;
use crate::theme::{self, Tokens};

/// Grid and table as two square icons in one hairline box; the chosen one is inverted. In a
/// right-to-left parent they still read grid, then table.
pub fn view_toggle(ui: &mut Ui, view: &mut ViewMode, tips: [&str; 2]) {
    let t = Tokens::get(ui.ctx());
    let rtl = ui.layout().prefer_right_to_left();
    let mut modes = [(ViewMode::Grid, tips[0]), (ViewMode::Table, tips[1])];
    if rtl {
        modes.reverse();
    }
    let mut rects = Vec::with_capacity(2);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (mode, tip) in modes {
            let on = *view == mode;
            let (rect, resp) = ui.allocate_exact_size(vec2(theme::CONTROL_H, theme::CONTROL_H), Sense::click());
            let (fill, ink) = match (on, resp.hovered()) {
                (true, _) => (t.invert_bg, t.invert_fg),
                (false, true) => (t.sunken, t.ink_strong),
                (false, false) => (egui::Color32::TRANSPARENT, t.muted),
            };
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::ZERO, fill);
            let c = rect.center();
            match mode {
                ViewMode::Grid => {
                    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        p.rect_filled(Rect::from_center_size(c + vec2(dx * 3.75, dy * 3.75), vec2(6.0, 6.0)), CornerRadius::ZERO, ink);
                    }
                }
                ViewMode::Table => {
                    for dy in [-5.0, 0.0, 5.0] {
                        p.rect_filled(Rect::from_center_size(c + vec2(0.0, dy), vec2(15.0, 2.5)), CornerRadius::ZERO, ink);
                    }
                }
            }
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, tip));
            if resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *view = mode;
            }
            rects.push(rect);
        }
    });
    if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
        let p = ui.painter();
        p.rect_stroke(first.union(*last), CornerRadius::ZERO, t.hairline(), egui::StrokeKind::Inside);
        for r in rects.iter().skip(1) {
            let x = if rtl { r.right() } else { r.left() };
            p.vline(x, first.top()..=first.bottom(), t.hairline());
        }
    }
}

/// The refresh control: a square in the same hairline box as the grid/table switch, and lit the
/// same way on hover (sunken; the switch keeps inverted for the chosen view). While `busy` it shows
/// a spinner and ignores clicks.
pub fn refresh_button(ui: &mut Ui, tip: &str, busy: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(theme::CONTROL_H, theme::CONTROL_H), if busy { Sense::hover() } else { Sense::click() });
    let hovered = resp.hovered() && !busy;
    let p = ui.painter();
    if hovered {
        p.rect_filled(rect, CornerRadius::ZERO, t.sunken);
    }
    p.rect_stroke(rect, CornerRadius::ZERO, t.hairline(), egui::StrokeKind::Inside);
    if busy {
        egui::Spinner::new().size(16.0).color(t.muted).paint_at(ui, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)));
    } else {
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "\u{27f3}",
            egui::FontId::proportional(17.0),
            if hovered { t.ink_strong } else { t.muted },
        );
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !busy, tip));
    let resp = resp.on_hover_text(tip);
    if busy { resp } else { resp.on_hover_cursor(egui::CursorIcon::PointingHand) }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;

    #[test]
    fn view_toggle_is_two_adjacent_squares_and_clicking_switches() {
        let mut h = Harness::builder().with_size(vec2(300.0, 100.0)).build_ui_state(
            |ui, view: &mut ViewMode| {
                ui.horizontal(|ui| view_toggle(ui, view, ["Cards", "Table"]));
            },
            ViewMode::Grid,
        );
        h.run_steps(2);
        let cards = h.get_by_label("Cards").rect();
        let table = h.get_by_label("Table").rect();
        assert_eq!((cards.width(), cards.height()), (theme::CONTROL_H, theme::CONTROL_H));
        assert_eq!((table.width(), table.height()), (theme::CONTROL_H, theme::CONTROL_H));
        // One hairline box: grid first, table flush against it, same row.
        assert_eq!(table.left(), cards.right());
        assert_eq!(table.top(), cards.top());

        h.get_by_label("Table").click();
        h.run_steps(2);
        assert_eq!(*h.state(), ViewMode::Table);
        // Clicking the chosen view again keeps it.
        h.get_by_label("Table").click();
        h.run_steps(2);
        assert_eq!(*h.state(), ViewMode::Table);
        h.get_by_label("Cards").click();
        h.run_steps(2);
        assert_eq!(*h.state(), ViewMode::Grid);
    }

    #[test]
    fn view_toggle_reads_grid_then_table_even_right_to_left() {
        let mut h = Harness::builder().with_size(vec2(300.0, 100.0)).build_ui_state(
            |ui, view: &mut ViewMode| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| view_toggle(ui, view, ["Cards", "Table"]));
            },
            ViewMode::Grid,
        );
        h.run_steps(2);
        let cards = h.get_by_label("Cards").rect();
        let table = h.get_by_label("Table").rect();
        assert!(cards.left() < table.left(), "grid still reads first: {cards:?} {table:?}");
        assert_eq!(table.left(), cards.right());
        h.get_by_label("Table").click();
        h.run_steps(2);
        assert_eq!(*h.state(), ViewMode::Table);
    }

    #[test]
    fn refresh_button_reports_clicks_only_when_not_busy() {
        // (busy, clicks reported to the caller)
        let mut h = Harness::builder().with_size(vec2(300.0, 100.0)).build_ui_state(
            |ui, state: &mut (bool, u32)| {
                if refresh_button(ui, "Refresh", state.0).clicked() {
                    state.1 += 1;
                }
            },
            (false, 0),
        );
        h.run_steps(2);
        let rect = h.get_by_label("Refresh").rect();
        assert_eq!((rect.width(), rect.height()), (theme::CONTROL_H, theme::CONTROL_H));
        h.get_by_label("Refresh").click();
        h.run_steps(2);
        assert_eq!(h.state().1, 1);

        // While busy it shows the spinner and ignores clicks.
        h.state_mut().0 = true;
        h.run_steps(2);
        h.get_by_label("Refresh").click();
        h.run_steps(2);
        assert_eq!(h.state().1, 1);

        h.state_mut().0 = false;
        h.run_steps(2);
        h.get_by_label("Refresh").click();
        h.run_steps(2);
        assert_eq!(h.state().1, 2);
    }

    #[test]
    fn selected_and_busy_states_are_exposed_to_assistive_tech() {
        // The inverted square and the spinner are visual only; the accesskit tree has to carry
        // the same facts, or a screen reader cannot tell the chosen view or a busy refresh.
        // egui maps WidgetInfo::selected onto the toggled state, not is_selected.
        let mut h = Harness::builder().with_size(vec2(300.0, 100.0)).build_ui_state(
            |ui, state: &mut (ViewMode, bool)| {
                ui.horizontal(|ui| {
                    view_toggle(ui, &mut state.0, ["Cards", "Table"]);
                    refresh_button(ui, "Refresh", state.1);
                });
            },
            (ViewMode::Grid, false),
        );
        h.run_steps(2);
        assert_eq!(h.get_by_label("Cards").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
        assert_eq!(h.get_by_label("Table").accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
        assert!(!h.get_by_label("Refresh").accesskit_node().is_disabled());

        h.get_by_label("Table").click();
        h.state_mut().1 = true;
        h.run_steps(2);
        assert_eq!(h.get_by_label("Cards").accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
        assert_eq!(h.get_by_label("Table").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
        assert!(h.get_by_label("Refresh").accesskit_node().is_disabled());
    }
}
