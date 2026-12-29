# Yuyuko Launcher

A standalone Windows desktop Touhou Project game launcher written in Rust, themed after **Yuyuko Saigyouji** with a soft light-blue and sakura-pink palette, drifting cherry blossom petals, and fluttering ghost butterflies.

## Features
- **Custom Frameless Title Bar**
  - Integrated light-blue & sakura-pink Yuyuko title bar with drag support, double-click maximize/restore, edge/corner resize handles, and custom minimize/maximize/close buttons
- **Yuyuko Light Blue & Pink Theme**
  - **Hakugyokurou (Day)** default light-blue & sakura-pink frosted-glass interface
  - **Saigyou Twilight** alternate dusk mode (moonlit blue-violet with luminous pink blossoms)
  - Animated background sakura petals & ethereal butterflies (toggleable in Settings)
  - Windows font fallback for crisp Japanese titles (`東方妖々夢`, etc.)
- **Built-in Touhou Catalog (TH06 – TH20 + Spin-offs & Fighters)**
  - Pre-populated titles, Japanese names, release years, descriptions, and executable hints
  - Add custom fangames, mods, or shortcuts anytime
- **Auto-Scan Folder**
  - Pick your Touhou directory and automatically link matching executables (`th07.exe`, `custom.exe`, `vpatch.exe`, etc.)
- **Launcher Utilities**
  - Launches games with the proper working directory
  - One-click `custom.exe` configuration launcher when detected
  - Optional `vpatch.exe` preference toggle per game
  - Optional **thcrap** (`thcrap_loader.exe`) patcher integration with configurable profile (`en.js`, etc.)
  - Open game folder in Explorer
  - Automatic session **playtime**, **launch count**, and **last played** tracking
  - Favorites, search, filtering, sorting, Grid/List view toggle, and personal notes

## Configuration Location
Library data and settings are saved to:
```
%APPDATA%\YuyukoTouhouLauncher\library.json
```

## Building from Source
With Rust MSVC and Visual Studio Build Tools (C++ workload) installed:
```powershell
cargo build --release
```
The compiled executable is placed at:
```
target\release\yuyuko_touhou_launcher.exe
```
