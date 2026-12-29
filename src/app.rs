use crate::launcher::{launch_entry, open_folder, scan_directory_for_games, LaunchMode, RunningProcess};
use crate::model::{
    format_playtime, format_relative_time, now_unix, FilterTab, GameEntry, GameKind,
    LauncherConfig, SortMode, ThemeVariant, ViewMode,
};
use crate::theme::{
    apply_egui_style, draw_pill, paint_backdrop, paint_game_banner_art, paint_rounded_gradient,
    paint_sakura_blossom, paint_window_control_icon, paint_yuyuko_crest, Palette, SakuraField,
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
        let bar_h = 36.0;

        egui::TopBottomPanel::top("custom_titlebar")
            .exact_height(bar_h)
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();

                // Soft frosted sky-to-sakura gradient bar
                let (c_tl, c_tr, c_bl, c_br) = if p.is_dark {
                    (
                        Color32::from_rgba_unmultiplied(32, 42, 78, 248),
                        Color32::from_rgba_unmultiplied(68, 44, 82, 248),
                        Color32::from_rgba_unmultiplied(38, 46, 86, 238),
                        Color32::from_rgba_unmultiplied(78, 48, 86, 238),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(198, 232, 253, 246),
                        Color32::from_rgba_unmultiplied(252, 214, 235, 246),
                        Color32::from_rgba_unmultiplied(222, 240, 254, 238),
                        Color32::from_rgba_unmultiplied(253, 224, 240, 238),
                    )
                };
                paint_rounded_gradient(ui.painter(), rect, 0.0, 0.0, 0.0, 0.0, c_tl, c_tr, c_bl, c_br);
                ui.painter().line_segment(
                    [Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)],
                    Stroke::new(1.0, Color32::WHITE.gamma_multiply(if p.is_dark { 0.16 } else { 0.72 })),
                );

                let btn_w = 42.0;
                let controls_w = btn_w * 3.0 + 10.0;
                let drag_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + if is_maximized { 0.0 } else { 6.0 }, rect.top() + if is_maximized { 0.0 } else { 6.0 }),
                    Pos2::new(rect.right() - controls_w, rect.bottom()),
                );

                let drag_resp = ui.interact(drag_rect, egui::Id::new("titlebar_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                }

                // Left mini crest + title
                let crest_center = Pos2::new(rect.left() + 20.0, rect.center().y);
                paint_yuyuko_crest(ui.painter(), crest_center, 9.5, self.elapsed, p);
                ui.painter().text(
                    Pos2::new(rect.left() + 36.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    "Yuyuko Launcher",
                    FontId::proportional(13.0),
                    p.text_primary,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 144.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    "白玉楼",
                    FontId::proportional(11.0),
                    p.pink_deep,
                );

                // Subtle centered window status ribbon
                if !self.running.is_empty() {
                    let msg = format!("● {} running", self.running.len());
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        msg,
                        FontId::proportional(11.5),
                        p.running_gold,
                    );
                }

                // Right-side custom window controls (minimize, maximize/restore, close)
                let btns = [
                    (0u8, "win_min", rect.right() - btn_w * 3.0 - 4.0),
                    (if is_maximized { 2u8 } else { 1u8 }, "win_max", rect.right() - btn_w * 2.0 - 4.0),
                    (3u8, "win_close", rect.right() - btn_w - 4.0),
                ];

                for (kind, id_str, left_x) in btns {
                    let b_rect = Rect::from_min_size(
                        Pos2::new(left_x, rect.top() + 5.0),
                        Vec2::new(btn_w - 4.0, bar_h - 10.0),
                    );
                    let resp = ui.interact(b_rect, egui::Id::new(id_str), Sense::click());
                    let is_close = kind == 3;
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let fill = if is_close {
                            Color32::from_rgb(236, 90, 140)
                        } else if p.is_dark {
                            Color32::from_rgba_unmultiplied(125, 211, 252, 65)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 195)
                        };
                        ui.painter().rect_filled(b_rect, CornerRadius::same(8), fill);
                        ui.painter().rect_stroke(
                            b_rect,
                            CornerRadius::same(8),
                            Stroke::new(
                                1.0,
                                if is_close {
                                    Color32::from_rgb(255, 198, 220)
                                } else {
                                    p.blue
                                },
                            ),
                            StrokeKind::Inside,
                        );
                    }
                    let icon_col = if is_close && resp.hovered() {
                        Color32::WHITE
                    } else if is_close {
                        p.pink_deep
                    } else {
                        p.text_primary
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

    fn render_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let header_frame = Frame::NONE
            .fill(p.panel_fill)
            .stroke(Stroke::new(1.1, p.card_stroke))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(18, 12));

        header_frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                // Yuyuko Crest
                let (crest_rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                paint_yuyuko_crest(ui.painter(), crest_rect.center(), 20.0, self.elapsed, p);

                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Yuyuko")
                                .size(21.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new("Launcher")
                                .size(21.0)
                                .strong()
                                .color(p.pink_deep),
                        );
                    });
                    ui.label(
                        RichText::new("白玉楼 · Touhou Project Library")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Settings button
                    let settings_btn = egui::Button::new(
                        RichText::new("⚙ Settings").size(12.5).color(p.text_primary),
                    )
                    .fill(p.chip_fill)
                    .stroke(Stroke::new(1.0, p.card_stroke))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add_sized([92.0, 32.0], settings_btn).clicked() {
                        self.show_settings = true;
                    }

                    // Theme toggle button
                    let theme_icon = if p.is_dark { "☀ Day" } else { "☾ Dusk" };
                    let theme_btn = egui::Button::new(
                        RichText::new(theme_icon).size(12.5).color(p.text_primary),
                    )
                    .fill(p.surface_tint)
                    .stroke(Stroke::new(1.0, p.card_stroke))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add_sized([82.0, 32.0], theme_btn).clicked() {
                        self.config.theme = match self.config.theme {
                            ThemeVariant::Hakugyokurou => ThemeVariant::SaigyouTwilight,
                            ThemeVariant::SaigyouTwilight => ThemeVariant::Hakugyokurou,
                        };
                        let next_p = Palette::for_variant(self.config.theme);
                        apply_egui_style(ui.ctx(), &next_p);
                        self.save_config();
                    }

                    // Add custom game
                    let add_btn = egui::Button::new(
                        RichText::new("+ Add Game").size(12.5).color(p.text_primary),
                    )
                    .fill(p.blue_soft)
                    .stroke(Stroke::new(1.0, p.blue))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add_sized([96.0, 32.0], add_btn).clicked() {
                        self.custom_draft = CustomGameDraft {
                            code: "FAN".to_string(),
                            year: "2025".to_string(),
                            ..Default::default()
                        };
                        self.show_add_modal = true;
                    }

                    // Auto-scan folder
                    let scan_btn = egui::Button::new(
                        RichText::new("Scan Folder")
                            .size(12.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(p.pink)
                    .stroke(Stroke::new(1.0, p.pink_deep.gamma_multiply(0.5)))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add_sized([110.0, 32.0], scan_btn).clicked() {
                        self.run_folder_scan();
                    }
                });
            });
        });
    }

    fn render_stats_and_hero(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let total = self.config.games.len();
        let ready = self.config.games.iter().filter(|g| g.is_configured()).count();
        let favorites = self.config.games.iter().filter(|g| g.favorite).count();
        let total_secs: u64 = self.config.games.iter().map(|g| g.total_play_secs).sum();
        let running_count = self.running.len();

        let selected_id = self
            .config
            .selected_game_id
            .clone()
            .unwrap_or_else(|| "th07".to_string());
        let selected_opt = self
            .config
            .games
            .iter()
            .find(|g| g.id == selected_id)
            .cloned();

        let Some(selected) = selected_opt else {
            return;
        };

        let avail_w = ui.available_width();
        let hero_h = 128.0;
        let (hero_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, hero_h), Sense::hover());

        // Soft drop shadow drawn unclipped beneath hero card
        ui.painter().rect_filled(
            hero_rect.translate(Vec2::new(0.0, 3.0)),
            CornerRadius::same(18),
            p.shadow,
        );

        // Hero sky-to-sakura rounded gradient fill (zero square corners!)
        let (c_tl, c_br) = if p.is_dark {
            (
                Color32::from_rgba_unmultiplied(54, 108, 168, 232),
                Color32::from_rgba_unmultiplied(156, 78, 134, 232),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(186, 228, 253, 244),
                Color32::from_rgba_unmultiplied(253, 206, 230, 246),
            )
        };
        paint_rounded_gradient(
            ui.painter(),
            hero_rect,
            18.0,
            18.0,
            18.0,
            18.0,
            c_tl,
            p.card_fill,
            p.blue_soft,
            c_br,
        );

        // Decorative sakura blossoms kept inside the clipped interior
        let deco_clip = ui.painter().with_clip_rect(hero_rect.shrink(6.0));
        paint_sakura_blossom(
            &deco_clip,
            Pos2::new(hero_rect.right() - 88.0, hero_rect.center().y + 4.0),
            56.0,
            self.elapsed * 0.08,
            Color32::WHITE.gamma_multiply(if p.is_dark { 0.14 } else { 0.42 }),
            p.pink.gamma_multiply(0.45),
        );
        paint_sakura_blossom(
            &deco_clip,
            Pos2::new(hero_rect.right() - 180.0, hero_rect.top() + 30.0),
            24.0,
            -self.elapsed * 0.14,
            Color32::WHITE.gamma_multiply(if p.is_dark { 0.10 } else { 0.36 }),
            p.blue.gamma_multiply(0.45),
        );

        // Crisp rounded border drawn on top
        ui.painter().rect_stroke(
            hero_rect,
            CornerRadius::same(18),
            Stroke::new(1.3, Color32::WHITE.gamma_multiply(if p.is_dark { 0.25 } else { 0.85 })),
            StrokeKind::Inside,
        );

        // Content overlay inside hero rect
        let inner = hero_rect.shrink2(Vec2::new(22.0, 14.0));
        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        child_ui.horizontal_centered(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.horizontal(|ui| {
                    let pill_pos = ui.cursor().min;
                    let r1 = draw_pill(
                        ui.painter(),
                        &selected.code,
                        pill_pos,
                        p.pink,
                        Color32::WHITE,
                        None,
                    );
                    ui.add_space(r1.width() + 6.0);
                    let status_text = if self.is_running(&selected.id) {
                        "● Running"
                    } else if selected.exe_exists() {
                        "● Ready"
                    } else if selected.is_configured() {
                        "● Missing Exe"
                    } else {
                        "Not Configured"
                    };
                    let status_color = if self.is_running(&selected.id) {
                        p.running_gold
                    } else if selected.exe_exists() {
                        p.ready_green
                    } else {
                        p.missing_rose
                    };
                    let r2 = draw_pill(
                        ui.painter(),
                        status_text,
                        ui.cursor().min,
                        p.card_fill_hover,
                        status_color,
                        Some(Stroke::new(0.8, status_color.gamma_multiply(0.45))),
                    );
                    ui.add_space(r2.width() + 6.0);
                    ui.label(
                        RichText::new(format!("{} · {}", selected.kind.label(), selected.year))
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                });

                ui.label(
                    RichText::new(&selected.title)
                        .size(21.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(format!("{}  ·  {}", selected.subtitle, selected.japanese_title))
                        .size(12.5)
                        .color(p.text_secondary),
                );

                // Quick stat bar
                ui.add_space(3.0);
                let stats_text = if running_count > 0 {
                    format!(
                        "{ready}/{total} Ready  ·  {favorites} Favorites  ·  Playtime: {}  ·  {running_count} Running",
                        format_playtime(total_secs)
                    )
                } else {
                    format!(
                        "{ready}/{total} Ready  ·  {favorites} Favorites  ·  Total Playtime: {}",
                        format_playtime(total_secs)
                    )
                };
                ui.label(RichText::new(stats_text).size(11.5).color(p.text_muted));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Hero primary action
                if selected.is_configured() {
                    let play_label = if self.is_running(&selected.id) {
                        "▶ Launch Again"
                    } else {
                        "▶ Play"
                    };
                    let play_btn = egui::Button::new(
                        RichText::new(play_label)
                            .size(15.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(p.pink)
                    .stroke(Stroke::new(1.2, Color32::WHITE.gamma_multiply(0.6)))
                    .corner_radius(CornerRadius::same(14));
                    if ui.add_sized([124.0, 44.0], play_btn).clicked() {
                        self.trigger_launch(&selected.id, LaunchMode::Game);
                    }

                    if selected.has_custom_exe() {
                        let cfg_btn = egui::Button::new(
                            RichText::new("Config").size(13.0).color(p.text_primary),
                        )
                        .fill(p.card_fill_hover)
                        .stroke(Stroke::new(1.0, p.blue))
                        .corner_radius(CornerRadius::same(12));
                        if ui.add_sized([76.0, 40.0], cfg_btn).clicked() {
                            self.trigger_launch(&selected.id, LaunchMode::CustomConfig);
                        }
                    }
                } else {
                    let link_btn = egui::Button::new(
                        RichText::new("Locate Exe")
                            .size(13.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(p.blue)
                    .stroke(Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.65)))
                    .corner_radius(CornerRadius::same(14));
                    if ui.add_sized([132.0, 42.0], link_btn).clicked() {
                        self.browse_exe_for_game(&selected.id);
                    }
                }

                // Detail drawer toggle
                let d_label = if self.show_detail_drawer {
                    "Hide Details"
                } else {
                    "Details"
                };
                let d_btn = egui::Button::new(
                    RichText::new(d_label).size(12.0).color(p.text_primary),
                )
                .fill(p.card_fill)
                .stroke(Stroke::new(1.0, p.card_stroke))
                .corner_radius(CornerRadius::same(10));
                if ui.add_sized([88.0, 34.0], d_btn).clicked() {
                    self.show_detail_drawer = !self.show_detail_drawer;
                }
            });
        });
    }

    fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let bar_frame = Frame::NONE
            .fill(p.panel_fill.gamma_multiply(0.92))
            .stroke(Stroke::new(1.0, p.card_stroke))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(12, 8));

        bar_frame.show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // Filter tabs
                for tab in FilterTab::ALL {
                    let active = self.filter_tab == tab;
                    let text = RichText::new(tab.label())
                        .size(12.5)
                        .strong()
                        .color(if active { Color32::WHITE } else { p.text_primary });
                    let btn = egui::Button::new(text)
                        .fill(if active { p.chip_active } else { p.chip_fill })
                        .stroke(Stroke::new(
                            1.0,
                            if active { p.pink_deep.gamma_multiply(0.5) } else { p.card_stroke },
                        ))
                        .corner_radius(CornerRadius::same(14));
                    if ui.add(btn).clicked() {
                        self.filter_tab = tab;
                    }
                }

                ui.add_space(6.0);
                // Search input
                let search = egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search TH07, Yuyuko, 妖々夢...")
                    .desired_width(210.0)
                    .margin(Margin::symmetric(10, 6));
                ui.add(search);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Grid / List toggle
                    let view_label = match self.config.view_mode {
                        ViewMode::Grid => "▤ List",
                        ViewMode::List => "▦ Grid",
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(view_label).size(12.0))
                                .fill(p.chip_fill)
                                .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        self.config.view_mode = match self.config.view_mode {
                            ViewMode::Grid => ViewMode::List,
                            ViewMode::List => ViewMode::Grid,
                        };
                        self.save_config();
                    }

                    // Sort dropdown
                    egui::ComboBox::from_id_salt("sort_combo")
                        .width(116.0)
                        .selected_text(format!("Sort: {}", self.config.sort_mode.label()))
                        .show_ui(ui, |ui| {
                            for mode in SortMode::ALL {
                                if ui
                                    .selectable_value(&mut self.config.sort_mode, mode, mode.label())
                                    .changed()
                                {
                                    self.save_config();
                                }
                            }
                        });

                    // Ready-only quick checkbox
                    if ui
                        .checkbox(&mut self.config.hide_unconfigured, "Only Ready")
                        .changed()
                    {
                        self.save_config();
                    }
                });
            });
        });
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
                let spacing = 12.0;
                let min_card_w = 224.0;
                let cols = ((avail + spacing) / (min_card_w + spacing)).floor().max(1.0) as usize;
                let card_w = ((avail - spacing * (cols.saturating_sub(1) as f32)) / cols as f32)
                    .floor()
                    .max(200.0);
                let card_h = 192.0;

                for row_chunk in indices.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for &idx in row_chunk {
                            let game = &self.config.games[idx];
                            let is_selected = self.config.selected_game_id.as_deref() == Some(game.id.as_str());
                            let is_running = self.is_running(&game.id);

                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                            let hovered = resp.hovered();
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let draw_rect = if hovered {
                                rect.translate(Vec2::new(0.0, -2.0))
                            } else {
                                rect
                            };

                            // Card shadow & frosted glass body
                            ui.painter().rect_filled(
                                draw_rect.translate(Vec2::new(0.0, if hovered { 5.0 } else { 2.5 })),
                                CornerRadius::same(14),
                                p.shadow,
                            );
                            ui.painter().rect_filled(
                                draw_rect,
                                CornerRadius::same(14),
                                if hovered || is_selected {
                                    p.card_fill_hover
                                } else {
                                    p.card_fill
                                },
                            );

                            // Top artwork banner with rounded top corners matching the card
                            let banner_rect = Rect::from_min_size(draw_rect.min, Vec2::new(card_w, 78.0));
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

                            // Favorite star button in top-right corner of banner
                            let star_rect = Rect::from_min_size(
                                Pos2::new(draw_rect.right() - 34.0, draw_rect.top() + 8.0),
                                Vec2::splat(26.0),
                            );
                            let star_resp = ui.interact(
                                star_rect,
                                ui.id().with(("fav_btn", &game.id)),
                                Sense::click(),
                            );
                            let star_bg = if game.favorite {
                                p.pink
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, if p.is_dark { 60 } else { 170 })
                            };
                            ui.painter()
                                .circle_filled(star_rect.center(), 11.5, star_bg);
                            ui.painter().text(
                                star_rect.center(),
                                Align2::CENTER_CENTER,
                                if game.favorite { "★" } else { "☆" },
                                FontId::proportional(13.0),
                                if game.favorite {
                                    Color32::WHITE
                                } else {
                                    p.text_primary
                                },
                            );
                            if star_resp.clicked() {
                                clicked_fav = Some(game.id.clone());
                            }

                            // Title & metadata clipped cleanly inside card width
                            let body_left = draw_rect.left() + 12.0;
                            let body_w = card_w - 24.0;
                            let body_clip = ui.painter().with_clip_rect(
                                Rect::from_min_size(
                                    Pos2::new(body_left, banner_rect.bottom() + 2.0),
                                    Vec2::new(body_w, 72.0),
                                ),
                            );
                            let mut title_display = game.title.clone();
                            if title_display.chars().count() > 28 {
                                title_display = title_display.chars().take(27).collect::<String>() + "…";
                            }
                            body_clip.text(
                                Pos2::new(body_left, banner_rect.bottom() + 9.0),
                                Align2::LEFT_TOP,
                                title_display,
                                FontId::proportional(13.5),
                                p.text_primary,
                            );
                            body_clip.text(
                                Pos2::new(body_left, banner_rect.bottom() + 29.0),
                                Align2::LEFT_TOP,
                                format!("{} · {}", game.kind.label(), game.year),
                                FontId::proportional(11.0),
                                p.text_muted,
                            );

                            // Status + playtime line
                            let status_y = banner_rect.bottom() + 50.0;
                            let (dot_col, status_str) = if is_running {
                                (p.running_gold, "Running")
                            } else if game.exe_exists() {
                                (p.ready_green, "Ready")
                            } else if game.is_configured() {
                                (p.missing_rose, "Missing file")
                            } else {
                                (p.text_muted, "Not linked")
                            };
                            body_clip.circle_filled(Pos2::new(body_left + 4.0, status_y + 6.5), 4.0, dot_col);
                            body_clip.text(
                                Pos2::new(body_left + 13.0, status_y),
                                Align2::LEFT_TOP,
                                status_str,
                                FontId::proportional(11.5),
                                dot_col,
                            );
                            if game.total_play_secs > 0 || game.play_count > 0 {
                                body_clip.text(
                                    Pos2::new(draw_rect.right() - 12.0, status_y),
                                    Align2::RIGHT_TOP,
                                    format_playtime(game.total_play_secs),
                                    FontId::proportional(11.0),
                                    p.text_secondary,
                                );
                            }

                            // Bottom primary action strip inside card
                            let btn_rect = Rect::from_min_size(
                                Pos2::new(body_left, draw_rect.bottom() - 36.0),
                                Vec2::new(body_w, 26.0),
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
                            ui.painter().rect_filled(btn_rect, CornerRadius::same(8), btn_fill);
                            ui.painter().text(
                                btn_rect.center(),
                                Align2::CENTER_CENTER,
                                if game.is_configured() {
                                    if is_running { "▶ Running..." } else { "▶ Play" }
                                } else {
                                    "Link Executable"
                                },
                                FontId::proportional(12.0),
                                btn_fg,
                            );

                            // Crisp rounded card border painted last so it cleanly frames the banner
                            let border_stroke = if is_selected {
                                Stroke::new(2.0, p.card_stroke_active)
                            } else if hovered {
                                Stroke::new(1.6, p.blue)
                            } else {
                                Stroke::new(1.1, p.card_stroke)
                            };
                            ui.painter().rect_stroke(
                                draw_rect,
                                CornerRadius::same(14),
                                border_stroke,
                                StrokeKind::Inside,
                            );

                            if action_resp.clicked() {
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
                            } else if resp.clicked() && !star_resp.clicked() {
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
                .fill(if is_selected { p.card_fill_hover } else { p.card_fill })
                .stroke(Stroke::new(
                    if is_selected { 1.6 } else { 1.0 },
                    if is_selected { p.card_stroke_active } else { p.card_stroke },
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
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(
                                RichText::new(&game.title)
                                    .size(13.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(format!("{} · {} · {}", game.japanese_title, game.kind.label(), game.year))
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if game.is_configured() {
                                let label = if is_running { "Running" } else { "▶ Play" };
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
                                            .fill(p.pink)
                                            .corner_radius(CornerRadius::same(8)),
                                    )
                                    .clicked()
                                {
                                    clicked_play = Some(game.id.clone());
                                }
                            } else if ui
                                .add(
                                    egui::Button::new(RichText::new("Link Exe").color(p.text_primary))
                                        .fill(p.blue_soft)
                                        .corner_radius(CornerRadius::same(8)),
                                )
                                .clicked()
                            {
                                clicked_browse = Some(game.id.clone());
                            }

                            ui.label(
                                RichText::new(format_playtime(game.total_play_secs))
                                    .size(11.5)
                                    .color(p.text_secondary),
                            );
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
            .fill(p.panel_fill)
            .stroke(Stroke::new(1.1, p.card_stroke))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(14));

        panel_frame.show(ui, |ui| {
            ScrollArea::vertical().id_salt("drawer_scroll").show(ui, |ui| {
                let g = &mut self.config.games[pos];

                // Mini cover header with rounded corners on all 4 sides
                let avail_w = (ui.available_width() - 6.0).max(160.0);
                let (banner_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 92.0), Sense::hover());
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

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&g.title).size(16.0).strong().color(p.text_primary));
                });
                ui.label(RichText::new(format!("{} ({})", g.subtitle, g.year)).size(12.0).color(p.text_secondary));
                ui.add_space(4.0);
                ui.label(RichText::new(&g.description).size(12.0).color(p.text_secondary));

                // Tags
                if !g.tags.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for tag in &g.tags {
                            let r = draw_pill(
                                ui.painter(),
                                tag,
                                ui.cursor().min,
                                p.surface_tint,
                                p.pink_deep,
                                Some(Stroke::new(0.8, p.pink_soft)),
                            );
                            ui.add_space(r.width() + 5.0);
                        }
                    });
                }

                ui.add_space(10.0);
                // Primary action buttons
                ui.horizontal(|ui| {
                    let play_btn = egui::Button::new(
                        RichText::new(if g.is_configured() { "▶ Play Game" } else { "Link Executable" })
                            .size(13.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(if g.is_configured() { p.pink } else { p.blue })
                    .corner_radius(CornerRadius::same(10));
                    if ui.add_sized([ui.available_width() - 42.0, 36.0], play_btn).clicked() {
                        if g.is_configured() {
                            launch_mode = Some(LaunchMode::Game);
                        } else {
                            browse_main = true;
                        }
                    }

                    let fav_btn = egui::Button::new(
                        RichText::new(if g.favorite { "★" } else { "☆" })
                            .size(16.0)
                            .color(if g.favorite { Color32::WHITE } else { p.pink }),
                    )
                    .fill(if g.favorite { p.pink } else { p.chip_fill })
                    .corner_radius(CornerRadius::same(10));
                    if ui.add_sized([34.0, 36.0], fav_btn).clicked() {
                        g.favorite = !g.favorite;
                        dirty = true;
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    if g.has_custom_exe()
                        && ui
                            .button("⚙ custom.exe")
                            .clicked()
                    {
                        launch_mode = Some(LaunchMode::CustomConfig);
                    }
                    if let Some(dir) = g.game_dir() {
                        if ui.button("Open Folder").clicked() {
                            open_dir_path = Some(dir);
                        }
                    }
                    if self.config.thcrap_loader_path.as_deref().is_some_and(|s| !s.trim().is_empty())
                        && ui.button("Launch thcrap").clicked()
                    {
                        launch_mode = Some(LaunchMode::Thcrap);
                    }
                });

                ui.add_space(10.0);
                ui.separator();

                // Stats card
                ui.label(RichText::new("Play Stats").size(12.5).strong().color(p.text_primary));
                egui::Grid::new("stats_grid")
                    .num_columns(2)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Total Playtime").size(11.5).color(p.text_muted));
                        ui.label(RichText::new(format_playtime(g.total_play_secs)).size(11.5).strong());
                        ui.end_row();
                        ui.label(RichText::new("Launches").size(11.5).color(p.text_muted));
                        ui.label(RichText::new(g.play_count.to_string()).size(11.5).strong());
                        ui.end_row();
                        ui.label(RichText::new("Last Played").size(11.5).color(p.text_muted));
                        ui.label(RichText::new(format_relative_time(g.last_played_unix)).size(11.5).strong());
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.separator();

                // Executables & Options
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Paths & Launch Options").size(12.5).strong().color(p.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(if self.edit_mode { "Done" } else { "Edit" }).clicked() {
                            self.edit_mode = !self.edit_mode;
                        }
                    });
                });

                let exe_label = shorten_path(g.exe_path.as_deref().unwrap_or("Not configured"), 34);
                let exe_ok = g.exe_exists();
                let exe_configured = g.is_configured();
                ui.label(RichText::new("Game Executable").size(11.0).color(p.text_muted));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&exe_label)
                            .size(11.0)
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

                if self.edit_mode {
                    ui.add_space(4.0);
                    ui.label(RichText::new("custom.exe Path").size(11.0).color(p.text_muted));
                    ui.horizontal(|ui| {
                        let c_label = g.custom_exe_path.as_deref().unwrap_or("Auto-detect");
                        ui.label(RichText::new(shorten_path(c_label, 30)).size(11.0));
                        if ui.small_button("Browse").clicked() {
                            browse_custom = true;
                        }
                    });

                    ui.label(RichText::new("vpatch.exe Path").size(11.0).color(p.text_muted));
                    ui.horizontal(|ui| {
                        let v_label = g.vpatch_path.as_deref().unwrap_or("Auto-detect");
                        ui.label(RichText::new(shorten_path(v_label, 30)).size(11.0));
                        if ui.small_button("Browse").clicked() {
                            browse_vpatch = true;
                        }
                    });

                    ui.label(RichText::new("Launch Arguments").size(11.0).color(p.text_muted));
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

                    ui.label(RichText::new("thcrap Game ID").size(11.0).color(p.text_muted));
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

                ui.add_space(4.0);
                if ui.checkbox(&mut g.use_vpatch, "Prefer vpatch.exe when available").changed() {
                    dirty = true;
                }
                if ui.checkbox(&mut g.use_thcrap, "Launch via thcrap patcher by default").changed() {
                    dirty = true;
                }

                ui.add_space(8.0);
                ui.label(RichText::new("Personal Notes").size(12.0).strong().color(p.text_primary));
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut g.notes)
                            .hint_text("High score goals, shot type favorites, spell cards...")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    dirty = true;
                }

                if g.is_custom {
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Remove Custom Game").color(p.missing_rose))
                                .fill(p.card_fill),
                        )
                        .clicked()
                    {
                        delete_custom = true;
                    }
                }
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
                left: 16,
                right: 16,
                top: 12,
                bottom: 14,
            }))
            .show(ctx, |ui| {
                self.render_header(ui, &p);
                ui.add_space(10.0);
                self.render_stats_and_hero(ui, &p);
                ui.add_space(10.0);
                self.render_toolbar(ui, &p);
                ui.add_space(10.0);

                let indices = self.filtered_game_indices();
                let show_drawer = self.show_detail_drawer && ui.available_width() > 740.0;

                if show_drawer {
                    let drawer_w = 310.0;
                    let main_w = (ui.available_width() - drawer_w - 12.0).max(320.0);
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
