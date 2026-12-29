use crate::launcher::{
    apply_scan_matches, compute_scan_matches, launch_entry, open_folder, AsyncScanResult,
    LaunchMode, RunningProcess, ScanTarget,
};
use crate::model::{
    format_playtime, format_relative_time, now_unix, FilterTab, GameEntry, GameKind,
    GamePathStatus, LauncherConfig, SortMode, ThemeVariant, ViewMode,
};
use crate::theme::{
    apply_egui_style, draw_pill, ease_out_cubic, exp_approach, lerp_color, lerp_f32,
    paint_backdrop, paint_game_banner_art, paint_play_triangle, paint_pulsing_dot, paint_spinner,
    paint_star_icon, paint_ui_icon, paint_ui_icon_rotated, paint_window_control_icon,
    paint_yuyuko_crest, semibold_font, Palette, SakuraField,
};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect,
    ResizeDirection, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct Toast {
    message: String,
    is_error: bool,
    created_at: Instant,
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

    // Performance caches (eliminates per-frame filesystem I/O & string allocations)
    path_cache: HashMap<String, GamePathStatus>,
    search_haystacks: HashMap<String, String>,
    display_titles: HashMap<String, String>,
    filtered_indices: Vec<usize>,
    filtered_dirty: bool,
    ready_count: usize,
    last_path_probe: Instant,
    was_focused: bool,

    // Async folder scanning & debounced persistence
    scan_rx: Option<mpsc::Receiver<AsyncScanResult>>,
    pending_save_at: Option<Instant>,

    // Smooth UI animation states
    theme_t: f32,
    last_styled_theme_t: f32,
    drawer_t: f32,
    detail_enter_t: f32,
    modal_veil_t: f32,
    tab_pill_left: f32,
    tab_pill_width: f32,
    tab_pill_init: bool,
    gear_angle: f32,
    theme_icon_spin: f32,
    hover_anims: HashMap<egui::Id, f32>,
    frame_animating: bool,
    focus_search_requested: bool,
}

impl YuyukoLauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = LauncherConfig::load();
        crate::theme::load_windows_fonts(&cc.egui_ctx);
        let initial_theme_t = match config.theme {
            ThemeVariant::Hakugyokurou => 0.0,
            ThemeVariant::SaigyouTwilight => 1.0,
        };
        let palette = Palette::blended(initial_theme_t);
        apply_egui_style(&cc.egui_ctx, &palette);

        let now = Instant::now();
        let mut app = Self {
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
            last_time: now,
            elapsed: 0.0,
            path_cache: HashMap::new(),
            search_haystacks: HashMap::new(),
            display_titles: HashMap::new(),
            filtered_indices: Vec::new(),
            filtered_dirty: true,
            ready_count: 0,
            last_path_probe: now,
            was_focused: true,
            scan_rx: None,
            pending_save_at: None,
            theme_t: initial_theme_t,
            last_styled_theme_t: initial_theme_t,
            drawer_t: 1.0,
            detail_enter_t: 1.0,
            modal_veil_t: 0.0,
            tab_pill_left: 0.0,
            tab_pill_width: 0.0,
            tab_pill_init: false,
            gear_angle: 0.0,
            theme_icon_spin: 0.0,
            hover_anims: HashMap::with_capacity(64),
            frame_animating: false,
            focus_search_requested: false,
        };
        app.rebuild_all_caches();
        app
    }

    fn rebuild_all_caches(&mut self) {
        self.path_cache.clear();
        self.search_haystacks.clear();
        self.display_titles.clear();
        let mut ready = 0usize;
        for g in &self.config.games {
            if g.is_configured() {
                ready += 1;
            }
            self.path_cache.insert(g.id.clone(), g.probe_path_status());
            self.search_haystacks.insert(g.id.clone(), g.build_search_haystack());
            self.display_titles.insert(g.id.clone(), truncate_title(&g.title, 26));
        }
        self.ready_count = ready;
        self.last_path_probe = Instant::now();
        self.filtered_dirty = true;
    }

    fn refresh_path_cache_all(&mut self) {
        let mut ready = 0usize;
        for g in &self.config.games {
            if g.is_configured() {
                ready += 1;
            }
            self.path_cache.insert(g.id.clone(), g.probe_path_status());
        }
        self.ready_count = ready;
        self.last_path_probe = Instant::now();
    }

    fn refresh_game_cache(&mut self, game_id: &str) {
        if let Some(g) = self.config.games.iter().find(|g| g.id == game_id) {
            self.path_cache.insert(g.id.clone(), g.probe_path_status());
            self.search_haystacks.insert(g.id.clone(), g.build_search_haystack());
            self.display_titles.insert(g.id.clone(), truncate_title(&g.title, 26));
        } else {
            self.path_cache.remove(game_id);
            self.search_haystacks.remove(game_id);
            self.display_titles.remove(game_id);
        }
        self.ready_count = self.config.games.iter().filter(|g| g.is_configured()).count();
        self.filtered_dirty = true;
    }

    fn cached_status(&self, game_id: &str) -> GamePathStatus {
        self.path_cache.get(game_id).cloned().unwrap_or_default()
    }

    fn ensure_filtered_indices(&mut self) {
        if !self.filtered_dirty {
            return;
        }
        let q_lower = self.search_query.trim().to_lowercase();
        let has_query = !q_lower.is_empty();

        self.filtered_indices.clear();
        for (i, g) in self.config.games.iter().enumerate() {
            if self.config.hide_unconfigured && !g.is_configured() {
                continue;
            }
            if !g.matches_filter(self.filter_tab) {
                continue;
            }
            if has_query {
                let matched = self
                    .search_haystacks
                    .get(&g.id)
                    .is_some_and(|h| h.contains(&q_lower));
                if !matched {
                    continue;
                }
            }
            self.filtered_indices.push(i);
        }

        let games = &self.config.games;
        match self.config.sort_mode {
            SortMode::SeriesOrder => {
                self.filtered_indices.sort_by_key(|&i| games[i].sort_order);
            }
            SortMode::Title => {
                self.filtered_indices.sort_by(|&a, &b| {
                    games[a]
                        .title
                        .as_bytes()
                        .iter()
                        .map(|c| c.to_ascii_lowercase())
                        .cmp(games[b].title.as_bytes().iter().map(|c| c.to_ascii_lowercase()))
                });
            }
            SortMode::MostPlayed => {
                self.filtered_indices.sort_by(|&a, &b| {
                    games[b]
                        .total_play_secs
                        .cmp(&games[a].total_play_secs)
                        .then_with(|| games[b].play_count.cmp(&games[a].play_count))
                });
            }
            SortMode::RecentlyPlayed => {
                self.filtered_indices.sort_by(|&a, &b| {
                    games[b]
                        .last_played_unix
                        .unwrap_or(0)
                        .cmp(&games[a].last_played_unix.unwrap_or(0))
                        .then_with(|| games[a].sort_order.cmp(&games[b].sort_order))
                });
            }
        }
        self.filtered_dirty = false;
    }

    /// Frame-rate independent hover/state spring backed by `self.hover_anims`.
    fn anim_value(&mut self, id: egui::Id, target: f32, speed: f32, dt: f32) -> f32 {
        let entry = self.hover_anims.entry(id).or_insert(target);
        if exp_approach(entry, target, speed, dt) {
            self.frame_animating = true;
        }
        *entry
    }

    fn push_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        let now = Instant::now();
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            created_at: now,
            expires_at: now + Duration::from_secs(if is_error { 5 } else { 3 }),
        });
    }

    fn save_config_now(&mut self) {
        self.pending_save_at = None;
        if let Err(err) = self.config.save() {
            self.push_toast(err, true);
        }
    }

    fn schedule_save(&mut self) {
        self.pending_save_at = Some(Instant::now() + Duration::from_millis(350));
    }

    fn flush_debounced_save(&mut self, now: Instant) {
        if let Some(due) = self.pending_save_at {
            if now >= due {
                self.save_config_now();
            }
        }
    }

    fn select_game(&mut self, id: String) {
        let changed = self.config.selected_game_id.as_deref() != Some(id.as_str());
        self.config.selected_game_id = Some(id);
        if changed {
            self.edit_mode = false;
            self.detail_enter_t = 0.0;
            self.frame_animating = true;
            self.schedule_save();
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
            self.filtered_dirty = true;
            self.save_config_now();
        }
    }

    fn poll_async_scan(&mut self) {
        let Some(rx) = &self.scan_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.scan_rx = None;
                let summary = apply_scan_matches(
                    &mut self.config.games,
                    result.exes_scanned,
                    result.matches,
                );
                let folder_str = result.folder.to_string_lossy().to_string();
                if !self.config.scan_directories.contains(&folder_str) {
                    self.config.scan_directories.push(folder_str);
                }
                self.refresh_path_cache_all();
                self.filtered_dirty = true;
                self.save_config_now();
                self.push_toast(
                    format!(
                        "Scanned {} exes: {} newly linked, {} updated.",
                        summary.exes_scanned, summary.newly_linked, summary.updated
                    ),
                    false,
                );
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.scan_rx = None;
            }
        }
    }

    fn is_running(&self, game_id: &str) -> bool {
        self.running.iter().any(|r| r.game_id == game_id)
    }

    fn trigger_launch(&mut self, game_id: &str, mode: LaunchMode, burst_origin: Option<Pos2>, p: &Palette) {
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
                if let Some(origin) = burst_origin {
                    self.sakura.spawn_burst(origin, 9, p.pink, p.blue);
                }
                if let Some(proc_info) = maybe_proc {
                    if let Some(game) = self.config.games.iter_mut().find(|g| g.id == game_id) {
                        game.play_count = game.play_count.saturating_add(1);
                        game.last_played_unix = Some(now_unix());
                    }
                    self.running.push(proc_info);
                    self.filtered_dirty = true;
                    self.save_config_now();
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
            self.refresh_game_cache(game_id);
            self.save_config_now();
            if found_custom {
                self.push_toast("Linked game executable (and detected custom.exe)!", false);
            } else {
                self.push_toast("Linked game executable!", false);
            }
        }
    }

    fn run_folder_scan(&mut self) {
        if self.scan_rx.is_some() {
            return;
        }
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select Folder Containing Touhou Games")
            .pick_folder()
        {
            let targets: Vec<ScanTarget> = self.config.games.iter().map(ScanTarget::from).collect();
            let (tx, rx) = mpsc::channel();
            self.scan_rx = Some(rx);
            self.push_toast("Scanning folder for Touhou games...", false);
            std::thread::spawn(move || {
                let res = compute_scan_matches(&folder, &targets);
                let _ = tx.send(res);
            });
        }
    }

    fn render_custom_titlebar(&mut self, ctx: &egui::Context, p: &Palette, dt: f32) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let bar_h = 46.0;

        let total = self.config.games.len();
        let ready = self.ready_count;
        let running_count = self.running.len();
        let is_scanning = self.scan_rx.is_some();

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
                let tile_w = if is_scanning { 216.0 } else { 196.0 };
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

                // Left crest + minimal title + subtle ready count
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

                let ready_pos = Pos2::new(rect.left() + 154.0, cy);
                let ready_galley = ui.painter().layout_no_wrap(
                    format!("·  {ready}/{total} ready"),
                    FontId::proportional(12.0),
                    p.text_muted,
                );
                let ready_w = ready_galley.size().x;
                ui.painter().galley(
                    Pos2::new(ready_pos.x, (cy - ready_galley.size().y * 0.5).round()),
                    ready_galley,
                    p.text_muted,
                );

                if running_count > 0 {
                    let dot_x = ready_pos.x + ready_w + 16.0;
                    paint_pulsing_dot(ui.painter(), Pos2::new(dot_x, cy), 3.4, p.running_gold, self.elapsed, true);
                    ui.painter().text(
                        Pos2::new(dot_x + 9.0, cy),
                        Align2::LEFT_CENTER,
                        format!("{running_count} running"),
                        semibold_font(12.0),
                        p.running_gold,
                    );
                }

                // Contrasting frosted tile for top-bar options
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
                let hover_fill = lerp_color(
                    Color32::from_rgba_unmultiplied(255, 255, 255, 190),
                    Color32::from_rgba_unmultiplied(125, 211, 252, 36),
                    p.twilight_t,
                );

                let mut x = tile_rect.left() + 3.0;

                // Scan button (with live spinner while scanning in background)
                let scan_w = if is_scanning { 76.0 } else { 56.0 };
                let scan_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(scan_w, inner_h));
                let scan_id = egui::Id::new("tb_scan");
                let scan_resp = ui
                    .interact(scan_rect, scan_id, Sense::click())
                    .on_hover_text(if is_scanning {
                        "Scanning folder in background..."
                    } else {
                        "Scan a folder for Touhou games"
                    });
                let scan_ht = self.anim_value(scan_id, if scan_resp.hovered() && !is_scanning { 1.0 } else { 0.0 }, 16.0, dt);
                if scan_resp.hovered() && !is_scanning {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if scan_ht > 0.01 {
                    ui.painter().rect_filled(scan_rect, CornerRadius::same(8), hover_fill.gamma_multiply(scan_ht));
                }
                if is_scanning {
                    paint_spinner(
                        ui.painter(),
                        Pos2::new(scan_rect.left() + 13.0, scan_rect.center().y),
                        4.8,
                        self.elapsed,
                        p.blue_deep,
                    );
                    ui.painter().text(
                        Pos2::new((scan_rect.left() + 24.0).round(), scan_rect.center().y.round()),
                        Align2::LEFT_CENTER,
                        "Scan…",
                        semibold_font(12.0),
                        p.blue_deep,
                    );
                } else {
                    ui.painter().text(
                        Pos2::new(scan_rect.center().x.round(), scan_rect.center().y.round()),
                        Align2::CENTER_CENTER,
                        "Scan",
                        semibold_font(12.0),
                        p.blue_deep,
                    );
                }
                if scan_resp.clicked() && !is_scanning {
                    action_scan = true;
                }
                x = scan_rect.right() + 2.0;

                // + Add button
                let add_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(62.0, inner_h));
                let add_id = egui::Id::new("tb_add");
                let add_resp = ui
                    .interact(add_rect, add_id, Sense::click())
                    .on_hover_text("Add custom Touhou / fangame");
                let add_ht = self.anim_value(add_id, if add_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                if add_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if add_ht > 0.01 {
                    ui.painter().rect_filled(add_rect, CornerRadius::same(8), hover_fill.gamma_multiply(add_ht));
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

                // Theme vector icon button with smooth spin on toggle
                let theme_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                let theme_id = egui::Id::new("tb_theme");
                let theme_tip = if p.is_dark { "Switch to Day theme" } else { "Switch to Dusk theme" };
                let theme_resp = ui
                    .interact(theme_rect, theme_id, Sense::click())
                    .on_hover_text(theme_tip);
                let theme_ht = self.anim_value(theme_id, if theme_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                if theme_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if theme_ht > 0.01 {
                    ui.painter().rect_filled(theme_rect, CornerRadius::same(8), hover_fill.gamma_multiply(theme_ht));
                }
                if exp_approach(&mut self.theme_icon_spin, 0.0, 9.0, dt) {
                    self.frame_animating = true;
                }
                paint_ui_icon_rotated(
                    ui.painter(),
                    theme_rect.center(),
                    if p.is_dark { "sun" } else { "moon" },
                    lerp_color(p.text_secondary, p.text_primary, theme_ht),
                    false,
                    self.theme_icon_spin + theme_ht * 0.22,
                );
                if theme_resp.clicked() {
                    action_theme = true;
                }
                x = theme_rect.right() + 2.0;

                // Settings vector icon button with gentle cog rotation on hover
                let set_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                let set_id = egui::Id::new("tb_settings");
                let set_resp = ui
                    .interact(set_rect, set_id, Sense::click())
                    .on_hover_text("Settings");
                let set_ht = self.anim_value(set_id, if set_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                if set_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    self.gear_angle += dt * 1.8;
                    self.frame_animating = true;
                }
                if set_ht > 0.01 {
                    ui.painter().rect_filled(set_rect, CornerRadius::same(8), hover_fill.gamma_multiply(set_ht));
                }
                paint_ui_icon_rotated(
                    ui.painter(),
                    set_rect.center(),
                    "gear",
                    lerp_color(p.text_secondary, p.text_primary, set_ht),
                    false,
                    self.gear_angle,
                );
                if set_resp.clicked() {
                    action_settings = true;
                }

                // Right-side custom window controls with smooth hover fade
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
                    let id = egui::Id::new(id_str);
                    let resp = ui.interact(b_rect, id, Sense::click());
                    let is_close = kind == 3;
                    let ht = self.anim_value(id, if resp.hovered() { 1.0 } else { 0.0 }, 18.0, dt);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if ht > 0.01 {
                        let fill = if is_close {
                            Color32::from_rgb(236, 90, 140)
                        } else {
                            lerp_color(
                                Color32::from_rgba_unmultiplied(255, 255, 255, 175),
                                Color32::from_rgba_unmultiplied(125, 211, 252, 50),
                                p.twilight_t,
                            )
                        };
                        ui.painter().rect_filled(b_rect, CornerRadius::same(8), fill.gamma_multiply(ht));
                    }
                    let icon_col = if is_close {
                        lerp_color(p.pink_deep, Color32::WHITE, ht)
                    } else {
                        lerp_color(p.text_secondary, p.text_primary, ht)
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
            self.theme_icon_spin = std::f32::consts::PI * 0.85;
            self.frame_animating = true;
            self.save_config_now();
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

    fn render_toolbar(&mut self, ui: &mut egui::Ui, p: &Palette, dt: f32) {
        let row_h = 32.0;
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), row_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                // Reserve a painter slot *behind* the tab labels for the smoothly sliding active pill
                let pill_shape_idx = ui.painter().add(egui::Shape::Noop);
                let mut active_tab_rect: Option<Rect> = None;

                let hover_tint = lerp_color(
                    Color32::from_rgba_unmultiplied(255, 255, 255, 130),
                    Color32::from_rgba_unmultiplied(125, 211, 252, 26),
                    p.twilight_t,
                );

                for tab in FilterTab::ALL {
                    let active = self.filter_tab == tab;
                    let tab_id = egui::Id::new(("filter_tab", tab.label()));
                    let galley = ui.painter().layout_no_wrap(
                        tab.label().to_string(),
                        semibold_font(12.0),
                        if active { Color32::WHITE } else { p.text_secondary },
                    );
                    let size = Vec2::new((galley.size().x + 22.0).round(), 26.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    let ht = self.anim_value(tab_id, if resp.hovered() && !active { 1.0 } else { 0.0 }, 16.0, dt);

                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if !active && ht > 0.01 {
                        ui.painter().rect_filled(rect, CornerRadius::same(11), hover_tint.gamma_multiply(ht));
                    }
                    let fg = if active {
                        Color32::WHITE
                    } else {
                        lerp_color(p.text_secondary, p.text_primary, ht)
                    };
                    ui.painter().text(
                        Pos2::new(rect.center().x.round(), rect.center().y.round()),
                        Align2::CENTER_CENTER,
                        tab.label(),
                        semibold_font(12.0),
                        fg,
                    );
                    if active {
                        active_tab_rect = Some(rect);
                    }
                    if resp.clicked() && !active {
                        self.filter_tab = tab;
                        self.filtered_dirty = true;
                        self.frame_animating = true;
                    }
                }

                if let Some(target_rect) = active_tab_rect {
                    if !self.tab_pill_init {
                        self.tab_pill_left = target_rect.left();
                        self.tab_pill_width = target_rect.width();
                        self.tab_pill_init = true;
                    } else {
                        let moved_x = exp_approach(&mut self.tab_pill_left, target_rect.left(), 18.0, dt);
                        let moved_w = exp_approach(&mut self.tab_pill_width, target_rect.width(), 18.0, dt);
                        if moved_x || moved_w {
                            self.frame_animating = true;
                        }
                    }
                    let pill_rect = Rect::from_min_size(
                        Pos2::new(self.tab_pill_left, target_rect.top()),
                        Vec2::new(self.tab_pill_width, target_rect.height()),
                    );
                    ui.painter().set(
                        pill_shape_idx,
                        egui::Shape::rect_filled(pill_rect, CornerRadius::same(11), p.chip_active),
                    );
                }

                ui.add_space(6.0);
                // Subtle search input with smooth focus border & Ctrl+F shortcut
                let search_id = egui::Id::new("library_search_input");
                let search_focused = ui.memory(|m| m.has_focus(search_id));
                let search_ft = self.anim_value(
                    egui::Id::new("search_focus_anim"),
                    if search_focused { 1.0 } else { 0.0 },
                    14.0,
                    dt,
                );
                let search_fill = lerp_color(
                    p.panel_fill.gamma_multiply(0.55),
                    p.panel_fill.gamma_multiply(0.88),
                    search_ft,
                );
                let search_stroke = lerp_color(
                    p.card_stroke.gamma_multiply(0.45),
                    p.pink,
                    search_ft,
                );
                Frame::NONE
                    .fill(search_fill)
                    .stroke(Stroke::new(1.0 + search_ft * 0.35, search_stroke))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        let search = egui::TextEdit::singleline(&mut self.search_query)
                            .id(search_id)
                            .hint_text(
                                RichText::new("Search")
                                    .size(12.0)
                                    .color(p.text_muted.gamma_multiply(0.55)),
                            )
                            .frame(false)
                            .desired_width(148.0);
                        let resp = ui.add(search);
                        if self.focus_search_requested {
                            resp.request_focus();
                            self.focus_search_requested = false;
                        }
                        if resp.changed() {
                            self.filtered_dirty = true;
                        }
                    });
                if !self.search_query.is_empty()
                    && ui
                        .add(
                            egui::Button::new(RichText::new("×").size(13.0).color(p.text_muted))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .on_hover_text("Clear search (Esc)")
                        .clicked()
                {
                    self.search_query.clear();
                    self.filtered_dirty = true;
                }

                // Right-aligned unified options tile
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let hover_fill = lerp_color(
                        Color32::from_rgba_unmultiplied(255, 255, 255, 190),
                        Color32::from_rgba_unmultiplied(125, 211, 252, 36),
                        p.twilight_t,
                    );
                    let active_fill = lerp_color(
                        Color32::from_rgba_unmultiplied(239, 108, 162, 42),
                        Color32::from_rgba_unmultiplied(252, 142, 192, 52),
                        p.twilight_t,
                    );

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
                    let ready_id = egui::Id::new("opt_ready");
                    let ready_resp = ui
                        .interact(ready_rect, ready_id, Sense::click())
                        .on_hover_text("Show only installed games");
                    let ready_ht = self.anim_value(ready_id, if ready_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                    let ready_at = self.anim_value(egui::Id::new("opt_ready_active"), if only_ready { 1.0 } else { 0.0 }, 14.0, dt);
                    if ready_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let ready_active_bg = lerp_color(
                        Color32::from_rgba_unmultiplied(42, 168, 134, 34),
                        Color32::from_rgba_unmultiplied(96, 224, 184, 38),
                        p.twilight_t,
                    );
                    if ready_at > 0.01 {
                        ui.painter().rect_filled(ready_rect, CornerRadius::same(8), ready_active_bg.gamma_multiply(ready_at));
                    } else if ready_ht > 0.01 {
                        ui.painter().rect_filled(ready_rect, CornerRadius::same(8), hover_fill.gamma_multiply(ready_ht));
                    }
                    let dot_col = lerp_color(p.text_muted.gamma_multiply(0.6), p.ready_green, ready_at);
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
                        lerp_color(p.text_secondary, p.ready_green, ready_at),
                    );
                    if ready_resp.clicked() {
                        self.config.hide_unconfigured = !self.config.hide_unconfigured;
                        self.filtered_dirty = true;
                        self.save_config_now();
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
                    let sort_btn_id = egui::Id::new("opt_sort");
                    let sort_resp = ui.interact(sort_rect, sort_btn_id, Sense::click());
                    let sort_open = ui.memory(|m| m.is_popup_open(sort_id));
                    let sort_ht = self.anim_value(sort_btn_id, if sort_open || sort_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                    if sort_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if sort_ht > 0.01 {
                        ui.painter().rect_filled(sort_rect, CornerRadius::same(8), hover_fill.gamma_multiply(sort_ht));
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
                                    self.filtered_dirty = true;
                                    self.save_config_now();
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
                    let view_id = egui::Id::new("opt_view");
                    let view_resp = ui
                        .interact(view_rect, view_id, Sense::click())
                        .on_hover_text(view_tip);
                    let view_ht = self.anim_value(view_id, if view_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                    if view_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if view_ht > 0.01 {
                        ui.painter().rect_filled(view_rect, CornerRadius::same(8), hover_fill.gamma_multiply(view_ht));
                    }
                    paint_ui_icon(
                        ui.painter(),
                        view_rect.center(),
                        view_icon,
                        lerp_color(p.text_secondary, p.text_primary, view_ht),
                        false,
                    );
                    if view_resp.clicked() {
                        self.config.view_mode = match self.config.view_mode {
                            ViewMode::Grid => ViewMode::List,
                            ViewMode::List => ViewMode::Grid,
                        };
                        self.save_config_now();
                    }
                    x = view_rect.right() + 2.0;

                    // 4. Details sidebar toggle button
                    let det_rect = Rect::from_min_size(Pos2::new(x, inner_y), Vec2::new(30.0, inner_h));
                    let det_id = egui::Id::new("opt_details");
                    let det_resp = ui
                        .interact(det_rect, det_id, Sense::click())
                        .on_hover_text(if self.show_detail_drawer {
                            "Hide details"
                        } else {
                            "Show details"
                        });
                    let det_ht = self.anim_value(det_id, if det_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                    if det_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if self.show_detail_drawer {
                        ui.painter().rect_filled(det_rect, CornerRadius::same(8), active_fill);
                    } else if det_ht > 0.01 {
                        ui.painter().rect_filled(det_rect, CornerRadius::same(8), hover_fill.gamma_multiply(det_ht));
                    }
                    paint_ui_icon(
                        ui.painter(),
                        det_rect.center(),
                        "sidebar",
                        if self.show_detail_drawer {
                            p.pink_deep
                        } else {
                            lerp_color(p.text_secondary, p.text_primary, det_ht)
                        },
                        self.show_detail_drawer,
                    );
                    if det_resp.clicked() {
                        self.show_detail_drawer = !self.show_detail_drawer;
                        self.frame_animating = true;
                    }
                });
            },
        );
    }

    fn render_game_grid(&mut self, ui: &mut egui::Ui, p: &Palette, dt: f32) {
        if self.filtered_indices.is_empty() {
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

        let mut clicked_select: Option<String> = None;
        let mut clicked_play: Option<(String, Pos2)> = None;
        let mut clicked_browse: Option<String> = None;
        let mut clicked_fav: Option<(String, Pos2)> = None;

        // Snapshot indices slice via length/indexing without reallocating
        let total_items = self.filtered_indices.len();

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

                let num_rows = total_items.div_ceil(cols);
                for row_idx in 0..num_rows {
                    let row_start = row_idx * cols;
                    let row_end = (row_start + cols).min(total_items);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for pos_in_filtered in row_start..row_end {
                            let idx = self.filtered_indices[pos_in_filtered];
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());

                            // Viewport culling: skip all painting & animations for off-screen cards!
                            if !ui.is_rect_visible(rect.expand(24.0)) {
                                continue;
                            }

                            let game_id = self.config.games[idx].id.clone();
                            let is_selected = self.config.selected_game_id.as_deref() == Some(game_id.as_str());
                            let is_running = self.is_running(&game_id);
                            let hovered = ui.rect_contains_pointer(rect);
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }

                            // Smooth spring animations for hover lift & selection accent
                            let hover_t = self.anim_value(
                                egui::Id::new(("card_hover", &game_id)),
                                if hovered { 1.0 } else { 0.0 },
                                15.0,
                                dt,
                            );
                            let select_t = self.anim_value(
                                egui::Id::new(("card_select", &game_id)),
                                if is_selected { 1.0 } else { 0.0 },
                                14.0,
                                dt,
                            );

                            let lift_y = -3.5 * ease_out_cubic(hover_t);
                            let draw_rect = rect.translate(Vec2::new(0.0, lift_y));

                            let status = self.cached_status(&game_id);
                            let game = &self.config.games[idx];
                            let is_configured = game.is_configured();

                            // Soft depth shadow expanding smoothly as card lifts
                            let shadow_y = lerp_f32(2.0, 6.5, hover_t);
                            let shadow_alpha = lerp_f32(0.68, 1.0, hover_t);
                            ui.painter().rect_filled(
                                draw_rect.translate(Vec2::new(0.0, shadow_y)),
                                CornerRadius::same(14),
                                p.shadow.gamma_multiply(shadow_alpha),
                            );

                            let card_bg = lerp_color(
                                p.card_fill.gamma_multiply(0.92),
                                p.card_fill_hover,
                                hover_t.max(select_t * 0.85),
                            );
                            ui.painter().rect_filled(draw_rect, CornerRadius::same(14), card_bg);

                            // Top artwork banner with smooth hover shimmer & sakura bloom breath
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
                                hover_t,
                                self.elapsed,
                            );

                            // Favorite star: fades in smoothly on hover (or always visible if favorited)
                            let star_alpha = if game.favorite { 1.0 } else { hover_t };
                            let star_rect = Rect::from_min_size(
                                Pos2::new(draw_rect.right() - 32.0, draw_rect.top() + 8.0),
                                Vec2::splat(24.0),
                            );
                            let mut star_clicked = false;
                            if star_alpha > 0.02 {
                                let star_resp = ui.interact(
                                    star_rect,
                                    ui.id().with(("fav_btn", &game.id)),
                                    Sense::click(),
                                );
                                let star_bg = if game.favorite {
                                    p.pink
                                } else {
                                    lerp_color(
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 155),
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 50),
                                        p.twilight_t,
                                    )
                                    .gamma_multiply(star_alpha)
                                };
                                let star_r = lerp_f32(8.5, 10.5, star_alpha);
                                ui.painter().circle_filled(star_rect.center(), star_r, star_bg);
                                paint_star_icon(
                                    ui.painter(),
                                    star_rect.center(),
                                    5.6 * lerp_f32(0.85, 1.0, star_alpha),
                                    game.favorite,
                                    if game.favorite {
                                        Color32::WHITE
                                    } else {
                                        p.text_primary.gamma_multiply(star_alpha)
                                    },
                                );
                                if star_resp.clicked() {
                                    star_clicked = true;
                                    clicked_fav = Some((game.id.clone(), star_rect.center()));
                                }
                            }

                            // Minimal 2-line card body: Title + quiet status dot & year/kind
                            let body_left = draw_rect.left() + 13.0;
                            let body_w = card_w - 26.0;
                            let body_clip = ui.painter().with_clip_rect(Rect::from_min_size(
                                Pos2::new(body_left, banner_rect.bottom() + 2.0),
                                Vec2::new(body_w, 64.0),
                            ));
                            let title_display = self
                                .display_titles
                                .get(&game.id)
                                .map(String::as_str)
                                .unwrap_or(&game.title);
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
                            } else if status.exe_exists {
                                p.ready_green
                            } else if is_configured {
                                p.missing_rose
                            } else {
                                p.text_muted.gamma_multiply(0.45)
                            };
                            paint_pulsing_dot(
                                &body_clip,
                                Pos2::new(body_left + 3.5, meta_y + 8.0),
                                3.0,
                                dot_col,
                                self.elapsed,
                                is_running,
                            );
                            body_clip.text(
                                Pos2::new((body_left + 12.0).round(), meta_y),
                                Align2::LEFT_TOP,
                                format!("{} · {}", game.year, game.kind.label()),
                                FontId::proportional(12.0),
                                p.text_muted,
                            );

                            // Smoothly fade & slide in Play/Link pill on hover (or keep visible while running)
                            let pill_t = if is_running { 1.0 } else { hover_t };
                            let mut action_clicked = false;
                            if pill_t > 0.03 {
                                let pill_w = if is_configured { 68.0 } else { 72.0 };
                                let slide_y = (1.0 - ease_out_cubic(pill_t)) * 5.0;
                                let btn_rect = Rect::from_min_size(
                                    Pos2::new(
                                        (draw_rect.right() - 12.0 - pill_w).round(),
                                        (draw_rect.bottom() - 32.0 + slide_y).round(),
                                    ),
                                    Vec2::new(pill_w, 22.0),
                                );
                                let action_resp = ui.interact(
                                    btn_rect,
                                    ui.id().with(("card_act", &game.id)),
                                    Sense::click(),
                                );
                                let btn_fill = if is_configured {
                                    if action_resp.hovered() { p.pink_deep } else { p.pink }
                                } else if action_resp.hovered() {
                                    p.blue_deep
                                } else {
                                    p.blue_soft
                                }
                                .gamma_multiply(pill_t);
                                let btn_fg = if is_configured || action_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    p.text_primary
                                }
                                .gamma_multiply(pill_t);
                                ui.painter().rect_filled(btn_rect, CornerRadius::same(11), btn_fill);
                                let cy = btn_rect.center().y.round();
                                if is_configured && !is_running {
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
                                        if is_configured { "Running" } else { "Link" },
                                        semibold_font(12.0),
                                        btn_fg,
                                    );
                                }
                                if action_resp.clicked() {
                                    action_clicked = true;
                                    if is_configured {
                                        clicked_play = Some((game.id.clone(), btn_rect.center()));
                                    } else {
                                        clicked_browse = Some(game.id.clone());
                                    }
                                }
                            }
                            if game.total_play_secs > 0 && pill_t < 0.92 {
                                let time_alpha = (1.0 - pill_t) * 0.8;
                                body_clip.text(
                                    Pos2::new((draw_rect.right() - 13.0).round(), meta_y),
                                    Align2::RIGHT_TOP,
                                    format_playtime(game.total_play_secs),
                                    FontId::proportional(12.0),
                                    p.text_muted.gamma_multiply(time_alpha),
                                );
                            }

                            // Smoothly interpolated border stroke (rest -> hover -> selected)
                            let rest_stroke_col = p.card_stroke.gamma_multiply(0.5);
                            let hover_stroke_col = lerp_color(rest_stroke_col, p.blue.gamma_multiply(0.85), hover_t);
                            let final_stroke_col = lerp_color(hover_stroke_col, p.card_stroke_active, select_t);
                            let final_stroke_w = lerp_f32(lerp_f32(1.0, 1.3, hover_t), 1.8, select_t);
                            ui.painter().rect_stroke(
                                draw_rect,
                                CornerRadius::same(14),
                                Stroke::new(final_stroke_w, final_stroke_col),
                                StrokeKind::Inside,
                            );

                            if action_clicked {
                                clicked_select = Some(game.id.clone());
                            } else if resp.double_clicked() {
                                clicked_select = Some(game.id.clone());
                                if is_configured {
                                    clicked_play = Some((game.id.clone(), draw_rect.center()));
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

        if let Some((id, origin)) = clicked_fav {
            let mut now_fav = false;
            if let Some(g) = self.config.games.iter_mut().find(|g| g.id == id) {
                g.favorite = !g.favorite;
                now_fav = g.favorite;
            }
            if now_fav {
                self.sakura.spawn_burst(origin, 7, p.pink, p.pink_soft);
            }
            self.filtered_dirty = true;
            self.save_config_now();
        }
        if let Some(id) = clicked_select {
            self.select_game(id);
        }
        if let Some((id, origin)) = clicked_play {
            self.trigger_launch(&id, LaunchMode::Game, Some(origin), p);
        }
        if let Some(id) = clicked_browse {
            self.browse_exe_for_game(&id);
        }
    }

    fn render_game_list(&mut self, ui: &mut egui::Ui, p: &Palette, dt: f32) {
        if self.filtered_indices.is_empty() {
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No matching games found in your library.")
                        .size(16.0)
                        .color(p.text_secondary),
                );
            });
            return;
        }

        let mut clicked_select: Option<String> = None;
        let mut clicked_play: Option<(String, Pos2)> = None;
        let mut clicked_browse: Option<String> = None;

        let total_items = self.filtered_indices.len();
        let row_h = 54.0;

        for pos_in_filtered in 0..total_items {
            let idx = self.filtered_indices[pos_in_filtered];
            let avail_w = (ui.available_width() - 8.0).max(260.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());

            // Viewport culling for off-screen rows
            if !ui.is_rect_visible(rect.expand(16.0)) {
                ui.add_space(5.0);
                continue;
            }

            let game_id = self.config.games[idx].id.clone();
            let is_selected = self.config.selected_game_id.as_deref() == Some(game_id.as_str());
            let is_running = self.is_running(&game_id);
            let hovered = ui.rect_contains_pointer(rect);
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            let hover_t = self.anim_value(
                egui::Id::new(("list_hover", &game_id)),
                if hovered { 1.0 } else { 0.0 },
                16.0,
                dt,
            );
            let select_t = self.anim_value(
                egui::Id::new(("list_select", &game_id)),
                if is_selected { 1.0 } else { 0.0 },
                14.0,
                dt,
            );

            let nudge_x = 2.5 * hover_t;
            let draw_rect = rect.translate(Vec2::new(nudge_x, 0.0));
            let status = self.cached_status(&game_id);
            let game = &self.config.games[idx];
            let is_configured = game.is_configured();

            let row_fill = lerp_color(
                p.card_fill.gamma_multiply(0.85),
                p.card_fill_hover,
                hover_t.max(select_t),
            );
            let row_stroke_col = lerp_color(
                lerp_color(p.card_stroke.gamma_multiply(0.45), p.blue.gamma_multiply(0.8), hover_t),
                p.card_stroke_active,
                select_t,
            );
            ui.painter().rect_filled(draw_rect, CornerRadius::same(12), row_fill);
            ui.painter().rect_stroke(
                draw_rect,
                CornerRadius::same(12),
                Stroke::new(lerp_f32(1.0, 1.5, select_t), row_stroke_col),
                StrokeKind::Inside,
            );

            // Code badge pill
            let code_bg = if game.favorite { p.pink } else { p.blue };
            let pill_pos = Pos2::new(draw_rect.left() + 12.0, (draw_rect.center().y - 10.5).round());
            let pill_r = draw_pill(ui.painter(), &game.code, pill_pos, code_bg, Color32::WHITE, None);

            // Status dot + Title & subtitle
            let text_left = pill_r.right() + 12.0;
            let dot_col = if is_running {
                p.running_gold
            } else if status.exe_exists {
                p.ready_green
            } else if is_configured {
                p.missing_rose
            } else {
                p.text_muted.gamma_multiply(0.45)
            };
            paint_pulsing_dot(
                ui.painter(),
                Pos2::new(text_left + 3.0, (draw_rect.top() + 19.0).round()),
                3.0,
                dot_col,
                self.elapsed,
                is_running,
            );
            ui.painter().text(
                Pos2::new((text_left + 13.0).round(), (draw_rect.top() + 11.0).round()),
                Align2::LEFT_TOP,
                &game.title,
                semibold_font(14.0),
                p.text_primary,
            );
            ui.painter().text(
                Pos2::new((text_left + 13.0).round(), (draw_rect.top() + 30.0).round()),
                Align2::LEFT_TOP,
                format!("{} · {} · {}", game.japanese_title, game.kind.label(), game.year),
                semibold_font(11.5),
                p.text_muted,
            );

            // Right-side action button + playtime
            let btn_w = 72.0;
            let btn_rect = Rect::from_min_size(
                Pos2::new((draw_rect.right() - 12.0 - btn_w).round(), (draw_rect.center().y - 13.0).round()),
                Vec2::new(btn_w, 26.0),
            );
            let btn_resp = ui.interact(btn_rect, ui.id().with(("list_act", &game.id)), Sense::click());
            if btn_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if is_configured {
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
                    clicked_play = Some((game.id.clone(), btn_rect.center()));
                }
            } else {
                let fill = if btn_resp.hovered() {
                    p.blue_soft.gamma_multiply(0.85)
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(btn_rect, CornerRadius::same(8), fill);
                ui.painter().rect_stroke(
                    btn_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, p.card_stroke.gamma_multiply(0.65)),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(btn_rect.center().x.round(), btn_rect.center().y.round()),
                    Align2::CENTER_CENTER,
                    "Link",
                    semibold_font(12.0),
                    p.text_secondary,
                );
                if btn_resp.clicked() {
                    clicked_browse = Some(game.id.clone());
                }
            }

            if game.total_play_secs > 0 {
                ui.painter().text(
                    Pos2::new((btn_rect.left() - 12.0).round(), draw_rect.center().y.round()),
                    Align2::RIGHT_CENTER,
                    format_playtime(game.total_play_secs),
                    FontId::proportional(12.0),
                    p.text_muted,
                );
            }

            if resp.clicked() && !btn_resp.clicked() {
                clicked_select = Some(game.id.clone());
            } else if resp.double_clicked() {
                clicked_select = Some(game.id.clone());
                if is_configured {
                    clicked_play = Some((game.id.clone(), draw_rect.center()));
                } else {
                    clicked_browse = Some(game.id.clone());
                }
            }

            ui.add_space(5.0);
        }

        if let Some(id) = clicked_select {
            self.select_game(id);
        }
        if let Some((id, origin)) = clicked_play {
            self.trigger_launch(&id, LaunchMode::Game, Some(origin), p);
        }
        if let Some(id) = clicked_browse {
            self.browse_exe_for_game(&id);
        }
    }

    fn render_detail_drawer(&mut self, ui: &mut egui::Ui, p: &Palette, dt: f32) {
        let Some(selected_id) = self.config.selected_game_id.clone() else {
            return;
        };
        let Some(pos) = self.config.games.iter().position(|g| g.id == selected_id) else {
            return;
        };

        let status = self.cached_status(&selected_id);
        let is_running = self.is_running(&selected_id);
        let enter_ease = ease_out_cubic(self.detail_enter_t);

        let mut immediate_dirty = false;
        let mut text_dirty = false;
        let mut launch_mode: Option<(LaunchMode, Option<Pos2>)> = None;
        let mut browse_main = false;
        let mut browse_custom = false;
        let mut browse_vpatch = false;
        let mut open_dir_path: Option<PathBuf> = None;
        let mut delete_custom = false;
        let mut fav_burst_origin: Option<Pos2> = None;

        let panel_frame = Frame::NONE
            .fill(p.panel_fill.gamma_multiply(0.88))
            .stroke(Stroke::new(1.0, p.card_stroke.gamma_multiply(0.6)))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(16));

        panel_frame.show(ui, |ui| {
            ScrollArea::vertical().id_salt("drawer_scroll").show(ui, |ui| {
                // Subtle upward glide settle when switching selected game
                let settle_pad = (1.0 - enter_ease) * 7.0;
                if settle_pad > 0.1 {
                    ui.add_space(settle_pad);
                }

                let play_ht_id = egui::Id::new("drawer_play_btn");
                let fav_ht_id = egui::Id::new("drawer_fav_btn");
                let play_ht_prev = self.hover_anims.get(&play_ht_id).copied().unwrap_or(0.0);
                let fav_ht_prev = self.hover_anims.get(&fav_ht_id).copied().unwrap_or(0.0);
                let mut play_hovered = false;
                let mut fav_hovered = false;

                let g = &mut self.config.games[pos];

                // Compact cover header with subtle shimmer on game switch
                let avail_w = (ui.available_width() - 2.0).max(160.0);
                let (banner_rect, banner_resp) = ui.allocate_exact_size(Vec2::new(avail_w, 76.0), Sense::hover());
                let banner_hover_t = if banner_resp.hovered() {
                    0.55
                } else {
                    (1.0 - enter_ease) * 0.65
                };
                paint_game_banner_art(
                    ui.painter(),
                    banner_rect,
                    12.0,
                    12.0,
                    &g.code,
                    &g.japanese_title,
                    g.accent_shift,
                    p,
                    banner_hover_t,
                    self.elapsed,
                );

                ui.add_space(10.0);
                ui.label(RichText::new(&g.title).font(semibold_font(17.0)).color(p.text_primary));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    let (status_text, status_color, is_filled) = if is_running {
                        ("Running", p.running_gold, true)
                    } else if status.exe_exists {
                        ("Ready", p.ready_green, true)
                    } else if g.is_configured() {
                        ("Missing", p.missing_rose, true)
                    } else {
                        ("Not linked", p.text_muted, false)
                    };
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    let dc = dot_rect.center();
                    if is_filled {
                        paint_pulsing_dot(ui.painter(), dc, 3.2, status_color, self.elapsed, is_running);
                    } else {
                        ui.painter().circle_stroke(dc, 3.0, Stroke::new(1.2, status_color));
                    }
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
                // Primary action row with smooth hover color transitions
                ui.horizontal(|ui| {
                    let play_w = (ui.available_width() - 44.0).max(120.0);
                    let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(play_w, 36.0), Sense::click());
                    play_hovered = play_resp.hovered();
                    if play_hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let base_fill = if g.is_configured() { p.pink } else { p.blue };
                    let hot_fill = if g.is_configured() { p.pink_deep } else { p.blue_deep };
                    let play_fill = lerp_color(base_fill, hot_fill, play_ht_prev);
                    let lift_rect = play_rect.translate(Vec2::new(0.0, -1.0 * play_ht_prev));
                    ui.painter().rect_filled(lift_rect, CornerRadius::same(10), play_fill);
                    let pcy = lift_rect.center().y.round();
                    if g.is_configured() {
                        paint_play_triangle(
                            ui.painter(),
                            Pos2::new(lift_rect.center().x - 19.0, pcy),
                            4.8,
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            Pos2::new((lift_rect.center().x + 6.0).round(), pcy),
                            Align2::CENTER_CENTER,
                            if is_running { "Running" } else { "Play" },
                            semibold_font(14.0),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().text(
                            Pos2::new(lift_rect.center().x.round(), pcy),
                            Align2::CENTER_CENTER,
                            "Link Executable",
                            semibold_font(14.0),
                            Color32::WHITE,
                        );
                    }
                    if play_resp.clicked() {
                        if g.is_configured() {
                            launch_mode = Some((LaunchMode::Game, Some(play_rect.center())));
                        } else {
                            browse_main = true;
                        }
                    }

                    let (fav_rect, fav_resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
                    fav_hovered = fav_resp.hovered();
                    if fav_hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let fav_fill = if g.favorite {
                        lerp_color(p.pink, p.pink_deep, fav_ht_prev)
                    } else {
                        lerp_color(p.chip_fill.gamma_multiply(0.6), p.chip_fill, fav_ht_prev)
                    };
                    ui.painter().rect_filled(fav_rect, CornerRadius::same(10), fav_fill);
                    paint_star_icon(
                        ui.painter(),
                        fav_rect.center(),
                        6.8 + fav_ht_prev * 0.6,
                        g.favorite,
                        if g.favorite { Color32::WHITE } else { p.text_secondary },
                    );
                    if fav_resp.clicked() {
                        g.favorite = !g.favorite;
                        if g.favorite {
                            fav_burst_origin = Some(fav_rect.center());
                        }
                        immediate_dirty = true;
                    }
                });

                // Quiet secondary actions (using cached filesystem status!)
                let has_thcrap = self
                    .config
                    .thcrap_loader_path
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                if status.has_custom_exe || status.game_dir.is_some() || has_thcrap {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let sec_btn = |label: &str| {
                            egui::Button::new(RichText::new(label).font(semibold_font(12.0)).color(p.text_secondary))
                                .fill(p.chip_fill.gamma_multiply(0.5))
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(8))
                        };
                        if status.has_custom_exe && ui.add(sec_btn("Config")).clicked() {
                            launch_mode = Some((LaunchMode::CustomConfig, None));
                        }
                        if let Some(dir) = status.game_dir.clone() {
                            if ui.add(sec_btn("Folder")).clicked() {
                                open_dir_path = Some(dir);
                            }
                        }
                        if has_thcrap && ui.add(sec_btn("thcrap")).clicked() {
                            launch_mode = Some((LaunchMode::Thcrap, None));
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
                // Collapsible Options & Notes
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
                    let exe_configured = g.is_configured();
                    ui.label(RichText::new("Executable").size(12.0).color(p.text_muted));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&exe_label)
                                .size(12.0)
                                .color(if status.exe_exists { p.text_primary } else { p.missing_rose }),
                        );
                        if ui.small_button("Browse").clicked() {
                            browse_main = true;
                        }
                        if exe_configured && ui.small_button("Clear").clicked() {
                            g.exe_path = None;
                            immediate_dirty = true;
                        }
                    });

                    ui.add_space(4.0);
                    if ui.checkbox(&mut g.use_vpatch, "Prefer vpatch.exe").changed() {
                        immediate_dirty = true;
                    }
                    if ui.checkbox(&mut g.use_thcrap, "Launch via thcrap").changed() {
                        immediate_dirty = true;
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
                            text_dirty = true;
                        }

                        ui.label(RichText::new("thcrap Game ID").size(12.0).color(p.text_muted));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut g.thcrap_game_id)
                                    .desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            text_dirty = true;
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
                        text_dirty = true;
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

                // Update drawer button hover springs after releasing `&mut self.config`
                let _ = self.anim_value(play_ht_id, if play_hovered { 1.0 } else { 0.0 }, 16.0, dt);
                let _ = self.anim_value(fav_ht_id, if fav_hovered { 1.0 } else { 0.0 }, 16.0, dt);
            });
        });

        if let Some(origin) = fav_burst_origin {
            self.sakura.spawn_burst(origin, 8, p.pink, p.pink_soft);
        }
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
                immediate_dirty = true;
            }
        }
        if browse_vpatch {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Select vpatch.exe")
                .add_filter("Executable", &["exe"])
                .pick_file()
            {
                self.config.games[pos].vpatch_path = Some(path.to_string_lossy().to_string());
                immediate_dirty = true;
            }
        }
        if let Some(dir) = open_dir_path {
            if let Err(err) = open_folder(&dir) {
                self.push_toast(err, true);
            }
        }
        if let Some((mode, origin)) = launch_mode {
            self.trigger_launch(&selected_id, mode, origin, p);
        }
        if delete_custom {
            self.config.games.remove(pos);
            self.config.selected_game_id = self.config.games.first().map(|g| g.id.clone());
            self.refresh_game_cache(&selected_id);
            self.save_config_now();
            self.push_toast("Removed custom game from library.", false);
        } else if immediate_dirty {
            self.refresh_game_cache(&selected_id);
            self.save_config_now();
        } else if text_dirty {
            self.refresh_game_cache(&selected_id);
            self.schedule_save();
        }
    }

    fn render_add_custom_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_add_modal {
            return;
        }
        let mut open = self.show_add_modal;
        let mut created = false;

        egui::Window::new("Add Custom Touhou / Fangame")
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Add a fangame, mod, or shortcut to your Yuyuko Launcher library.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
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
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_draft.tags)
                                .hint_text("Fangame, RPG, Music")
                                .desired_width(250.0),
                        );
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
                ui.add(
                    egui::TextEdit::multiline(&mut self.custom_draft.description)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );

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
            self.refresh_game_cache(&id);
            self.select_game(id);
            self.show_add_modal = false;
            self.save_config_now();
            self.push_toast("Added custom game to library!", false);
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut immediate_dirty = false;
        let mut text_dirty = false;
        let mut browse_thcrap = false;
        let mut open_cfg_dir = false;

        egui::Window::new("Launcher Settings")
            .order(egui::Order::Foreground)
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
                            self.theme_icon_spin = std::f32::consts::PI * 0.85;
                            self.frame_animating = true;
                            immediate_dirty = true;
                        }
                    }
                });
                if ui
                    .checkbox(&mut self.config.show_particles, "Animate floating sakura petals & butterflies")
                    .changed()
                {
                    immediate_dirty = true;
                }

                ui.add_space(10.0);
                ui.separator();
                ui.label(
                    RichText::new("thcrap Patcher Integration (Optional)")
                        .size(13.0)
                        .strong()
                        .color(p.text_primary),
                );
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
                        immediate_dirty = true;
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
                        text_dirty = true;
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
                immediate_dirty = true;
            }
        }
        if open_cfg_dir {
            if let Some(parent) = LauncherConfig::config_path().parent() {
                if let Err(err) = open_folder(parent) {
                    self.push_toast(err, true);
                }
            }
        }
        if immediate_dirty {
            self.save_config_now();
        } else if text_dirty {
            self.schedule_save();
        }
    }

    fn render_toast(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(toast) = &self.toast else {
            return;
        };
        let now = Instant::now();
        if now >= toast.expires_at {
            self.toast = None;
            return;
        }

        let total_dur = toast.expires_at.duration_since(toast.created_at).as_secs_f32().max(0.1);
        let age = now.duration_since(toast.created_at).as_secs_f32();
        let remaining = toast.expires_at.duration_since(now).as_secs_f32();

        // Smooth ease-out slide-up on enter (0.22s) and slide-down fade on exit (0.25s)
        let enter_t = ease_out_cubic((age / 0.22).clamp(0.0, 1.0));
        let exit_t = ease_out_cubic((remaining / 0.25).clamp(0.0, 1.0));
        let vis = enter_t.min(exit_t);
        let slide_offset = (1.0 - vis) * 18.0;

        if age < 0.25 || remaining < 0.30 {
            self.frame_animating = true;
        }

        let base_fill = if toast.is_error {
            Color32::from_rgb(206, 74, 114)
        } else {
            p.blue_deep
        };
        let fill = base_fill.gamma_multiply(vis);
        let progress = (remaining / total_dur).clamp(0.0, 1.0);

        egui::Area::new(egui::Id::new("toast_area"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -20.0 + slide_offset))
            .show(ctx, |ui| {
                let frame_resp = Frame::NONE
                    .fill(fill)
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 9,
                        bottom: 11,
                    })
                    .stroke(Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.55 * vis)))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&toast.message)
                                .size(12.5)
                                .strong()
                                .color(Color32::WHITE.gamma_multiply(vis)),
                        );
                    });

                // Delicate auto-dismiss progress hairline along bottom edge of toast
                let r = frame_resp.response.rect;
                let bar_left = r.left() + 12.0;
                let bar_w = ((r.width() - 24.0) * progress).max(0.0);
                if bar_w > 1.0 {
                    ui.painter().rect_filled(
                        Rect::from_min_size(Pos2::new(bar_left, r.bottom() - 3.5), Vec2::new(bar_w, 2.0)),
                        CornerRadius::same(1),
                        Color32::WHITE.gamma_multiply(0.65 * vis),
                    );
                }
            });
    }
}

impl eframe::App for YuyukoLauncherApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.pending_save_at.is_some() {
            let _ = self.config.save();
            self.pending_save_at = None;
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_time).as_secs_f32().clamp(0.0, 0.05);
        self.last_time = now;
        self.frame_animating = false;

        let (is_minimized, is_focused, cursor_pos) = ctx.input(|i| {
            let vp = i.viewport();
            (
                vp.minimized.unwrap_or(false),
                vp.focused.unwrap_or(true),
                i.pointer.hover_pos(),
            )
        });

        // Keyboard shortcuts: Ctrl+F to search, Escape to close modal or clear search
        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::F) {
                self.focus_search_requested = true;
            }
            if i.key_pressed(egui::Key::Escape) {
                if self.show_settings {
                    self.show_settings = false;
                } else if self.show_add_modal {
                    self.show_add_modal = false;
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.filtered_dirty = true;
                }
            }
        });

        // Refresh path cache lazily when regaining window focus (at most every 8 seconds)
        if is_focused && !self.was_focused && self.last_path_probe.elapsed() >= Duration::from_secs(8) {
            self.refresh_path_cache_all();
        }
        self.was_focused = is_focused;

        self.poll_running_processes();
        self.poll_async_scan();
        self.flush_debounced_save(now);

        // Pause ambient time when minimized or in-game in the background so resuming never jumps
        let in_game_background = !is_focused && !self.running.is_empty();
        if !is_minimized && !in_game_background {
            self.elapsed += dt;
        }

        // Smooth Day <-> Saigyou Twilight theme crossfade
        let target_theme_t = match self.config.theme {
            ThemeVariant::Hakugyokurou => 0.0,
            ThemeVariant::SaigyouTwilight => 1.0,
        };
        if exp_approach(&mut self.theme_t, target_theme_t, 9.5, dt) {
            self.frame_animating = true;
        }
        let p = Palette::blended(self.theme_t);
        if (self.theme_t - self.last_styled_theme_t).abs() > 0.015
            || (self.theme_t == target_theme_t && self.last_styled_theme_t != target_theme_t)
        {
            apply_egui_style(ctx, &p);
            self.last_styled_theme_t = self.theme_t;
        }

        // Smooth detail switch settle & modal backdrop veil
        if exp_approach(&mut self.detail_enter_t, 1.0, 14.0, dt) {
            self.frame_animating = true;
        }
        let modal_open = self.show_settings || self.show_add_modal;
        if exp_approach(&mut self.modal_veil_t, if modal_open { 1.0 } else { 0.0 }, 14.0, dt) {
            self.frame_animating = true;
        }

        // Paint Yuyuko backdrop + live drifting petals & butterflies
        let screen_rect = ctx.screen_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        paint_backdrop(&bg_painter, screen_rect, self.elapsed, &p);
        if self.config.show_particles {
            let particle_dt = if is_minimized || in_game_background { 0.0 } else { dt };
            self.sakura
                .step_and_paint(&bg_painter, screen_rect, particle_dt, self.elapsed, &p, cursor_pos);
        }

        // Custom frameless Yuyuko title bar + resize handles
        self.handle_window_resize_handles(ctx);
        self.render_custom_titlebar(ctx, &p, dt);

        // Ensure cached filtered/sorted indices are up to date
        self.ensure_filtered_indices();

        // Main transparent layout shell
        egui::CentralPanel::default()
            .frame(Frame::NONE.inner_margin(Margin {
                left: 18,
                right: 18,
                top: 12,
                bottom: 14,
            }))
            .show(ctx, |ui| {
                self.render_toolbar(ui, &p, dt);
                ui.add_space(10.0);

                let can_show_drawer = self.show_detail_drawer && ui.available_width() > 740.0;
                if exp_approach(&mut self.drawer_t, if can_show_drawer { 1.0 } else { 0.0 }, 13.0, dt) {
                    self.frame_animating = true;
                }
                let drawer_ease = ease_out_cubic(self.drawer_t);
                let full_drawer_w = 296.0;
                let visible_drawer_w = (full_drawer_w * drawer_ease).round();
                let gap = if visible_drawer_w > 1.0 { 14.0 * drawer_ease } else { 0.0 };
                let main_w = (ui.available_width() - visible_drawer_w - gap).max(320.0);

                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(main_w, ui.available_height()),
                        Layout::top_down(Align::Min),
                        |ui| {
                            // Keep a single stable scroll ID so toggling the drawer preserves scroll position!
                            ScrollArea::vertical()
                                .id_salt("games_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| match self.config.view_mode {
                                    ViewMode::Grid => self.render_game_grid(ui, &p, dt),
                                    ViewMode::List => self.render_game_list(ui, &p, dt),
                                });
                        },
                    );

                    if visible_drawer_w > 2.0 {
                        ui.add_space((gap - 10.0).max(0.0));
                        let (drawer_slot, _) = ui.allocate_exact_size(
                            Vec2::new(visible_drawer_w, ui.available_height()),
                            Sense::hover(),
                        );
                        // Clip to slot & slide full-width drawer inside so text never squishes while sliding!
                        let slide_x = (1.0 - drawer_ease) * 32.0;
                        let inner_rect = Rect::from_min_size(
                            Pos2::new(drawer_slot.left() + slide_x, drawer_slot.top()),
                            Vec2::new(full_drawer_w, drawer_slot.height()),
                        );
                        let mut child_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(inner_rect)
                                .layout(Layout::top_down(Align::Min)),
                        );
                        child_ui.set_clip_rect(drawer_slot);
                        self.render_detail_drawer(&mut child_ui, &p, dt);
                    }
                });
            });

        // Soft dimmed backdrop veil behind open modals (click outside modal to dismiss)
        if self.modal_veil_t > 0.01 {
            let veil_col = lerp_color(
                Color32::from_rgba_unmultiplied(36, 30, 68, 72),
                Color32::from_rgba_unmultiplied(12, 14, 32, 118),
                p.twilight_t,
            )
            .gamma_multiply(self.modal_veil_t);
            egui::Area::new(egui::Id::new("modal_backdrop_veil"))
                .order(egui::Order::Middle)
                .fixed_pos(screen_rect.min)
                .interactable(modal_open)
                .show(ctx, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
                    ui.painter().rect_filled(rect, CornerRadius::ZERO, veil_col);
                    if modal_open && resp.clicked() {
                        self.show_settings = false;
                        self.show_add_modal = false;
                    }
                });
        }

        self.render_add_custom_modal(ctx, &p);
        self.render_settings_modal(ctx, &p);

        // Foreground sakura burst petals (from favorite/launch clicks)
        if self.sakura.has_active_bursts() {
            let burst_painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("sakura_bursts"),
            ));
            self.sakura.step_and_paint_bursts(&burst_painter, dt);
        }

        self.render_toast(ctx, &p);

        // Crisp outer rim border when unmaximized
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

        // Smart adaptive frame pacing.
        // Note: egui 0.31 subtracts `predicted_dt` (~16.67ms) inside `request_repaint_after()`,
        // so passing <=16ms collapses to Duration::ZERO (unbounded spin!). Adding ~17ms offset:
        // - 25ms -> ~8.3ms sleep (~110-120 FPS) during active UI transitions/springs/bursts
        // - 33ms -> ~16.3ms sleep (~60 FPS) for smooth ambient sakura petals & butterflies
        // - 83ms -> ~66ms sleep (~15 FPS) when unfocused
        // - 0 FPS when particles off and idle, or minimized with no active tasks!
        let effectively_minimized = is_minimized || screen_rect.width() <= 1.0 || screen_rect.height() <= 1.0;
        let has_live_anim = self.frame_animating
            || self.sakura.has_active_bursts()
            || self.scan_rx.is_some();

        if effectively_minimized || in_game_background {
            if !self.running.is_empty() || self.scan_rx.is_some() || self.pending_save_at.is_some() {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        } else if !is_focused {
            if has_live_anim {
                ctx.request_repaint_after(Duration::from_millis(33));
            } else if self.config.show_particles {
                ctx.request_repaint_after(Duration::from_millis(83));
            } else if self.toast.is_some() || self.pending_save_at.is_some() {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        } else if has_live_anim {
            // Ultra-smooth ~100-120 FPS during interactive springs, tab/drawer slides, theme fade, and bursts
            ctx.request_repaint_after(Duration::from_millis(25));
        } else if self.config.show_particles {
            // Silky 60 FPS ambient sakura petals & butterflies at minimal CPU
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if !self.running.is_empty() || self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.pending_save_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

fn truncate_title(title: &str, max_chars: usize) -> String {
    if title.chars().count() > max_chars {
        title.chars().take(max_chars.saturating_sub(1)).collect::<String>() + "…"
    } else {
        title.to_string()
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
