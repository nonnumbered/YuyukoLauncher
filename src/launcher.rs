use crate::model::GameEntry;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Instant;

pub struct RunningProcess {
    pub game_id: String,
    pub game_title: String,
    pub child: Child,
    pub started_at: Instant,
}

pub enum LaunchMode {
    Game,
    CustomConfig,
    Thcrap,
}

pub fn launch_entry(
    entry: &GameEntry,
    mode: LaunchMode,
    thcrap_loader: Option<&str>,
    thcrap_config: &str,
) -> Result<Option<RunningProcess>, String> {
    match mode {
        LaunchMode::Game => {
            if entry.use_thcrap {
                if let Some(loader) = thcrap_loader.filter(|s| !s.trim().is_empty()) {
                    return launch_thcrap(entry, loader, thcrap_config);
                }
            }

            if entry.use_vpatch {
                if let Some(vpatch) = entry.effective_vpatch_exe() {
                    let cwd = vpatch
                        .parent()
                        .map(PathBuf::from)
                        .or_else(|| entry.game_dir());
                    let mut cmd = Command::new(&vpatch);
                    if let Some(dir) = cwd {
                        cmd.current_dir(dir);
                    }
                    let child = cmd
                        .spawn()
                        .map_err(|e| format!("Could not launch vpatch.exe: {e}"))?;
                    return Ok(Some(RunningProcess {
                        game_id: entry.id.clone(),
                        game_title: entry.title.clone(),
                        child,
                        started_at: Instant::now(),
                    }));
                }
            }

            let exe_str = entry
                .exe_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "No executable path configured for this game yet.".to_string())?;
            let exe = PathBuf::from(exe_str);
            if !exe.is_file() {
                return Err(format!("Executable not found:\n{}", exe.display()));
            }

            let mut cmd = Command::new(&exe);
            if let Some(dir) = exe.parent() {
                cmd.current_dir(dir);
            }
            for arg in split_args(&entry.launch_args) {
                cmd.arg(arg);
            }

            let child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))?;

            Ok(Some(RunningProcess {
                game_id: entry.id.clone(),
                game_title: entry.title.clone(),
                child,
                started_at: Instant::now(),
            }))
        }
        LaunchMode::CustomConfig => {
            let custom = entry
                .effective_custom_exe()
                .ok_or_else(|| "custom.exe was not found in this game's folder.".to_string())?;
            let mut cmd = Command::new(&custom);
            if let Some(dir) = custom.parent() {
                cmd.current_dir(dir);
            }
            cmd.spawn()
                .map_err(|e| format!("Failed to launch custom.exe: {e}"))?;
            Ok(None)
        }
        LaunchMode::Thcrap => {
            let loader = thcrap_loader
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Configure thcrap_loader.exe in Settings first.".to_string())?;
            launch_thcrap(entry, loader, thcrap_config)
        }
    }
}

fn launch_thcrap(
    entry: &GameEntry,
    loader_str: &str,
    thcrap_config: &str,
) -> Result<Option<RunningProcess>, String> {
    let loader = PathBuf::from(loader_str);
    if !loader.is_file() {
        return Err(format!("thcrap loader not found:\n{}", loader.display()));
    }
    let cfg = if thcrap_config.trim().is_empty() {
        "en.js"
    } else {
        thcrap_config.trim()
    };
    let game_id = if entry.thcrap_game_id.trim().is_empty() {
        entry.id.as_str()
    } else {
        entry.thcrap_game_id.trim()
    };

    let mut cmd = Command::new(&loader);
    if let Some(dir) = loader.parent() {
        cmd.current_dir(dir);
    }
    cmd.arg(cfg).arg(game_id);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch via thcrap: {e}"))?;

    Ok(Some(RunningProcess {
        game_id: entry.id.clone(),
        game_title: entry.title.clone(),
        child,
        started_at: Instant::now(),
    }))
}

pub fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
        Ok(())
    }
}

pub fn scan_directory_for_games(root: &Path, games: &mut [GameEntry]) -> ScanSummary {
    let mut files = Vec::new();
    collect_executables(root, 0, 5, &mut files);

    let mut matched = 0usize;
    let mut updated = 0usize;

    for game in games.iter_mut() {
        if game.is_custom {
            continue;
        }
        let mut found: Option<PathBuf> = None;

        for hint in &game.exe_hints {
            let hint_lower = hint.to_lowercase();
            if let Some(path) = files.iter().find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_lowercase() == hint_lower)
            }) {
                found = Some(path.clone());
                break;
            }
        }

        // Secondary fallback: match folder name containing exact code (e.g. "TH07") + non-custom exe
        if found.is_none() {
            let code_lower = game.code.to_lowercase().replace('.', "");
            if let Some(path) = files.iter().find(|p| {
                let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                    return false;
                };
                let fl = fname.to_lowercase();
                if fl == "custom.exe"
                    || fl == "vpatch.exe"
                    || fl.contains("unins")
                    || fl.contains("setup")
                    || fl.contains("config")
                    || fl.contains("update")
                {
                    return false;
                }
                let stem = fl.trim_end_matches(".exe");
                stem == code_lower || stem == format!("{code_lower}e")
            }) {
                found = Some(path.clone());
            }
        }

        if let Some(path) = found {
            let path_str = path.to_string_lossy().to_string();
            let already_same = game.exe_path.as_deref() == Some(path_str.as_str());
            if !already_same {
                let was_empty = !game.is_configured();
                game.exe_path = Some(path_str);
                if let Some(dir) = path.parent() {
                    let custom = dir.join("custom.exe");
                    if custom.is_file() {
                        game.custom_exe_path = Some(custom.to_string_lossy().to_string());
                    }
                    let vpatch = dir.join("vpatch.exe");
                    if vpatch.is_file() {
                        game.vpatch_path = Some(vpatch.to_string_lossy().to_string());
                    }
                }
                if was_empty {
                    matched += 1;
                } else {
                    updated += 1;
                }
            }
        }
    }

    ScanSummary {
        exes_scanned: files.len(),
        newly_linked: matched,
        updated,
    }
}

pub struct ScanSummary {
    pub exes_scanned: usize,
    pub newly_linked: usize,
    pub updated: usize,
}

fn collect_executables(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_executables(&path, depth + 1, max_depth, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            out.push(path);
        }
    }
}

fn split_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}
