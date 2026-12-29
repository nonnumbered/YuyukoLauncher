use crate::launcher::{launch_entry, open_folder, scan_directory_for_games, LaunchMode, RunningProcess};
use crate::model::{
    format_playtime, format_relative_time, now_unix, FilterTab, GameEntry, GameKind,
    LauncherConfig, SortMode, ThemeVariant, ViewMode,
};
use crate::theme::{
    apply_egui_style, draw_pill, paint_backdrop, paint_game_banner_art, paint_play_triangle,
    paint_star_icon, paint_ui_icon, paint_window_control_icon, paint_yuyuko_crest, semibold_font,
    Palette, SakuraField,
};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect,
    ResizeDirection, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct Toast {
    message: String,
    is_error: bool,
    expires_at: Instant,
}

#[derive(Default)]
struct CustomGameDraft {
    code: String,
    title: String,
    subtitle: String,
    japanese_title: String,
    year: String,
    description: String,
    exe_path: String,
    tags: String,
}

pub struct YuyukoLauncherApp {
    config: LauncherConfig,
    sakura: SakuraField,
    filter_tab: FilterTab,
    search_query: String,
    show_settings: bool,
    show_add_modal: bool,
    show_detail_drawer: bool,
    edit_mode: bool,
    custom_draft: CustomGameDraft,
    running: Vec<RunningProcess>,
    toast: Option<Toast>,
    last_time: Instant,
    elapsed: f32,
}

impl YuyukoLauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = LauncherConfig::load();
        crate::theme::load_windows_fonts(&cc.egui_ctx);
        let palette = Palette::for_variant(config.theme);
        apply_egui_style(&cc.egui_ctx, &palette);

        Self {
            config,
            sakura: SakuraField::default(),
            filter_tab: FilterTab::All,
            search_query: String::new(),
            show_settings: false,
            show_add_modal: false,
            show_detail_drawer: true,
            edit_mode: false,
            custom_draft: CustomGameDraft {
                code: "FAN".to_string(),
                year: "2025".to_string(),
                ..Default::default()
            },
            running: Vec::new(),
            toast: None,
            last_time: Instant::now(),
            elapsed: 0.0,
        }
    }

    fn push_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(if is_error { 5 } else { 3 }),
        });
    }

    fn save_config(&mut self) {
        if let Err(err) = self.config.save() {
            self.push_toast(err, true);
        }
    }

    fn poll_running_processes(&mut self) {
        let mut finished = Vec::new();
        let mut idx = 0;
        while idx < self.running.len() {
            match self.running[idx].child.try_wait() {
                Ok(Some(_status)) => {
                    finished.push(self.running.swap_remove(idx));
                }
                Ok(None) => {
                    idx += 1;
                }
                Err(_) => {
                    finished.push(self.running.swap_remove(idx));
                }
            }
        }

        if !finished.is_empty() {
            for proc_info in finished {
                let played_secs = proc_info.started_at.elapsed().as_secs();
                if let Some(game) = self.config.games.iter_mut().find(|g| g.id == proc_info.game_id) {
                    game.total_play_secs = game.total_play_secs.saturating_add(played_secs);
                }
                self.push_toast(
                    format!(
                        "{} closed ({} this session)",
                        proc_info.game_title,
                        format_playtime(played_secs)
                    ),
                    false,
                );
            }
            self.save_config();
        }
    }

    fn is_running(&self, game_id: &str) -> bool {
        self.running.iter().any(|r| r.game_id == game_id)
    }

    fn trigger_launch(&mut self, game_id: &str, mode: LaunchMode) {
        let Some(entry) = self.config.games.iter().find(|g| g.id == game_id).cloned() else {
            return;
        };

        let result = launch_entry(
            &entry,
            mode,
            self.config.thcrap_loader_path.as_deref(),
            &self.config.thcrap_config_name,
        );

        match result {
            Ok(maybe_proc) => {
                if let Some(proc_info) = maybe_proc {
                    if let Some(game) = self.config.games.iter_mut().find(|g| g.id == game_id) {
                        game.play_count = game.play_count.saturating_add(1);
                        game.last_played_unix = Some(now_unix());
                    }
                    self.running.push(proc_info);
                    self.save_config();
                    self.push_toast(format!("Launching {}...", entry.title), false);
                } else {
                    self.push_toast(format!("Opened custom.exe for {}", entry.code), false);
                }
            }
            Err(err) => self.push_toast(err, true),
        }
    }

    fn browse_exe_for_game(&mut self, game_id: &str) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Select Touhou Game Executable")
            .add_filter("Executable", &["exe"])
            .pick_file()
        {
            let path_str = path.to_string_lossy().to_string();
            let mut found_custom = false;
            if let Some(game) = self.config.games.iter_mut().find(|g| g.id == game_id) {
                game.exe_path = Some(path_str);
                if let Some(dir) = path.parent() {
                    let custom = dir.join("custom.exe");
                    if custom.is_file() {
                        game.custom_exe_path = Some(custom.to_string_lossy().to_string());
                        found_custom = true;
                    }
                    let vpatch = dir.join("vpatch.exe");
                    if vpatch.is_file() {
                        game.vpatch_path = Some(vpatch.to_string_lossy().to_string());
                    }
                }
            }
            self.save_config();
            if found_custom {
                self.push_toast("Linked game executable (and detected custom.exe)!", false);
            } else {
                self.push_toast("Linked game executable!", false);
            }
        }
    }

    fn run_folder_scan(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select Folder Containing Touhou Games")
            .pick_folder()
        {
            let summary = scan_directory_for_games(&folder, &mut self.config.games);
            let folder_str = folder.to_string_lossy().to_string();
            if !self.config.scan_directories.contains(&folder_str) {
                self.config.scan_directories.push(folder_str);
            }
            self.save_config();
            self.push_toast(
                format!(
                    "Scanned {} exes: {} newly linked, {} updated.",
                    summary.exes_scanned, summary.newly_linked, summary.updated
                ),
                false,
            );
        }
    }

    fn filtered_game_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = self
            .config
            .games
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                if self.config.hide_unconfigured && !g.is_configured() {
                    return false;
                }
                g.matches_filter(self.filter_tab) && g.matches_query(&self.search_query)
            })
            .map(|(i, _)| i)
            .collect();

        match self.config.sort_mode {
            SortMode::SeriesOrder => {
                indices.sort_by_key(|&i| self.config.games[i].sort_order);
            }
            SortMode::Title => {
                indices.sort_by(|&a, &b| {
                    self.config.games[a]
                        .title
                        .to_lowercase()
                        .cmp(&self.config.games[b].title.to_lowercase())
                });
            }
            SortMode::MostPlayed => {
                indices.sort_by(|&a, &b| {
                    self.config.games[b]
                        .total_play_secs
                        .cmp(&self.config.games[a].total_play_secs)
                        .then_with(|| {
                            self.config.games[b]
                                .play_count
                                .cmp(&self.config.games[a].play_count)
                        })
                });
            }
            SortMode::RecentlyPlayed => {
                indices.sort_by(|&a, &b| {
                    self.config.games[b]
                        .last_played_unix
                        .unwrap_or(0)
                        .cmp(&self.config.games[a].last_played_unix.unwrap_or(0))
                        .then_with(|| {
                            self.config.games[a]
                                .sort_order
                                .cmp(&self.config.games[b].sort_order)
                        })
                });
            }
        }

        indices
    }

    fn render_custom_titlebar(&mut self, ctx: &egui::Context, p: &Palette) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let bar_h = 46.0;

        let total = self.config.games.len();
        let ready = self.config.games.iter().filter(|g| g.is_configured()).count();
        let running_count = self.running.len();

        let mut action_scan = false;
        let mut action_add = false;
        let mut action_theme = false;
        let mut action_settings = false;

        egui::TopBottomPanel::top("custom_titlebar")
            .exact_height(bar_h)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();

                let btn_w = 38.0;
                let win_controls_w = btn_w * 3.0 + 14.0;
                let tile_w = 196.0;
                let tile_right = rect.right() - win_controls_w - 8.0;
                let tile_left = (tile_right - tile_w).max(rect.left() + 260.0);

                // Seamless drag region across all open space in the top bar
                let drag_rect = Rect::from_min_max(
                    Pos2::new(
                        rect.left() + if is_maximized { 0.0 } else { 6.0 },
                        rect.top() + if is_maximized { 0.0 } else { 6.0 },
                    ),
                    Pos2::new(tile_left - 8.0, rect.bottom()),
                );

                let drag_resp = ui.interact(drag_rect, egui::Id::new("titlebar_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                }

                // Left crest + minimal title + subtle ready count (aligned with content margin)
                let cy = (rect.center().y + 1.0).round();
                let crest_center = Pos2::new(rect.left() + 28.0, cy);
                paint_yuyuko_crest(ui.painter(), crest_center, 11.5, self.elapsed, p);
                ui.painter().text(
                    Pos2::new(rect.left() + 48.0, cy),
                    Align2::LEFT_CENTER,
                    "Yuyuko",
                    semibold_font(15.0),
                    p.text_primary,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 108.0, cy),
                    Align2::LEFT_CENTER,
                    "白玉楼",
                    semibold_font(12.0),
                    p.pink_deep.gamma_multiply(0.85),
                );
                let count_str = if running_count > 0 {
                    format!("·  {ready}/{total} ready  ·  ● {running_count} running")
                } else {
                    format!("·  {ready}/{total} ready")
                };
                ui.painter().text(
                    Pos2::new(rect.left() + 154.0, cy),
                    Align2::LEFT_CENTER,
                    count_str,
                    FontId::proportional(12.0),
                    if running_count > 0 { p.running_gold } else { p.text_muted },
                );

                // Contrasting frosted tile for top-bar options (uniform height & baseline)
                let tile_h = 32.0;
                let tile_rect = Rect::from_min_size(
                    Pos2::new(tile_left.round(), (cy - tile_h * 0.5).round()),
                    Vec2::new((tile_right - tile_left).round(), tile_h),
                );
                ui.painter().rect_filled(
                    tile_rect,
                    CornerRadius::same(11),
                    p.panel_fill.gamma_multiply(0.84),
                );
                ui.painter().rect_stroke(
                    tile_rect,
                    CornerRadius::same(11),
                    Stroke::new(1.0, p.card_stroke.gamma_multiply(0.55)),
                    StrokeKind::Inside,
                );

                let inner_h = 26.0;
                let inner_y = (tile_rect.center().y - inner_h * 0.5).round();
                let hover_fill = if p.is_dark {
                    Color32::from_rgba_unmultiplied(125, 211, 252, 36)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 190)
                };

                let mut x = tile_rect.left() + 3.0;

                // Scan button
                let scan_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(56.0, inner_h));
                let scan_resp = ui.interact(scan_rect, egui::Id::new("tb_scan"), Sense::click())
                    .on_hover_text("Scan a folder for Touhou games");
                if scan_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(scan_rect, CornerRadius::same(8), hover_fill);
                }
                ui.painter().text(
                    Pos2::new(scan_rect.center().x.round(), scan_rect.center().y.round()),
                    Align2::CENTER_CENTER,
                    "Scan",
                    semibold_font(12.0),
                    p.blue_deep,
                );
                if scan_resp.clicked() {
                    action_scan = true;
                }
                x = scan_rect.right() + 2.0;

                // + Add button
                let add_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(62.0, inner_h));
                let add_resp = ui.interact(add_rect, egui::Id::new("tb_add"), Sense::click())
                    .on_hover_text("Add custom Touhou / fangame");
                if add_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(add_rect, CornerRadius::same(8), hover_fill);
                }
                ui.painter().text(
                    Pos2::new(add_rect.center().x.round(), add_rect.center().y.round()),
                    Align2::CENTER_CENTER,
                    "+ Add",
                    semibold_font(12.0),
                    p.text_primary,
                );
                if add_resp.clicked() {
                    action_add = true;
                }
                x = add_rect.right() + 4.0;

                // Faint divider inside tile
                ui.painter().line_segment(
                    [Pos2::new(x.round(), inner_y + 5.0), Pos2::new(x.round(), inner_y + inner_h - 5.0)],
                    Stroke::new(1.0, p.card_stroke.gamma_multiply(0.45)),
                );
                x += 5.0;

                // Theme vector icon button
                let theme_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                let theme_tip = if p.is_dark { "Switch to Day theme" } else { "Switch to Dusk theme" };
                let theme_resp = ui.interact(theme_rect, egui::Id::new("tb_theme"), Sense::click())
                    .on_hover_text(theme_tip);
                if theme_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(theme_rect, CornerRadius::same(8), hover_fill);
                }
                paint_ui_icon(
                    ui.painter(),
                    theme_rect.center(),
                    if p.is_dark { "sun" } else { "moon" },
                    if theme_resp.hovered() { p.text_primary } else { p.text_secondary },
                    false,
                );
                if theme_resp.clicked() {
                    action_theme = true;
                }
                x = theme_rect.right() + 2.0;

                // Settings vector icon button
                let set_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                let set_resp = ui.interact(set_rect, egui::Id::new("tb_settings"), Sense::click())
                    .on_hover_text("Settings");
                if set_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(set_rect, CornerRadius::same(8), hover_fill);
                }
                paint_ui_icon(
                    ui.painter(),
                    set_rect.center(),
                    "gear",
                    if set_resp.hovered() { p.text_primary } else { p.text_secondary },
                    false,
                );
                if set_resp.clicked() {
                    action_settings = true;
                }

                // Right-side custom window controls (minimize, maximize/restore, close)
                let btns = [
                    (0u8, "win_min", rect.right() - btn_w * 3.0 - 8.0),
                    (if is_maximized { 2u8 } else { 1u8 }, "win_max", rect.right() - btn_w * 2.0 - 8.0),
                    (3u8, "win_close", rect.right() - btn_w - 8.0),
                ];

                for (kind, id_str, left_x) in btns {
                    let b_rect = Rect::from_min_size(
                        Pos2::new(left_x, (cy - 14.0).round()),
                        Vec2::new(btn_w - 4.0, 28.0),
                    );
                    let resp = ui.interact(b_rect, egui::Id::new(id_str), Sense::click());
                    let is_close = kind == 3;
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let fill = if is_close {
                            Color32::from_rgb(236, 90, 140)
                        } else if p.is_dark {
                            Color32::from_rgba_unmultiplied(125, 211, 252, 50)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 175)
                        };
                        ui.painter().rect_filled(b_rect, CornerRadius::same(8), fill);
                    }
                    let icon_col = if is_close && resp.hovered() {
                        Color32::WHITE
                    } else if is_close {
                        p.pink_deep
                    } else {
                        p.text_secondary
                    };
                    paint_window_control_icon(ui.painter(), b_rect.center(), kind, icon_col);

                    if resp.clicked() {
                        match id_str {
                            "win_min" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                            "win_max" => ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized)),
                            "win_close" => ctx.send_viewport_cmd(ViewportCommand::Close),
                            _ => {}
                        }
                    }
                }
            });

        if action_scan {
            self.run_folder_scan();
        }
        if action_add {
            self.custom_draft = CustomGameDraft {
                code: "FAN".to_string(),
                year: "2025".to_string(),
                ..Default::default()
            };
            self.show_add_modal = true;
        }
        if action_theme {
            self.config.theme = match self.config.theme {
                ThemeVariant::Hakugyokurou => ThemeVariant::SaigyouTwilight,
                ThemeVariant::SaigyouTwilight => ThemeVariant::Hakugyokurou,
            };
            let next_p = Palette::for_variant(self.config.theme);
            apply_egui_style(ctx, &next_p);
            self.save_config();
        }
        if action_settings {
            self.show_settings = true;
        }
    }

    fn handle_window_resize_handles(&self, ctx: &egui::Context) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if is_maximized {
            return;
        }
        let rect = ctx.screen_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };

        let edge = 6.0;
        let corner = 12.0;
        let near_left = pos.x <= rect.left() + edge;
        let near_right = pos.x >= rect.right() - edge;
        let near_top = pos.y <= rect.top() + edge;
        let near_bottom = pos.y >= rect.bottom() - edge;

        let c_left = pos.x <= rect.left() + corner;
        let c_right = pos.x >= rect.right() - corner;
        let c_top = pos.y <= rect.top() + corner;
        let c_bottom = pos.y >= rect.bottom() - corner;

        let dir = if c_left && c_top {
            Some(ResizeDirection::NorthWest)
        } else if c_right && c_top {
            Some(ResizeDirection::NorthEast)
        } else if c_left && c_bottom {
            Some(ResizeDirection::SouthWest)
        } else if c_right && c_bottom {
            Some(ResizeDirection::SouthEast)
        } else if near_left {
            Some(ResizeDirection::West)
        } else if near_right {
            Some(ResizeDirection::East)
        } else if near_top {
            Some(ResizeDirection::North)
        } else if near_bottom {
            Some(ResizeDirection::South)
        } else {
            None
        };

        if let Some(d) = dir {
            let cursor = match d {
                ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
                ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
                ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
                ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
            };
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
            }
        }
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let row_h = 32.0;
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), row_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                // Clean minimal text tabs (uniform height, only active tab gets a pill fill)
                for tab in FilterTab::ALL {
                    let active = self.filter_tab == tab;
                    let text = RichText::new(tab.label())
                        .font(semibold_font(12.0))
                        .color(if active { Color32::WHITE } else { p.text_secondary });
                    let btn = egui::Button::new(text)
                        .fill(if active { p.chip_active } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(11))
                        .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).clicked() {
                        self.filter_tab = tab;
                    }
                }

                ui.add_space(6.0);
                // Simple subtle search input (matched height to tabs & right options tile)
                let search_fill = p.panel_fill.gamma_multiply(0.55);
                let search_stroke = p.card_stroke.gamma_multiply(0.45);
                Frame::NONE
                    .fill(search_fill)
                    .stroke(Stroke::new(1.0, search_stroke))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        let search = egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text(
                                RichText::new("Search")
                                    .size(12.0)
                                    .color(p.text_muted.gamma_multiply(0.55)),
                            )
                            .frame(false)
                            .desired_width(148.0);
                        ui.add(search);
                    });
                if !self.search_query.is_empty()
                    && ui
                        .add(
                            egui::Button::new(RichText::new("×").size(13.0).color(p.text_muted))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .on_hover_text("Clear search")
                        .clicked()
                {
                    self.search_query.clear();
                }

                // Right-aligned unified options tile (exact tight width, zero empty space)
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let hover_fill = if p.is_dark {
                        Color32::from_rgba_unmultiplied(125, 211, 252, 36)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 190)
                    };
                    let active_fill = if p.is_dark {
                        Color32::from_rgba_unmultiplied(252, 142, 192, 52)
                    } else {
                        Color32::from_rgba_unmultiplied(239, 108, 162, 42)
                    };

                    let tile_w = 248.0;
                    let tile_h = 32.0;
                    let (tile_rect, _) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::hover());
                    ui.painter().rect_filled(
                        tile_rect,
                        CornerRadius::same(11),
                        p.panel_fill.gamma_multiply(0.84),
                    );
                    ui.painter().rect_stroke(
                        tile_rect,
                        CornerRadius::same(11),
                        Stroke::new(1.0, p.card_stroke.gamma_multiply(0.55)),
                        StrokeKind::Inside,
                    );

                    let inner_h = 26.0;
                    let inner_y = (tile_rect.center().y - inner_h * 0.5).round();
                    let mut x = tile_rect.left() + 3.0;

                    // 1. Ready-only toggle
                    let only_ready = self.config.hide_unconfigured;
                    let ready_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(68.0, inner_h));
                    let ready_resp = ui
                        .interact(ready_rect, egui::Id::new("opt_ready"), Sense::click())
                        .on_hover_text("Show only installed games");
                    if ready_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let ready_bg = if only_ready {
                        if p.is_dark {
                            Color32::from_rgba_unmultiplied(96, 224, 184, 38)
                        } else {
                            Color32::from_rgba_unmultiplied(42, 168, 134, 34)
                        }
                    } else if ready_resp.hovered() {
                        hover_fill
                    } else {
                        Color32::TRANSPARENT
                    };
                    if ready_bg != Color32::TRANSPARENT {
                        ui.painter().rect_filled(ready_rect, CornerRadius::same(8), ready_bg);
                    }
                    let dot_col = if only_ready { p.ready_green } else { p.text_muted.gamma_multiply(0.6) };
                    ui.painter().circle_filled(
                        Pos2::new((ready_rect.left() + 12.0).round(), ready_rect.center().y.round()),
                        3.2,
                        dot_col,
                    );
                    ui.painter().text(
                        Pos2::new((ready_rect.left() + 21.0).round(), ready_rect.center().y.round()),
                        Align2::LEFT_CENTER,
                        "Ready",
                        semibold_font(12.0),
                        if only_ready { p.ready_green } else { p.text_secondary },
                    );
                    if ready_resp.clicked() {
                        self.config.hide_unconfigured = !self.config.hide_unconfigured;
                        self.save_config();
                    }
                    x = ready_rect.right() + 4.0;

                    // Divider 1
                    ui.painter().line_segment(
                        [Pos2::new(x.round(), inner_y + 5.0), Pos2::new(x.round(), inner_y + inner_h - 5.0)],
                        Stroke::new(1.0, p.card_stroke.gamma_multiply(0.45)),
                    );
                    x += 5.0;

                    // 2. Sort dropdown button
                    let sort_id = ui.make_persistent_id("sort_popup_menu");
                    let sort_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(94.0, inner_h));
                    let sort_resp = ui.interact(sort_rect, egui::Id::new("opt_sort"), Sense::click());
                    let sort_open = ui.memory(|m| m.is_popup_open(sort_id));
                    if sort_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if sort_open || sort_resp.hovered() {
                        ui.painter().rect_filled(sort_rect, CornerRadius::same(8), hover_fill);
                    }
                    ui.painter().text(
                        Pos2::new((sort_rect.left() + 10.0).round(), sort_rect.center().y.round()),
                        Align2::LEFT_CENTER,
                        self.config.sort_mode.label(),
                        semibold_font(12.0),
                        p.text_primary,
                    );
                    paint_ui_icon(
                        ui.painter(),
                        Pos2::new(sort_rect.right() - 12.0, sort_rect.center().y),
                        "chevron_down",
                        p.text_secondary,
                        false,
                    );
                    if sort_resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(sort_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        sort_id,
                        &sort_resp,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(116.0);
                            for mode in SortMode::ALL {
                                if ui
                                    .selectable_value(&mut self.config.sort_mode, mode, mode.label())
                                    .changed()
                                {
                                    self.save_config();
                                }
                            }
                        },
                    );
                    x = sort_rect.right() + 4.0;

                    // Divider 2
                    ui.painter().line_segment(
                        [Pos2::new(x.round(), inner_y + 5.0), Pos2::new(x.round(), inner_y + inner_h - 5.0)],
                        Stroke::new(1.0, p.card_stroke.gamma_multiply(0.45)),
                    );
                    x += 5.0;

                    // 3. Grid / List icon button
                    let (view_icon, view_tip) = match self.config.view_mode {
                        ViewMode::Grid => ("list", "Switch to list view"),
                        ViewMode::List => ("grid", "Switch to grid view"),
                    };
                    let view_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                    let view_resp = ui
                        .interact(view_rect, egui::Id::new("opt_view"), Sense::click())
                        .on_hover_text(view_tip);
                    if view_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(view_rect, CornerRadius::same(8), hover_fill);
                    }
                    paint_ui_icon(
                        ui.painter(),
                        view_rect.center(),
                        view_icon,
                        if view_resp.hovered() { p.text_primary } else { p.text_secondary },
                        false,
                    );
                    if view_resp.clicked() {
                        self.config.view_mode = match self.config.view_mode {
                            ViewMode::Grid => ViewMode::List,
                            ViewMode::List => ViewMode::Grid,
                        };
                        self.save_config();
                    }
                    x = view_rect.right() + 2.0;

                    // 4. Details sidebar toggle button
                    let det_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                    let det_resp = ui
                        .interact(det_rect, egui::Id::new("opt_details"), Sense::click())
                        .on_hover_text(if self.show_detail_drawer {
                            "Hide details"
                        } else {
                            "Show details"
                        });
                    if det_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if self.show_detail_drawer {
                        ui.painter().rect_filled(det_rect, CornerRadius::same(8), active_fill);
                    } else if det_resp.hovered() {
                        ui.painter().rect_filled(det_rect, CornerRadius::same(8), hover_fill);
                    }
                    paint_ui_icon(
                        ui.painter(),
                        det_rect.center(),
                        "sidebar",
                        if self.show_detail_drawer {
                            p.pink_deep
                        } else if det_resp.hovered() {
                            p.text_primary
                        } else {
                            p.text_secondary
                        },
                        self.show_detail_drawer,
                    );
                    if det_resp.clicked() {
                        self.show_detail_drawer = !self.show_detail_drawer;
                    }
                });
            },
        );
    }

    fn render_game_grid(&mut self, ui: &mut egui::Ui, indices: &[usize], p: &Palette) {
        if indices.is_empty() {
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No matching games found in your library.")
                        .size(16.0)
                        .color(p.text_secondary),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Try clearing filters, scanning a Touhou folder, or adding a custom fangame.")
                        .size(12.5)
                        .color(p.text_muted),
                );
            });
            return;
        }

        // Generous inner margin so hover lift, drop shadows, and right borders never clip
        let mut clicked_select: Option<String> = None;
        let mut clicked_play: Option<String> = None;
        let mut clicked_browse: Option<String> = None;
        let mut clicked_fav: Option<String> = None;

        Frame::NONE
            .inner_margin(Margin {
                left: 3,
                right: 12,
                top: 6,
                bottom: 10,
            })
            .show(ui, |ui| {
                let avail = (ui.available_width() - 2.0).max(260.0);
                let spacing = 15.0;
                let min_card_w = 220.0;
                let cols = ((avail + spacing) / (min_card_w + spacing)).floor().max(1.0) as usize;
                let card_w = ((avail - spacing * (cols.saturating_sub(1) as f32)) / cols as f32)
                    .floor()
                    .max(196.0);
                let card_h = 136.0;

                for row_chunk in indices.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for &idx in row_chunk {
                            let game = &self.config.games[idx];
                            let is_selected = self.config.selected_game_id.as_deref() == Some(game.id.as_str());
                            let is_running = self.is_running(&game.id);

                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                            let hovered = ui.rect_contains_pointer(rect);
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let draw_rect = if hovered {
                                rect.translate(Vec2::new(0.0, -2.0))
                            } else {
                                rect
                            };

                            // Soft card shadow & frosted glass body
                            ui.painter().rect_filled(
                                draw_rect.translate(Vec2::new(0.0, if hovered { 4.0 } else { 2.0 })),
                                CornerRadius::same(14),
                                p.shadow.gamma_multiply(0.75),
                            );
                            ui.painter().rect_filled(
                                draw_rect,
                                CornerRadius::same(14),
                                if hovered || is_selected {
                                    p.card_fill_hover
                                } else {
                                    p.card_fill.gamma_multiply(0.92)
                                },
                            );

                            // Top artwork banner with rounded top corners matching the card
                            let banner_rect = Rect::from_min_size(draw_rect.min, Vec2::new(card_w, 66.0));
                            paint_game_banner_art(
                                ui.painter(),
                                banner_rect,
                                14.0,
                                0.0,
                                &game.code,
                                &game.japanese_title,
                                game.accent_shift,
                                p,
                                hovered,
                                self.elapsed,
                            );

                            // Favorite star: visible only when favorited or hovering card
                            let star_rect = Rect::from_min_size(
                                Pos2::new(draw_rect.right() - 32.0, draw_rect.top() + 8.0),
                                Vec2::splat(24.0),
                            );
                            let mut star_clicked = false;
                            if game.favorite || hovered {
                                let star_resp = ui.interact(
                                    star_rect,
                                    ui.id().with(("fav_btn", &game.id)),
                                    Sense::click(),
                                );
                                let star_bg = if game.favorite {
                                    p.pink
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, if p.is_dark { 50 } else { 155 })
                                };
                                ui.painter()
                                    .circle_filled(star_rect.center(), 10.5, star_bg);
                                paint_star_icon(
                                    ui.painter(),
                                    star_rect.center(),
                                    5.6,
                                    game.favorite,
                                    if game.favorite {
                                        Color32::WHITE
                                    } else {
                                        p.text_primary
                                    },
                                );
                                if star_resp.clicked() {
                                    star_clicked = true;
                                    clicked_fav = Some(game.id.clone());
                                }
                            }

                            // Minimal 2-line card body: Title + quiet status dot & year/kind
                            let body_left = draw_rect.left() + 13.0;
                            let body_w = card_w - 26.0;
                            let body_clip = ui.painter().with_clip_rect(
                                Rect::from_min_size(
                                    Pos2::new(body_left, banner_rect.bottom() + 2.0),
                                    Vec2::new(body_w, 64.0),
                                ),
                            );
                            let mut title_display = game.title.clone();
                            if title_display.chars().count() > 26 {
                                title_display = title_display.chars().take(25).collect::<String>() + "…";
                            }
                            body_clip.text(
                                Pos2::new(body_left.round(), (banner_rect.bottom() + 12.0).round()),
                                Align2::LEFT_TOP,
                                title_display,
                                semibold_font(14.0),
                                p.text_primary,
                            );

                            let meta_y = (draw_rect.bottom() - 28.0).round();
                            let dot_col = if is_running {
                                p.running_gold
                            } else if game.exe_exists() {
                                p.ready_green
                            } else if game.is_configured() {
                                p.missing_rose
                            } else {
                                p.text_muted.gamma_multiply(0.45)
                            };
                            body_clip.circle_filled(Pos2::new(body_left + 3.5, meta_y + 8.0), 3.0, dot_col);
                            body_clip.text(
                                Pos2::new((body_left + 12.0).round(), meta_y),
                                Align2::LEFT_TOP,
                                format!("{} · {}", game.year, game.kind.label()),
                                FontId::proportional(12.0),
                                p.text_muted,
                            );

                            let mut action_clicked = false;
                            if hovered || is_running {
                                let pill_w = if game.is_configured() { 68.0 } else { 72.0 };
                                let btn_rect = Rect::from_min_size(
                                    Pos2::new((draw_rect.right() - 12.0 - pill_w).round(), (draw_rect.bottom() - 32.0).round()),
                                    Vec2::new(pill_w, 22.0),
                                );
                                let action_resp = ui.interact(
                                    btn_rect,
                                    ui.id().with(("card_act", &game.id)),
                                    Sense::click(),
                                );
                                let btn_fill = if game.is_configured() {
                                    if action_resp.hovered() { p.pink_deep } else { p.pink }
                                } else if action_resp.hovered() {
                                    p.blue_deep
                                } else {
                                    p.blue_soft
                                };
                                let btn_fg = if game.is_configured() || action_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    p.text_primary
                                };
                                ui.painter().rect_filled(btn_rect, CornerRadius::same(11), btn_fill);
                                let cy = btn_rect.center().y.round();
                                if game.is_configured() && !is_running {
                                    paint_play_triangle(
                                        ui.painter(),
                                        Pos2::new(btn_rect.center().x - 16.0, cy),
                                        3.8,
                                        btn_fg,
                                    );
                                    ui.painter().text(
                                        Pos2::new((btn_rect.center().x + 5.0).round(), cy),
                                        Align2::CENTER_CENTER,
                                        "Play",
                                        semibold_font(12.0),
                                        btn_fg,
                                    );
                                } else {
                                    ui.painter().text(
                                        Pos2::new(btn_rect.center().x.round(), cy),
                                        Align2::CENTER_CENTER,
                                        if game.is_configured() { "Running" } else { "Link" },
                                        semibold_font(12.0),
                                        btn_fg,
                                    );
                                }
                                if action_resp.clicked() {
                                    action_clicked = true;
                                }
                            } else if game.total_play_secs > 0 {
                                body_clip.text(
                                    Pos2::new((draw_rect.right() - 13.0).round(), meta_y),
                                    Align2::RIGHT_TOP,
                                    format_playtime(game.total_play_secs),
                                    FontId::proportional(12.0),
                                    p.text_muted.gamma_multiply(0.8),
                                );
                            }

                            // Whisper-thin card border; crisp accent only when selected
                            let border_stroke = if is_selected {
                                Stroke::new(1.8, p.card_stroke_active)
                            } else if hovered {
                                Stroke::new(1.2, p.blue.gamma_multiply(0.75))
                            } else {
                                Stroke::new(1.0, p.card_stroke.gamma_multiply(0.5))
                            };
                            ui.painter().rect_stroke(
                                draw_rect,
                                CornerRadius::same(14),
                                border_stroke,
                                StrokeKind::Inside,
                            );

                            if action_clicked {
                                clicked_select = Some(game.id.clone());
                                if game.is_configured() {
                                    clicked_play = Some(game.id.clone());
                                } else {
                                    clicked_browse = Some(game.id.clone());
                                }
                            } else if resp.double_clicked() {
                                clicked_select = Some(game.id.clone());
                                if game.is_configured() {
                                    clicked_play = Some(game.id.clone());
                                } else {
                                    clicked_browse = Some(game.id.clone());
                                }
                            } else if resp.clicked() && !star_clicked {
                                clicked_select = Some(game.id.clone());
                            }
                        }
                    });
                    ui.add_space(spacing);
                }
            });

        if let Some(id) = clicked_fav {
            if let Some(g) = self.config.games.iter_mut().find(|g| g.id == id) {
                g.favorite = !g.favorite;
            }
            self.save_config();
        }
        if let Some(id) = clicked_select {
            self.config.selected_game_id = Some(id);
            self.edit_mode = false;
            self.save_config();
        }
        if let Some(id) = clicked_play {
            self.trigger_launch(&id, LaunchMode::Game);
        }
        if let Some(id) = clicked_browse {
            self.browse_exe_for_game(&id);
        }
    }

    fn render_game_list(&mut self, ui: &mut egui::Ui, indices: &[usize], p: &Palette) {
        let mut clicked_select = None;
        let mut clicked_play = None;
        let mut clicked_browse = None;

        for &idx in indices {
            let game = &self.config.games[idx];
            let is_selected = self.config.selected_game_id.as_deref() == Some(game.id.as_str());
            let is_running = self.is_running(&game.id);

            let row_frame = Frame::NONE
                .fill(if is_selected { p.card_fill_hover } else { p.card_fill.gamma_multiply(0.85) })
                .stroke(Stroke::new(
                    if is_selected { 1.5 } else { 1.0 },
                    if is_selected { p.card_stroke_active } else { p.card_stroke.gamma_multiply(0.45) },
                ))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(12, 8));

            let resp = row_frame
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let code_bg = if game.favorite { p.pink } else { p.blue };
                        let r = draw_pill(
                            ui.painter(),
                            &game.code,
                            ui.cursor().min,
                            code_bg,
                            Color32::WHITE,
                            None,
                        );
                        ui.add_space(r.width() + 10.0);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(&game.title)
                                    .font(semibold_font(14.0))
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(format!("{} · {} · {}", game.japanese_title, game.kind.label(), game.year))
                                    .font(semibold_font(12.0))
                                    .color(p.text_muted),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if game.is_configured() {
                                let (btn_rect, btn_resp) =
                                    ui.allocate_exact_size(Vec2::new(72.0, 26.0), Sense::click());
                                if btn_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let fill = if btn_resp.hovered() { p.pink_deep } else { p.pink };
                                ui.painter().rect_filled(btn_rect, CornerRadius::same(8), fill);
                                let cy = btn_rect.center().y.round();
                                if is_running {
                                    ui.painter().text(
                                        Pos2::new(btn_rect.center().x.round(), cy),
                                        Align2::CENTER_CENTER,
                                        "Running",
                                        semibold_font(12.0),
                                        Color32::WHITE,
                                    );
                                } else {
                                    paint_play_triangle(
                                        ui.painter(),
                                        Pos2::new(btn_rect.center().x - 16.0, cy),
                                        3.8,
                                        Color32::WHITE,
                                    );
                                    ui.painter().text(
                                        Pos2::new((btn_rect.center().x + 5.0).round(), cy),
                                        Align2::CENTER_CENTER,
                                        "Play",
                                        semibold_font(12.0),
                                        Color32::WHITE,
                                    );
                                }
                                if btn_resp.clicked() {
                                    clicked_play = Some(game.id.clone());
                                }
                            } else if ui
                                .add(
                                    egui::Button::new(RichText::new("Link").font(semibold_font(12.0)).color(p.text_secondary))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::new(1.0, p.card_stroke.gamma_multiply(0.6)))
                                        .corner_radius(CornerRadius::same(8)),
                                )
                                .clicked()
                            {
                                clicked_browse = Some(game.id.clone());
                            }

                            if game.total_play_secs > 0 {
                                ui.label(
                                    RichText::new(format_playtime(game.total_play_secs))
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                            }
                        });
                    });
                })
                .response;

            if resp.interact(Sense::click()).clicked() {
                clicked_select = Some(game.id.clone());
            }
            ui.add_space(5.0);
        }

        if let Some(id) = clicked_select {
            self.config.selected_game_id = Some(id);
            self.edit_mode = false;
            self.save_config();
        }
        if let Some(id) = clicked_play {
            self.trigger_launch(&id, LaunchMode::Game);
        }
        if let Some(id) = clicked_browse {
            self.browse_exe_for_game(&id);
        }
    }

    fn render_detail_drawer(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(selected_id) = self.config.selected_game_id.clone() else {
            return;
        };
        let Some(pos) = self.config.games.iter().position(|g| g.id == selected_id) else {
            return;
        };

        let mut dirty = false;
        let mut launch_mode: Option<LaunchMode> = None;
        let mut browse_main = false;
        let mut browse_custom = false;
        let mut browse_vpatch = false;
        let mut open_dir_path: Option<PathBuf> = None;
        let mut delete_custom = false;

        let panel_frame = Frame::NONE
            .fill(p.panel_fill.gamma_multiply(0.88))
            .stroke(Stroke::new(1.0, p.card_stroke.gamma_multiply(0.6)))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(16));

        panel_frame.show(ui, |ui| {
            ScrollArea::vertical().id_salt("drawer_scroll").show(ui, |ui| {
                let g = &mut self.config.games[pos];

                // Compact cover header
                let avail_w = (ui.available_width() - 2.0).max(160.0);
                let (banner_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 76.0), Sense::hover());
                paint_game_banner_art(
                    ui.painter(),
                    banner_rect,
                    12.0,
                    12.0,
                    &g.code,
                    &g.japanese_title,
                    g.accent_shift,
                    p,
                    false,
                    self.elapsed,
                );

                ui.add_space(10.0);
                let is_running = self.running.iter().any(|r| r.game_id == g.id);
                ui.label(RichText::new(&g.title).font(semibold_font(17.0)).color(p.text_primary));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    let (status_text, status_color) = if is_running {
                        ("● Running", p.running_gold)
                    } else if g.exe_exists() {
                        ("● Ready", p.ready_green)
                    } else if g.is_configured() {
                        ("● Missing", p.missing_rose)
                    } else {
                        ("○ Not linked", p.text_muted)
                    };
                    ui.label(RichText::new(status_text).font(semibold_font(12.0)).color(status_color));
                    ui.label(
                        RichText::new(format!("· {} · {}", g.subtitle, g.year))
                            .size(12.0)
                            .color(p.text_muted),
                    );
                });

                ui.add_space(8.0);
                ui.label(RichText::new(&g.description).size(13.0).color(p.text_secondary));

                // Quiet text tags instead of bordered chips
                if !g.tags.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(g.tags.join("  ·  "))
                            .size(12.0)
                            .color(p.pink_deep.gamma_multiply(0.8)),
                    );
                }

                ui.add_space(12.0);
                // Primary action row (mathematically centered vector Play triangle & Star)
                ui.horizontal(|ui| {
                    let play_w = (ui.available_width() - 44.0).max(120.0);
                    let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(play_w, 36.0), Sense::click());
                    if play_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let play_fill = if g.is_configured() {
                        if play_resp.hovered() { p.pink_deep } else { p.pink }
                    } else if play_resp.hovered() {
                        p.blue_deep
                    } else {
                        p.blue
                    };
                    ui.painter().rect_filled(play_rect, CornerRadius::same(10), play_fill);
                    let pcy = play_rect.center().y.round();
                    if g.is_configured() {
                        paint_play_triangle(
                            ui.painter(),
                            Pos2::new(play_rect.center().x - 19.0, pcy),
                            4.8,
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            Pos2::new((play_rect.center().x + 6.0).round(), pcy),
                            Align2::CENTER_CENTER,
                            "Play",
                            semibold_font(14.0),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().text(
                            Pos2::new(play_rect.center().x.round(), pcy),
                            Align2::CENTER_CENTER,
                            "Link Executable",
                            semibold_font(14.0),
                            Color32::WHITE,
                        );
                    }
                    if play_resp.clicked() {
                        if g.is_configured() {
                            launch_mode = Some(LaunchMode::Game);
                        } else {
                            browse_main = true;
                        }
                    }

                    let (fav_rect, fav_resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
                    if fav_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let fav_fill = if g.favorite {
                        if fav_resp.hovered() { p.pink_deep } else { p.pink }
                    } else if fav_resp.hovered() {
                        p.chip_fill
                    } else {
                        p.chip_fill.gamma_multiply(0.6)
                    };
                    ui.painter().rect_filled(fav_rect, CornerRadius::same(10), fav_fill);
                    paint_star_icon(
                        ui.painter(),
                        fav_rect.center(),
                        6.8,
                        g.favorite,
                        if g.favorite { Color32::WHITE } else { p.text_secondary },
                    );
                    if fav_resp.clicked() {
                        g.favorite = !g.favorite;
                        dirty = true;
                    }
                });

                // Quiet secondary actions
                let has_thcrap = self
                    .config
                    .thcrap_loader_path
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                if g.has_custom_exe() || g.game_dir().is_some() || has_thcrap {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let sec_btn = |label: &str| {
                            egui::Button::new(RichText::new(label).font(semibold_font(12.0)).color(p.text_secondary))
                                .fill(p.chip_fill.gamma_multiply(0.5))
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(8))
                        };
                        if g.has_custom_exe() && ui.add(sec_btn("Config")).clicked() {
                            launch_mode = Some(LaunchMode::CustomConfig);
                        }
                        if let Some(dir) = g.game_dir() {
                            if ui.add(sec_btn("Folder")).clicked() {
                                open_dir_path = Some(dir);
                            }
                        }
                        if has_thcrap && ui.add(sec_btn("thcrap")).clicked() {
                            launch_mode = Some(LaunchMode::Thcrap);
                        }
                    });
                }

                // Compact inline play stats
                ui.add_space(12.0);
                let launch_word = if g.play_count == 1 { "launch" } else { "launches" };
                let stats_line = if g.play_count > 0 || g.total_play_secs > 0 {
                    format!(
                        "{} played  ·  {} {}  ·  {}",
                        format_playtime(g.total_play_secs),
                        g.play_count,
                        launch_word,
                        format_relative_time(g.last_played_unix),
                    )
                } else {
                    "Not played yet".to_string()
                };
                ui.label(RichText::new(stats_line).size(12.0).color(p.text_muted));

                ui.add_space(10.0);
                // Collapsible Options & Notes so the default sidebar stays calm & minimal
                egui::CollapsingHeader::new(
                    RichText::new("Options & Notes")
                        .font(semibold_font(12.0))
                        .color(p.text_secondary),
                )
                .id_salt(("game_options", &g.id))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    let exe_label = shorten_path(g.exe_path.as_deref().unwrap_or("Not configured"), 30);
                    let exe_ok = g.exe_exists();
                    let exe_configured = g.is_configured();
                    ui.label(RichText::new("Executable").size(12.0).color(p.text_muted));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&exe_label)
                                .size(12.0)
                                .color(if exe_ok { p.text_primary } else { p.missing_rose }),
                        );
                        if ui.small_button("Browse").clicked() {
                            browse_main = true;
                        }
                        if exe_configured && ui.small_button("Clear").clicked() {
                            g.exe_path = None;
                            dirty = true;
                        }
                    });

                    ui.add_space(4.0);
                    if ui.checkbox(&mut g.use_vpatch, "Prefer vpatch.exe").changed() {
                        dirty = true;
                    }
                    if ui.checkbox(&mut g.use_thcrap, "Launch via thcrap").changed() {
                        dirty = true;
                    }

                    ui.add_space(4.0);
                    if ui.small_button(if self.edit_mode { "Hide Advanced" } else { "Advanced Paths" }).clicked() {
                        self.edit_mode = !self.edit_mode;
                    }

                    if self.edit_mode {
                        ui.add_space(4.0);
                        ui.label(RichText::new("custom.exe").size(12.0).color(p.text_muted));
                        ui.horizontal(|ui| {
                            let c_label = g.custom_exe_path.as_deref().unwrap_or("Auto-detect");
                            ui.label(RichText::new(shorten_path(c_label, 26)).size(12.0));
                            if ui.small_button("Browse").clicked() {
                                browse_custom = true;
                            }
                        });

                        ui.label(RichText::new("vpatch.exe").size(12.0).color(p.text_muted));
                        ui.horizontal(|ui| {
                            let v_label = g.vpatch_path.as_deref().unwrap_or("Auto-detect");
                            ui.label(RichText::new(shorten_path(v_label, 26)).size(12.0));
                            if ui.small_button("Browse").clicked() {
                                browse_vpatch = true;
                            }
                        });

                        ui.label(RichText::new("Launch Arguments").size(12.0).color(p.text_muted));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut g.launch_args)
                                    .hint_text("e.g. -window")
                                    .desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            dirty = true;
                        }

                        ui.label(RichText::new("thcrap Game ID").size(12.0).color(p.text_muted));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut g.thcrap_game_id)
                                    .desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            dirty = true;
                        }
                    }

                    ui.add_space(6.0);
                    ui.label(RichText::new("Notes").size(12.0).color(p.text_muted));
                    if ui
                        .add(
                            egui::TextEdit::multiline(&mut g.notes)
                                .hint_text("High score goals, favorite shot types...")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        dirty = true;
                    }

                    if g.is_custom {
                        ui.add_space(6.0);
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Remove Custom Game").color(p.missing_rose))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            delete_custom = true;
                        }
                    }
                });
            });
        });

        if browse_main {
            self.browse_exe_for_game(&selected_id);
        }
        if browse_custom {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Select custom.exe")
                .add_filter("Executable", &["exe"])
                .pick_file()
            {
                self.config.games[pos].custom_exe_path = Some(path.to_string_lossy().to_string());
                dirty = true;
            }
        }
        if browse_vpatch {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Select vpatch.exe")
                .add_filter("Executable", &["exe"])
                .pick_file()
            {
                self.config.games[pos].vpatch_path = Some(path.to_string_lossy().to_string());
                dirty = true;
            }
        }
        if let Some(dir) = open_dir_path {
            if let Err(err) = open_folder(&dir) {
                self.push_toast(err, true);
            }
        }
        if let Some(mode) = launch_mode {
            self.trigger_launch(&selected_id, mode);
        }
        if delete_custom {
            self.config.games.remove(pos);
            self.config.selected_game_id = self.config.games.first().map(|g| g.id.clone());
            dirty = true;
            self.push_toast("Removed custom game from library.", false);
        }
        if dirty {
            self.save_config();
        }
    }

    fn render_add_custom_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_add_modal {
            return;
        }
        let mut open = self.show_add_modal;
        let mut created = false;

        egui::Window::new("Add Custom Touhou / Fangame")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new("Add a fangame, mod, or shortcut to your Yuyuko Launcher library.").size(12.0).color(p.text_secondary));
                ui.add_space(6.0);

                egui::Grid::new("add_custom_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Title *");
                        ui.add(egui::TextEdit::singleline(&mut self.custom_draft.title).desired_width(250.0));
                        ui.end_row();

                        ui.label("Code");
                        ui.add(egui::TextEdit::singleline(&mut self.custom_draft.code).desired_width(120.0));
                        ui.end_row();

                        ui.label("Subtitle");
                        ui.add(egui::TextEdit::singleline(&mut self.custom_draft.subtitle).desired_width(250.0));
                        ui.end_row();

                        ui.label("Japanese");
                        ui.add(egui::TextEdit::singleline(&mut self.custom_draft.japanese_title).desired_width(250.0));
                        ui.end_row();

                        ui.label("Year");
                        ui.add(egui::TextEdit::singleline(&mut self.custom_draft.year).desired_width(90.0));
                        ui.end_row();

                        ui.label("Tags");
                        ui.add(egui::TextEdit::singleline(&mut self.custom_draft.tags).hint_text("Fangame, RPG, Music").desired_width(250.0));
                        ui.end_row();

                        ui.label("Executable");
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.custom_draft.exe_path).desired_width(180.0));
                            if ui.button("Browse").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Executable", &["exe"])
                                    .pick_file()
                                {
                                    self.custom_draft.exe_path = path.to_string_lossy().to_string();
                                }
                            }
                        });
                        ui.end_row();
                    });

                ui.add_space(4.0);
                ui.label("Description");
                ui.add(egui::TextEdit::multiline(&mut self.custom_draft.description).desired_rows(2).desired_width(f32::INFINITY));

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Add to Library").strong().color(Color32::WHITE))
                                .fill(p.pink)
                                .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        if !self.custom_draft.title.trim().is_empty() {
                            created = true;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.show_add_modal = false;
                    }
                });
            });

        if !open {
            self.show_add_modal = false;
        }
        if created {
            let id = format!("custom_{}", now_unix());
            let year = self.custom_draft.year.trim().parse::<u16>().unwrap_or(2025);
            let tags: Vec<String> = self
                .custom_draft
                .tags
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let exe = if self.custom_draft.exe_path.trim().is_empty() {
                None
            } else {
                Some(self.custom_draft.exe_path.trim().to_string())
            };
            let entry = GameEntry {
                id: id.clone(),
                code: if self.custom_draft.code.trim().is_empty() {
                    "FAN".to_string()
                } else {
                    self.custom_draft.code.trim().to_uppercase()
                },
                title: self.custom_draft.title.trim().to_string(),
                subtitle: if self.custom_draft.subtitle.trim().is_empty() {
                    "Custom Entry".to_string()
                } else {
                    self.custom_draft.subtitle.trim().to_string()
                },
                japanese_title: self.custom_draft.japanese_title.trim().to_string(),
                year,
                kind: GameKind::Custom,
                description: self.custom_draft.description.trim().to_string(),
                sort_order: 900 + self.config.games.len() as u32,
                accent_shift: ((self.config.games.len() as f32) * 0.27).fract(),
                exe_path: exe,
                custom_exe_path: None,
                vpatch_path: None,
                use_vpatch: false,
                use_thcrap: false,
                thcrap_game_id: String::new(),
                launch_args: String::new(),
                favorite: false,
                notes: String::new(),
                tags,
                play_count: 0,
                total_play_secs: 0,
                last_played_unix: None,
                exe_hints: Vec::new(),
                is_custom: true,
            };
            self.config.games.push(entry);
            self.config.selected_game_id = Some(id);
            self.show_add_modal = false;
            self.save_config();
            self.push_toast("Added custom game to library!", false);
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut dirty = false;
        let mut browse_thcrap = false;
        let mut open_cfg_dir = false;

        egui::Window::new("Launcher Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new("Appearance").size(13.0).strong().color(p.text_primary));
                ui.horizontal(|ui| {
                    for variant in [ThemeVariant::Hakugyokurou, ThemeVariant::SaigyouTwilight] {
                        if ui
                            .selectable_value(&mut self.config.theme, variant, variant.label())
                            .changed()
                        {
                            let next_p = Palette::for_variant(self.config.theme);
                            apply_egui_style(ctx, &next_p);
                            dirty = true;
                        }
                    }
                });
                if ui
                    .checkbox(&mut self.config.show_particles, "Animate floating sakura petals & butterflies")
                    .changed()
                {
                    dirty = true;
                }

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("thcrap Patcher Integration (Optional)").size(13.0).strong().color(p.text_primary));
                ui.label(
                    RichText::new("Point to thcrap_loader.exe to launch English/modded games directly.")
                        .size(11.5)
                        .color(p.text_muted),
                );
                let thcrap_label = shorten_path(
                    self.config
                        .thcrap_loader_path
                        .as_deref()
                        .unwrap_or("Not configured"),
                    38,
                );
                let has_thcrap = self.config.thcrap_loader_path.is_some();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&thcrap_label).size(11.5));
                    if ui.button("Browse").clicked() {
                        browse_thcrap = true;
                    }
                    if has_thcrap && ui.button("Clear").clicked() {
                        self.config.thcrap_loader_path = None;
                        dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Config profile:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.config.thcrap_config_name)
                                .desired_width(120.0),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Library Storage").size(13.0).strong().color(p.text_primary));
                let cfg_path = LauncherConfig::config_path();
                ui.label(
                    RichText::new(cfg_path.display().to_string())
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.horizontal(|ui| {
                    if ui.button("Open Config Folder").clicked() {
                        open_cfg_dir = true;
                    }
                    if ui.button("Scan Folder Now").clicked() {
                        self.run_folder_scan();
                    }
                });
            });

        if !open {
            self.show_settings = false;
        }
        if browse_thcrap {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Select thcrap_loader.exe")
                .add_filter("Executable", &["exe"])
                .pick_file()
            {
                self.config.thcrap_loader_path = Some(path.to_string_lossy().to_string());
                dirty = true;
            }
        }
        if open_cfg_dir {
            if let Some(parent) = LauncherConfig::config_path().parent() {
                if let Err(err) = open_folder(parent) {
                    self.push_toast(err, true);
                }
            }
        }
        if dirty {
            self.save_config();
        }
    }

    fn render_toast(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(toast) = &self.toast else {
            return;
        };
        if Instant::now() >= toast.expires_at {
            self.toast = None;
            return;
        }

        let fill = if toast.is_error {
            Color32::from_rgb(206, 74, 114)
        } else {
            p.blue_deep
        };
        egui::Area::new(egui::Id::new("toast_area"))
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -20.0))
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(fill)
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(16, 9))
                    .stroke(Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.55)))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&toast.message)
                                .size(12.5)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    });
            });
    }
}

impl eframe::App for YuyukoLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_time).as_secs_f32().clamp(0.0, 0.1);
        self.last_time = now;
        self.elapsed += dt;

        self.poll_running_processes();

        let p = Palette::for_variant(self.config.theme);

        // Paint Yuyuko light-blue -> sakura-pink backdrop + live drifting petals & butterflies
        let screen_rect = ctx.screen_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        paint_backdrop(&bg_painter, screen_rect, &p);
        if self.config.show_particles {
            self.sakura.step_and_paint(&bg_painter, screen_rect, dt, self.elapsed, &p);
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if !self.running.is_empty() || self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // Custom frameless Yuyuko title bar + resize handles
        self.handle_window_resize_handles(ctx);
        self.render_custom_titlebar(ctx, &p);

        // Main transparent layout shell
        egui::CentralPanel::default()
            .frame(Frame::NONE.inner_margin(Margin {
                left: 18,
                right: 18,
                top: 12,
                bottom: 14,
            }))
            .show(ctx, |ui| {
                self.render_toolbar(ui, &p);
                ui.add_space(10.0);

                let indices = self.filtered_game_indices();
                let show_drawer = self.show_detail_drawer && ui.available_width() > 740.0;

                if show_drawer {
                    let drawer_w = 296.0;
                    let main_w = (ui.available_width() - drawer_w - 14.0).max(320.0);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(main_w, ui.available_height()),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ScrollArea::vertical()
                                    .id_salt("games_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| match self.config.view_mode {
                                        ViewMode::Grid => self.render_game_grid(ui, &indices, &p),
                                        ViewMode::List => self.render_game_list(ui, &indices, &p),
                                    });
                            },
                        );

                        ui.add_space(4.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(drawer_w, ui.available_height()),
                            Layout::top_down(Align::Min),
                            |ui| {
                                self.render_detail_drawer(ui, &p);
                            },
                        );
                    });
                } else {
                    ScrollArea::vertical()
                        .id_salt("games_scroll_full")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.config.view_mode {
                            ViewMode::Grid => self.render_game_grid(ui, &indices, &p),
                            ViewMode::List => self.render_game_list(ui, &indices, &p),
                        });
                }
            });

        self.render_add_custom_modal(ctx, &p);
        self.render_settings_modal(ctx, &p);
        self.render_toast(ctx, &p);

        // Crisp outer rim border when unmaximized so the frameless window edges pop cleanly
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if !is_maximized {
            let fg = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("window_frame_rim"),
            ));
            fg.rect_stroke(
                screen_rect,
                CornerRadius::ZERO,
                Stroke::new(1.5, p.card_stroke_active.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
        }
    }
}

fn shorten_path(path: &str, max_chars: usize) -> String {
    if path.chars().count() <= max_chars {
        return path.to_string();
    }
    let tail: String = path
        .chars()
        .rev()
        .take(max_chars.saturating_sub(3))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}
