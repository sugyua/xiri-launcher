//! An app's details page: a card that pops up in the middle of the window over a dimmed grid, with
//! arrows to the next and previous app and a click anywhere outside it to close. Hand-written copy
//! and screenshots come from `core::details`; the live facts (version, date, download size, release
//! notes) from the app's latest GitHub release.

use std::sync::Arc;
use xiri_launcher_core::xiri::AppInfo as CraftApp;

use egui::{Color32, CornerRadius, Id, Margin, Order, Rect, RichText, Sense, Stroke, Ui, emath::easing, pos2, vec2};
use xiri_launcher_core::details::AppDetails;
use xiri_launcher_core::platform::pick_asset;
use xiri_launcher_core::protocol::Command;

use crate::app::LauncherUi;
use crate::model::AppEntry;
use crate::theme::{self, Tokens, rgb, tint};
use crate::views::date_text;
use crate::widgets::{self, Glyph, Kind};

/// Screenshots are 8:5.
const SHOT_ASPECT: f32 = 0.625;
const PAD: f32 = theme::PAD;
/// As tall as the name, headline, "Like …" and version lines beside it, so the icon fills the row.
const ICON: f32 = 112.0;
/// The previous / next buttons over a picture.
const ARROW: f32 = 36.0;
const SLIDE_SECS: f32 = 0.22;
/// The width of the main button and its menu in the page's top, when the page is wide.
const ACTION_W: f32 = 300.0;

/// A details picture, as the backend has sent it.
pub(crate) enum Picture {
    /// Asked for, not here yet.
    Loading,
    Ready(Arc<[u8]>),
    /// Why it couldn't be had (offline, not published…).
    Failed(String),
}

impl Picture {
    pub(crate) fn from_result(result: Result<Vec<u8>, String>) -> Self {
        match result {
            Ok(bytes) => Self::Ready(bytes.into()),
            Err(why) => Self::Failed(why),
        }
    }
}

impl LauncherUi {
    /// Asks the backend for the pictures of `app`'s page that we don't have. Pictures that failed
    /// earlier are asked for again: opening the page is the "try again".
    fn request_pictures(&mut self, app: &str) {
        let Some(details) = AppDetails::by_id(app) else { return };
        let mut missing = false;
        for shot in details.shots {
            let key = (details.id.to_string(), shot.key.to_string());
            if !matches!(self.pictures.get(&key), Some(Picture::Ready(_) | Picture::Loading)) {
                self.pictures.insert(key, Picture::Loading);
                missing = true;
            }
        }
        if missing {
            self.send(Command::FetchScreenshots { app: details.id.to_string() });
        }
    }

    /// Why the picture couldn't be had, if that is what happened to it.
    fn failure(&self, app: &str, key: &str) -> Option<String> {
        match self.pictures.get(&(app.to_string(), key.to_string())) {
            Some(Picture::Failed(why)) => Some(why.clone()),
            _ => None,
        }
    }

    /// The picture to draw, once it has arrived.
    fn picture_source(&self, app: &str, key: &str) -> Option<egui::ImageSource<'static>> {
        match self.pictures.get(&(app.to_string(), key.to_string())) {
            Some(Picture::Ready(bytes)) => Some(egui::ImageSource::Bytes {
                uri: format!("bytes://screenshots/{app}/{key}.jpg").into(),
                bytes: egui::load::Bytes::Shared(bytes.clone()),
            }),
            _ => None,
        }
    }

    /// Draws the drawer for `self.detail`, sliding in and out. Call it every frame, after the
    /// main panels, so it covers them.
    pub(crate) fn details_drawer(&mut self, ctx: &egui::Context) {
        if let Some(id) = &self.detail
            && self.detail_shown.as_ref() != Some(id)
        {
            self.detail_shown = Some(id.clone());
            self.detail_shot = 0;
            self.detail_zoom = false;
            let app = id.clone();
            self.request_pictures(&app);
        }
        // Asked every frame, even while closed, so the first opening starts from 0 and slides.
        let open = self.detail.is_some();
        let slide = if self.reduce_motion { 0.0 } else { SLIDE_SECS };
        let k = ctx.animate_bool_with_time_and_easing(Id::new("details-slide"), open, slide, easing::cubic_out);
        let Some(id) = self.detail_shown.clone() else { return };
        let Some(details) = AppDetails::by_id(&id) else {
            self.xiri_details_drawer(ctx);
            return;
        };
        if k <= 0.0 && !open {
            self.detail_shown = None;
            return;
        }
        let Some(entry) = self.entry(&id).cloned() else { return };
        if !open {
            self.detail_zoom = false;
        }
        self.details_keys(ctx, details, open);

        let t = Tokens::get(ctx);
        // The whole window is the backdrop; the card sits in the middle and rises a little as it fades in.
        let area = ctx.content_rect();
        let width = (area.width() - 64.0).clamp(480.0, 1280.0).min((area.width() - 16.0).max(1.0));
        let height = (area.height() - 40.0).clamp(320.0, 1000.0).min((area.height() - 8.0).max(1.0));
        // Wide enough, the page reads in two columns: the pictures and the story, then the facts.
        let wide = width >= theme::PAGE_COLUMNS_FROM;
        let panel = Rect::from_center_size(area.center() + vec2(0.0, (1.0 - k) * 24.0), vec2(width, height));
        let (previous, next) = self.neighbour_apps(&id);
        self.details_scrim(ctx, area, k, &t);
        egui::Area::new(Id::new("details-drawer")).order(Order::Foreground).fixed_pos(panel.min).constrain(false).show(ctx, |ui| {
            ui.set_opacity(k.clamp(0.0, 1.0));
            let painter = ui.painter();
            painter.add(theme::shadow(&t).as_shape(panel, CornerRadius::ZERO));
            painter.rect_filled(panel, CornerRadius::ZERO, t.bg);
            painter.rect_stroke(panel, CornerRadius::ZERO, Stroke::new(1.0, t.line_strong), egui::StrokeKind::Inside);

            ui.set_min_size(panel.size());
            ui.set_max_size(panel.size());
            // A bar that stays on screen says there is more below the fold; in the app's colour.
            let page_visuals = crate::sheet::accent_scroll(ui, &t, t.app_ink(&entry.app));
            // One scroll position per app, so the next app opens at its top.
            egui::ScrollArea::vertical().id_salt(("details-scroll", id.clone())).auto_shrink([false, false]).show(ui, |ui| {
                // The bar's colours are for the bar alone.
                *ui.visuals_mut() = page_visuals;
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                self.details_hero(ui, &entry, details, &t, (previous.as_deref(), next.as_deref()), wide);
                egui::Frame::new().inner_margin(Margin::same(PAD as i8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let app_color = rgb(entry.app.color);
                    if wide && details.shots.is_empty() {
                        // No pictures to fill the left side: the story and features share it, and the
                        // release facts take the right, so neither side is left empty.
                        let gap = theme::COLUMN_GAP;
                        let total = ui.available_width();
                        let left_w = ((total - gap) * 0.58).floor();
                        let right_w = total - gap - left_w;
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(left_w);
                                ui.spacing_mut().item_spacing.y = 8.0;
                                for p in details.paragraphs() {
                                    ui.add(egui::Label::new(RichText::new(p).size(14.5).color(t.ink)).wrap());
                                }
                                ui.add_space(14.0);
                                features(ui, details, &entry.app, &t);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(right_w);
                                ui.spacing_mut().item_spacing.y = 8.0;
                                self.release_section(ui, &entry, details, &t, 2);
                            });
                        });
                    } else if wide {
                        let gap = theme::COLUMN_GAP;
                        let total = ui.available_width();
                        let left_w = ((total - gap) * 0.58).floor();
                        let right_w = total - gap - left_w;
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(left_w);
                                ui.spacing_mut().item_spacing.y = 8.0;
                                self.gallery(ui, details, &t, app_color);
                                ui.add_space(8.0);
                                for p in details.paragraphs() {
                                    ui.add(egui::Label::new(RichText::new(p).size(14.5).color(t.ink)).wrap());
                                }
                            });
                            ui.vertical(|ui| {
                                ui.set_width(right_w);
                                ui.spacing_mut().item_spacing.y = 8.0;
                                features(ui, details, &entry.app, &t);
                            });
                        });
                        // The release gets the full width under both columns, so neither column
                        // is left with an empty tail: its facts sit in one row of four.
                        ui.add_space(22.0);
                        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 11.0, t.hairline());
                        self.release_section(ui, &entry, details, &t, 4);
                    } else {
                        self.gallery(ui, details, &t, app_color);
                        ui.add_space(8.0);
                        for p in details.paragraphs() {
                            ui.add(egui::Label::new(RichText::new(p).size(14.5).color(t.ink)).wrap());
                        }
                        ui.add_space(14.0);
                        features(ui, details, &entry.app, &t);
                        ui.add_space(14.0);
                        self.release_section(ui, &entry, details, &t, 2);
                    }
                });
            });
        });
        if self.detail_zoom && open {
            self.lightbox(ctx, details, &t);
        }
    }

    /// The apps before and after `id` in the order the grid shows them (wrapping round), among
    /// those that have a page.
    fn neighbour_apps(&self, id: &str) -> (Option<String>, Option<String>) {
        let mut ids: Vec<String> = self.visible_ids().into_iter().filter(|i| AppDetails::by_id(i).is_some()).collect();
        if !ids.iter().any(|item| item == id) {
            ids = xiri_launcher_core::SUITE.iter().map(|a| a.id.to_string()).filter(|i| AppDetails::by_id(i).is_some()).collect();
        }
        let Some(at) = ids.iter().position(|i| i == id) else { return (None, None) };
        if ids.len() < 2 {
            return (None, None);
        }
        let n = ids.len();
        let around = |i: usize| ids.get(i % n).map(|s| (*s).to_string());
        (around(at + n - 1), around(at + 1))
    }

    /// Esc closes the enlarged picture first, then the drawer; ← and → flip through the pictures.
    /// Nothing happens under a dialog, and the arrows leave a text field alone.
    fn details_keys(&mut self, ctx: &egui::Context, details: &AppDetails, open: bool) {
        if !open || self.dialog.is_some() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.detail_zoom {
                self.detail_zoom = false;
            } else {
                self.detail = None;
            }
        }
        let shots = details.shots.len();
        if shots > 1 && !ctx.egui_wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.flip_shot(shots, true);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.flip_shot(shots, false);
            }
        }
    }

    /// Moves to the next (or previous) of `count` pictures, wrapping around.
    fn flip_shot(&mut self, count: usize, forward: bool) {
        if count < 2 {
            return;
        }
        let at = self.detail_shot.min(count - 1);
        self.detail_shot = if forward { (at + 1) % count } else { (at + count - 1) % count };
    }

    /// The page behind the drawer, dimmed (egui can't blur what is under a layer); a click on it closes the drawer.
    fn details_scrim(&mut self, ctx: &egui::Context, area: Rect, k: f32, t: &Tokens) {
        egui::Area::new(Id::new("details-scrim")).order(Order::Middle).fixed_pos(area.min).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(area.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::scrim(t, k));
            if resp.on_hover_cursor(egui::CursorIcon::Default).clicked() {
                self.detail = None;
            }
        });
    }

    /// The drawer's top: a wash of the app's colour under a 2 px rule, the close button, the name,
    /// version and main button, and the app's links.
    fn details_hero(&mut self, ui: &mut Ui, entry: &AppEntry, details: &AppDetails, t: &Tokens, around: (Option<&str>, Option<&str>), wide: bool) {
        let app = &entry.app;
        let app_color = rgb(app.color);
        let status = entry.status(self.platform, self.caps.manage_apps);
        let hero = egui::Frame::new().fill(tint(app_color, if t.dark { 0.09 } else { 0.07 })).inner_margin(Margin::same(PAD as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::hud(ui, tl!("App details"), t.faint);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::glyph_button(ui, Glyph::Close, tl!("Close (Esc)")).clicked() {
                        self.detail = None;
                    }
                    // Right to left: next, then previous, so they read as a pair before the close.
                    if let (_, Some(next)) = around
                        && step_button(ui, false, tl!("Next app"), t)
                    {
                        self.detail = Some(next.to_string());
                    }
                    if let (Some(previous), _) = around
                        && step_button(ui, true, tl!("Previous app"), t)
                    {
                        self.detail = Some(previous.to_string());
                    }
                });
            });
            ui.add_space(10.0);
            let hero_w = ui.available_width();
            ui.horizontal(|ui| {
                if let Some(icon) = crate::icons::app(&app.id) {
                    ui.add(egui::Image::new(icon).fit_to_exact_size(vec2(ICON, ICON)));
                }
                ui.add_space(8.0);
                // Beside the buttons when the page is wide: the text keeps what they leave.
                let text_w = if wide { (hero_w - ICON - 16.0 - ACTION_W - 24.0).max(200.0) } else { (hero_w - ICON - 16.0).max(40.0) };
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    widgets::wordmark(ui, app, theme::PAGE_TITLE);
                    ui.add(egui::Label::new(RichText::new(details.headline).size(15.0).color(t.ink)).wrap());
                    // "Version 0.5.0 · Oct 8, 2026", or the installed-versus-latest line.
                    let version = crate::views::version_line(entry, &status);
                    if !version.trim().is_empty() {
                        ui.label(RichText::new(version).size(12.5).color(t.muted));
                    }
                });
                if wide {
                    // The main button and its menu, at the right, level with the name.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.allocate_ui_with_layout(vec2(ACTION_W, theme::CONTROL_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            self.actions_in(ui, entry, &status, ACTION_W, false);
                        });
                    });
                }
            });
            ui.add_space(14.0);
            // The menu leaves out the links: they are the buttons right below.
            if !wide {
                let row_w = ui.available_width();
                ui.horizontal(|ui| self.actions_in(ui, entry, &status, row_w, false));
            }
            link_buttons(ui, app);
        });
        let r = hero.response.rect;
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 2.0)), CornerRadius::ZERO, app_color);
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, t.hairline());
    }

    /// The facts of the latest release in cells, then its notes.
    fn release_section(&self, ui: &mut Ui, entry: &AppEntry, details: &AppDetails, t: &Tokens, per_row: usize) {
        widgets::eyebrow(ui, "02", tl!("Latest release"));
        ui.add_space(4.0);
        let Some(r) = entry.release() else {
            ui.label(RichText::new(tl!("No release published yet")).color(t.muted));
            return;
        };
        let size = self.platform.and_then(|p| {
            let stems: Vec<&str> = entry.app.stems().collect();
            pick_asset(r, &stems, p, p.default_kinds()).map(|(a, _)| widgets::human_bytes(a.size))
        });
        let facts: Vec<(&str, String)> = [
            (tl!("Version"), Some(r.version.as_ref().map_or_else(|| r.tag.clone(), |v| v.to_string()))),
            (tl!("Released"), r.published_at.map(date_text)),
            (tl!("Download"), size),
            (tl!("Platforms"), Some(details.platforms.to_string())),
        ]
        .into_iter()
        .filter_map(|(label, value)| value.map(|v| (label, v)))
        .collect();
        for pair in facts.chunks(per_row) {
            ui.columns(per_row, |cols| {
                for (col, (label, value)) in cols.iter_mut().zip(pair) {
                    egui::Frame::new().stroke(t.hairline()).inner_margin(theme::BOX_MARGIN).show(col, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 2.0;
                        widgets::hud(ui, label, t.faint);
                        ui.add(egui::Label::new(RichText::new(value).size(14.0).color(t.ink_strong)).wrap());
                    });
                }
            });
        }
        ui.add_space(8.0);
        crate::notes::show(ui, &r.notes);
    }

    /// The current screenshot, large, over the whole window; ‹ › flip through them, a click or Esc closes it.
    fn lightbox(&mut self, ctx: &egui::Context, details: &AppDetails, t: &Tokens) {
        let count = details.shots.len();
        let at = self.detail_shot.min(count.saturating_sub(1));
        let Some(shot) = details.shots.get(at) else {
            self.detail_zoom = false;
            return;
        };
        let src = self.picture_source(details.id, shot.key);
        let failed = self.failure(details.id, shot.key);
        let full = ctx.content_rect();
        egui::Area::new(Id::new("details-lightbox")).order(Order::Tooltip).fixed_pos(full.min).show(ctx, |ui| {
            let (rect, backdrop) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::backdrop());
            // As large as the window allows, but no larger than 1400 points: the files are 1200 px wide.
            let room = rect.shrink2(vec2(112.0, 96.0));
            let w = room.width().min(room.height() / SHOT_ASPECT).clamp(1.0, 1400.0);
            let pic = Rect::from_center_size(rect.center(), vec2(w, w * SHOT_ASPECT));
            match src {
                Some(src) => egui::Image::new(src).paint_at(ui, pic),
                // Flipped to a picture that hasn't arrived: the same frame, saying so.
                None => placeholder(ui, pic, Id::new("lightbox-placeholder"), failed.as_deref(), t, true),
            }
            ui.painter().rect_stroke(pic, CornerRadius::ZERO, Stroke::new(1.0, theme::backdrop_ink(40)), egui::StrokeKind::Outside);
            let caption = if count > 1 { format!("{} · {}/{count}", shot.caption, at + 1) } else { shot.caption.to_string() };
            let ink = theme::backdrop_ink(190);
            let galley = widgets::hud_galley(ui, &caption, ink);
            let caption_at = pos2(rect.center().x - galley.size().x / 2.0, pic.bottom() + 14.0);
            ui.painter().galley(caption_at, galley, ink);

            if count > 1 {
                let y = pic.center().y - ARROW / 2.0;
                let prev = Rect::from_min_size(pos2(pic.left() - 16.0 - ARROW, y), vec2(ARROW, ARROW));
                let next = Rect::from_min_size(pos2(pic.right() + 16.0, y), vec2(ARROW, ARROW));
                if arrow_button(ui, prev, Id::new("zoom-prev"), true, tl!("Previous picture (←)"), t) {
                    self.flip_shot(count, false);
                }
                if arrow_button(ui, next, Id::new("zoom-next"), false, tl!("Next picture (→)"), t) {
                    self.flip_shot(count, true);
                }
            }
            let close =
                Rect::from_min_size(pos2(rect.right() - 16.0 - theme::CONTROL_H, rect.top() + 16.0), vec2(theme::CONTROL_H, theme::CONTROL_H));
            let mut done = backdrop.clicked();
            ui.scope_builder(egui::UiBuilder::new().max_rect(close), |ui| {
                done |= widgets::glyph_button(ui, Glyph::Close, tl!("Close (Esc)")).clicked();
            });
            if done {
                self.detail_zoom = false;
            }
        });
    }

    /// The lead screenshot, its caption, and a row of thumbnails to switch between them. A picture
    /// that hasn't arrived is a frame of the same size saying so, so nothing moves when it does.
    fn gallery(&mut self, ui: &mut Ui, details: &AppDetails, t: &Tokens, app_color: Color32) {
        let Some(&current) = details.shots.get(self.detail_shot).or(details.shots.first()) else { return };
        let w = ui.available_width();
        let pic = match self.picture_source(details.id, current.key) {
            Some(lead) => {
                let image = ui.add(egui::Image::new(lead).fit_to_exact_size(vec2(w, w * SHOT_ASPECT)).sense(Sense::click()));
                image.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tl!("Enlarge picture")));
                let rect = image.rect;
                // The arrows below are added after the picture, so they keep their own clicks.
                if image.on_hover_cursor(egui::CursorIcon::ZoomIn).on_hover_text(tl!("Click to enlarge")).clicked() {
                    self.detail_zoom = true;
                }
                rect
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(vec2(w, w * SHOT_ASPECT), Sense::hover());
                let failed = self.failure(details.id, current.key);
                placeholder(ui, rect, Id::new("lead-placeholder"), failed.as_deref(), t, false);
                rect
            }
        };
        ui.painter().rect_stroke(pic, CornerRadius::ZERO, t.hairline(), egui::StrokeKind::Inside);
        let count = details.shots.len();
        if count < 2 {
            widgets::hud(ui, current.caption, t.faint);
            return;
        }
        // Previous and next, over the sides of the picture.
        let y = pic.center().y - ARROW / 2.0;
        let prev = Rect::from_min_size(pos2(pic.left() + 10.0, y), vec2(ARROW, ARROW));
        let next = Rect::from_min_size(pos2(pic.right() - 10.0 - ARROW, y), vec2(ARROW, ARROW));
        if arrow_button(ui, prev, Id::new("shot-prev"), true, tl!("Previous picture (←)"), t) {
            self.flip_shot(count, false);
        }
        if arrow_button(ui, next, Id::new("shot-next"), false, tl!("Next picture (→)"), t) {
            self.flip_shot(count, true);
        }
        widgets::hud(ui, &format!("{} · {}/{count}", current.caption, self.detail_shot.min(count - 1) + 1), t.faint);
        let gap = 8.0;
        let thumb_w = ((w - gap * (count as f32 - 1.0)) / count as f32).floor().max(1.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, shot) in details.shots.iter().enumerate() {
                let selected = i == self.detail_shot;
                let size = vec2(thumb_w, thumb_w * SHOT_ASPECT);
                let resp = match self.picture_source(details.id, shot.key) {
                    Some(src) => ui.add(egui::Image::new(src).fit_to_exact_size(size).sense(Sense::click())),
                    // Too small for words: a blank frame, still there to pick.
                    None => {
                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
                        resp
                    }
                };
                // The other pictures sit under a veil of the page's own background (a little lighter on hover):
                // they fade toward the page, not toward grey, in both themes.
                if !selected {
                    let veil = if resp.hovered() { 0.25 } else { 0.55 };
                    ui.painter().rect_filled(resp.rect, CornerRadius::ZERO, t.bg.gamma_multiply(veil));
                }
                let stroke = if selected { Stroke::new(2.0, app_color) } else { t.hairline() };
                ui.painter().rect_stroke(resp.rect, CornerRadius::ZERO, stroke, egui::StrokeKind::Inside);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(shot.caption).clicked() {
                    self.detail_shot = i;
                }
            }
        });
    }
}

/// What stands in for a picture that isn't here: a frame of the picture's size saying why. `failed`
/// is the reason the picture couldn't be had; without one it is still on its way.
fn placeholder(ui: &mut Ui, rect: Rect, id: Id, failed: Option<&str>, t: &Tokens, over_backdrop: bool) {
    let text = if failed.is_some() { tl!("Pictures couldn't be loaded. Reopen this page to try again.") } else { tl!("Loading pictures…") };
    ui.painter().rect_filled(rect, CornerRadius::ZERO, if over_backdrop { theme::backdrop_panel() } else { t.sunken });
    let ink = if over_backdrop { theme::backdrop_ink(190) } else { t.faint };
    let galley = ui.painter().layout(text.to_string(), egui::FontId::proportional(13.5), ink, (rect.width() - 32.0).max(1.0));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
    let resp = ui.interact(rect, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    if let Some(why) = failed {
        resp.on_hover_text(why);
    }
}

/// A square header-style button with a chevron: previous (`left`) or next app. True when clicked.
fn step_button(ui: &mut Ui, left: bool, tip: &str, t: &Tokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(theme::CONTROL_H, theme::CONTROL_H), Sense::click());
    let (fill, ink) = if resp.hovered() { (t.invert_bg, t.invert_fg) } else { (Color32::TRANSPARENT, t.muted) };
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::ZERO, fill, t.hairline(), egui::StrokeKind::Inside);
    let (c, s) = (rect.center(), if left { -1.0 } else { 1.0 });
    painter.add(egui::Shape::line(
        vec![pos2(c.x - s * 3.0, c.y - 5.5), pos2(c.x + s * 3.0, c.y), pos2(c.x - s * 3.0, c.y + 5.5)],
        Stroke::new(1.75, ink),
    ));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// The app's links as a row of buttons each as wide as its label; the ↗ says each opens the
/// browser, like the links on the cards.
fn link_buttons(ui: &mut Ui, app: &CraftApp) {
    let links = [(tl!("Website"), app.website()), (tl!("GitHub"), app.repo_url()), (tl!("Releases"), app.releases_url())];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (label, url) in links {
            if widgets::button(ui, &format!("{label} ↗"), Kind::Secondary, 0.0).on_hover_text(url.as_str()).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
    });
}

/// The numbered feature cells.
fn features(ui: &mut Ui, details: &AppDetails, app: &CraftApp, t: &Tokens) {
    widgets::eyebrow(ui, "01", tl!("Features"));
    ui.add_space(4.0);
    for (i, f) in details.features.iter().enumerate() {
        egui::Frame::new().stroke(t.hairline()).inner_margin(theme::BOX_MARGIN).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.horizontal(|ui| {
                widgets::hud(ui, &format!("{:02}", i + 1), t.app_ink(app));
                ui.label(RichText::new(f.title).size(15.0).family(theme::semibold()).color(t.ink_strong));
            });
            ui.add(egui::Label::new(RichText::new(f.text).size(13.5).color(t.muted)).wrap());
        });
    }
}

/// A square button with a chevron, drawn over a picture: opaque enough to read on any image,
/// inverted on hover like the site's outlined buttons. True when clicked.
fn arrow_button(ui: &mut Ui, rect: Rect, id: Id, left: bool, tip: &str, t: &Tokens) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let (fill, ink) = if resp.hovered() { (t.invert_bg, t.invert_fg) } else { (t.bg.gamma_multiply(0.92), t.ink) };
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::ZERO, fill, Stroke::new(1.0, t.line_strong), egui::StrokeKind::Inside);
    let (c, s) = (rect.center(), if left { -1.0 } else { 1.0 });
    let points = vec![pos2(c.x - s * 3.5, c.y - 6.0), pos2(c.x + s * 3.5, c.y), pos2(c.x - s * 3.5, c.y + 6.0)];
    painter.add(egui::Shape::line(points, Stroke::new(1.75, ink)));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use xiri_launcher_core::protocol::{Backend, Capabilities, Event};

    use super::*;
    use crate::app::Dialog;
    use crate::settings::Settings;

    struct FakeBackend(Rc<RefCell<Vec<Command>>>);
    impl Backend for FakeBackend {
        fn send(&mut self, command: Command) {
            self.0.borrow_mut().push(command);
        }
        fn poll(&mut self) -> Vec<Event> {
            Vec::new()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { manage_apps: true, reveal_label: "Show", self_update: false }
        }
        fn platform(&self) -> Option<xiri_launcher_core::Platform> {
            None
        }
        fn now(&self) -> i64 {
            0
        }
    }

    fn launcher(sent: Rc<RefCell<Vec<Command>>>) -> LauncherUi {
        let ctx = egui::Context::default();
        let settings = Settings { language: "en".into(), notify: false, ..Default::default() };
        LauncherUi::new(&ctx, Box::new(FakeBackend(sent)), settings)
    }

    /// The page draws in the launcher's font families; install them on the first frame
    /// (set_fonts applies from the next frame) and draw nothing until they are bound.
    fn fonts_ready(ui: &Ui) -> bool {
        let id = egui::Id::new("details-test-fonts");
        if ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
            true
        } else {
            theme::install_fonts(ui.ctx(), None);
            ui.ctx().data_mut(|d| d.insert_temp(id, true));
            false
        }
    }


    /// One key press in the next frame, as the platform sends it.
    fn press(h: &mut Harness<'_, Option<LauncherUi>>, key: egui::Key) {
        h.event(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    }

    #[test]
    fn picture_from_result_keeps_bytes_or_the_reason() {
        match Picture::from_result(Ok(vec![1, 2, 3])) {
            Picture::Ready(bytes) => assert_eq!(&*bytes, &[1, 2, 3]),
            _ => panic!("bytes are ready"),
        }
        match Picture::from_result(Err("offline".into())) {
            Picture::Failed(why) => assert_eq!(why, "offline"),
            _ => panic!("an error is a failure"),
        }
    }

    #[test]
    fn flip_shot_wraps_clamps_and_ignores_a_single_picture() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut ui = launcher(sent);
        ui.detail_shot = 0;
        ui.flip_shot(4, true);
        assert_eq!(ui.detail_shot, 1);
        ui.flip_shot(4, false);
        assert_eq!(ui.detail_shot, 0);
        ui.flip_shot(4, false);
        assert_eq!(ui.detail_shot, 3, "backwards from the first wraps to the last");
        ui.flip_shot(4, true);
        assert_eq!(ui.detail_shot, 0, "forwards from the last wraps to the first");
        // A stale index past the end is clamped before moving, not wrapped from nowhere.
        ui.detail_shot = 99;
        ui.flip_shot(4, true);
        assert_eq!(ui.detail_shot, 0);
        ui.detail_shot = 99;
        ui.flip_shot(4, false);
        assert_eq!(ui.detail_shot, 2);
        ui.detail_shot = 0;
        ui.flip_shot(1, true);
        ui.flip_shot(0, false);
        assert_eq!(ui.detail_shot, 0, "nothing to flip through");
    }

    #[test]
    fn request_pictures_asks_once_and_retries_only_what_failed() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut ui = launcher(sent.clone());
        let details = AppDetails::by_id("photocraft").expect("photocraft has a page");
        assert!(details.shots.len() > 1);

        ui.request_pictures("no-such-app");
        assert!(sent.borrow().is_empty(), "an app without a page asks for nothing");

        ui.request_pictures("photocraft");
        assert_eq!(*sent.borrow(), vec![Command::FetchScreenshots { app: "photocraft".into() }]);
        for shot in details.shots {
            assert!(matches!(ui.pictures.get(&("photocraft".into(), shot.key.into())), Some(Picture::Loading)));
        }
        // Opening the page again while they are on their way asks for nothing new.
        ui.request_pictures("photocraft");
        assert_eq!(sent.borrow().len(), 1);

        // One arrives, one fails: reopening retries the failure and leaves the rest alone.
        let (ready, failed) = (details.shots[0].key, details.shots[1].key);
        ui.pictures.insert(("photocraft".into(), ready.into()), Picture::Ready(vec![9].into()));
        ui.pictures.insert(("photocraft".into(), failed.into()), Picture::Failed("offline".into()));
        ui.request_pictures("photocraft");
        assert_eq!(sent.borrow().len(), 2, "the retry is one more ask");
        assert!(matches!(ui.pictures.get(&("photocraft".into(), ready.into())), Some(Picture::Ready(_))));
        assert!(matches!(ui.pictures.get(&("photocraft".into(), failed.into())), Some(Picture::Loading)));
    }

    #[test]
    fn failure_and_picture_source_read_the_picture_state() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut ui = launcher(sent);
        assert_eq!(ui.failure("photocraft", "demo"), None);
        assert!(ui.picture_source("photocraft", "demo").is_none());

        ui.pictures.insert(("photocraft".into(), "demo".into()), Picture::Loading);
        assert_eq!(ui.failure("photocraft", "demo"), None, "still on its way is not a failure");
        assert!(ui.picture_source("photocraft", "demo").is_none());

        ui.pictures.insert(("photocraft".into(), "demo".into()), Picture::Failed("offline".into()));
        assert_eq!(ui.failure("photocraft", "demo").as_deref(), Some("offline"));
        assert!(ui.picture_source("photocraft", "demo").is_none());

        ui.pictures.insert(("photocraft".into(), "demo".into()), Picture::Ready(vec![1, 2].into()));
        assert_eq!(ui.failure("photocraft", "demo"), None);
        match ui.picture_source("photocraft", "demo") {
            Some(egui::ImageSource::Bytes { uri, .. }) => {
                assert_eq!(format!("{uri}"), "bytes://screenshots/photocraft/demo.jpg");
            }
            _ => panic!("a ready picture is a bytes source"),
        }
    }

    #[test]
    fn neighbour_apps_wrap_round_the_pages_and_skip_unknown_apps() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let ui = launcher(sent);
        let ids: Vec<String> = ui.visible_ids().into_iter().filter(|i| AppDetails::by_id(i).is_some()).collect();
        assert!(ids.len() > 2, "the suite has several pages: {ids:?}");
        let (previous, next) = ui.neighbour_apps(&ids[0]);
        assert_eq!(previous.as_deref(), Some(ids[ids.len() - 1].as_str()), "before the first is the last");
        assert_eq!(next.as_deref(), Some(ids[1].as_str()));
        let (previous, next) = ui.neighbour_apps(&ids[ids.len() - 1]);
        assert_eq!(previous.as_deref(), Some(ids[ids.len() - 2].as_str()));
        assert_eq!(next.as_deref(), Some(ids[0].as_str()), "after the last is the first");
        assert_eq!(ui.neighbour_apps("no-such-app"), (None, None));
    }

    #[test]
    fn details_keys_close_the_zoom_first_then_the_drawer_and_flip_pictures() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut h = Harness::builder().with_size(vec2(600.0, 400.0)).build_ui_state(
            move |ui, state: &mut Option<LauncherUi>| {
                if state.is_none() {
                    *state = Some(launcher(sent.clone()));
                }
                let launcher = state.as_mut().unwrap();
                let details = AppDetails::by_id("photocraft").unwrap();
                launcher.details_keys(ui.ctx(), details, true);
            },
            None,
        );
        h.run_steps(2);
        let launcher = h.state_mut().as_mut().unwrap();
        launcher.detail = Some("photocraft".into());
        launcher.detail_zoom = true;
        launcher.detail_shot = 0;

        press(&mut h, egui::Key::ArrowRight);
        h.run_steps(1);
        assert_eq!(h.state().as_ref().unwrap().detail_shot, 1);
        press(&mut h, egui::Key::ArrowLeft);
        h.run_steps(1);
        assert_eq!(h.state().as_ref().unwrap().detail_shot, 0);

        // Esc closes the enlarged picture first; the drawer stays.
        press(&mut h, egui::Key::Escape);
        h.run_steps(1);
        let launcher = h.state().as_ref().unwrap();
        assert!(!launcher.detail_zoom);
        assert_eq!(launcher.detail.as_deref(), Some("photocraft"));
        // A second Esc closes the drawer.
        press(&mut h, egui::Key::Escape);
        h.run_steps(1);
        assert!(h.state().as_ref().unwrap().detail.is_none());

        // Under a dialog the keys belong to the dialog.
        let launcher = h.state_mut().as_mut().unwrap();
        launcher.detail = Some("photocraft".into());
        launcher.dialog = Some(Dialog::Settings);
        press(&mut h, egui::Key::Escape);
        h.run_steps(1);
        assert_eq!(h.state().as_ref().unwrap().detail.as_deref(), Some("photocraft"));
    }

    #[test]
    fn step_arrow_and_placeholder_draw_and_report_clicks() {
        let mut h = Harness::builder().with_size(vec2(600.0, 300.0)).build_ui_state(
            |ui, clicks: &mut Vec<&'static str>| {
                if !fonts_ready(ui) {
                    return;
                }
                let t = Tokens::DARK;
                ui.horizontal(|ui| {
                    if step_button(ui, true, "Prev app", &t) {
                        clicks.push("prev");
                    }
                    if step_button(ui, false, "Next app", &t) {
                        clicks.push("next");
                    }
                });
                let rect = Rect::from_min_size(pos2(10.0, 80.0), vec2(ARROW, ARROW));
                if arrow_button(ui, rect, Id::new("test-arrow"), false, "After", &t) {
                    clicks.push("arrow");
                }
                placeholder(ui, Rect::from_min_size(pos2(10.0, 140.0), vec2(300.0, 60.0)), Id::new("test-loading"), None, &t, false);
                placeholder(
                    ui,
                    Rect::from_min_size(pos2(10.0, 210.0), vec2(300.0, 60.0)),
                    Id::new("test-failed"),
                    Some("offline"),
                    &t,
                    true,
                );
            },
            Vec::new(),
        );
        h.run_steps(2);
        assert_eq!(h.get_by_label("Prev app").rect().height(), theme::CONTROL_H);
        h.get_by_label("Next app").click();
        h.run_steps(1);
        h.get_by_label("After").click();
        h.run_steps(1);
        assert_eq!(*h.state(), vec!["next", "arrow"]);
    }

    #[test]
    fn link_buttons_and_features_show_the_apps_links_and_feature_cells() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let ui = launcher(sent);
        let app = ui.entries[0].app.clone();
        let details = AppDetails::by_id("photocraft").unwrap();
        let first_title = details.features[0].title;
        let mut h = Harness::builder().with_size(vec2(700.0, 500.0)).build_ui_state(
            move |ui, _: &mut ()| {
                if !fonts_ready(ui) {
                    return;
                }
                link_buttons(ui, &app);
                features(ui, details, &app, &Tokens::DARK);
            },
            (),
        );
        h.run_steps(2);
        // Website, GitHub and Releases, each marked as opening the browser.
        assert_eq!(h.query_all_by_label_contains("↗").count(), 3);
        h.get_by_label_contains(first_title);
    }
}
