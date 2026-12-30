use crate::launcher::{
    apply_scan_matches, compute_scan_matches, launch_entry, open_folder, AsyncScanResult,
    LaunchMode, RunningProcess, ScanTarget,
};
use crate::model::{
    format_playtime, format_relative_time, now_unix, FilterTab, GameEntry, GameKind,
    GamePathStatus, LauncherConfig, SortMode, ThemeVariant, ViewMode,
};
use crate::theme::{
    apply_egui_style, card_art_colors, draw_pill, ease_out_cubic, exp_approach, lerp_color,
    lerp_f32, paint_backdrop, paint_game_banner_art, paint_play_triangle, paint_pulsing_dot,
    paint_rounded_gradient, paint_sakura_blossom, paint_spinner, paint_star_icon,
    paint_theme_preview_art, paint_ui_icon, paint_ui_icon_rotated, paint_window_control_icon,
    paint_yuyuko_crest, semibold_font, Palette, SakuraField,
};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, IdMap, Layout, Margin, Pos2,
    Rect, ResizeDirection, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};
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
    accent_shift: f32,
    exe_exists: bool,
}

struct GameCache {
    status: GamePathStatus,
    search_haystack: String,
    display_title: String,
    grid_meta: String,
    list_meta: String,
    drawer_subtitle: String,
    playtime_label: String,
    tags_joined: String,
    exe_short: String,
    custom_exe_short: String,
    vpatch_short: String,
}

impl GameCache {
    fn build(g: &GameEntry) -> Self {
        let exe_raw = g.exe_path.as_deref().unwrap_or("Not configured");
        let has_custom = g
            .custom_exe_path
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let custom_raw = g.custom_exe_path.as_deref().unwrap_or("Auto-detect");
        let has_vpatch = g
            .vpatch_path
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let vpatch_raw = g.vpatch_path.as_deref().unwrap_or("Auto-detect");

        Self {
            status: g.probe_path_status(),
            search_haystack: g.build_search_haystack(),
            display_title: truncate_title(&g.title, 26),
            grid_meta: format!("{} · {}", g.year, g.kind.label()),
            list_meta: format!("{} · {} · {}", g.japanese_title, g.kind.label(), g.year),
            drawer_subtitle: format!("· {} · {}", g.subtitle, g.year),
            playtime_label: if g.total_play_secs > 0 {
                format_playtime(g.total_play_secs)
            } else {
                String::new()
            },
            tags_joined: g.tags.join("  ·  "),
            exe_short: shorten_path(exe_raw, 32),
            custom_exe_short: shorten_path(custom_raw, if has_custom { 18 } else { 22 }),
            vpatch_short: shorten_path(vpatch_raw, if has_vpatch { 18 } else { 22 }),
        }
    }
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

    // Performance caches (flat Vec indexed parallel to `config.games`: zero per-frame hashing/cloning/formatting)
    game_caches: Vec<GameCache>,
    filtered_indices: Vec<usize>,
    filtered_dirty: bool,
    ready_count: usize,
    ready_label: String,
    config_path_display: String,
    config_path_short: String,
    last_path_probe: Instant,
    was_focused: bool,
    cached_stats_game: Option<String>,
    cached_stats_line: String,
    cached_stats_at: Instant,

    // Async folder scanning & debounced persistence
    scan_rx: Option<mpsc::Receiver<AsyncScanResult>>,
    pending_save_at: Option<Instant>,

    // Smooth UI animation states
    launch_t: f32,
    launch_burst_spawned: bool,
    theme_t: f32,
    last_styled_theme_t: f32,
    drawer_t: f32,
    detail_enter_t: f32,
    modal_veil_t: f32,
    modal_enter_t: f32,
    tab_pill_left: f32,
    tab_pill_width: f32,
    tab_pill_init: bool,
    gear_angle: f32,
    theme_icon_spin: f32,
    hover_anims: IdMap<f32>,
    frame_animating: bool,
    focus_search_requested: bool,
}

impl YuyukoLauncherApp {
    pub fn new(egui_ctx: &egui::Context) -> Self {
        let config = LauncherConfig::load();
        crate::theme::load_windows_fonts(egui_ctx);
        let initial_theme_t = match config.theme {
            ThemeVariant::Hakugyokurou => 0.0,
            ThemeVariant::SaigyouTwilight => 1.0,
        };
        let palette = Palette::blended(initial_theme_t);
        apply_egui_style(egui_ctx, &palette);

        let now = Instant::now();
        let config_path_display = LauncherConfig::config_path().display().to_string();
        let config_path_short = shorten_path(&config_path_display, 58);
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
            game_caches: Vec::new(),
            filtered_indices: Vec::new(),
            filtered_dirty: true,
            ready_count: 0,
            ready_label: String::new(),
            config_path_display,
            config_path_short,
            last_path_probe: now,
            was_focused: true,
            cached_stats_game: None,
            cached_stats_line: String::new(),
            cached_stats_at: now,
            scan_rx: None,
            pending_save_at: None,
            launch_t: 0.0,
            launch_burst_spawned: false,
            theme_t: initial_theme_t,
            last_styled_theme_t: initial_theme_t,
            drawer_t: 0.0,
            detail_enter_t: 0.0,
            modal_veil_t: 0.0,
            modal_enter_t: 1.0,
            tab_pill_left: 0.0,
            tab_pill_width: 0.0,
            tab_pill_init: false,
            gear_angle: 0.0,
            theme_icon_spin: 0.0,
            hover_anims: IdMap::with_capacity_and_hasher(64, Default::default()),
            frame_animating: true,
            focus_search_requested: false,
        };
        app.rebuild_all_caches();
        app
    }

    fn update_ready_summary(&mut self) {
        self.ready_count = self.config.games.iter().filter(|g| g.is_configured()).count();
        self.ready_label = format!("·  {}/{} ready", self.ready_count, self.config.games.len());
    }

    fn rebuild_all_caches(&mut self) {
        self.game_caches.clear();
        self.game_caches.reserve(self.config.games.len());
        for g in &self.config.games {
            self.game_caches.push(GameCache::build(g));
        }
        self.update_ready_summary();
        self.last_path_probe = Instant::now();
        self.filtered_dirty = true;
    }

    fn refresh_path_cache_all(&mut self) {
        if self.game_caches.len() != self.config.games.len() {
            self.rebuild_all_caches();
            return;
        }
        for (cache, g) in self.game_caches.iter_mut().zip(self.config.games.iter()) {
            cache.status = g.probe_path_status();
        }
        self.update_ready_summary();
        self.last_path_probe = Instant::now();
    }

    fn refresh_game_cache(&mut self, game_id: &str) {
        if self.game_caches.len() != self.config.games.len() {
            self.rebuild_all_caches();
            return;
        }
        if let Some(pos) = self.config.games.iter().position(|g| g.id == game_id) {
            self.game_caches[pos] = GameCache::build(&self.config.games[pos]);
        }
        self.update_ready_summary();
        self.filtered_dirty = true;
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
                    .game_caches
                    .get(i)
                    .is_some_and(|c| c.search_haystack.contains(&q_lower));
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
                if let Some(pos) = self.config.games.iter().position(|g| g.id == proc_info.game_id) {
                    self.config.games[pos].total_play_secs =
                        self.config.games[pos].total_play_secs.saturating_add(played_secs);
                    let total_secs = self.config.games[pos].total_play_secs;
                    if let Some(cache) = self.game_caches.get_mut(pos) {
                        cache.playtime_label = if total_secs > 0 {
                            format_playtime(total_secs)
                        } else {
                            String::new()
                        };
                    }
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
            self.cached_stats_game = None;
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
                    self.cached_stats_game = None;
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
                let cy = (rect.center().y + 1.0).round();
                let btn_h = 28.0;
                let btn_y = (cy - btn_h * 0.5).round();

                // Measure right-side cluster from right to left for crisp, balanced placement:
                // [ Scan ] [ + Add ]  |  [ Theme ] [ Settings ]  |  [ — ] [ □ ] [ × ]
                let win_btn_w = 34.0;
                let win_gap = 2.0;
                let close_left = (rect.right() - 10.0 - win_btn_w).round();
                let max_left = close_left - win_gap - win_btn_w;
                let min_left = max_left - win_gap - win_btn_w;

                let div1_x = (min_left - 9.0).round();

                let icon_btn_w = 30.0;
                let set_left = (div1_x - 9.0 - icon_btn_w).round();
                let theme_left = set_left - 2.0 - icon_btn_w;

                let div2_x = (theme_left - 9.0).round();

                let add_galley = ui
                    .painter()
                    .layout_no_wrap("Add".to_string(), semibold_font(12.0), p.text_primary);
                let add_w = (10.0 + 10.0 + 5.0 + add_galley.size().x + 11.0).round();
                let add_left = (div2_x - 9.0 - add_w).round();

                let scan_label = if is_scanning { "Scan…" } else { "Scan" };
                let scan_galley = ui
                    .painter()
                    .layout_no_wrap(scan_label.to_string(), semibold_font(12.0), p.blue_deep);
                let scan_w = (10.0 + 11.0 + 5.0 + scan_galley.size().x + 11.0).round();
                let scan_left = (add_left - 6.0 - scan_w).round();

                // Seamless drag region across all open space in the top bar
                let drag_right = (scan_left - 8.0).max(rect.left() + 180.0);
                let drag_rect = Rect::from_min_max(
                    Pos2::new(
                        rect.left() + if is_maximized { 0.0 } else { 6.0 },
                        rect.top() + if is_maximized { 0.0 } else { 6.0 },
                    ),
                    Pos2::new(drag_right, rect.bottom()),
                );

                let drag_resp = ui.interact(drag_rect, egui::Id::new("titlebar_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                }

                // Left crest + minimal title + subtle ready count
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
                    self.ready_label.clone(),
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

                let ghost_hover_fill = lerp_color(
                    Color32::from_rgba_unmultiplied(255, 255, 255, 175),
                    Color32::from_rgba_unmultiplied(125, 211, 252, 42),
                    p.twilight_t,
                );
                let divider_stroke = Stroke::new(1.0, p.card_stroke.gamma_multiply(0.40));

                // 1. Library action pills: Scan & Add
                let scan_rect = Rect::from_min_size(Pos2::new(scan_left, btn_y), Vec2::new(scan_w, btn_h));
                let scan_id = egui::Id::new("tb_scan");
                let scan_resp = ui
                    .interact(scan_rect, scan_id, Sense::click())
                    .on_hover_text(if is_scanning {
                        "Scanning folder in background..."
                    } else {
                        "Scan a folder for Touhou games"
                    });
                let scan_ht = self.anim_value(
                    scan_id,
                    if scan_resp.hovered() && !is_scanning { 1.0 } else { 0.0 },
                    16.0,
                    dt,
                );
                if scan_resp.hovered() && !is_scanning {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let scan_base_fill = lerp_color(
                    p.blue_soft.gamma_multiply(0.58),
                    Color32::from_rgba_unmultiplied(72, 152, 212, 46),
                    p.twilight_t,
                );
                let scan_hot_fill = lerp_color(
                    p.blue_soft.gamma_multiply(0.92),
                    Color32::from_rgba_unmultiplied(92, 182, 244, 78),
                    p.twilight_t,
                );
                ui.painter().rect_filled(
                    scan_rect,
                    CornerRadius::same(9),
                    lerp_color(scan_base_fill, scan_hot_fill, scan_ht),
                );
                ui.painter().rect_stroke(
                    scan_rect,
                    CornerRadius::same(9),
                    Stroke::new(1.0, lerp_color(p.blue.gamma_multiply(0.38), p.blue.gamma_multiply(0.76), scan_ht)),
                    StrokeKind::Inside,
                );
                let scan_icon_pos = Pos2::new((scan_rect.left() + 15.5).round(), scan_rect.center().y);
                if is_scanning {
                    paint_spinner(ui.painter(), scan_icon_pos, 4.8, self.elapsed, p.blue_deep);
                } else {
                    paint_ui_icon(ui.painter(), scan_icon_pos, "scan", p.blue_deep, false);
                }
                let scan_text_y = (scan_rect.center().y - scan_galley.size().y * 0.5).round();
                ui.painter().galley(
                    Pos2::new((scan_rect.left() + 26.0).round(), scan_text_y),
                    scan_galley,
                    p.blue_deep,
                );
                if scan_resp.clicked() && !is_scanning {
                    action_scan = true;
                }

                let add_rect = Rect::from_min_size(Pos2::new(add_left, btn_y), Vec2::new(add_w, btn_h));
                let add_id = egui::Id::new("tb_add");
                let add_resp = ui
                    .interact(add_rect, add_id, Sense::click())
                    .on_hover_text("Add custom Touhou / fangame");
                let add_ht = self.anim_value(add_id, if add_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                if add_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let add_base_fill = p.panel_fill.gamma_multiply(0.66);
                let add_hot_fill = lerp_color(
                    Color32::from_rgba_unmultiplied(255, 255, 255, 232),
                    Color32::from_rgba_unmultiplied(64, 76, 122, 236),
                    p.twilight_t,
                );
                ui.painter().rect_filled(
                    add_rect,
                    CornerRadius::same(9),
                    lerp_color(add_base_fill, add_hot_fill, add_ht),
                );
                ui.painter().rect_stroke(
                    add_rect,
                    CornerRadius::same(9),
                    Stroke::new(
                        1.0,
                        lerp_color(p.card_stroke.gamma_multiply(0.45), p.pink.gamma_multiply(0.70), add_ht),
                    ),
                    StrokeKind::Inside,
                );
                paint_ui_icon(
                    ui.painter(),
                    Pos2::new((add_rect.left() + 14.5).round(), add_rect.center().y),
                    "plus",
                    lerp_color(p.text_secondary, p.pink_deep, add_ht),
                    false,
                );
                let add_text_y = (add_rect.center().y - add_galley.size().y * 0.5).round();
                ui.painter().galley(
                    Pos2::new((add_rect.left() + 25.0).round(), add_text_y),
                    add_galley,
                    p.text_primary,
                );
                if add_resp.clicked() {
                    action_add = true;
                }

                // Hairline divider separating library actions from app utilities
                ui.painter().line_segment(
                    [Pos2::new(div2_x, cy - 6.5), Pos2::new(div2_x, cy + 6.5)],
                    divider_stroke,
                );

                // 2. App utility ghost icons: Theme & Settings
                let theme_rect = Rect::from_min_size(Pos2::new(theme_left, btn_y), Vec2::new(icon_btn_w, btn_h));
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
                    ui.painter().rect_filled(theme_rect, CornerRadius::same(8), ghost_hover_fill.gamma_multiply(theme_ht));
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

                let set_rect = Rect::from_min_size(Pos2::new(set_left, btn_y), Vec2::new(icon_btn_w, btn_h));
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
                    ui.painter().rect_filled(set_rect, CornerRadius::same(8), ghost_hover_fill.gamma_multiply(set_ht));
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

                // Hairline divider separating app utilities from window controls
                ui.painter().line_segment(
                    [Pos2::new(div1_x, cy - 6.5), Pos2::new(div1_x, cy + 6.5)],
                    divider_stroke,
                );

                // 3. Right-side custom window controls with smooth hover fade
                let btns = [
                    (0u8, "win_min", min_left),
                    (if is_maximized { 2u8 } else { 1u8 }, "win_max", max_left),
                    (3u8, "win_close", close_left),
                ];

                for (kind, id_str, left_x) in btns {
                    let b_rect = Rect::from_min_size(
                        Pos2::new(left_x, btn_y),
                        Vec2::new(win_btn_w, btn_h),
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
                            ghost_hover_fill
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
            let next_shift = ((self.config.games.len() as f32) * 0.27).fract();
            self.custom_draft = CustomGameDraft {
                code: "FAN".to_string(),
                year: "2025".to_string(),
                accent_shift: next_shift,
                ..Default::default()
            };
            self.show_settings = false;
            self.show_add_modal = true;
            self.modal_enter_t = 0.0;
            self.frame_animating = true;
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
            self.show_add_modal = false;
            self.show_settings = true;
            self.modal_enter_t = 0.0;
            self.frame_animating = true;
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
        let ctrl_h = 30.0;
        let group_gap = 6.0;

        // Pre-measure right-side modular controls (reusing galleys to avoid duplicate text layout)
        let ready_galley = ui
            .painter()
            .layout_no_wrap("Ready".to_string(), semibold_font(12.0), Color32::PLACEHOLDER);
        let ready_w = (10.0 + 7.0 + 6.0 + ready_galley.size().x + 11.0).round();

        let sort_label = self.config.sort_mode.label();
        let sort_galley = ui
            .painter()
            .layout_no_wrap(sort_label.to_string(), semibold_font(12.0), p.text_primary);
        let sort_w = (11.0 + sort_galley.size().x + 8.0 + 8.0 + 9.0).round();

        let view_w = 62.0;
        let det_w = 32.0;
        let right_cluster_w = ready_w + group_gap + sort_w + group_gap + view_w + group_gap + det_w;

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
                        Color32::PLACEHOLDER,
                    );
                    let galley_size = galley.size();
                    let size = Vec2::new((galley_size.x + 22.0).round(), 28.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    let ht = self.anim_value(tab_id, if resp.hovered() && !active { 1.0 } else { 0.0 }, 16.0, dt);

                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if !active && ht > 0.01 {
                        ui.painter().rect_filled(rect, CornerRadius::same(10), hover_tint.gamma_multiply(ht));
                    }
                    let fg = if active {
                        Color32::WHITE
                    } else {
                        lerp_color(p.text_secondary, p.text_primary, ht)
                    };
                    ui.painter().galley(
                        Pos2::new(
                            (rect.center().x - galley_size.x * 0.5).round(),
                            (rect.center().y - galley_size.y * 0.5).round(),
                        ),
                        galley,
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
                        egui::Shape::rect_filled(pill_rect, CornerRadius::same(10), p.chip_active),
                    );
                }

                ui.add_space(6.0);
                // Subtle search input with responsive width, smooth focus border & Ctrl+F shortcut
                let clear_reserve = if self.search_query.is_empty() { 0.0 } else { 22.0 };
                let search_inner_w = (ui.available_width() - right_cluster_w - clear_reserve - 34.0)
                    .clamp(64.0, 152.0);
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
                            .desired_width(search_inner_w);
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

                // Right-aligned modular toolbar controls:
                // [ ● Ready ]  [ Sort ∨ ]  [ ⊞ | ≡ ]  [ ◫ ]
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (cluster_rect, _) =
                        ui.allocate_exact_size(Vec2::new(right_cluster_w, ctrl_h), Sense::hover());

                    let base_fill = p.panel_fill.gamma_multiply(0.76);
                    let hot_fill = lerp_color(
                        Color32::from_rgba_unmultiplied(255, 255, 255, 232),
                        Color32::from_rgba_unmultiplied(62, 74, 118, 236),
                        p.twilight_t,
                    );
                    let base_stroke = p.card_stroke.gamma_multiply(0.48);
                    let hot_stroke = lerp_color(p.blue.gamma_multiply(0.65), p.blue.gamma_multiply(0.75), p.twilight_t);

                    let y = cluster_rect.top().round();
                    let mut x = cluster_rect.left().round();

                    // 1. Ready-only toggle pill
                    let only_ready = self.config.hide_unconfigured;
                    let ready_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(ready_w, ctrl_h));
                    let ready_id = egui::Id::new("opt_ready");
                    let ready_resp = ui
                        .interact(ready_rect, ready_id, Sense::click())
                        .on_hover_text("Show only installed games");
                    let ready_ht = self.anim_value(ready_id, if ready_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                    let ready_at = self.anim_value(
                        egui::Id::new("opt_ready_active"),
                        if only_ready { 1.0 } else { 0.0 },
                        14.0,
                        dt,
                    );
                    if ready_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let ready_active_fill = lerp_color(
                        Color32::from_rgba_unmultiplied(222, 248, 240, 224),
                        Color32::from_rgba_unmultiplied(44, 102, 108, 224),
                        p.twilight_t,
                    );
                    let ready_idle_fill = lerp_color(base_fill, hot_fill, ready_ht);
                    let ready_fill = lerp_color(ready_idle_fill, ready_active_fill, ready_at);
                    let ready_stroke = lerp_color(
                        lerp_color(base_stroke, hot_stroke, ready_ht),
                        p.ready_green.gamma_multiply(0.70),
                        ready_at,
                    );
                    ui.painter().rect_filled(ready_rect, CornerRadius::same(10), ready_fill);
                    ui.painter().rect_stroke(
                        ready_rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0, ready_stroke),
                        StrokeKind::Inside,
                    );
                    let dot_col = lerp_color(p.text_muted.gamma_multiply(0.65), p.ready_green, ready_at);
                    ui.painter().circle_filled(
                        Pos2::new((ready_rect.left() + 13.5).round(), ready_rect.center().y.round()),
                        3.2,
                        dot_col,
                    );
                    let ready_fg = lerp_color(
                        lerp_color(p.text_secondary, p.text_primary, ready_ht),
                        p.ready_green,
                        ready_at,
                    );
                    ui.painter().galley(
                        Pos2::new(
                            (ready_rect.left() + 23.0).round(),
                            (ready_rect.center().y - ready_galley.size().y * 0.5).round(),
                        ),
                        ready_galley,
                        ready_fg,
                    );
                    if ready_resp.clicked() {
                        self.config.hide_unconfigured = !self.config.hide_unconfigured;
                        self.filtered_dirty = true;
                        self.save_config_now();
                    }
                    x = ready_rect.right() + group_gap;

                    // 2. Sort dropdown pill (compact width fitted to active label)
                    let sort_id = ui.make_persistent_id("sort_popup_menu");
                    let sort_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(sort_w, ctrl_h));
                    let sort_btn_id = egui::Id::new("opt_sort");
                    let sort_resp = ui
                        .interact(sort_rect, sort_btn_id, Sense::click())
                        .on_hover_text("Sort games");
                    let sort_open = ui.memory(|m| m.is_popup_open(sort_id));
                    let sort_ht = self.anim_value(
                        sort_btn_id,
                        if sort_open || sort_resp.hovered() { 1.0 } else { 0.0 },
                        16.0,
                        dt,
                    );
                    if sort_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        sort_rect,
                        CornerRadius::same(10),
                        lerp_color(base_fill, hot_fill, sort_ht),
                    );
                    ui.painter().rect_stroke(
                        sort_rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0, lerp_color(base_stroke, hot_stroke, sort_ht)),
                        StrokeKind::Inside,
                    );
                    ui.painter().galley(
                        Pos2::new(
                            (sort_rect.left() + 11.0).round(),
                            (sort_rect.center().y - sort_galley.size().y * 0.5).round(),
                        ),
                        sort_galley,
                        p.text_primary,
                    );
                    paint_ui_icon(
                        ui.painter(),
                        Pos2::new((sort_rect.right() - 13.0).round(), sort_rect.center().y),
                        "chevron_down",
                        lerp_color(p.text_secondary, p.text_primary, sort_ht),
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
                    x = sort_rect.right() + group_gap;

                    // 3. Segmented Grid / List view switcher with smooth sliding active thumb
                    let view_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(view_w, ctrl_h));
                    ui.painter().rect_filled(view_rect, CornerRadius::same(10), base_fill);
                    ui.painter().rect_stroke(
                        view_rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0, base_stroke),
                        StrokeKind::Inside,
                    );

                    let seg_h = ctrl_h - 6.0;
                    let seg_y = (view_rect.top() + 3.0).round();
                    let seg_w = 28.0;
                    let grid_rect = Rect::from_min_size(Pos2::new(view_rect.left() + 3.0, seg_y), Vec2::new(seg_w, seg_h));
                    let list_rect = Rect::from_min_size(Pos2::new(grid_rect.right(), seg_y), Vec2::new(seg_w, seg_h));

                    let grid_id = egui::Id::new("opt_view_grid");
                    let list_id = egui::Id::new("opt_view_list");
                    let grid_resp = ui.interact(grid_rect, grid_id, Sense::click()).on_hover_text("Grid view");
                    let list_resp = ui.interact(list_rect, list_id, Sense::click()).on_hover_text("List view");
                    if grid_resp.hovered() || list_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }

                    let is_list = self.config.view_mode == ViewMode::List;
                    let seg_t = self.anim_value(
                        egui::Id::new("opt_view_seg"),
                        if is_list { 1.0 } else { 0.0 },
                        16.0,
                        dt,
                    );
                    let grid_ht = self.anim_value(
                        grid_id,
                        if grid_resp.hovered() && is_list { 1.0 } else { 0.0 },
                        16.0,
                        dt,
                    );
                    let list_ht = self.anim_value(
                        list_id,
                        if list_resp.hovered() && !is_list { 1.0 } else { 0.0 },
                        16.0,
                        dt,
                    );

                    let thumb_x = lerp_f32(grid_rect.left(), list_rect.left(), seg_t);
                    let thumb_rect = Rect::from_min_size(Pos2::new(thumb_x, seg_y), Vec2::new(seg_w, seg_h));
                    let thumb_fill = lerp_color(
                        Color32::from_rgba_unmultiplied(255, 255, 255, 232),
                        Color32::from_rgba_unmultiplied(125, 211, 252, 54),
                        p.twilight_t,
                    );
                    ui.painter().rect_filled(thumb_rect, CornerRadius::same(7), thumb_fill);
                    ui.painter().rect_stroke(
                        thumb_rect,
                        CornerRadius::same(7),
                        Stroke::new(1.0, p.blue.gamma_multiply(0.42)),
                        StrokeKind::Inside,
                    );

                    let grid_col = lerp_color(
                        lerp_color(p.text_muted, p.text_primary, grid_ht),
                        p.blue_deep,
                        1.0 - seg_t,
                    );
                    let list_col = lerp_color(
                        lerp_color(p.text_muted, p.text_primary, list_ht),
                        p.blue_deep,
                        seg_t,
                    );
                    paint_ui_icon(ui.painter(), grid_rect.center(), "grid", grid_col, !is_list);
                    paint_ui_icon(ui.painter(), list_rect.center(), "list", list_col, is_list);

                    if grid_resp.clicked() && self.config.view_mode != ViewMode::Grid {
                        self.config.view_mode = ViewMode::Grid;
                        self.frame_animating = true;
                        self.save_config_now();
                    }
                    if list_resp.clicked() && self.config.view_mode != ViewMode::List {
                        self.config.view_mode = ViewMode::List;
                        self.frame_animating = true;
                        self.save_config_now();
                    }
                    x = view_rect.right() + group_gap;

                    // 4. Standalone Details sidebar toggle (aligned directly above the Details drawer)
                    let det_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(det_w, ctrl_h));
                    let det_id = egui::Id::new("opt_details");
                    let det_resp = ui
                        .interact(det_rect, det_id, Sense::click())
                        .on_hover_text(if self.show_detail_drawer {
                            "Hide details panel"
                        } else {
                            "Show details panel"
                        });
                    let det_ht = self.anim_value(det_id, if det_resp.hovered() { 1.0 } else { 0.0 }, 16.0, dt);
                    let det_at = self.anim_value(
                        egui::Id::new("opt_details_active"),
                        if self.show_detail_drawer { 1.0 } else { 0.0 },
                        14.0,
                        dt,
                    );
                    if det_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let det_active_fill = lerp_color(
                        Color32::from_rgba_unmultiplied(252, 224, 238, 228),
                        Color32::from_rgba_unmultiplied(128, 72, 114, 212),
                        p.twilight_t,
                    );
                    let det_idle_fill = lerp_color(base_fill, hot_fill, det_ht);
                    let det_fill = lerp_color(det_idle_fill, det_active_fill, det_at);
                    let det_stroke = lerp_color(
                        lerp_color(base_stroke, hot_stroke, det_ht),
                        p.pink.gamma_multiply(0.72),
                        det_at,
                    );
                    ui.painter().rect_filled(det_rect, CornerRadius::same(10), det_fill);
                    ui.painter().rect_stroke(
                        det_rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0, det_stroke),
                        StrokeKind::Inside,
                    );
                    let det_icon_col = lerp_color(
                        lerp_color(p.text_secondary, p.text_primary, det_ht),
                        p.pink_deep,
                        det_at,
                    );
                    paint_ui_icon(
                        ui.painter(),
                        det_rect.center(),
                        "sidebar",
                        det_icon_col,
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

                            let is_selected = self.config.selected_game_id.as_deref()
                                == Some(self.config.games[idx].id.as_str());
                            let is_running = self.is_running(&self.config.games[idx].id);
                            let hovered = ui.rect_contains_pointer(rect);
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }

                            // Smooth spring animations for hover lift & selection accent (zero String clone!)
                            let hover_id = egui::Id::new(("card_hover", self.config.games[idx].id.as_str()));
                            let select_id = egui::Id::new(("card_select", self.config.games[idx].id.as_str()));
                            let hover_t = self.anim_value(hover_id, if hovered { 1.0 } else { 0.0 }, 15.0, dt);
                            let select_t = self.anim_value(select_id, if is_selected { 1.0 } else { 0.0 }, 14.0, dt);

                            let enter_y = if self.launch_t < 0.998 {
                                let card_t = ((self.launch_t * 1.42)
                                    - (pos_in_filtered.min(11) as f32) * 0.038)
                                    .clamp(0.0, 1.0);
                                (1.0 - ease_out_cubic(card_t)) * 14.0
                            } else {
                                0.0
                            };
                            let lift_y = -3.5 * ease_out_cubic(hover_t) + enter_y;
                            let draw_rect = rect.translate(Vec2::new(0.0, lift_y));

                            let game = &self.config.games[idx];
                            let cache = &self.game_caches[idx];
                            let exe_exists = cache.status.exe_exists;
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
                            body_clip.text(
                                Pos2::new(body_left.round(), (banner_rect.bottom() + 12.0).round()),
                                Align2::LEFT_TOP,
                                &cache.display_title,
                                semibold_font(14.0),
                                p.text_primary,
                            );

                            let meta_y = (draw_rect.bottom() - 28.0).round();
                            let dot_col = if is_running {
                                p.running_gold
                            } else if exe_exists {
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
                                &cache.grid_meta,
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
                            if !cache.playtime_label.is_empty() && pill_t < 0.92 {
                                let time_alpha = (1.0 - pill_t) * 0.8;
                                body_clip.text(
                                    Pos2::new((draw_rect.right() - 13.0).round(), meta_y),
                                    Align2::RIGHT_TOP,
                                    &cache.playtime_label,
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

            let is_selected = self.config.selected_game_id.as_deref()
                == Some(self.config.games[idx].id.as_str());
            let is_running = self.is_running(&self.config.games[idx].id);
            let hovered = ui.rect_contains_pointer(rect);
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            let hover_id = egui::Id::new(("list_hover", self.config.games[idx].id.as_str()));
            let select_id = egui::Id::new(("list_select", self.config.games[idx].id.as_str()));
            let hover_t = self.anim_value(hover_id, if hovered { 1.0 } else { 0.0 }, 16.0, dt);
            let select_t = self.anim_value(select_id, if is_selected { 1.0 } else { 0.0 }, 14.0, dt);

            let enter_y = if self.launch_t < 0.998 {
                let row_t = ((self.launch_t * 1.45) - (pos_in_filtered.min(11) as f32) * 0.032)
                    .clamp(0.0, 1.0);
                (1.0 - ease_out_cubic(row_t)) * 12.0
            } else {
                0.0
            };
            let nudge_x = 2.5 * hover_t;
            let draw_rect = rect.translate(Vec2::new(nudge_x, enter_y));
            let game = &self.config.games[idx];
            let cache = &self.game_caches[idx];
            let exe_exists = cache.status.exe_exists;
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
            } else if exe_exists {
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
                &cache.list_meta,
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

            if !cache.playtime_label.is_empty() {
                ui.painter().text(
                    Pos2::new((btn_rect.left() - 12.0).round(), draw_rect.center().y.round()),
                    Align2::RIGHT_CENTER,
                    &cache.playtime_label,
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
        let Some(selected_id_ref) = self.config.selected_game_id.as_deref() else {
            return;
        };
        let Some(pos) = self.config.games.iter().position(|g| g.id == selected_id_ref) else {
            return;
        };

        let is_running = self.is_running(&self.config.games[pos].id);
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
                let cache = &self.game_caches[pos];
                let status = &cache.status;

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
                        RichText::new(&cache.drawer_subtitle)
                            .size(12.0)
                            .color(p.text_muted),
                    );
                });

                ui.add_space(8.0);
                ui.label(RichText::new(&g.description).size(13.0).color(p.text_secondary));

                // Quiet text tags instead of bordered chips (pre-joined in cache!)
                if !cache.tags_joined.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(&cache.tags_joined)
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
                    let lift_rect = play_rect.translate(Vec2::new(0.0, -play_ht_prev));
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

                // Compact inline play stats (cached to avoid per-frame formatting & clock syscalls)
                ui.add_space(12.0);
                let stats_stale = self.cached_stats_game.as_deref() != Some(g.id.as_str())
                    || self.cached_stats_at.elapsed() >= Duration::from_secs(30);
                if stats_stale {
                    let launch_word = if g.play_count == 1 { "launch" } else { "launches" };
                    self.cached_stats_line = if g.play_count > 0 || g.total_play_secs > 0 {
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
                    self.cached_stats_game = Some(g.id.clone());
                    self.cached_stats_at = Instant::now();
                }
                ui.label(RichText::new(&self.cached_stats_line).size(12.0).color(p.text_muted));

                ui.add_space(12.0);
                // Custom collapsible Options & Notes matching the rest of the Yuyuko UI
                let opt_open_id = egui::Id::new(("game_options_open", g.id.as_str()));
                let mut options_open = ui.data(|d| d.get_temp::<bool>(opt_open_id).unwrap_or(false));
                let has_notes = !g.notes.trim().is_empty();

                let (hdr_rect, hdr_resp) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 30.0), Sense::click());
                if hdr_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if hdr_resp.clicked() {
                    options_open = !options_open;
                    ui.data_mut(|d| d.insert_temp(opt_open_id, options_open));
                }
                let hdr_ht = anim_spring(
                    &mut self.hover_anims,
                    &mut self.frame_animating,
                    opt_open_id.with("hov"),
                    if hdr_resp.hovered() { 1.0 } else { 0.0 },
                    16.0,
                    dt,
                );
                let hdr_ot = anim_spring(
                    &mut self.hover_anims,
                    &mut self.frame_animating,
                    opt_open_id.with("open"),
                    if options_open { 1.0 } else { 0.0 },
                    15.0,
                    dt,
                );

                let hdr_rest_fill = lerp_color(
                    Color32::from_rgba_unmultiplied(255, 255, 255, 130),
                    Color32::from_rgba_unmultiplied(50, 60, 102, 135),
                    p.twilight_t,
                );
                let hdr_hot_fill = lerp_color(
                    Color32::from_rgba_unmultiplied(255, 255, 255, 220),
                    Color32::from_rgba_unmultiplied(64, 76, 124, 210),
                    p.twilight_t,
                );
                let hdr_fill = lerp_color(hdr_rest_fill, hdr_hot_fill, hdr_ht.max(hdr_ot * 0.55));
                let hdr_stroke = lerp_color(
                    p.card_stroke.gamma_multiply(lerp_f32(0.38, 0.58, hdr_ot)),
                    p.pink.gamma_multiply(0.72),
                    hdr_ht,
                );
                ui.painter().rect_filled(hdr_rect, CornerRadius::same(10), hdr_fill);
                ui.painter().rect_stroke(
                    hdr_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0, hdr_stroke),
                    StrokeKind::Inside,
                );

                let hdr_fg = lerp_color(p.text_secondary, p.text_primary, hdr_ht.max(hdr_ot));
                ui.painter().text(
                    Pos2::new((hdr_rect.left() + 11.0).round(), hdr_rect.center().y.round()),
                    Align2::LEFT_CENTER,
                    "Options & Notes",
                    semibold_font(12.0),
                    hdr_fg,
                );
                if has_notes && !options_open {
                    ui.painter().circle_filled(
                        Pos2::new((hdr_rect.right() - 28.0).round(), hdr_rect.center().y.round()),
                        2.6,
                        p.pink.gamma_multiply(0.85),
                    );
                }
                paint_ui_icon_rotated(
                    ui.painter(),
                    Pos2::new((hdr_rect.right() - 14.0).round(), hdr_rect.center().y),
                    "chevron_down",
                    lerp_color(p.text_muted, p.text_primary, hdr_ht.max(hdr_ot)),
                    false,
                    lerp_f32(-std::f32::consts::FRAC_PI_2, 0.0, hdr_ot),
                );

                if hdr_ot > 0.005 {
                    ui.add_space(6.0 * ease_out_cubic(hdr_ot));
                    let card_w = (avail_w - 24.0).max(160.0);
                    draw_animated_reveal(
                        ui,
                        opt_open_id.with("h"),
                        options_open,
                        hdr_ot,
                        avail_w,
                        300.0,
                        |ui| {
                            modal_section_frame(p)
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(11))
                                .show(ui, |ui| {
                                    ui.set_width(card_w);
                                    ui.set_max_width(card_w);
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                                    // Executable section
                                    let exe_configured = g.is_configured();
                                    let exe_box_state = if status.exe_exists {
                                        PathBoxState::Ok
                                    } else if exe_configured {
                                        PathBoxState::Missing
                                    } else {
                                        PathBoxState::Unset
                                    };

                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Executable")
                                                .font(semibold_font(11.5))
                                                .color(p.text_secondary),
                                        );
                                        if exe_configured && !status.exe_exists {
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new("Missing")
                                                        .font(semibold_font(10.5))
                                                        .color(p.missing_rose),
                                                );
                                            });
                                        }
                                    });
                                    ui.add_space(5.0);
                                    draw_status_path_box(
                                        ui,
                                        card_w,
                                        28.0,
                                        &cache.exe_short,
                                        g.exe_path.as_deref().filter(|s| !s.trim().is_empty()),
                                        exe_box_state,
                                        p,
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if exe_configured {
                                            let clear_w = 56.0;
                                            let browse_w = (card_w - clear_w - 6.0).max(90.0);
                                            let (browse_clicked, _) = draw_modal_button(
                                                ui,
                                                egui::Id::new(("opt_browse_exe", g.id.as_str())),
                                                "Browse",
                                                Some("folder"),
                                                ModalBtnKind::Secondary,
                                                true,
                                                browse_w,
                                                28.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if browse_clicked {
                                                browse_main = true;
                                            }
                                            let (clear_clicked, _) = draw_modal_button(
                                                ui,
                                                egui::Id::new(("opt_clear_exe", g.id.as_str())),
                                                "Clear",
                                                None,
                                                ModalBtnKind::DangerGhost,
                                                true,
                                                clear_w,
                                                28.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if clear_clicked {
                                                g.exe_path = None;
                                                immediate_dirty = true;
                                            }
                                        } else {
                                            let (browse_clicked, _) = draw_modal_button(
                                                ui,
                                                egui::Id::new(("opt_browse_exe", g.id.as_str())),
                                                "Browse Executable",
                                                Some("folder"),
                                                ModalBtnKind::Secondary,
                                                true,
                                                card_w,
                                                28.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if browse_clicked {
                                                browse_main = true;
                                            }
                                        }
                                    });

                                    ui.add_space(10.0);
                                    draw_hairline_divider(ui, card_w, p);
                                    ui.add_space(10.0);

                                    // Launch toggles matching Settings toggle switches
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(card_w, 24.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new("Prefer vpatch.exe")
                                                    .font(semibold_font(12.0))
                                                    .color(p.text_primary),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if draw_toggle_switch(
                                                    ui,
                                                    egui::Id::new(("opt_vpatch_toggle", g.id.as_str())),
                                                    &mut g.use_vpatch,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                ) {
                                                    immediate_dirty = true;
                                                }
                                            });
                                        },
                                    );

                                    ui.add_space(7.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(card_w, 24.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new("Launch via thcrap")
                                                    .font(semibold_font(12.0))
                                                    .color(p.text_primary),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if draw_toggle_switch(
                                                    ui,
                                                    egui::Id::new(("opt_thcrap_toggle", g.id.as_str())),
                                                    &mut g.use_thcrap,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                ) {
                                                    immediate_dirty = true;
                                                }
                                            });
                                        },
                                    );

                                    // Advanced Paths disclosure row
                                    ui.add_space(9.0);
                                    let adv_id = egui::Id::new(("opt_adv_toggle", g.id.as_str()));
                                    let (adv_rect, adv_resp) =
                                        ui.allocate_exact_size(Vec2::new(card_w, 26.0), Sense::click());
                                    if adv_resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if adv_resp.clicked() {
                                        self.edit_mode = !self.edit_mode;
                                    }
                                    let adv_ht = anim_spring(
                                        &mut self.hover_anims,
                                        &mut self.frame_animating,
                                        adv_id.with("hov"),
                                        if adv_resp.hovered() { 1.0 } else { 0.0 },
                                        16.0,
                                        dt,
                                    );
                                    let adv_ot = anim_spring(
                                        &mut self.hover_anims,
                                        &mut self.frame_animating,
                                        adv_id.with("open"),
                                        if self.edit_mode { 1.0 } else { 0.0 },
                                        15.0,
                                        dt,
                                    );
                                    let adv_rest = lerp_color(
                                        Color32::from_rgba_unmultiplied(240, 247, 255, 165),
                                        Color32::from_rgba_unmultiplied(36, 44, 78, 175),
                                        p.twilight_t,
                                    );
                                    let adv_hot = lerp_color(
                                        Color32::from_rgba_unmultiplied(232, 246, 255, 240),
                                        Color32::from_rgba_unmultiplied(74, 88, 140, 225),
                                        p.twilight_t,
                                    );
                                    ui.painter().rect_filled(
                                        adv_rect,
                                        CornerRadius::same(8),
                                        lerp_color(adv_rest, adv_hot, adv_ht.max(adv_ot * 0.45)),
                                    );
                                    ui.painter().rect_stroke(
                                        adv_rect,
                                        CornerRadius::same(8),
                                        Stroke::new(
                                            1.0,
                                            lerp_color(
                                                p.card_stroke.gamma_multiply(0.40),
                                                p.blue.gamma_multiply(0.75),
                                                adv_ht,
                                            ),
                                        ),
                                        StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        Pos2::new((adv_rect.left() + 9.0).round(), adv_rect.center().y.round()),
                                        Align2::LEFT_CENTER,
                                        "Advanced Paths",
                                        semibold_font(11.5),
                                        lerp_color(p.text_secondary, p.text_primary, adv_ht.max(adv_ot)),
                                    );
                                    paint_ui_icon_rotated(
                                        ui.painter(),
                                        Pos2::new((adv_rect.right() - 12.0).round(), adv_rect.center().y),
                                        "chevron_down",
                                        lerp_color(p.text_muted, p.text_primary, adv_ht.max(adv_ot)),
                                        false,
                                        lerp_f32(-std::f32::consts::FRAC_PI_2, 0.0, adv_ot),
                                    );

                                    if adv_ot > 0.005 {
                                        draw_animated_reveal(
                                            ui,
                                            adv_id.with("h"),
                                            self.edit_mode,
                                            adv_ot,
                                            card_w,
                                            210.0,
                                            |ui| {
                                                ui.add_space(9.0);
                                                ui.label(
                                                    RichText::new("custom.exe")
                                                        .font(semibold_font(11.5))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                let has_custom_override = g
                                                    .custom_exe_path
                                                    .as_deref()
                                                    .is_some_and(|s| !s.trim().is_empty());
                                                let mut clear_custom = false;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    let browse_w = 60.0;
                                                    let clear_w = if has_custom_override { 24.0 } else { 0.0 };
                                                    let gaps = if has_custom_override { 10.0 } else { 5.0 };
                                                    let box_w = (card_w - browse_w - clear_w - gaps).max(90.0);
                                                    draw_status_path_box(
                                                        ui,
                                                        box_w,
                                                        28.0,
                                                        &cache.custom_exe_short,
                                                        g.custom_exe_path
                                                            .as_deref()
                                                            .filter(|s| !s.trim().is_empty()),
                                                        if has_custom_override {
                                                            PathBoxState::Ok
                                                        } else {
                                                            PathBoxState::Unset
                                                        },
                                                        p,
                                                    );
                                                    let (clicked, _) = draw_modal_button(
                                                        ui,
                                                        egui::Id::new(("opt_browse_custom", g.id.as_str())),
                                                        "Browse",
                                                        None,
                                                        ModalBtnKind::Secondary,
                                                        true,
                                                        browse_w,
                                                        28.0,
                                                        p,
                                                        &mut self.hover_anims,
                                                        &mut self.frame_animating,
                                                        dt,
                                                    );
                                                    if clicked {
                                                        browse_custom = true;
                                                    }
                                                    if has_custom_override {
                                                        let (cleared, _) = draw_modal_button(
                                                            ui,
                                                            egui::Id::new(("opt_clear_custom", g.id.as_str())),
                                                            "×",
                                                            None,
                                                            ModalBtnKind::DangerGhost,
                                                            true,
                                                            clear_w,
                                                            28.0,
                                                            p,
                                                            &mut self.hover_anims,
                                                            &mut self.frame_animating,
                                                            dt,
                                                        );
                                                        if cleared {
                                                            clear_custom = true;
                                                        }
                                                    }
                                                });
                                                if clear_custom {
                                                    g.custom_exe_path = None;
                                                    immediate_dirty = true;
                                                }

                                                ui.add_space(8.0);
                                                ui.label(
                                                    RichText::new("vpatch.exe")
                                                        .font(semibold_font(11.5))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                let has_vpatch_override = g
                                                    .vpatch_path
                                                    .as_deref()
                                                    .is_some_and(|s| !s.trim().is_empty());
                                                let mut clear_vpatch = false;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    let browse_w = 60.0;
                                                    let clear_w = if has_vpatch_override { 24.0 } else { 0.0 };
                                                    let gaps = if has_vpatch_override { 10.0 } else { 5.0 };
                                                    let box_w = (card_w - browse_w - clear_w - gaps).max(90.0);
                                                    draw_status_path_box(
                                                        ui,
                                                        box_w,
                                                        28.0,
                                                        &cache.vpatch_short,
                                                        g.vpatch_path
                                                            .as_deref()
                                                            .filter(|s| !s.trim().is_empty()),
                                                        if has_vpatch_override {
                                                            PathBoxState::Ok
                                                        } else {
                                                            PathBoxState::Unset
                                                        },
                                                        p,
                                                    );
                                                    let (clicked, _) = draw_modal_button(
                                                        ui,
                                                        egui::Id::new(("opt_browse_vpatch", g.id.as_str())),
                                                        "Browse",
                                                        None,
                                                        ModalBtnKind::Secondary,
                                                        true,
                                                        browse_w,
                                                        28.0,
                                                        p,
                                                        &mut self.hover_anims,
                                                        &mut self.frame_animating,
                                                        dt,
                                                    );
                                                    if clicked {
                                                        browse_vpatch = true;
                                                    }
                                                    if has_vpatch_override {
                                                        let (cleared, _) = draw_modal_button(
                                                            ui,
                                                            egui::Id::new(("opt_clear_vpatch", g.id.as_str())),
                                                            "×",
                                                            None,
                                                            ModalBtnKind::DangerGhost,
                                                            true,
                                                            clear_w,
                                                            28.0,
                                                            p,
                                                            &mut self.hover_anims,
                                                            &mut self.frame_animating,
                                                            dt,
                                                        );
                                                        if cleared {
                                                            clear_vpatch = true;
                                                        }
                                                    }
                                                });
                                                if clear_vpatch {
                                                    g.vpatch_path = None;
                                                    immediate_dirty = true;
                                                }

                                                ui.add_space(8.0);
                                                ui.label(
                                                    RichText::new("Launch Arguments")
                                                        .font(semibold_font(11.5))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                if draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new(("opt_launch_args", g.id.as_str())),
                                                    &mut g.launch_args,
                                                    "e.g. -window",
                                                    card_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                ) {
                                                    text_dirty = true;
                                                }

                                                ui.add_space(8.0);
                                                ui.label(
                                                    RichText::new("thcrap Game ID")
                                                        .font(semibold_font(11.5))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                if draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new(("opt_thcrap_id", g.id.as_str())),
                                                    &mut g.thcrap_game_id,
                                                    "e.g. th07",
                                                    card_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                ) {
                                                    text_dirty = true;
                                                }
                                            },
                                        );
                                    }

                                    ui.add_space(10.0);
                                    draw_hairline_divider(ui, card_w, p);
                                    ui.add_space(10.0);

                                    // Notes section
                                    ui.label(
                                        RichText::new("Notes")
                                            .font(semibold_font(11.5))
                                            .color(p.text_secondary),
                                    );
                                    ui.add_space(5.0);
                                    if draw_styled_multiline_input(
                                        ui,
                                        egui::Id::new(("opt_notes_input", g.id.as_str())),
                                        &mut g.notes,
                                        "High score goals, favorite shot types...",
                                        card_w,
                                        3,
                                        p,
                                        &mut self.hover_anims,
                                        &mut self.frame_animating,
                                        dt,
                                    ) {
                                        text_dirty = true;
                                    }

                                    if g.is_custom {
                                        ui.add_space(10.0);
                                        let (rm_clicked, _) = draw_modal_button(
                                            ui,
                                            egui::Id::new(("opt_remove_custom", g.id.as_str())),
                                            "Remove Custom Game",
                                            None,
                                            ModalBtnKind::DangerGhost,
                                            true,
                                            card_w,
                                            28.0,
                                            p,
                                            &mut self.hover_anims,
                                            &mut self.frame_animating,
                                            dt,
                                        );
                                        if rm_clicked {
                                            delete_custom = true;
                                        }
                                    }
                                });
                        },
                    );
                }

                // Update drawer button hover springs after releasing `&mut self.config`
                let _ = self.anim_value(play_ht_id, if play_hovered { 1.0 } else { 0.0 }, 16.0, dt);
                let _ = self.anim_value(fav_ht_id, if fav_hovered { 1.0 } else { 0.0 }, 16.0, dt);
            });
        });

        if let Some(origin) = fav_burst_origin {
            self.sakura.spawn_burst(origin, 8, p.pink, p.pink_soft);
        }
        if browse_main {
            let id = self.config.games[pos].id.clone();
            self.browse_exe_for_game(&id);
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
            let id = self.config.games[pos].id.clone();
            self.trigger_launch(&id, mode, origin, p);
        }
        if delete_custom {
            self.config.games.remove(pos);
            self.game_caches.remove(pos);
            self.config.selected_game_id = self.config.games.first().map(|g| g.id.clone());
            self.update_ready_summary();
            self.filtered_dirty = true;
            self.save_config_now();
            self.push_toast("Removed custom game from library.", false);
        } else if immediate_dirty {
            let id = self.config.games[pos].id.clone();
            self.refresh_game_cache(&id);
            self.save_config_now();
        } else if text_dirty {
            let id = self.config.games[pos].id.clone();
            self.refresh_game_cache(&id);
            self.schedule_save();
        }
    }

    fn render_add_custom_modal(&mut self, ctx: &egui::Context, p: &Palette, dt: f32) {
        if !self.show_add_modal {
            return;
        }
        let mut close_requested = false;
        let mut created_origin: Option<Pos2> = None;
        let mut browse_exe = false;

        let enter_ease = ease_out_cubic(self.modal_enter_t);
        let slide_y = (1.0 - enter_ease) * 16.0;
        let modal_w = 516.0;
        let max_body_h = (ctx.screen_rect().height() - 165.0).max(240.0);
        let elapsed = self.elapsed;
        let can_create = !self.custom_draft.title.trim().is_empty();

        egui::Area::new(egui::Id::new("add_custom_modal_area"))
            .order(egui::Order::Foreground)
            .movable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, slide_y))
            .show(ctx, |ui| {
                modal_shell_frame(p).show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.set_max_width(modal_w);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                    if paint_modal_header(
                        ui,
                        modal_w,
                        "plus",
                        "Add Custom Game",
                        "Add a Touhou fangame, mod, or shortcut to your library",
                        0.0,
                        elapsed,
                        p,
                        &mut self.hover_anims,
                        &mut self.frame_animating,
                        dt,
                    ) {
                        close_requested = true;
                    }

                    // Body
                    Frame::NONE
                        .inner_margin(Margin::symmetric(18, 14))
                        .show(ui, |ui| {
                            let body_w = (modal_w - 36.0).max(260.0);
                            ui.set_width(body_w);
                            ui.set_max_width(body_w);
                            ScrollArea::vertical()
                                .id_salt("add_modal_body_scroll")
                                .max_height(max_body_h)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    let inner_w = body_w;

                                    // Live library card preview + accent color swatches
                                    modal_section_frame(p)
                                        .inner_margin(Margin::same(11))
                                        .show(ui, |ui| {
                                            let preview_card_w = (inner_w - 24.0).max(260.0);
                                            ui.set_width(preview_card_w);
                                            ui.set_max_width(preview_card_w);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 14.0;
                                                let preview_w = 204.0;
                                                let preview_h = 68.0;
                                                let (banner_rect, banner_resp) = ui.allocate_exact_size(
                                                    Vec2::new(preview_w, preview_h),
                                                    Sense::hover(),
                                                );
                                                let preview_ht = anim_spring(
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    egui::Id::new("add_preview_hover"),
                                                    if banner_resp.hovered() { 1.0 } else { 0.0 },
                                                    14.0,
                                                    dt,
                                                );
                                                let preview_code = if self.custom_draft.code.trim().is_empty() {
                                                    "FAN".to_string()
                                                } else {
                                                    self.custom_draft.code.trim().to_uppercase()
                                                };
                                                let preview_jp = if self.custom_draft.japanese_title.trim().is_empty() {
                                                    "カスタム作品"
                                                } else {
                                                    self.custom_draft.japanese_title.trim()
                                                };
                                                paint_game_banner_art(
                                                    ui.painter(),
                                                    banner_rect,
                                                    10.0,
                                                    10.0,
                                                    &preview_code,
                                                    preview_jp,
                                                    self.custom_draft.accent_shift,
                                                    p,
                                                    preview_ht,
                                                    elapsed,
                                                );

                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 3.0;
                                                    ui.label(
                                                        RichText::new("CARD PREVIEW")
                                                            .font(semibold_font(10.0))
                                                            .color(p.text_muted),
                                                    );
                                                    let title_text = if self.custom_draft.title.trim().is_empty() {
                                                        "Untitled Game"
                                                    } else {
                                                        self.custom_draft.title.trim()
                                                    };
                                                    let title_col = if self.custom_draft.title.trim().is_empty() {
                                                        p.text_muted.gamma_multiply(0.75)
                                                    } else {
                                                        p.text_primary
                                                    };
                                                    ui.label(
                                                        RichText::new(truncate_title(title_text, 24))
                                                            .font(semibold_font(14.0))
                                                            .color(title_col),
                                                    );
                                                    let yr = if self.custom_draft.year.trim().is_empty() {
                                                        "2025"
                                                    } else {
                                                        self.custom_draft.year.trim()
                                                    };
                                                    let sub = if self.custom_draft.subtitle.trim().is_empty() {
                                                        "Custom Entry"
                                                    } else {
                                                        self.custom_draft.subtitle.trim()
                                                    };
                                                    ui.label(
                                                        RichText::new(format!("{yr} · {}", truncate_title(sub, 24)))
                                                            .size(11.5)
                                                            .color(p.text_muted),
                                                    );
                                                    ui.add_space(3.0);

                                                    // Accent tint swatches
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        ui.label(
                                                            RichText::new("Tint")
                                                                .size(11.0)
                                                                .color(p.text_muted),
                                                        );
                                                        for shift in [0.06_f32, 0.28, 0.50, 0.72, 0.94] {
                                                            let active =
                                                                (self.custom_draft.accent_shift - shift).abs() < 0.08;
                                                            let (sw_rect, sw_resp) = ui.allocate_exact_size(
                                                                Vec2::splat(18.0),
                                                                Sense::click(),
                                                            );
                                                            if sw_resp.hovered() {
                                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                            }
                                                            let (c1, c2) = card_art_colors(shift, p.twilight_t);
                                                            let fill = lerp_color(c1, c2, 0.45);
                                                            let r = if active || sw_resp.hovered() { 7.5 } else { 6.5 };
                                                            ui.painter().circle_filled(sw_rect.center(), r, fill);
                                                            if active {
                                                                ui.painter().circle_stroke(
                                                                    sw_rect.center(),
                                                                    8.6,
                                                                    Stroke::new(1.6, p.pink),
                                                                );
                                                            } else {
                                                                ui.painter().circle_stroke(
                                                                    sw_rect.center(),
                                                                    r,
                                                                    Stroke::new(
                                                                        1.0,
                                                                        Color32::WHITE.gamma_multiply(0.55),
                                                                    ),
                                                                );
                                                            }
                                                            if sw_resp.clicked() {
                                                                self.custom_draft.accent_shift = shift;
                                                            }
                                                        }
                                                    });
                                                });
                                            });
                                        });

                                    ui.add_space(10.0);

                                    // Structured form fields card
                                    modal_section_frame(p).show(ui, |ui| {
                                        let col_gap = 10.0;
                                        let form_w = (inner_w - 28.0).max(260.0);
                                        ui.set_width(form_w);
                                        ui.set_max_width(form_w);

                                        // Row 1: Title (wide) + Code (compact)
                                        let code_w = 106.0;
                                        let title_w = (form_w - code_w - col_gap).max(140.0);
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            ui.vertical(|ui| {
                                                ui.set_width(title_w);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 3.0;
                                                    ui.label(
                                                        RichText::new("Title")
                                                            .font(semibold_font(12.0))
                                                            .color(p.text_primary),
                                                    );
                                                    ui.label(
                                                        RichText::new("*")
                                                            .font(semibold_font(12.0))
                                                            .color(p.pink),
                                                    );
                                                });
                                                ui.add_space(4.0);
                                                draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("add_title_input"),
                                                    &mut self.custom_draft.title,
                                                    "e.g. Touhou Luna Nights",
                                                    title_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                            });
                                            ui.vertical(|ui| {
                                                ui.set_width(code_w);
                                                ui.label(
                                                    RichText::new("Code")
                                                        .font(semibold_font(12.0))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("add_code_input"),
                                                    &mut self.custom_draft.code,
                                                    "FAN",
                                                    code_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                            });
                                        });

                                        ui.add_space(10.0);

                                        // Row 2: Subtitle (wide) + Year (compact)
                                        let year_w = 106.0;
                                        let sub_w = (form_w - year_w - col_gap).max(140.0);
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            ui.vertical(|ui| {
                                                ui.set_width(sub_w);
                                                ui.label(
                                                    RichText::new("Subtitle")
                                                        .font(semibold_font(12.0))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("add_subtitle_input"),
                                                    &mut self.custom_draft.subtitle,
                                                    "e.g. Action / Danmaku Fangame",
                                                    sub_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                            });
                                            ui.vertical(|ui| {
                                                ui.set_width(year_w);
                                                ui.label(
                                                    RichText::new("Year")
                                                        .font(semibold_font(12.0))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("add_year_input"),
                                                    &mut self.custom_draft.year,
                                                    "2025",
                                                    year_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                            });
                                        });

                                        ui.add_space(10.0);

                                        // Row 3: Japanese Title + Tags (50/50 split)
                                        let half_w = ((form_w - col_gap) * 0.5).floor();
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            ui.vertical(|ui| {
                                                ui.set_width(half_w);
                                                ui.label(
                                                    RichText::new("Japanese Title")
                                                        .font(semibold_font(12.0))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("add_jp_input"),
                                                    &mut self.custom_draft.japanese_title,
                                                    "東方...",
                                                    half_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                            });
                                            ui.vertical(|ui| {
                                                ui.set_width(half_w);
                                                ui.label(
                                                    RichText::new("Tags")
                                                        .font(semibold_font(12.0))
                                                        .color(p.text_secondary),
                                                );
                                                ui.add_space(4.0);
                                                draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("add_tags_input"),
                                                    &mut self.custom_draft.tags,
                                                    "Fangame, RPG, Music",
                                                    half_w,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                            });
                                        });

                                        ui.add_space(10.0);

                                        // Row 4: Executable path + Browse button
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(
                                                RichText::new("Executable")
                                                    .font(semibold_font(12.0))
                                                    .color(p.text_secondary),
                                            );
                                            if !self.custom_draft.exe_path.trim().is_empty() {
                                                let (dot_col, status_txt) = if self.custom_draft.exe_exists {
                                                    (p.ready_green, "Found")
                                                } else {
                                                    (p.missing_rose, "File not found")
                                                };
                                                let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 12.0), Sense::hover());
                                                ui.painter().circle_filled(dr.center(), 2.8, dot_col);
                                                ui.label(
                                                    RichText::new(status_txt)
                                                        .font(semibold_font(11.0))
                                                        .color(dot_col),
                                                );
                                            }
                                        });
                                        ui.add_space(4.0);
                                        let browse_w = 92.0;
                                        let exe_input_w = (form_w - browse_w - 8.0).max(160.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            if draw_styled_text_input(
                                                ui,
                                                egui::Id::new("add_exe_input"),
                                                &mut self.custom_draft.exe_path,
                                                "Optional path to game .exe",
                                                exe_input_w,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            ) {
                                                let trimmed = self.custom_draft.exe_path.trim();
                                                self.custom_draft.exe_exists =
                                                    !trimmed.is_empty() && PathBuf::from(trimmed).is_file();
                                            }
                                            let (clicked, _) = draw_modal_button(
                                                ui,
                                                egui::Id::new("add_browse_exe_btn"),
                                                "Browse",
                                                Some("folder"),
                                                ModalBtnKind::Secondary,
                                                true,
                                                browse_w,
                                                30.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if clicked {
                                                browse_exe = true;
                                            }
                                        });

                                        ui.add_space(10.0);

                                        // Row 5: Description
                                        ui.label(
                                            RichText::new("Description")
                                                .font(semibold_font(12.0))
                                                .color(p.text_secondary),
                                        );
                                        ui.add_space(4.0);
                                        draw_styled_multiline_input(
                                            ui,
                                            egui::Id::new("add_desc_input"),
                                            &mut self.custom_draft.description,
                                            "Optional short description shown in the details drawer...",
                                            form_w,
                                            2,
                                            p,
                                            &mut self.hover_anims,
                                            &mut self.frame_animating,
                                            dt,
                                        );
                                    });
                                });
                        });

                    // Footer bar
                    paint_modal_footer(ui, modal_w, p, |ui| {
                        ui.horizontal(|ui| {
                            let (dot_col, status_str) = if can_create {
                                (p.ready_green, "Ready to add to library")
                            } else {
                                (p.text_muted.gamma_multiply(0.5), "Enter a title to continue")
                            };
                            let (dr, _) = ui.allocate_exact_size(Vec2::new(10.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.0, dot_col);
                            ui.label(
                                RichText::new(status_str)
                                    .size(12.0)
                                    .color(if can_create { p.text_secondary } else { p.text_muted }),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (add_clicked, add_center) = draw_modal_button(
                                    ui,
                                    egui::Id::new("add_submit_btn"),
                                    "Add to Library",
                                    Some("plus"),
                                    ModalBtnKind::Primary,
                                    can_create,
                                    134.0,
                                    32.0,
                                    p,
                                    &mut self.hover_anims,
                                    &mut self.frame_animating,
                                    dt,
                                );
                                if add_clicked && can_create {
                                    created_origin = Some(add_center);
                                }
                                let (cancel_clicked, _) = draw_modal_button(
                                    ui,
                                    egui::Id::new("add_cancel_btn"),
                                    "Cancel",
                                    None,
                                    ModalBtnKind::Ghost,
                                    true,
                                    76.0,
                                    32.0,
                                    p,
                                    &mut self.hover_anims,
                                    &mut self.frame_animating,
                                    dt,
                                );
                                if cancel_clicked {
                                    close_requested = true;
                                }
                            });
                        });
                    });
                });
            });

        if browse_exe {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Select Custom Game Executable")
                .add_filter("Executable", &["exe"])
                .pick_file()
            {
                self.custom_draft.exe_exists = path.is_file();
                self.custom_draft.exe_path = path.to_string_lossy().to_string();
                if self.custom_draft.title.trim().is_empty() {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        let cleaned = stem.replace('_', " ").trim().to_string();
                        if !cleaned.is_empty() {
                            self.custom_draft.title = cleaned;
                        }
                    }
                }
            }
        }

        if close_requested {
            self.show_add_modal = false;
        }
        if let Some(origin) = created_origin {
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
                accent_shift: self.custom_draft.accent_shift,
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
            self.sakura.spawn_burst(origin, 10, p.pink, p.blue);
            self.save_config_now();
            self.push_toast("Added custom game to library!", false);
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, p: &Palette, dt: f32) {
        if !self.show_settings {
            return;
        }
        let mut close_requested = false;
        let mut immediate_dirty = false;
        let mut text_dirty = false;
        let mut browse_thcrap = false;
        let mut clear_thcrap = false;
        let mut open_cfg_dir = false;
        let mut trigger_scan = false;

        let enter_ease = ease_out_cubic(self.modal_enter_t);
        let slide_y = (1.0 - enter_ease) * 16.0;
        let modal_w = 504.0;
        let max_body_h = (ctx.screen_rect().height() - 165.0).max(240.0);
        let elapsed = self.elapsed;
        let is_scanning = self.scan_rx.is_some();
        let ready = self.ready_count;
        let total = self.config.games.len();

        egui::Area::new(egui::Id::new("settings_modal_area"))
            .order(egui::Order::Foreground)
            .movable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, slide_y))
            .show(ctx, |ui| {
                modal_shell_frame(p).show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.set_max_width(modal_w);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                    if paint_modal_header(
                        ui,
                        modal_w,
                        "gear",
                        "Settings",
                        "Theme, ambient effects, patcher & library storage",
                        elapsed * 0.28,
                        elapsed,
                        p,
                        &mut self.hover_anims,
                        &mut self.frame_animating,
                        dt,
                    ) {
                        close_requested = true;
                    }

                    // Body
                    Frame::NONE
                        .inner_margin(Margin::symmetric(18, 14))
                        .show(ui, |ui| {
                            let body_w = (modal_w - 36.0).max(260.0);
                            ui.set_width(body_w);
                            ui.set_max_width(body_w);
                            ScrollArea::vertical()
                                .id_salt("settings_modal_body_scroll")
                                .max_height(max_body_h)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    let inner_w = body_w;

                                    // Section 1: Appearance
                                    modal_section_frame(p).show(ui, |ui| {
                                        let card_inner_w = (inner_w - 28.0).max(260.0);
                                        ui.set_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("Appearance")
                                                    .font(semibold_font(13.0))
                                                    .color(p.text_primary),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new(self.config.theme.label())
                                                        .font(semibold_font(11.5))
                                                        .color(p.pink_deep),
                                                );
                                            });
                                        });
                                        ui.add_space(10.0);

                                        // Visual Day / Twilight theme preview cards
                                        let gap = 10.0;
                                        let card_w = ((card_inner_w - gap) * 0.5).floor();
                                        let card_h = 98.0;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            let themes = [
                                                (
                                                    ThemeVariant::Hakugyokurou,
                                                    "Hakugyokurou",
                                                    "Airy sky-blue & sakura day",
                                                    "theme_card_day",
                                                ),
                                                (
                                                    ThemeVariant::SaigyouTwilight,
                                                    "Saigyou Twilight",
                                                    "Moonlit dusk & luminous pink",
                                                    "theme_card_dusk",
                                                ),
                                            ];
                                            for (variant, name, desc, id_key) in themes {
                                                let selected = self.config.theme == variant;
                                                let card_id = egui::Id::new(id_key);
                                                let (rect, resp) =
                                                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                }
                                                let ht = anim_spring(
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    card_id,
                                                    if resp.hovered() { 1.0 } else { 0.0 },
                                                    15.0,
                                                    dt,
                                                );
                                                let st = anim_spring(
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    card_id.with("sel"),
                                                    if selected { 1.0 } else { 0.0 },
                                                    14.0,
                                                    dt,
                                                );
                                                let draw_rect = rect.translate(Vec2::new(0.0, -1.5 * ht));

                                                let card_bg = lerp_color(
                                                    p.card_fill.gamma_multiply(0.92),
                                                    p.card_fill_hover,
                                                    ht.max(st * 0.7),
                                                );
                                                ui.painter().rect_filled(draw_rect, CornerRadius::same(10), card_bg);

                                                // Miniature visual theme artwork strip
                                                let art_rect = Rect::from_min_size(
                                                    draw_rect.min,
                                                    Vec2::new(draw_rect.width(), 54.0),
                                                );
                                                paint_theme_preview_art(ui.painter(), art_rect, variant, ht, elapsed);

                                                // Active check badge in top-right of preview
                                                if st > 0.02 {
                                                    let badge_c = Pos2::new(draw_rect.right() - 14.0, draw_rect.top() + 14.0);
                                                    ui.painter().circle_filled(
                                                        badge_c,
                                                        8.5 * lerp_f32(0.75, 1.0, st),
                                                        p.pink.gamma_multiply(st),
                                                    );
                                                    paint_ui_icon(
                                                        ui.painter(),
                                                        badge_c,
                                                        "check",
                                                        Color32::WHITE.gamma_multiply(st),
                                                        false,
                                                    );
                                                }

                                                // Labels below preview strip
                                                ui.painter().text(
                                                    Pos2::new(
                                                        (draw_rect.left() + 10.0).round(),
                                                        (art_rect.bottom() + 9.0).round(),
                                                    ),
                                                    Align2::LEFT_TOP,
                                                    name,
                                                    semibold_font(12.5),
                                                    p.text_primary,
                                                );
                                                ui.painter().text(
                                                    Pos2::new(
                                                        (draw_rect.left() + 10.0).round(),
                                                        (art_rect.bottom() + 25.0).round(),
                                                    ),
                                                    Align2::LEFT_TOP,
                                                    desc,
                                                    FontId::proportional(11.0),
                                                    p.text_muted,
                                                );

                                                let stroke_col = lerp_color(
                                                    lerp_color(p.card_stroke.gamma_multiply(0.55), p.blue, ht),
                                                    p.card_stroke_active,
                                                    st,
                                                );
                                                let stroke_w = lerp_f32(lerp_f32(1.0, 1.3, ht), 1.8, st);
                                                ui.painter().rect_stroke(
                                                    draw_rect,
                                                    CornerRadius::same(10),
                                                    Stroke::new(stroke_w, stroke_col),
                                                    StrokeKind::Inside,
                                                );

                                                if resp.clicked() && !selected {
                                                    self.config.theme = variant;
                                                    self.theme_icon_spin = std::f32::consts::PI * 0.85;
                                                    self.frame_animating = true;
                                                    immediate_dirty = true;
                                                }
                                            }
                                        });

                                        ui.add_space(12.0);
                                        // Hairline divider inside Appearance card
                                        let (div_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(card_inner_w, 1.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().line_segment(
                                            [div_rect.left_center(), div_rect.right_center()],
                                            Stroke::new(1.0, p.card_stroke.gamma_multiply(0.35)),
                                        );
                                        ui.add_space(10.0);

                                        // Ambient petals & butterflies toggle switch row
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.label(
                                                    RichText::new("Floating sakura & butterflies")
                                                        .font(semibold_font(12.5))
                                                        .color(p.text_primary),
                                                );
                                                ui.label(
                                                    RichText::new("Soft animated petals and ghost butterflies in the backdrop")
                                                        .size(11.5)
                                                        .color(p.text_muted),
                                                );
                                            });
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if draw_toggle_switch(
                                                    ui,
                                                    egui::Id::new("settings_particles_toggle"),
                                                    &mut self.config.show_particles,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                ) {
                                                    immediate_dirty = true;
                                                }
                                            });
                                        });
                                    });

                                    ui.add_space(10.0);

                                    // Section 2: thcrap Patcher Integration
                                    modal_section_frame(p).show(ui, |ui| {
                                        let card_inner_w = (inner_w - 28.0).max(260.0);
                                        ui.set_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        let has_thcrap = self
                                            .config
                                            .thcrap_loader_path
                                            .as_deref()
                                            .is_some_and(|s| !s.trim().is_empty());

                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("thcrap Patcher")
                                                    .font(semibold_font(13.0))
                                                    .color(p.text_primary),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                let (pill_bg, pill_fg, pill_txt) = if has_thcrap {
                                                    (p.ready_green.gamma_multiply(0.18), p.ready_green, "Configured")
                                                } else {
                                                    (p.chip_fill.gamma_multiply(0.75), p.text_muted, "Optional")
                                                };
                                                Frame::NONE
                                                    .fill(pill_bg)
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::symmetric(8, 2))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(pill_txt)
                                                                .font(semibold_font(11.0))
                                                                .color(pill_fg),
                                                        );
                                                    });
                                            });
                                        });
                                        ui.add_space(3.0);
                                        ui.label(
                                            RichText::new(
                                                "Point to thcrap_loader.exe to launch English-patched or modded games.",
                                            )
                                            .size(11.5)
                                            .color(p.text_muted),
                                        );
                                        ui.add_space(9.0);

                                        // Loader executable path row
                                        let clear_w = if has_thcrap { 58.0 } else { 0.0 };
                                        let browse_w = 88.0;
                                        let extra_gap = if has_thcrap { 14.0 } else { 8.0 };
                                        let path_box_w = (card_inner_w - browse_w - clear_w - extra_gap).max(140.0);
                                        let raw_thcrap = self
                                            .config
                                            .thcrap_loader_path
                                            .as_deref()
                                            .unwrap_or("Not configured");
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            draw_readonly_path_box(
                                                ui,
                                                path_box_w,
                                                &shorten_path(raw_thcrap, 36),
                                                if has_thcrap { Some(raw_thcrap) } else { None },
                                                has_thcrap,
                                                p,
                                            );
                                            let (browse_clicked, _) = draw_modal_button(
                                                ui,
                                                egui::Id::new("settings_thcrap_browse"),
                                                "Browse",
                                                Some("folder"),
                                                ModalBtnKind::Secondary,
                                                true,
                                                browse_w,
                                                30.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if browse_clicked {
                                                browse_thcrap = true;
                                            }
                                            if has_thcrap {
                                                let (clear_clicked, _) = draw_modal_button(
                                                    ui,
                                                    egui::Id::new("settings_thcrap_clear"),
                                                    "Clear",
                                                    None,
                                                    ModalBtnKind::DangerGhost,
                                                    true,
                                                    clear_w,
                                                    30.0,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                );
                                                if clear_clicked {
                                                    clear_thcrap = true;
                                                }
                                            }
                                        });

                                        ui.add_space(9.0);
                                        // Config profile row
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                ui.label(
                                                    RichText::new("Config profile")
                                                        .font(semibold_font(12.0))
                                                        .color(p.text_primary),
                                                );
                                                ui.label(
                                                    RichText::new("Patch profile filename (default: en.js)")
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                );
                                            });
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if draw_styled_text_input(
                                                    ui,
                                                    egui::Id::new("settings_thcrap_profile"),
                                                    &mut self.config.thcrap_config_name,
                                                    "en.js",
                                                    146.0,
                                                    p,
                                                    &mut self.hover_anims,
                                                    &mut self.frame_animating,
                                                    dt,
                                                ) {
                                                    text_dirty = true;
                                                }
                                            });
                                        });
                                    });

                                    ui.add_space(10.0);

                                    // Section 3: Library Storage
                                    modal_section_frame(p).show(ui, |ui| {
                                        let card_inner_w = (inner_w - 28.0).max(260.0);
                                        ui.set_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("Library Storage")
                                                    .font(semibold_font(13.0))
                                                    .color(p.text_primary),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                Frame::NONE
                                                    .fill(p.blue.gamma_multiply(0.16))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::symmetric(8, 2))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(format!("{ready} / {total} ready"))
                                                                .font(semibold_font(11.0))
                                                                .color(p.blue_deep),
                                                        );
                                                    });
                                            });
                                        });
                                        ui.add_space(8.0);
                                        draw_readonly_path_box(
                                            ui,
                                            card_inner_w,
                                            &self.config_path_short,
                                            Some(&self.config_path_display),
                                            true,
                                            p,
                                        );
                                        ui.add_space(9.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let (open_clicked, _) = draw_modal_button(
                                                ui,
                                                egui::Id::new("settings_open_cfg"),
                                                "Open Config Folder",
                                                Some("folder"),
                                                ModalBtnKind::Secondary,
                                                true,
                                                152.0,
                                                30.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if open_clicked {
                                                open_cfg_dir = true;
                                            }
                                            let scan_label = if is_scanning {
                                                "Scanning…"
                                            } else {
                                                "Scan Folder Now"
                                            };
                                            let (scan_clicked, scan_center) = draw_modal_button(
                                                ui,
                                                egui::Id::new("settings_scan_now"),
                                                scan_label,
                                                if is_scanning { None } else { Some("scan") },
                                                ModalBtnKind::Secondary,
                                                !is_scanning,
                                                144.0,
                                                30.0,
                                                p,
                                                &mut self.hover_anims,
                                                &mut self.frame_animating,
                                                dt,
                                            );
                                            if is_scanning {
                                                paint_spinner(
                                                    ui.painter(),
                                                    Pos2::new(scan_center.x - 46.0, scan_center.y),
                                                    4.5,
                                                    elapsed,
                                                    p.blue_deep,
                                                );
                                            }
                                            if scan_clicked && !is_scanning {
                                                trigger_scan = true;
                                            }
                                        });
                                    });
                                });
                        });

                    // Footer bar
                    paint_modal_footer(ui, modal_w, p, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(concat!("Yuyuko Launcher v", env!("CARGO_PKG_VERSION")))
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (done_clicked, _) = draw_modal_button(
                                    ui,
                                    egui::Id::new("settings_done_btn"),
                                    "Done",
                                    None,
                                    ModalBtnKind::Primary,
                                    true,
                                    88.0,
                                    32.0,
                                    p,
                                    &mut self.hover_anims,
                                    &mut self.frame_animating,
                                    dt,
                                );
                                if done_clicked {
                                    close_requested = true;
                                }
                            });
                        });
                    });
                });
            });

        if close_requested {
            self.show_settings = false;
        }
        if trigger_scan {
            self.run_folder_scan();
        }
        if clear_thcrap {
            self.config.thcrap_loader_path = None;
            immediate_dirty = true;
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

impl YuyukoLauncherApp {
    pub fn on_exit(&mut self) {
        if self.pending_save_at.is_some() {
            let _ = self.config.save();
            self.pending_save_at = None;
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) -> Option<Duration> {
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

        // Smooth app opening entrance animation
        if exp_approach(&mut self.launch_t, 1.0, 6.2, dt) {
            self.frame_animating = true;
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
        if modal_open && exp_approach(&mut self.modal_enter_t, 1.0, 16.0, dt) {
            self.frame_animating = true;
        }

        // Paint Yuyuko backdrop + live drifting petals & butterflies
        let screen_rect = ctx.screen_rect();
        if !self.launch_burst_spawned && screen_rect.width() > 100.0 {
            self.launch_burst_spawned = true;
            if self.config.show_particles {
                self.sakura.spawn_burst(
                    Pos2::new(screen_rect.left() + 28.0, screen_rect.top() + 24.0),
                    10,
                    p.pink,
                    p.blue,
                );
            }
        }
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

        self.render_add_custom_modal(ctx, &p, dt);
        self.render_settings_modal(ctx, &p, dt);

        // Foreground sakura burst petals (from opening bloom & favorite/launch clicks)
        if self.sakura.has_active_bursts() {
            let burst_painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("sakura_bursts"),
            ));
            self.sakura.step_and_paint_bursts(&burst_painter, dt);
        }

        // Brief soft sakura-sky dissolve on initial window open (non-blocking)
        if self.launch_t < 0.65 {
            let dissolve = 1.0 - ease_out_cubic((self.launch_t / 0.65).clamp(0.0, 1.0));
            let veil_painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("launch_veil"),
            ));
            veil_painter.rect_filled(
                screen_rect,
                CornerRadius::ZERO,
                p.bg_mid.gamma_multiply(dissolve * 0.55),
            );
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

        // Exact adaptive frame pacing (zero spin-wait, 0% CPU when idle)
        let effectively_minimized =
            is_minimized || screen_rect.width() <= 1.0 || screen_rect.height() <= 1.0;
        let has_live_anim = self.frame_animating
            || self.sakura.has_active_bursts()
            || self.scan_rx.is_some();

        if effectively_minimized || in_game_background {
            if !self.running.is_empty() || self.scan_rx.is_some() || self.pending_save_at.is_some() {
                Some(Duration::from_millis(500))
            } else {
                None
            }
        } else if !is_focused {
            if has_live_anim {
                Some(Duration::from_millis(16))
            } else if self.config.show_particles {
                Some(Duration::from_millis(66))
            } else if self.toast.is_some() || self.pending_save_at.is_some() {
                Some(Duration::from_millis(120))
            } else {
                None
            }
        } else if has_live_anim {
            Some(Duration::from_millis(8))
        } else if self.config.show_particles {
            Some(Duration::from_millis(16))
        } else if !self.running.is_empty() || self.toast.is_some() {
            Some(Duration::from_millis(50))
        } else if self.pending_save_at.is_some() {
            Some(Duration::from_millis(120))
        } else {
            None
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalBtnKind {
    Primary,
    Secondary,
    Ghost,
    DangerGhost,
}

fn draw_animated_reveal(
    ui: &mut egui::Ui,
    height_id: egui::Id,
    open: bool,
    open_t: f32,
    width: f32,
    default_h: f32,
    content: impl FnOnce(&mut egui::Ui),
) {
    if open_t <= 0.005 {
        return;
    }
    if open && open_t >= 0.995 {
        let resp = ui.scope(content);
        let h = resp.response.rect.height();
        if h > 4.0 {
            ui.data_mut(|d| d.insert_temp(height_id, h));
        }
        return;
    }

    let eased = ease_out_cubic(open_t);
    let cached_h = ui.data(|d| d.get_temp::<f32>(height_id).unwrap_or(default_h));
    let vis_h = (cached_h * eased).max(1.0);
    let (slot_rect, _) = ui.allocate_exact_size(Vec2::new(width, vis_h), Sense::hover());
    let glide_y = -(1.0 - eased) * 10.0;
    let inner_rect = Rect::from_min_size(
        Pos2::new(slot_rect.left(), slot_rect.top() + glide_y),
        Vec2::new(width, cached_h.max(2000.0)),
    );
    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    child_ui.set_clip_rect(slot_rect.intersect(ui.clip_rect()));
    child_ui.multiply_opacity(eased);
    let inner = child_ui.scope(content);
    let measured = inner.response.rect.height();
    if measured > 4.0 {
        ui.data_mut(|d| d.insert_temp(height_id, measured));
    }
}

fn anim_spring(
    anims: &mut IdMap<f32>,
    animating: &mut bool,
    id: egui::Id,
    target: f32,
    speed: f32,
    dt: f32,
) -> f32 {
    let entry = anims.entry(id).or_insert(target);
    if exp_approach(entry, target, speed, dt) {
        *animating = true;
    }
    *entry
}

fn modal_shell_frame(p: &Palette) -> Frame {
    let fill = lerp_color(
        Color32::from_rgba_unmultiplied(249, 252, 255, 250),
        Color32::from_rgba_unmultiplied(34, 42, 76, 250),
        p.twilight_t,
    );
    let border = lerp_color(
        Color32::from_rgba_unmultiplied(158, 206, 240, 210),
        Color32::from_rgba_unmultiplied(146, 206, 248, 130),
        p.twilight_t,
    );
    let shadow_col = lerp_color(
        Color32::from_rgba_unmultiplied(46, 40, 88, 62),
        Color32::from_rgba_unmultiplied(6, 8, 22, 145),
        p.twilight_t,
    );
    Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.2, border))
        .corner_radius(CornerRadius::same(18))
        .shadow(egui::epaint::Shadow {
            offset: [0, 12],
            blur: 28,
            spread: 2,
            color: shadow_col,
        })
        .inner_margin(Margin::ZERO)
}

fn modal_section_frame(p: &Palette) -> Frame {
    let fill = lerp_color(
        Color32::from_rgba_unmultiplied(255, 255, 255, 195),
        Color32::from_rgba_unmultiplied(48, 57, 98, 185),
        p.twilight_t,
    );
    Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, p.card_stroke.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::same(13))
}

#[allow(clippy::too_many_arguments)]
fn paint_modal_header(
    ui: &mut egui::Ui,
    width: f32,
    icon_kind: &str,
    title: &str,
    subtitle: &str,
    icon_angle: f32,
    elapsed: f32,
    p: &Palette,
    anims: &mut IdMap<f32>,
    animating: &mut bool,
    dt: f32,
) -> bool {
    let header_h = 62.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());

    let hdr_tl = lerp_color(
        Color32::from_rgba_unmultiplied(212, 238, 255, 235),
        Color32::from_rgba_unmultiplied(50, 74, 124, 225),
        p.twilight_t,
    );
    let hdr_tr = lerp_color(
        Color32::from_rgba_unmultiplied(253, 222, 240, 235),
        Color32::from_rgba_unmultiplied(96, 58, 102, 225),
        p.twilight_t,
    );
    let hdr_bl = lerp_color(
        Color32::from_rgba_unmultiplied(244, 250, 255, 235),
        Color32::from_rgba_unmultiplied(40, 50, 88, 225),
        p.twilight_t,
    );
    let hdr_br = lerp_color(
        Color32::from_rgba_unmultiplied(255, 244, 250, 235),
        Color32::from_rgba_unmultiplied(56, 48, 86, 225),
        p.twilight_t,
    );
    paint_rounded_gradient(
        ui.painter(),
        rect,
        16.8,
        16.8,
        0.0,
        0.0,
        hdr_tl,
        hdr_tr,
        hdr_bl,
        hdr_br,
    );

    // Subtle sakura blossom watermark clipped inside header
    let clip = ui.painter().with_clip_rect(rect.shrink(1.0));
    paint_sakura_blossom(
        &clip,
        Pos2::new(rect.right() - 56.0, rect.center().y + 4.0),
        26.0,
        0.4 + elapsed * 0.06,
        Color32::WHITE.gamma_multiply(lerp_f32(0.42, 0.10, p.twilight_t)),
        p.pink.gamma_multiply(0.24),
    );

    // Frosted icon badge on left
    let badge_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 18.0, (rect.center().y - 17.0).round()),
        Vec2::splat(34.0),
    );
    let badge_bg = lerp_color(
        Color32::from_rgba_unmultiplied(255, 255, 255, 225),
        Color32::from_rgba_unmultiplied(255, 255, 255, 28),
        p.twilight_t,
    );
    ui.painter().rect_filled(badge_rect, CornerRadius::same(11), badge_bg);
    ui.painter().rect_stroke(
        badge_rect,
        CornerRadius::same(11),
        Stroke::new(1.0, p.pink.gamma_multiply(lerp_f32(0.35, 0.45, p.twilight_t))),
        StrokeKind::Inside,
    );
    paint_ui_icon_rotated(
        ui.painter(),
        badge_rect.center(),
        icon_kind,
        p.pink_deep,
        false,
        icon_angle,
    );

    // Title & subtitle
    let text_x = badge_rect.right() + 12.0;
    ui.painter().text(
        Pos2::new(text_x.round(), (rect.top() + 14.0).round()),
        Align2::LEFT_TOP,
        title,
        semibold_font(15.5),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(text_x.round(), (rect.top() + 35.0).round()),
        Align2::LEFT_TOP,
        subtitle,
        FontId::proportional(11.5),
        p.text_secondary,
    );

    // Circular close button on right
    let close_rect = Rect::from_min_size(
        Pos2::new((rect.right() - 44.0).round(), (rect.center().y - 14.0).round()),
        Vec2::splat(28.0),
    );
    let close_id = egui::Id::new(("modal_close", title));
    let close_resp = ui
        .interact(close_rect, close_id, Sense::click())
        .on_hover_text("Close (Esc)");
    let close_ht = anim_spring(
        anims,
        animating,
        close_id,
        if close_resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
    );
    if close_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let close_rest_bg = lerp_color(
        Color32::from_rgba_unmultiplied(255, 255, 255, 165),
        Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        p.twilight_t,
    );
    let close_bg = lerp_color(close_rest_bg, Color32::from_rgb(236, 90, 140), close_ht);
    ui.painter().circle_filled(close_rect.center(), 13.5, close_bg);
    let close_fg = lerp_color(p.text_secondary, Color32::WHITE, close_ht);
    paint_window_control_icon(ui.painter(), close_rect.center(), 3, close_fg);

    // Bottom hairline
    ui.painter().line_segment(
        [Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)],
        Stroke::new(1.0, p.card_stroke.gamma_multiply(0.45)),
    );

    close_resp.clicked()
}

fn paint_modal_footer(
    ui: &mut egui::Ui,
    width: f32,
    p: &Palette,
    content: impl FnOnce(&mut egui::Ui),
) {
    let footer_fill = lerp_color(
        Color32::from_rgba_unmultiplied(240, 247, 255, 200),
        Color32::from_rgba_unmultiplied(28, 35, 65, 215),
        p.twilight_t,
    );
    let frame_resp = Frame::NONE
        .fill(footer_fill)
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 0,
            sw: 17,
            se: 17,
        })
        .inner_margin(Margin::symmetric(18, 11))
        .show(ui, |ui| {
            ui.set_width((width - 36.0).max(200.0));
            content(ui);
        });
    let r = frame_resp.response.rect;
    ui.painter().line_segment(
        [Pos2::new(r.left(), r.top() + 0.5), Pos2::new(r.right(), r.top() + 0.5)],
        Stroke::new(1.0, p.card_stroke.gamma_multiply(0.42)),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_styled_text_input(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut String,
    hint: &str,
    width: f32,
    p: &Palette,
    anims: &mut IdMap<f32>,
    animating: &mut bool,
    dt: f32,
) -> bool {
    let focused = ui.memory(|m| m.has_focus(id));
    let ft = anim_spring(anims, animating, id.with("focus"), if focused { 1.0 } else { 0.0 }, 15.0, dt);
    let rest_fill = lerp_color(
        Color32::from_rgba_unmultiplied(246, 250, 255, 225),
        Color32::from_rgba_unmultiplied(32, 39, 70, 230),
        p.twilight_t,
    );
    let focus_fill = lerp_color(
        Color32::from_rgba_unmultiplied(255, 255, 255, 252),
        Color32::from_rgba_unmultiplied(38, 46, 82, 248),
        p.twilight_t,
    );
    let stroke_col = lerp_color(p.card_stroke.gamma_multiply(0.6), p.pink, ft);

    let mut changed = false;
    let frame_resp = Frame::NONE
        .fill(lerp_color(rest_fill, focus_fill, ft))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let inner_w = (width - 20.0).max(40.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            let resp = ui.add(
                egui::TextEdit::singleline(value)
                    .id(id)
                    .hint_text(
                        RichText::new(hint)
                            .size(12.5)
                            .color(p.text_muted.gamma_multiply(0.65)),
                    )
                    .frame(false)
                    .margin(Margin::ZERO)
                    .desired_width(inner_w),
            );
            changed = resp.changed();
        });
    ui.painter().rect_stroke(
        frame_resp.response.rect,
        CornerRadius::same(9),
        Stroke::new(1.0 + ft * 0.45, stroke_col),
        StrokeKind::Inside,
    );
    changed
}

#[allow(clippy::too_many_arguments)]
fn draw_styled_multiline_input(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut String,
    hint: &str,
    width: f32,
    rows: usize,
    p: &Palette,
    anims: &mut IdMap<f32>,
    animating: &mut bool,
    dt: f32,
) -> bool {
    let focused = ui.memory(|m| m.has_focus(id));
    let ft = anim_spring(anims, animating, id.with("focus"), if focused { 1.0 } else { 0.0 }, 15.0, dt);
    let rest_fill = lerp_color(
        Color32::from_rgba_unmultiplied(246, 250, 255, 225),
        Color32::from_rgba_unmultiplied(32, 39, 70, 230),
        p.twilight_t,
    );
    let focus_fill = lerp_color(
        Color32::from_rgba_unmultiplied(255, 255, 255, 252),
        Color32::from_rgba_unmultiplied(38, 46, 82, 248),
        p.twilight_t,
    );
    let stroke_col = lerp_color(p.card_stroke.gamma_multiply(0.6), p.pink, ft);

    let mut changed = false;
    let frame_resp = Frame::NONE
        .fill(lerp_color(rest_fill, focus_fill, ft))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let inner_w = (width - 20.0).max(80.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            let resp = ui.add(
                egui::TextEdit::multiline(value)
                    .id(id)
                    .hint_text(
                        RichText::new(hint)
                            .size(12.5)
                            .color(p.text_muted.gamma_multiply(0.65)),
                    )
                    .frame(false)
                    .margin(Margin::ZERO)
                    .desired_rows(rows)
                    .desired_width(inner_w),
            );
            changed = resp.changed();
        });
    ui.painter().rect_stroke(
        frame_resp.response.rect,
        CornerRadius::same(9),
        Stroke::new(1.0 + ft * 0.45, stroke_col),
        StrokeKind::Inside,
    );
    changed
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PathBoxState {
    Ok,
    Missing,
    Unset,
}

fn draw_hairline_divider(ui: &mut egui::Ui, width: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, p.card_stroke.gamma_multiply(0.32)),
    );
}

fn draw_readonly_path_box(
    ui: &mut egui::Ui,
    width: f32,
    display_text: &str,
    tooltip: Option<&str>,
    is_set: bool,
    p: &Palette,
) {
    draw_status_path_box(
        ui,
        width,
        30.0,
        display_text,
        tooltip,
        if is_set {
            PathBoxState::Ok
        } else {
            PathBoxState::Unset
        },
        p,
    );
}

fn draw_status_path_box(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    display_text: &str,
    tooltip: Option<&str>,
    state: PathBoxState,
    p: &Palette,
) {
    let fill = lerp_color(
        Color32::from_rgba_unmultiplied(242, 248, 255, 210),
        Color32::from_rgba_unmultiplied(30, 36, 66, 215),
        p.twilight_t,
    );
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if let Some(tip) = tooltip {
        resp = resp.on_hover_text(tip);
    }
    let _ = resp;
    let stroke_col = match state {
        PathBoxState::Missing => p.missing_rose.gamma_multiply(0.55),
        _ => p.card_stroke.gamma_multiply(0.45),
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(9),
        Stroke::new(1.0, stroke_col),
        StrokeKind::Inside,
    );

    let (dot_col, text_col) = match state {
        PathBoxState::Ok => (p.ready_green, p.text_primary),
        PathBoxState::Missing => (p.missing_rose, p.missing_rose),
        PathBoxState::Unset => (p.text_muted.gamma_multiply(0.45), p.text_muted),
    };
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 12.0, rect.center().y), 3.0, dot_col);

    let clip = ui.painter().with_clip_rect(Rect::from_min_max(
        Pos2::new(rect.left() + 20.0, rect.top()),
        Pos2::new(rect.right() - 8.0, rect.bottom()),
    ));
    clip.text(
        Pos2::new((rect.left() + 22.0).round(), rect.center().y.round()),
        Align2::LEFT_CENTER,
        display_text,
        FontId::proportional(11.5),
        text_col,
    );
}

fn draw_toggle_switch(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut bool,
    p: &Palette,
    anims: &mut IdMap<f32>,
    animating: &mut bool,
    dt: f32,
) -> bool {
    let size = Vec2::new(42.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }

    let on_t = anim_spring(anims, animating, id.with("on"), if *value { 1.0 } else { 0.0 }, 16.0, dt);
    let ht = anim_spring(
        anims,
        animating,
        id.with("hov"),
        if resp.hovered() { 1.0 } else { 0.0 },
        16.0,
        dt,
    );

    let off_track = lerp_color(
        Color32::from_rgb(198, 212, 232),
        Color32::from_rgb(76, 86, 126),
        p.twilight_t,
    );
    let track_col = lerp_color(off_track, p.pink, on_t);
    let radius = CornerRadius::same(12);
    ui.painter().rect_filled(rect, radius, track_col);
    if ht > 0.01 {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.2, p.pink_deep.gamma_multiply(0.55 * ht)),
            StrokeKind::Inside,
        );
    }

    let thumb_x = lerp_f32(rect.left() + 12.0, rect.right() - 12.0, ease_out_cubic(on_t));
    let thumb_c = Pos2::new(thumb_x, rect.center().y);
    ui.painter().circle_filled(
        thumb_c + Vec2::new(0.0, 1.0),
        9.0,
        Color32::from_rgba_unmultiplied(24, 20, 48, 36),
    );
    ui.painter().circle_filled(thumb_c, 8.6, Color32::WHITE);

    changed
}

#[allow(clippy::too_many_arguments)]
fn draw_modal_button(
    ui: &mut egui::Ui,
    id: egui::Id,
    label: &str,
    icon: Option<&str>,
    kind: ModalBtnKind,
    enabled: bool,
    width: f32,
    height: f32,
    p: &Palette,
    anims: &mut IdMap<f32>,
    animating: &mut bool,
    dt: f32,
) -> (bool, Pos2) {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let ht = anim_spring(anims, animating, id, if hovered { 1.0 } else { 0.0 }, 16.0, dt);

    let lift_y = if kind == ModalBtnKind::Primary && enabled {
        -ht
    } else {
        0.0
    };
    let draw_rect = rect.translate(Vec2::new(0.0, lift_y));

    let (fill, stroke, fg) = match kind {
        ModalBtnKind::Primary => {
            if enabled {
                let bg = lerp_color(p.pink, p.pink_deep, ht);
                (bg, Stroke::NONE, Color32::WHITE)
            } else {
                let bg = lerp_color(p.chip_fill, p.card_stroke, 0.25).gamma_multiply(0.7);
                (bg, Stroke::NONE, p.text_muted.gamma_multiply(0.7))
            }
        }
        ModalBtnKind::Secondary => {
            let rest_bg = lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                Color32::from_rgba_unmultiplied(64, 76, 122, 215),
                p.twilight_t,
            );
            let hot_bg = lerp_color(
                Color32::from_rgba_unmultiplied(232, 246, 255, 245),
                Color32::from_rgba_unmultiplied(82, 98, 152, 235),
                p.twilight_t,
            );
            let bg = lerp_color(rest_bg, hot_bg, ht);
            let st_col = lerp_color(p.card_stroke.gamma_multiply(0.75), p.blue, ht);
            let txt = if enabled {
                lerp_color(p.text_primary, p.blue_deep, ht * 0.7)
            } else {
                p.text_muted
            };
            (bg, Stroke::new(1.0, st_col), txt)
        }
        ModalBtnKind::Ghost => {
            let hot_bg = lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 190),
                Color32::from_rgba_unmultiplied(125, 211, 252, 32),
                p.twilight_t,
            );
            let bg = if ht > 0.01 {
                hot_bg.gamma_multiply(ht)
            } else {
                Color32::TRANSPARENT
            };
            let txt = lerp_color(p.text_secondary, p.text_primary, ht);
            (bg, Stroke::NONE, txt)
        }
        ModalBtnKind::DangerGhost => {
            let bg = if ht > 0.01 {
                p.missing_rose.gamma_multiply(0.16 * ht)
            } else {
                Color32::TRANSPARENT
            };
            let txt = lerp_color(p.text_muted, p.missing_rose, ht);
            (bg, Stroke::NONE, txt)
        }
    };

    ui.painter().rect_filled(draw_rect, CornerRadius::same(10), fill);
    if stroke.width > 0.0 {
        ui.painter()
            .rect_stroke(draw_rect, CornerRadius::same(10), stroke, StrokeKind::Inside);
    }

    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), semibold_font(12.0), fg);
    let cy = draw_rect.center().y.round();
    if let Some(icon_name) = icon {
        let icon_w = 13.0;
        let gap = 6.0;
        let total_w = icon_w + gap + galley.size().x;
        let start_x = draw_rect.center().x - total_w * 0.5;
        paint_ui_icon(
            ui.painter(),
            Pos2::new(start_x + icon_w * 0.5, cy),
            icon_name,
            fg,
            false,
        );
        ui.painter().galley(
            Pos2::new((start_x + icon_w + gap).round(), (cy - galley.size().y * 0.5).round()),
            galley,
            fg,
        );
    } else {
        ui.painter().galley(
            Pos2::new(
                (draw_rect.center().x - galley.size().x * 0.5).round(),
                (cy - galley.size().y * 0.5).round(),
            ),
            galley,
            fg,
        );
    }

    (enabled && resp.clicked(), draw_rect.center())
}

#[cfg(test)]
mod modal_layout_tests {
    use super::*;

    fn assert_modal_alignment(
        name: &str,
        screen: Vec2,
        open_add: bool,
        open_settings: bool,
        expected_w: f32,
        setup: impl FnOnce(&mut YuyukoLauncherApp, &egui::Context),
    ) {
        let ctx = egui::Context::default();
        let mut app = YuyukoLauncherApp::new(&ctx);
        app.show_add_modal = open_add;
        app.show_settings = open_settings;
        setup(&mut app, &ctx);

        let p = Palette::blended(1.0);
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
            ..Default::default()
        };
        let mut last_out = None;
        for _ in 0..5 {
            last_out = Some(ctx.run(raw.clone(), |ctx| {
                if open_add {
                    app.render_add_custom_modal(ctx, &p, 0.016);
                }
                if open_settings {
                    app.render_settings_modal(ctx, &p, 0.016);
                }
            }));
        }
        let out = last_out.unwrap();

        let mut shell_rect = None;
        let mut header_mesh = None;
        let mut header_line = None;
        let mut footer_line = None;
        let mut max_inner_right = f32::NEG_INFINITY;

        fn collect(
            shape: &egui::Shape,
            shell_rect: &mut Option<(Rect, f32)>,
            header_mesh: &mut Option<Rect>,
            header_line: &mut Option<(f32, f32)>,
            footer_line: &mut Option<(f32, f32)>,
            max_inner_right: &mut f32,
        ) {
            match shape {
                egui::Shape::Vec(v) => {
                    for s in v {
                        collect(s, shell_rect, header_mesh, header_line, footer_line, max_inner_right);
                    }
                }
                egui::Shape::Rect(r) => {
                    if shell_rect.is_none() && (r.stroke.width - 1.2).abs() < 0.05 && r.rect.width() > 450.0 {
                        *shell_rect = Some((r.rect, r.stroke.width));
                    } else if r.rect.width() > 100.0 && r.rect.height() < 550.0 {
                        *max_inner_right = max_inner_right.max(r.rect.right());
                    }
                }
                egui::Shape::Mesh(m) => {
                    let b = m.calc_bounds();
                    if header_mesh.is_none() && b.width() > 450.0 && (b.height() - 62.0).abs() < 1.0 {
                        *header_mesh = Some(b);
                    }
                }
                egui::Shape::LineSegment { points, .. } => {
                    let w = (points[1].x - points[0].x).abs();
                    if w > 450.0 {
                        if header_line.is_none() {
                            *header_line = Some((points[0].x, points[1].x));
                        } else {
                            *footer_line = Some((points[0].x, points[1].x));
                        }
                    }
                }
                _ => {}
            }
        }

        for (idx, cs) in out.shapes.iter().enumerate() {
            if idx == 0 {
                // Shape 0 is modal_shell_frame (shadow + outer frame)
                collect(
                    &cs.shape,
                    &mut shell_rect,
                    &mut header_mesh,
                    &mut header_line,
                    &mut footer_line,
                    &mut f32::NEG_INFINITY.clone(),
                );
            } else {
                collect(
                    &cs.shape,
                    &mut shell_rect,
                    &mut header_mesh,
                    &mut header_line,
                    &mut footer_line,
                    &mut max_inner_right,
                );
            }
        }

        let (shell, stroke_w) = shell_rect.expect("shell rect missing");
        let header = header_mesh.expect("header mesh missing");
        let (hl_l, hl_r) = header_line.expect("header hairline missing");
        let (fl_l, fl_r) = footer_line.expect("footer hairline missing");

        let inner_left = shell.left() + stroke_w;
        let inner_right = shell.right() - stroke_w;
        let inner_w = inner_right - inner_left;

        println!(
            "[{name}] shell_inner=({inner_left:.2}..{inner_right:.2}, w={inner_w:.2}) header=({:.2}..{:.2}, w={:.2}) max_inner_right={max_inner_right:.2}",
            header.left(),
            header.right(),
            header.width()
        );

        assert!(
            (inner_w - expected_w).abs() < 0.05,
            "{name}: shell inner width {inner_w:.2} != expected {expected_w:.2}"
        );
        assert!(
            (header.left() - inner_left).abs() < 0.05 && (header.right() - inner_right).abs() < 0.05,
            "{name}: header ({:.2}..{:.2}) != shell inner ({inner_left:.2}..{inner_right:.2})",
            header.left(),
            header.right()
        );
        assert!(
            (hl_l - inner_left).abs() < 0.05 && (hl_r - inner_right).abs() < 0.05,
            "{name}: header line ({hl_l:.2}..{hl_r:.2}) != shell inner ({inner_left:.2}..{inner_right:.2})"
        );
        assert!(
            (fl_l - inner_left).abs() < 0.05 && (fl_r - inner_right).abs() < 0.05,
            "{name}: footer line ({fl_l:.2}..{fl_r:.2}) != shell inner ({inner_left:.2}..{inner_right:.2})"
        );
        assert!(
            max_inner_right <= inner_right + 0.05,
            "{name}: inner widget right {max_inner_right:.2} exceeds shell inner right {inner_right:.2}"
        );
    }

    #[test]
    fn modal_headers_and_shells_align_exactly() {
        assert_modal_alignment("Add default 1260x820", Vec2::new(1260.0, 820.0), true, false, 516.0, |_, _| {});
        assert_modal_alignment("Add compact 860x560", Vec2::new(860.0, 560.0), true, false, 516.0, |_, _| {});
        assert_modal_alignment("Add long text + focused", Vec2::new(1260.0, 820.0), true, false, 516.0, |app, ctx| {
            app.custom_draft.title = "Very Long Touhou Fangame Title With Many Words Beyond Limit".into();
            app.custom_draft.code = "LONG-CODE-999".into();
            app.custom_draft.subtitle = "Action / Danmaku / Metroidvania / Long Subtitle Text".into();
            app.custom_draft.japanese_title = "東方とても長いタイトルテスト文字列".into();
            app.custom_draft.tags = "Fangame, Danmaku, Action, RPG, Soundtrack, Mod".into();
            app.custom_draft.exe_path = r"C:\Games\Touhou\Very\Long\Folder\Path\fangame_launcher.exe".into();
            app.custom_draft.exe_exists = false;
            app.custom_draft.description = "Long description text to test multiline wrapping inside the modal form.".into();
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("add_title_input")));
        });
        assert_modal_alignment("Settings default 1260x820", Vec2::new(1260.0, 820.0), false, true, 504.0, |_, _| {});
        assert_modal_alignment("Settings compact 860x560 + thcrap", Vec2::new(860.0, 560.0), false, true, 504.0, |app, ctx| {
            app.config.thcrap_loader_path = Some(r"C:\Games\thcrap\thcrap_loader.exe".into());
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("settings_thcrap_profile")));
        });
    }
}
