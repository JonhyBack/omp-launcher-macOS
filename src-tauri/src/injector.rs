#[cfg(target_os = "windows")]
use dll_syringe::{process::OwnedProcess, Syringe};
#[cfg(target_os = "windows")]
use log::info;
#[cfg(target_os = "windows")]
use std::path::PathBuf;
#[cfg(target_os = "windows")]
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use crate::{constants::*, errors::*};

#[cfg(not(target_os = "windows"))]
use crate::{constants::*, errors::*};
#[cfg(not(target_os = "windows"))]
use log::info;
#[cfg(not(target_os = "windows"))]
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "windows"))]
use std::process::{Command, Stdio};

#[cfg(not(target_os = "windows"))]
pub fn prepare_client_files(
    game_dir: &Path,
    dll_path: &str,
    omp_file: &str,
    _strict: bool,
) -> Result<()> {
    place_client_file(game_dir, dll_path, SAMP_DLL)?;
    place_client_file(game_dir, omp_file, OMP_CLIENT_DLL)
}

#[cfg(not(target_os = "windows"))]
fn place_client_file(game_dir: &Path, src: &str, dst_name: &str) -> Result<()> {
    if src.is_empty() {
        return Ok(());
    }

    let src_path = Path::new(src);
    if !src_path.is_file() {
        return Err(LauncherError::NotFound(format!(
            "Client DLL source not found: {}",
            src
        )));
    }

    let dst = game_dir.join(dst_name);
    // The "custom" SA-MP version passes the in-folder DLL back as the source.
    // std::fs::copy(x, x) truncates the file to 0 bytes on macOS, which then
    // crashes the game. If src and dst are the same file it is already in
    // place: skip the copy.
    let same_file = match (std::fs::canonicalize(src_path), std::fs::canonicalize(&dst)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same_file {
        info!("[run_samp] already in place, skip self-copy: {}", dst.display());
        return Ok(());
    }

    std::fs::copy(src_path, &dst)
        .map(|_| info!("[run_samp] placed {} -> {}", src, dst.display()))
        .map_err(|e| LauncherError::Process(format!("Failed to place {}: {}", dst.display(), e)))
}

#[cfg(not(target_os = "windows"))]
fn stage_injector(game_dir: &Path) -> Result<PathBuf> {
    const BUNDLED: &[u8] = include_bytes!("../../tools/injector.exe");
    let dest = game_dir.join(OMP_WINE_INJECTOR_EXE);

    std::fs::write(&dest, BUNDLED).map_err(|e| {
        LauncherError::Process(format!("Failed to stage injector.exe: {}", e))
    })?;
    info!("[run_samp] staged injector at {}", dest.display());
    Ok(dest)
}

// Windowed mode (Beta → Windowed mode, on by default): ThirteenAG's
// The Local crowd (omp-crowd.dll): GTA's own pedestrians and traffic back on, as GTA Online
// does it - only where the server allows it (its query rules say "crowd: yes"). Then the DLL
// is placed with omp-crowd.ini and loaded after the clients; the server's relay decides the
// rest. Otherwise the .ini is removed, and without it the DLL does nothing.
const CROWD_DLL: &[u8] = include_bytes!("../../tools/omp-crowd/omp-crowd.dll");
const CROWD_INI: &str = "[world]\r\nenabled=1\r\ndiag=1\r\npeds=1\r\nped_density=0.6\r\nmax_peds=20\r\n";

// Set by the inject command for each launch, from the server's "crowd" rule.
pub static LOCAL_CROWD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Set by the inject command for each launch: Settings -> Beta -> "Keyboard layout fix".
pub static KEYBOARD_FIX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Set by the inject command for each launch: Settings -> Beta -> "Fast audio decoding" (macOS).
pub static FAST_AUDIO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Set by the inject command for each launch: Unix locale for the game process, so Wine picks the
// matching ANSI code page (ru_RU -> CP1251). "" leaves the environment alone. Ignored on Windows.
pub static GAME_LOCALE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
const GAME_LOCALES: &[&str] = &["ru_RU.UTF-8", "pl_PL.UTF-8", "el_GR.UTF-8", "tr_TR.UTF-8", "en_US.UTF-8"];

// Trust boundary: only allowlisted locales reach the game's environment.
fn allowed_game_locale(v: &str) -> &str {
    if v.is_empty() || GAME_LOCALES.contains(&v) {
        v
    } else {
        log::warn!("[run_samp] ignoring unknown game locale '{}'", v);
        ""
    }
}

pub fn set_game_locale(v: Option<&str>) {
    *GAME_LOCALE.lock().unwrap_or_else(|e| e.into_inner()) = allowed_game_locale(v.unwrap_or("")).to_string();
}

#[cfg(test)]
mod game_locale_tests {
    use super::allowed_game_locale;
    #[test]
    fn allowlist() {
        assert_eq!(allowed_game_locale(""), "");
        assert_eq!(allowed_game_locale("ru_RU.UTF-8"), "ru_RU.UTF-8");
        assert_eq!(allowed_game_locale("ru_RU.UTF-8; rm -rf ~"), "");
        assert_eq!(allowed_game_locale("C"), "");
    }
}

fn stage_crowd(game_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let ini = game_dir.join("omp-crowd.ini");
    if !LOCAL_CROWD.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = std::fs::remove_file(&ini);
        return None;
    }
    let dll = game_dir.join("omp-crowd.dll");
    if let Err(e) = std::fs::write(&dll, CROWD_DLL) {
        log::warn!("[run_samp] failed to stage omp-crowd.dll: {}", e);
        return None;
    }
    // The player's own settings stay; a fresh one gets the defaults.
    if !ini.exists() {
        if let Err(e) = std::fs::write(&ini, CROWD_INI) {
            log::warn!("[run_samp] failed to stage omp-crowd.ini: {}", e);
        }
    }
    info!("[run_samp] staged omp-crowd (Local crowd on)");
    Some(dll)
}

// WindowedMode packaged as a plain DLL (github.com/Mac-Andreas/omp-windowedmode).
// GTA SA's true fullscreen does an exclusive D3D mode-set that is unstable under
// CrossOver; the DLL keeps the device windowed, here as a normal bordered
// window. Stages the DLL next to the exe and returns its path.
#[cfg(not(target_os = "windows"))]
fn stage_windowed_mode(game_dir: &Path) -> Option<PathBuf> {
    const DLL: &[u8] = include_bytes!("../../tools/windowedmode/windowedmode.dll");
    const INI: &str = include_str!("../../tools/windowedmode/windowedmode.ini");
    let dll_path = game_dir.join("windowedmode.dll");
    if let Err(e) = std::fs::write(&dll_path, DLL) {
        log::warn!("[run_samp] failed to stage windowedmode.dll: {}", e);
        return None;
    }
    let ini_path = game_dir.join("windowedmode.ini");
    let ini = match std::fs::read_to_string(&ini_path) {
        Ok(existing) => pin_bordered_window(&existing),
        Err(_) => INI.to_string(),
    };
    if let Err(e) = std::fs::write(&ini_path, ini) {
        log::warn!("[run_samp] failed to stage windowedmode.ini: {}", e);
    }
    info!("[run_samp] staged windowed mode at {}", dll_path.display());
    Some(dll_path)
}

// With a Cyrillic input source, winemac's MapVirtualKeyA(VK_TO_CHAR) returns the
// Cyrillic char for A-Z (e.g. U+0426 for 'W') and GTA drops anything above 0xFF,
// so letter keys don't work. omp-keyfix.dll IAT-hooks it; harmless with Latin
// layouts. Opt-in via KEYBOARD_FIX; when off the DLL is removed, since the debug
// vorbis proxy loads it whenever it exists. Returns the staged path.
#[cfg(not(target_os = "windows"))]
const KEYFIX_DLL: &[u8] = include_bytes!("../../tools/omp-keyfix/omp-keyfix.dll");
#[cfg(not(target_os = "windows"))]
fn stage_keyfix(game_dir: &Path) -> Option<PathBuf> {
    let dll_path = game_dir.join("omp-keyfix.dll");
    if !KEYBOARD_FIX.load(std::sync::atomic::Ordering::SeqCst) {
        info!("[run_samp] keyfix disabled, removing {}", dll_path.display());
        if let Err(e) = std::fs::remove_file(&dll_path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("[run_samp] failed to remove omp-keyfix.dll: {}", e);
            }
        }
        return None;
    }
    if let Err(e) = std::fs::write(&dll_path, KEYFIX_DLL) {
        log::warn!("[run_samp] failed to stage omp-keyfix.dll: {}", e);
        return None;
    }
    info!("[run_samp] staged keyfix at {}", dll_path.display());
    Some(dll_path)
}

// GTA SA keeps the video mode it last used in gta_sa.set as an index into the
// current screen's mode list (RenderWare: windowed, then each 32-bit and 16-bit
// mode). Plug in a bigger monitor and the list grows; pick a mode there and the
// index points past the end of the list once you're back on the Mac's screen
// (38 against the MacBook's 37). GTA 1.0 doesn't check it: psSelectDevice reads
// past its own list, RenderWare refuses the mode, rsRWINITIALIZE fails, and the
// game destroys its window and quits a few seconds after starting. In windowed
// mode the window size comes from windowedmode.ini, so the saved mode only
// picks the first device: reset it to 0, GTA's "none chosen", and it falls back
// to 800x600x32, which every screen has. Called before each windowed launch.
#[cfg(not(target_os = "windows"))]
const GTA_SET_VERSION: u32 = 6;
// The version, the controls (4 controller types x 59 actions x 12 bytes), then
// the menu settings up to m_nDisplayVideoMode (gta-reversed, CMenuManager::LoadSettings).
#[cfg(not(target_os = "windows"))]
const GTA_SET_VIDEO_MODE_OFFSET: usize = 4 + 4 * 59 * 12 + 34;

#[cfg(not(target_os = "windows"))]
fn reset_saved_video_mode(game_dir: &Path) {
    let Some(drive_c) = game_dir
        .ancestors()
        .find(|p| p.file_name().map_or(false, |n| n == "drive_c"))
    else {
        return;
    };
    let Ok(users) = std::fs::read_dir(drive_c.join("users")) else { return };
    for user in users.flatten() {
        let set = user.path().join("Documents/GTA San Andreas User Files/gta_sa.set");
        let Ok(mut data) = std::fs::read(&set) else { continue };
        match reset_video_mode_bytes(&mut data) {
            Some(old) => match std::fs::write(&set, &data) {
                Ok(()) => info!("[run_samp] gta_sa.set: saved video mode {} reset to 0 (GTA picks a safe default)", old),
                Err(e) => log::warn!("[run_samp] couldn't rewrite {}: {}", set.display(), e),
            },
            None => {}
        }
    }
}

// Some(old index) if it was changed; None if it was already 0 or this isn't a
// gta_sa.set laid out the way GTA SA 1.0 writes it (then it's left alone).
#[cfg(not(target_os = "windows"))]
fn reset_video_mode_bytes(data: &mut [u8]) -> Option<i32> {
    let off = GTA_SET_VIDEO_MODE_OFFSET;
    if data.len() < off + 4 {
        return None;
    }
    let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    // Version 6, and the controls section starts with action ids 0, 1, 2.
    if word(0) != GTA_SET_VERSION || word(4) != 0 || word(16) != 1 || word(28) != 2 {
        return None;
    }
    let old = word(off) as i32;
    if old == 0 {
        return None;
    }
    data[off..off + 4].copy_from_slice(&0i32.to_le_bytes());
    Some(old)
}

#[cfg(all(test, not(target_os = "windows")))]
mod video_mode_tests {
    use super::{reset_video_mode_bytes, GTA_SET_VIDEO_MODE_OFFSET};
    fn sample(mode: i32) -> Vec<u8> {
        let mut d = vec![0u8; 2900];
        d[0..4].copy_from_slice(&6u32.to_le_bytes());
        for a in 0..59u32 { let at = 4 + a as usize * 12; d[at..at + 4].copy_from_slice(&a.to_le_bytes()); }
        d[GTA_SET_VIDEO_MODE_OFFSET..GTA_SET_VIDEO_MODE_OFFSET + 4].copy_from_slice(&mode.to_le_bytes());
        d
    }
    #[test]
    fn resets_a_mode_from_another_screen() {
        let mut d = sample(38);
        assert_eq!(reset_video_mode_bytes(&mut d), Some(38));
        assert_eq!(&d[GTA_SET_VIDEO_MODE_OFFSET..GTA_SET_VIDEO_MODE_OFFSET + 4], &[0, 0, 0, 0]);
    }
    #[test]
    fn leaves_zero_and_foreign_files_alone() {
        let mut d = sample(0);
        assert_eq!(reset_video_mode_bytes(&mut d), None);
        let mut bad = sample(38);
        bad[0..4].copy_from_slice(&5u32.to_le_bytes());
        assert_eq!(reset_video_mode_bytes(&mut bad), None);
        let mut short = vec![0u8; 100];
        assert_eq!(reset_video_mode_bytes(&mut short), None);
    }
}

// The size, in points (what Wine's desktop is: the bottle isn't in Retina
// mode), that a window must fit to be safe on every connected display: the
// smallest width and height among them. With an external monitor plugged in
// that's usually the Mac's own screen - so a window sized for it survives the
// monitor being unplugged mid-game (macOS moves the window to the remaining
// screen, and a game window larger than the desktop crashes). None if the
// displays can't be read.
#[cfg(target_os = "macos")]
fn main_display_points() -> Option<(i32, i32)> {
    #[repr(C)]
    struct CGPoint { x: f64, y: f64 }
    #[repr(C)]
    struct CGSize { width: f64, height: f64 }
    #[repr(C)]
    struct CGRect { origin: CGPoint, size: CGSize }
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayBounds(display: u32) -> CGRect;
        fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    }
    let mut ids = [0u32; 16];
    let mut count = 0u32;
    let listed = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) } == 0 && count > 0;
    if !listed {
        ids[0] = unsafe { CGMainDisplayID() };
        count = 1;
    }
    let mut fit: Option<(i32, i32)> = None;
    for &id in &ids[..count as usize] {
        let r = unsafe { CGDisplayBounds(id) };
        let _ = (r.origin.x, r.origin.y);
        let (w, h) = (r.size.width as i32, r.size.height as i32);
        if w < 640 || h < 480 { continue; }
        fit = Some(match fit { Some((fw, fh)) => (fw.min(w), fh.min(h)), None => (w, h) });
    }
    fit
}
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn main_display_points() -> Option<(i32, i32)> { None }

// The DLL writes its state (mode, position, size) back to windowedmode.ini on
// exit. Keep that, but pin the bordered window mode (Alt+Enter changes only
// last until the next launch), move a window still at the old 640x480 default
// up to 1280x800 (so the game doesn't render tiny and get upscaled), and fit
// the window to the screen it opens on: a size saved on a bigger external
// monitor doesn't fit the Mac's own screen once the monitor's unplugged, and a
// game window larger than the desktop crashes on start. A position that would
// put it off the screen goes back to centred.
#[cfg(not(target_os = "windows"))]
fn pin_bordered_window(ini: &str) -> String {
    fit_window(ini, main_display_points())
}

#[cfg(not(target_os = "windows"))]
fn fit_window(ini: &str, display: Option<(i32, i32)>) -> String {
    let value = |key: &str| -> Option<i32> {
        ini.lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
            .and_then(|v| v.split(|c: char| c == ';' || c.is_whitespace()).next())
            .and_then(|v| v.parse().ok())
    };
    let (mut w, mut h) = (value("resolutionX").unwrap_or(1280), value("resolutionY").unwrap_or(800));
    if w <= 640 { w = 1280; h = 800; }
    let (mut x, mut y) = (value("positionX").unwrap_or(-1), value("positionY").unwrap_or(-1));
    if let Some((dw, dh)) = display {
        // Room for the borders, the title bar and the menu bar.
        let (max_w, max_h) = (dw - 16, dh - 64);
        if w > max_w || h > max_h {
            let scale = f64::min(max_w as f64 / w as f64, max_h as f64 / h as f64);
            w = ((w as f64 * scale) as i32) & !1;
            h = ((h as f64 * scale) as i32) & !1;
        }
        if x != -1 && (x < 0 || x + w > dw) { x = -1; }
        if y != -1 && (y < 0 || y + h > dh) { y = -1; }
    }
    let keep_comment = |line: &str, new: String| match line.find(';') {
        Some(i) => format!("{}\t{}", new, line[i..].trim_end()),
        None => new,
    };
    ini.lines()
        .map(|line| {
            let key = line.trim().split('=').next().unwrap_or("").trim();
            match key {
                "mode" => "mode=1\t\t\t; 1: window, 2: window borderless, 3: fullscreen".to_string(),
                "resolutionX" => keep_comment(line, format!("resolutionX={}", w)),
                "resolutionY" => keep_comment(line, format!("resolutionY={}", h)),
                "positionX" => keep_comment(line, format!("positionX={}", x)),
                "positionY" => keep_comment(line, format!("positionY={}", y)),
                _ => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

#[cfg(all(test, not(target_os = "windows")))]
mod fit_window_tests {
    use super::fit_window;
    const SAVED: &str = "[window]\r\nmode=2\r\nmaximized=0\r\npositionX=0\t; -1: centered\r\npositionY=24\t; -1: centered\r\nresolutionX=1672\r\nresolutionY=992\r\n";

    #[test]
    fn shrinks_a_window_saved_on_a_bigger_monitor() {
        let out = fit_window(SAVED, Some((1440, 900)));
        let num = |k: &str| -> i32 { out.lines().find_map(|l| l.strip_prefix(k)).unwrap().split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap() };
        let (w, h) = (num("resolutionX="), num("resolutionY="));
        assert!(w <= 1424 && h <= 836 && w > 1300 && h > 780, "{}", out);
        assert!(((w as f64 / h as f64) - 1672.0 / 992.0).abs() < 0.01, "{}", out);
        assert!(out.contains("mode=1"));
        assert!(out.contains("positionX=0\t; -1: centered"));
    }

    #[test]
    fn leaves_a_window_that_fits() {
        let out = fit_window(SAVED, Some((2560, 1440)));
        assert!(out.contains("resolutionX=1672") && out.contains("resolutionY=992"), "{}", out);
        assert!(out.contains("positionY=24"));
    }

    #[test]
    fn recentres_a_window_left_on_another_screen() {
        let ini = SAVED.replace("positionX=0", "positionX=1800");
        let out = fit_window(&ini, Some((1440, 900)));
        assert!(out.contains("positionX=-1"), "{}", out);
    }

    #[test]
    fn bumps_the_old_640_default() {
        let out = fit_window("resolutionX=640\r\nresolutionY=480\r\n", Some((1440, 900)));
        assert!(out.contains("resolutionX=1280") && out.contains("resolutionY=800"), "{}", out);
    }
}

// Debug-mode injection uses a vorbisFile.dll proxy instead of the external
// injector. gta-sa.exe imports vorbisFile.dll, so Wine loads the proxy at
// process start; the proxy then LoadLibrary's samp.dll + omp-client.dll. The
// upshot is that gta-sa.exe is the *direct* child of cxstart, so its stdout /
// stderr (and any Wine unhandled-exception backtrace) stay wired to our log
// for the whole session — the external injector exits right after injecting,
// severing that pipe and hiding every in-game crash.
#[cfg(not(target_os = "windows"))]
const VORBIS_PROXY: &[u8] = include_bytes!("../../tools/samp-loader/vorbisFile.dll");
#[cfg(not(target_os = "windows"))]
const VORBIS_REAL: &str = "vorbisFile.dll";
#[cfg(not(target_os = "windows"))]
const VORBIS_BACKUP: &str = "vorbisFile_o.dll";
// The debug proxy forwards every ov_* to this file: the fast build or a copy of the genuine one.
#[cfg(not(target_os = "windows"))]
const VORBIS_DEC: &str = "vorbisDec.dll";
// Self-contained SSE2 build of vorbisFile.dll (same 34 ov_* exports). The genuine 2003
// DLL decodes ~52x slower under Rosetta, freezing the game while audio streams play.
#[cfg(not(target_os = "windows"))]
const VORBIS_FAST: &[u8] = include_bytes!("../../tools/vorbis-fast/vorbisFile.dll");

// Skip identical bytes (the file may be mapped by a running game), else write a
// sibling .tmp and rename it over `path`, so the target is never half-written.
#[cfg(not(target_os = "windows"))]
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(path).map_or(false, |b| b == bytes) {
        return Ok(());
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

// Replace <game>/vorbisFile.dll with `bytes`, backing up the genuine DLL first.
#[cfg(not(target_os = "windows"))]
fn stage_vorbis(game_dir: &Path, bytes: &[u8], label: &str) -> Result<()> {
    let real = game_dir.join(VORBIS_REAL);
    let backup = game_dir.join(VORBIS_BACKUP);
    // Never replace vorbisFile.dll without a genuine copy to restore later.
    let genuine = |b: Vec<u8>| b != VORBIS_PROXY && b != VORBIS_FAST;
    if !backup.is_file() && !std::fs::read(&real).map_or(false, genuine) {
        return Err(LauncherError::Process(
            "genuine vorbisFile.dll not found; reinstall/verify game files".to_string(),
        ));
    }
    // Back up the genuine DLL exactly once. If the backup already exists the
    // proxy is (or was) installed, so the current vorbisFile.dll may itself be
    // the proxy — never overwrite the genuine backup with it.
    if !backup.exists() {
        std::fs::rename(&real, &backup).map_err(|e| {
            LauncherError::Process(format!("Failed to back up vorbisFile.dll: {}", e))
        })?;
    }
    write_atomic(&real, bytes).map_err(|e| {
        LauncherError::Process(format!("Failed to stage {}: {}", label, e))
    })?;
    info!("[run_samp] staged {}", label);
    Ok(())
}

// Debug mode: the proxy as vorbisFile.dll plus the decoder it forwards to. Without
// vorbisDec.dll the game can't start, so both are launch errors.
#[cfg(not(target_os = "windows"))]
fn stage_vorbis_proxy(game_dir: &Path) -> Result<()> {
    stage_vorbis(game_dir, VORBIS_PROXY, "vorbis proxy (debug injection)")?;
    let dec = game_dir.join(VORBIS_DEC);
    let res = if FAST_AUDIO.load(std::sync::atomic::Ordering::SeqCst) {
        write_atomic(&dec, VORBIS_FAST)
    } else {
        std::fs::read(game_dir.join(VORBIS_BACKUP)).and_then(|b| write_atomic(&dec, &b))
    };
    res.map_err(|e| LauncherError::Process(format!("Failed to stage {}: {}", VORBIS_DEC, e)))?;
    info!("[run_samp] staged {} (fast={})", VORBIS_DEC, FAST_AUDIO.load(std::sync::atomic::Ordering::SeqCst));
    Ok(())
}

// Normal mode: fast decoder as vorbisFile.dll when on, else the genuine one. Best effort:
// a failed fast staging falls back to genuine and the launch continues.
#[cfg(not(target_os = "windows"))]
fn stage_vorbis_normal(game_dir: &Path) {
    let _ = std::fs::remove_file(game_dir.join(VORBIS_DEC));
    if FAST_AUDIO.load(std::sync::atomic::Ordering::SeqCst) {
        match stage_vorbis(game_dir, VORBIS_FAST, "fast vorbisFile.dll") {
            Ok(()) => return,
            Err(e) => log::warn!("[run_samp] {}; using genuine vorbisFile.dll", e),
        }
    }
    restore_vorbis_proxy(game_dir);
}

// Undo stage_vorbis_proxy: put the genuine vorbisFile.dll back. Called on every
// non-debug launch so a left-over proxy can't double-inject alongside the
// external injector (which would crash the game on start).
#[cfg(not(target_os = "windows"))]
pub(crate) fn restore_vorbis_proxy(game_dir: &Path) {
    let real = game_dir.join(VORBIS_REAL);
    let backup = game_dir.join(VORBIS_BACKUP);
    if backup.is_file() {
        // No remove_file first: rename atomically replaces `real` on Unix, so a
        // failed rename leaves the proxy in place instead of no DLL at all.
        match std::fs::rename(&backup, &real) {
            Ok(()) => info!("[run_samp] restored genuine vorbisFile.dll"),
            Err(e) => log::warn!("[run_samp] failed to restore vorbisFile.dll: {}", e),
        }
    }
}

// WINEDEBUG channels for the two debug-log levels (passed to cxstart
// --debugmsg). STANDARD is error class only: it keeps real failures like
// `err:msvcrt:_wassert` (the mmdevapi audio abort) and `err:seh` unhandled
// exceptions while turning off trace/warn/fixme. That matters because the
// open.mp client floods trace:unwind / trace:seh (~350k lines, tens of MB) with
// C++ exceptions during normal play. A genuine unhandled crash still prints its
// module-named backtrace — Wine dumps that unconditionally, regardless of
// WINEDEBUG. DETAILED turns those traces back on plus module/dll/process
// tracking: large files and a slower game, but a full trail of everything.
// The mmdevapi assert(!status) crash is now identified (CoreAudio rejecting the
// negotiated buffer format/period — see the Audio fix below), so STANDARD no
// longer force-traces +mmdevapi,+coreaudio: those flooded logs to >1GB/session.
// DETAILED still enables them for anyone diagnosing a new audio failure.
#[cfg(not(target_os = "windows"))]
const STANDARD_WINE_CHANNELS: &str = "err+all,fixme-all,warn-all,trace-all";
#[cfg(not(target_os = "windows"))]
const DETAILED_WINE_CHANNELS: &str =
    "+seh,+module,+loaddll,+process,+mmdevapi,+coreaudio,err+all,fixme+all";

// Dev override for WINEDEBUG (debug launches only); reaches a cxstart arg, so allowlist the charset.
#[cfg(not(target_os = "windows"))]
fn valid_winedebug(v: &str) -> bool {
    !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || "_+,.-".contains(c))
}

#[cfg(all(test, not(target_os = "windows")))]
mod winedebug_tests {
    use super::valid_winedebug;
    #[test]
    fn charset() {
        assert!(valid_winedebug("+timestamp,+seh,warn+all,trace-dsound"));
        assert!(!valid_winedebug(""));
        assert!(!valid_winedebug("+seh --cx-log /tmp/x"));
        assert!(!valid_winedebug("+seh;rm"));
    }
}

// Create <game>/omp-logs/session_<YYYY-MM-DD_HH-MM-SS>.log, write a header, and
// return its path (the file is closed so cxstart can append wine's stderr to it
// via --cx-log without fighting us for the handle).
#[cfg(not(target_os = "windows"))]
fn start_session_log(game_dir: &Path, header: &[(&str, String)]) -> Option<PathBuf> {
    use std::io::Write;
    let dir = game_dir.join("omp-logs");
    std::fs::create_dir_all(&dir).ok()?;
    let now = chrono::Local::now();
    let path = dir.join(format!("session_{}.log", now.format("%Y-%m-%d_%H-%M-%S")));
    let mut f = std::fs::File::create(&path).ok()?;
    let _ = writeln!(f, "================ open.mp launcher session ================");
    let _ = writeln!(f, "started : {}", now.format("%Y-%m-%d %H:%M:%S%.3f %z"));
    for (k, v) in header {
        let _ = writeln!(f, "{k:<9}: {v}");
    }
    let _ = writeln!(f, "==========================================================");
    let _ = writeln!(f, "Below is the wine process stderr (game + injector + Wine).");
    let _ = writeln!(f, "An unhandled C++ exception prints 'Unhandled exception:");
    let _ = writeln!(f, "0xe06d7363' with a Backtrace naming the faulting module.");
    let _ = writeln!(f, "----------------------------------------------------------\n");
    let _ = f.flush();
    Some(path)
}

// Wait (off-thread) for the launched cxstart/wine process to exit, then append
// the exit status and the tail of the SA-MP chatlog (the in-game "samp debug")
// to the session log. Non-blocking: the launcher process stays alive while the
// user plays, so the thread lives until the game ends.
#[cfg(not(target_os = "windows"))]
fn finalize_session_log(mut child: std::process::Child, log_path: PathBuf) {
    use std::io::Write;
    std::thread::spawn(move || {
        let status = child.wait();
        let exit_code = status
            .as_ref()
            .ok()
            .and_then(|s| s.code())
            .map(|c| c.to_string())
            .unwrap_or_else(|| "?".into());
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&log_path) {
            let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
            let _ = writeln!(f, "\n----------------------------------------------------------");
            let _ = writeln!(f, "[{ts}] game process exited (code {exit_code}): {status:?}");
            if exit_code == "3" {
                let _ = writeln!(f, "  note: exit code 3 = CRT abort() — an unhandled C++");
                let _ = writeln!(f, "  exception / terminate(). Look above for 'Unhandled");
                let _ = writeln!(f, "  exception: 0xe06d7363' and its Backtrace.");
            }
            if let Some(home) = dirs_next::home_dir() {
                let chat = home.join("Documents/GTA San Andreas User Files/SAMP/chatlog.txt");
                if let Ok(contents) = std::fs::read_to_string(&chat) {
                    let lines: Vec<&str> = contents.lines().collect();
                    let tail = &lines[lines.len().saturating_sub(40)..];
                    let _ = writeln!(f, "----- SA-MP chatlog (last {} lines) -----", tail.len());
                    for l in tail {
                        let _ = writeln!(f, "{l}");
                    }
                }
            }
            let _ = writeln!(f, "================ session end ================");
            let _ = f.flush();
        }
    });
}

// One launch at a time, and a Cancel that sticks. A launch spends ~20 s in
// setup (registry fixes through wine) before the game starts, and the frontend
// can ask for another in that window - a retry, or Cancel then Play again.
// Two games in one bottle collide: the second finds GTA's "already running"
// event and quits, or crashes (0x746929, IsAlreadyRunning) if the first has no
// window yet. So launches queue behind LAUNCH_LOCK, Cancel bumps LAUNCH_GEN,
// and right before the game starts a launch checks it's still wanted and
// clears any game that came up in the meantime.
#[cfg(not(target_os = "windows"))]
static LAUNCH_LOCK: once_cell::sync::Lazy<tokio::sync::Mutex<()>> =
    once_cell::sync::Lazy::new(|| tokio::sync::Mutex::new(()));
#[cfg(not(target_os = "windows"))]
static LAUNCH_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The launch overlay's Cancel: any launch still in setup stops before it
/// starts the game.
#[cfg(not(target_os = "windows"))]
pub fn cancel_launches() {
    LAUNCH_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}
#[cfg(target_os = "windows")]
pub fn cancel_launches() {}

#[cfg(not(target_os = "windows"))]
fn launch_still_wanted(gen: u64) -> Result<()> {
    if LAUNCH_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
        info!("[run_samp] cancelled before the game started");
        return Err(LauncherError::Process("Launch cancelled".to_string()));
    }
    let killed = crate::helpers::kill_game_processes();
    if killed > 0 {
        info!("[run_samp] killed {} game process(es) that started during setup", killed);
        std::thread::sleep(std::time::Duration::from_millis(1200));
    }
    Ok(())
}

// Read back what run_samp wrote to the bottle (one `reg query` per key) and the
// keyfix DLL, and log whether each setting took effect. Never fails the launch.
#[cfg(not(target_os = "windows"))]
fn verify_launch_setup(
    cxstart: &Path,
    bottle: &str,
    expect: &[(String, String, Option<String>)],
    game_dir: &Path,
    debug: bool,
) {
    let (mut ok, mut bad) = (0, 0);
    let mut keys: Vec<&str> = expect.iter().map(|e| e.0.as_str()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let out = Command::new(cxstart)
            .arg("--bottle")
            .arg(bottle)
            .args(["reg", "query", key])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        // A missing key means every value under it is absent, so a failed query
        // still checks the expectations, against an empty value set.
        let values = match out {
            Ok(o) if o.status.success() => parse_reg_query(&String::from_utf8_lossy(&o.stdout)),
            Ok(o) => {
                log::warn!("[verify] query failed {}: {}", key, o.status);
                Vec::new()
            }
            Err(e) => {
                log::warn!("[verify] query failed {}: {}", key, e);
                Vec::new()
            }
        };
        for (_, name, want) in expect.iter().filter(|e| e.0 == key) {
            let got = values
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str());
            if reg_value_matches(want.as_deref(), got) {
                ok += 1;
                match want {
                    Some(v) => info!("[verify] ok {}\\{}={}", key, name, v),
                    None => info!("[verify] ok {}\\{} absent", key, name),
                }
            } else {
                bad += 1;
                log::warn!(
                    "[verify] MISMATCH {}\\{} expected={} got={}",
                    key,
                    name,
                    want.as_deref().unwrap_or("<absent>"),
                    got.unwrap_or("<absent>")
                );
            }
        }
    }
    info!("[verify] registry: {} ok, {} mismatched", ok, bad);

    let dll = game_dir.join("omp-keyfix.dll");
    match (KEYBOARD_FIX.load(std::sync::atomic::Ordering::SeqCst), std::fs::read(&dll)) {
        (true, Ok(b)) if b == KEYFIX_DLL => info!("[verify] ok {} matches embedded", dll.display()),
        (true, Ok(_)) => log::warn!("[verify] MISMATCH {} expected=embedded got=different bytes", dll.display()),
        (true, Err(e)) => log::warn!("[verify] MISMATCH {} expected=embedded got={}", dll.display(), e),
        (false, Err(_)) if !dll.exists() => info!("[verify] ok {} absent", dll.display()),
        (false, _) => log::warn!("[verify] MISMATCH {} expected=absent got=present", dll.display()),
    }

    let fast = FAST_AUDIO.load(std::sync::atomic::Ordering::SeqCst);
    let vorbis = game_dir.join(VORBIS_REAL);
    let got = std::fs::read(&vorbis);
    let (good, want) = match &got {
        Ok(b) if debug => (b == VORBIS_PROXY, "proxy"),
        Ok(b) if fast => (b == VORBIS_FAST, "fast"),
        Ok(b) => (b != VORBIS_FAST && b != VORBIS_PROXY, "genuine"),
        Err(_) => (false, if debug { "proxy" } else if fast { "fast" } else { "genuine" }),
    };
    if good {
        info!("[verify] ok {} {}", vorbis.display(), want);
    } else {
        log::warn!("[verify] MISMATCH {} expected={} got={}", vorbis.display(), want,
            got.as_ref().map(|_| "different bytes".to_string()).unwrap_or_else(|e| e.to_string()));
    }
    if debug {
        let dec = game_dir.join(VORBIS_DEC);
        let want = if fast { VORBIS_FAST.to_vec() } else { std::fs::read(game_dir.join(VORBIS_BACKUP)).unwrap_or_default() };
        let label = if fast { "fast" } else { "genuine" };
        match std::fs::read(&dec) {
            Ok(b) if !want.is_empty() && b == want => info!("[verify] ok {} {}", dec.display(), label),
            Ok(_) => log::warn!("[verify] MISMATCH {} expected={} got=different bytes", dec.display(), label),
            Err(e) => log::warn!("[verify] MISMATCH {} expected={} got={}", dec.display(), label, e),
        }
    }
}

// `reg query` lines look like `    Name    REG_SZ    Value` (4-space separated);
// returns (name, value) pairs, skipping the key header and blank lines.
#[cfg(not(target_os = "windows"))]
fn parse_reg_query(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|l| {
            let mut f = l.trim_end_matches('\r').strip_prefix("    ")?.splitn(3, "    ");
            let (name, ty, val) = (f.next()?, f.next()?, f.next().unwrap_or(""));
            ty.starts_with("REG_").then(|| (name.to_string(), val.to_string()))
        })
        .collect()
}

// Wine prints dwords as 0x…; numbers compare numerically, anything else as text.
#[cfg(not(target_os = "windows"))]
fn reg_value_matches(want: Option<&str>, got: Option<&str>) -> bool {
    let num = |s: &str| match s.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse::<u32>().ok(),
    };
    match (want, got) {
        (None, None) => true,
        (Some(w), Some(g)) => w == g || matches!((num(w), num(g)), (Some(a), Some(b)) if a == b),
        _ => false,
    }
}

#[cfg(all(test, not(target_os = "windows")))]
mod reg_query_tests {
    use super::*;

    #[test]
    fn parses_sz_and_dword() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Wine\\Direct3D\r\n    OffscreenRenderingMode    REG_SZ    backbuffer\r\n    MaxVersionGL    REG_DWORD    0x30002\r\n\r\n";
        let v = parse_reg_query(out);
        assert_eq!(v, vec![
            ("OffscreenRenderingMode".to_string(), "backbuffer".to_string()),
            ("MaxVersionGL".to_string(), "0x30002".to_string()),
        ]);
        assert!(reg_value_matches(Some("0x00030002"), Some(&v[1].1)));
        assert!(reg_value_matches(Some("0"), Some("0x0")));
        assert!(!reg_value_matches(Some("2"), Some("0x1")));
        assert!(reg_value_matches(None, None));
        assert!(!reg_value_matches(None, Some("x")));
    }
}

#[cfg(not(target_os = "windows"))]
pub async fn run_samp(
    name: &str,
    ip: &str,
    port: i32,
    executable_dir: &str,
    dll_path: &str,
    omp_file: &str,
    password: &str,
    custom_game_exe: &str,
    debug: bool,
    detailed: bool,
    audio_fix: bool,
    render_fix: bool,
    text_fix: bool,
    windowed_mode: bool,
) -> Result<()> {
    let _one_launch = LAUNCH_LOCK.lock().await;
    let launch_gen = LAUNCH_GEN.load(std::sync::atomic::Ordering::SeqCst);
    let game_dir = PathBuf::from(executable_dir);
    let locale = GAME_LOCALE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let locale_env: Vec<(&str, String)> = if locale.is_empty() {
        Vec::new()
    } else {
        info!("[run_samp] game locale LC_ALL/LANG={}", locale);
        vec![("LC_ALL", locale.clone()), ("LANG", locale)]
    };
    let winedebug_override = match std::env::var("OMP_WINEDEBUG") {
        Ok(v) if debug && valid_winedebug(&v) => {
            info!("[run_samp] WINEDEBUG override from OMP_WINEDEBUG: {}", v);
            Some(v)
        }
        Ok(v) if debug && !v.is_empty() => {
            log::warn!("[run_samp] ignoring OMP_WINEDEBUG with invalid characters: {:?}", v);
            None
        }
        _ => None,
    };
    let wine_channels = winedebug_override.as_deref().unwrap_or(if detailed {
        DETAILED_WINE_CHANNELS
    } else {
        STANDARD_WINE_CHANNELS
    });
    if !game_dir.is_dir() {
        return Err(LauncherError::NotFound(format!(
            "GTA SA directory not found: {}",
            executable_dir
        )));
    }

    // Only one game at a time: kill any running/zombie GTA SA first. A
    // crashed instance left behind also makes the next connection crash on
    // the loading screen and can hold the DLLs we are about to replace.
    let killed = crate::helpers::kill_game_processes();
    if killed > 0 {
        info!("[run_samp] killed {} stale game process(es)", killed);
        // Give the OS a moment to reap them and release file locks.
        std::thread::sleep(std::time::Duration::from_millis(1200));
    }

    let names: Vec<&str> = if !custom_game_exe.is_empty() {
        vec![custom_game_exe]
    } else {
        GTA_SA_EXECUTABLES.to_vec()
    };
    let exe_name = match names.iter().find(|n| game_dir.join(n).is_file()) {
        Some(n) => n.to_string(),
        None => {
            return Err(LauncherError::NotFound(format!(
                "Game executable not found in {} (tried {})",
                game_dir.display(),
                names.join(", ")
            )))
        }
    };
    let exe_path = game_dir.join(&exe_name);

    // Place the chosen client DLLs next to the exe so the injector can find
    // them by their canonical Windows paths inside the bottle.
    place_client_file(&game_dir, dll_path, SAMP_DLL)?;
    place_client_file(&game_dir, omp_file, OMP_CLIENT_DLL)?;

    let prefix = {
        let mut cur = game_dir.as_path();
        let mut found: Option<PathBuf> = None;
        while let Some(parent) = cur.parent() {
            if parent.join("drive_c").is_dir() {
                found = Some(parent.to_path_buf());
                break;
            }
            cur = parent;
        }
        found
    };

    // SA-MP / open.mp connect arguments (used for the direct-exe fallback).
    let mut game_args: Vec<String> = vec![
        "-c".into(),
        "-n".into(),
        name.to_string(),
        "-h".into(),
        ip.to_string(),
        "-p".into(),
        port.to_string(),
    ];
    if !password.is_empty() {
        game_args.push("-z".into());
        game_args.push(password.to_string());
    }

    let cx = crossover_dir();
    let cxstart_path = cx.join("bin/cxstart");
    let cxstart = cxstart_path.as_path();
    let wine_bin = [cx.join("bin/wine"), cx.join("CrossOver-Hosted Application/wine")]
        .into_iter()
        .find(|p| p.is_file());

    let pfx = prefix.ok_or_else(|| {
        LauncherError::NotFound(
            "Could not locate the Wine bottle (no drive_c ancestor)".to_string(),
        )
    })?;
    let bottle = pfx
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    // Debug mode (Settings → Danger Zone): inject via the vorbisFile.dll proxy
    // (so the game is cxstart's direct child and keeps its stderr) and capture
    // a verbose per-session log. Off: restore the genuine vorbisFile.dll so a
    // left-over proxy can't double-inject with the external injector.
    if debug {
        stage_vorbis_proxy(&game_dir)?;
        // The proxy loads windowedmode.dll first (when it's been placed: Beta -> Windowed
        // mode) and omp-crowd.dll after the clients. Without the windowed DLL here, GTA
        // came up full screen at its fallback mode (the saved one is reset for windowed).
        if windowed_mode {
            let _ = stage_windowed_mode(&game_dir);
        } else {
            let _ = std::fs::remove_file(game_dir.join("windowedmode.dll"));
        }
        // The proxy loads omp-keyfix.dll (if present) right after windowedmode.dll.
        let _ = stage_keyfix(&game_dir);
        let _ = stage_crowd(&game_dir);
    } else {
        stage_vorbis_normal(&game_dir);
    }

    // Map a unix path inside the bottle to its Windows path: everything
    // under <prefix>/drive_c maps to C:\ .
    let to_win_path = |p: &Path| -> Option<String> {
        let rel = p.strip_prefix(pfx.join("drive_c")).ok()?;
        let mut s = String::from("C:\\");
        s.push_str(&rel.to_string_lossy().replace('/', "\\"));
        Some(s)
    };

    if !cxstart.is_file() {
        // No CrossOver: best-effort direct exe launch via bundled wine.
        let wine = wine_bin.ok_or_else(|| {
            LauncherError::NotFound(
                "CrossOver not found in /Applications or ~/Applications. Install \
                 CrossOver to run the game on macOS."
                    .to_string(),
            )
        })?;
        if debug {
            stage_vorbis_proxy(&game_dir)?;
            let header = vec![
                ("mode".into(), "wine fallback (no CrossOver) + vorbis-proxy".to_string()),
                ("level".into(), if detailed { "detailed" } else { "standard" }.to_string()),
                ("WINEDEBUG".into(), wine_channels.to_string()),
                ("wine".into(), wine.display().to_string()),
                ("prefix".into(), pfx.display().to_string()),
                ("exe".into(), exe_path.display().to_string()),
                ("args".into(), game_args.join(" ")),
            ];
            let log_path = start_session_log(&game_dir, &header);
            // Running wine directly: its stderr is ours, so redirect it to the
            // session log file (no cxstart --cx-log here).
            let log_file = log_path.as_ref().and_then(|p| {
                std::fs::OpenOptions::new().append(true).open(p).ok()
            });
            let mut cmd = Command::new(wine);
            cmd.env("WINEPREFIX", &pfx)
                .env("WINEDEBUG", wine_channels)
                .envs(locale_env.clone())
                .arg(&exe_path)
                .args(&game_args)
                .current_dir(&game_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(log_file.map(Stdio::from).unwrap_or_else(Stdio::null));
            info!("[run_samp] wine fallback exe='{}' debug=on", exe_path.display());
            let child = cmd
                .spawn()
                .map_err(|e| LauncherError::Process(format!("Failed to launch via Wine: {}", e)))?;
            if let Some(p) = log_path {
                finalize_session_log(child, p);
            }
            return Ok(());
        }
        info!("[run_samp] wine fallback exe='{}' debug=off", exe_path.display());
        return Command::new(wine)
            .env("WINEPREFIX", &pfx)
            .envs(locale_env.clone())
            .arg(&exe_path)
            .args(&game_args)
            .current_dir(&game_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| LauncherError::Process(format!("Failed to launch via Wine: {}", e)));
    }

    // --- CrossOver path ---------------------------------------------------

    // Write the SA-MP client registry key so the game knows the exe path and
    // the player name — SA-MP reads HKCU\Software\SAMP on startup.
    // Every write/delete also records what verify_launch_setup expects to read back.
    let expect: std::cell::RefCell<Vec<(String, String, Option<String>)>> = Default::default();
    let reg = |key: &str, val: &str, data: &str| {
        expect.borrow_mut().push((key.into(), val.into(), Some(data.into())));
        let _ = Command::new(cxstart)
            .arg("--bottle")
            .arg(&bottle)
            .args(["reg", "add", key, "/v", val, "/t", "REG_SZ", "/d", data, "/f"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        info!("[run_samp] reg add {}\\{} = {}", key, val, data);
    };
    let reg_dword = |key: &str, val: &str, data: &str| {
        expect.borrow_mut().push((key.into(), val.into(), Some(data.into())));
        let _ = Command::new(cxstart)
            .arg("--bottle")
            .arg(&bottle)
            .args(["reg", "add", key, "/v", val, "/t", "REG_DWORD", "/d", data, "/f"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        info!("[run_samp] reg add (dword) {}\\{} = {}", key, val, data);
    };
    let reg_del = |key: &str, val: &str| {
        expect.borrow_mut().push((key.into(), val.into(), None));
        let _ = Command::new(cxstart)
            .arg("--bottle")
            .arg(&bottle)
            .args(["reg", "delete", key, "/v", val, "/f"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        info!("[run_samp] reg delete {}\\{}", key, val);
    };
    if let Some(exe_win) = to_win_path(&exe_path) {
        reg("HKCU\\Software\\SAMP", "gta_sa_exe", &exe_win);
    }
    reg("HKCU\\Software\\SAMP", "PlayerName", name);

    // Audio fix (Advanced → Audio fix, on by default). GTA SA aborts the whole
    // process (exit 3) when Wine's mmdevapi hits assert(!status) negotiating an
    // audio format CoreAudio rejects — a frequent, intermittent crash on macOS.
    // Pinning DirectSound to a fixed 48kHz/16-bit format (which every built-in
    // Mac output supports) keeps the game off that failing path. We no longer
    // force HardwareAcceleration=Emulation: it denies GTA's LOCHARDWARE|CTRL3D
    // buffer, pushing it onto a software stream path whose refills block the
    // main thread (~15 fps stutter). It is actively deleted because older
    // launches left it in the bottle. Audio must be a real driver regardless:
    // with it empty the game refuses to start ("cannot find Audio card
    // installed"). When the user reverts the fix we delete the DirectSound
    // values so Wine negotiates the format itself (the crashy default).
    reg("HKCU\\Software\\Wine\\Drivers", "Audio", "coreaudio");
    if audio_fix {
        reg_del("HKCU\\Software\\Wine\\DirectSound", "HardwareAcceleration");
        reg("HKCU\\Software\\Wine\\DirectSound", "DefaultSampleRate", "48000");
        reg("HKCU\\Software\\Wine\\DirectSound", "DefaultBitsPerSample", "16");
    } else {
        reg_del("HKCU\\Software\\Wine\\DirectSound", "HardwareAcceleration");
        reg_del("HKCU\\Software\\Wine\\DirectSound", "DefaultSampleRate");
        reg_del("HKCU\\Software\\Wine\\DirectSound", "DefaultBitsPerSample");
    }

    // Render fix (Beta → Render fix). GTA SA is a Direct3D8 game; under Wine its
    // D3D8 calls go through wined3d's GL backend. The recurring texture crash —
    // an access violation deep in wined3d (0x7Bxxxxxx) while the game locks a
    // surface into mapped/write-combined GPU memory (a 0xBCF4xxxx pointer in the
    // EAX/EDX of the dump) — happens on the FBO offscreen-rendering path. Two
    // wined3d registry knobs steer it off that path:
    //   OffscreenRenderingMode=backbuffer — render to the backbuffer instead of
    //     FBO-backed textures, the codepath that faults on the lock.
    //   csmt=0 — disable the command-stream multithreading that races the lock
    //     under heavy texture churn (the open.mp client streams many textures).
    // We also pin MaxVersionGL so the backend doesn't pick a core-profile path
    // GTA's fixed-function D3D8 emulation mishandles. Turning the fix off deletes
    // these so wined3d returns to its (crashy on this hardware) defaults.
    if render_fix {
        reg("HKCU\\Software\\Wine\\Direct3D", "OffscreenRenderingMode", "backbuffer");
        reg_dword("HKCU\\Software\\Wine\\Direct3D", "csmt", "0");
        reg_dword("HKCU\\Software\\Wine\\Direct3D", "MaxVersionGL", "0x00030002");
    } else {
        reg_del("HKCU\\Software\\Wine\\Direct3D", "OffscreenRenderingMode");
        reg_del("HKCU\\Software\\Wine\\Direct3D", "csmt");
        reg_del("HKCU\\Software\\Wine\\Direct3D", "MaxVersionGL");
    }

    // Text fix (Beta → Text fix). SA-MP draws chat, dialogs and textdraws with
    // ID3DXFont from d3dx9_25.dll (D3DXCreateFont, small bold Arial), which
    // rasterises glyphs through GDI with the system font smoothing. The bottle
    // defaults to plain grayscale smoothing (FontSmoothingType=1), and Arial's
    // GASP table turns grayscale off at these small sizes, so the text comes
    // out aliased: hard pixel edges inside SA-MP's black outline. Windows
    // defaults to ClearType, which ignores GASP — set the same in the bottle
    // (type 2, gamma 1400, RGB). The game exe is also pinned to Wine's builtin
    // d3dx9_25 (AppDefaults, not bottle-wide): Microsoft's native DLL, which the
    // bottle otherwise loads from system32, draws a stray column of the
    // neighbouring cached glyph next to some letters under Wine ("R|egister",
    // "Mac|Andreas"), while the builtin one renders the same text cleanly.
    // Turning the fix off restores the bottle's grayscale defaults.
    let desktop = "HKCU\\Control Panel\\Desktop";
    let d3dx_overrides = format!(
        "HKCU\\Software\\Wine\\AppDefaults\\{}\\DllOverrides",
        exe_name
    );
    reg(desktop, "FontSmoothing", "2");
    if text_fix {
        reg_dword(desktop, "FontSmoothingType", "2");
        reg_dword(desktop, "FontSmoothingGamma", "0x578");
        reg_dword(desktop, "FontSmoothingOrientation", "1");
        reg(&d3dx_overrides, "d3dx9_25", "builtin");
    } else {
        reg_dword(desktop, "FontSmoothingType", "1");
        reg_dword(desktop, "FontSmoothingGamma", "0");
        reg_del(&d3dx_overrides, "d3dx9_25");
    }

    let exe_win = to_win_path(&exe_path).ok_or_else(|| {
        LauncherError::NotFound("game exe is outside the bottle drive_c".to_string())
    })?;

    // A video mode saved on a monitor that's gone stops GTA on start (see
    // reset_saved_video_mode). Both launch paths, while windowed mode is on.
    if windowed_mode {
        reset_saved_video_mode(&game_dir);
    }

    // --- Debug: launch the game directly; the vorbis proxy injects samp.dll +
    // omp-client.dll. cxstart's --cx-log redirects the wine process stderr (the
    // game + Wine, incl. unhandled-exception backtraces) to the session log —
    // piping cxstart's own stdio does NOT capture a GUI app's output. ---
    if debug {
        let header = vec![
            ("mode".into(), "cxstart --cx-log + vorbis-proxy injection".to_string()),
            ("level".into(), if detailed { "detailed" } else { "standard" }.to_string()),
            ("WINEDEBUG".into(), wine_channels.to_string()),
            ("bottle".into(), bottle.clone()),
            ("exe".into(), exe_win.clone()),
            ("args".into(), game_args.join(" ")),
            ("samp".into(), to_win_path(&game_dir.join(SAMP_DLL)).unwrap_or_default()),
            ("omp".into(), if omp_file.is_empty() {
                "<disabled>".into()
            } else {
                to_win_path(&game_dir.join(OMP_CLIENT_DLL)).unwrap_or_default()
            }),
            ("game_dir".into(), game_dir.display().to_string()),
        ];
        verify_launch_setup(cxstart, &bottle, &expect.borrow(), &game_dir, true);
        launch_still_wanted(launch_gen)?;
        let log_path = start_session_log(&game_dir, &header);

        let mut cmd = Command::new(cxstart);
        cmd.envs(locale_env.clone()).arg("--bottle").arg(&bottle);
        if let Some(ref p) = log_path {
            cmd.arg("--cx-log").arg(p).arg("--debugmsg").arg(wine_channels);
            info!("[run_samp] session log -> {}", p.display());
        }
        cmd.arg(&exe_win)
            .args(&game_args)
            .current_dir(&game_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        info!("[run_samp] cxstart bottle='{}' exe='{}' debug=on (vorbis-proxy)", bottle, exe_win);

        let child = cmd
            .spawn()
            .map_err(|e| LauncherError::Process(format!("Failed to launch game: {}", e)))?;
        if let Some(p) = log_path {
            finalize_session_log(child, p);
        }
        return Ok(());
    }

    // --- Normal: external injector spawns the game and injects the DLLs. ---
    let injector_unix = stage_injector(&game_dir)?;
    let injector_win = to_win_path(&injector_unix).ok_or_else(|| {
        LauncherError::NotFound("injector.exe is outside the bottle drive_c".to_string())
    })?;

    // Build the game args string as a single quoted argument for injector.exe
    // --spawn (it passes it verbatim to CreateProcess).
    let args_str = game_args.join(" ");

    let samp_win = to_win_path(&game_dir.join(SAMP_DLL)).ok_or_else(|| {
        LauncherError::NotFound("samp.dll is outside the bottle drive_c".to_string())
    })?;
    let mut dll_args: Vec<String> = vec!["--".into()];
    // Windowed mode goes first so its hooks are in place before the client
    // DLLs run and before the game creates its D3D device.
    if windowed_mode {
        let windowed_win = stage_windowed_mode(&game_dir)
            .and_then(|p| to_win_path(&p))
            .ok_or_else(|| {
                LauncherError::Process("Failed to stage windowedmode.dll".to_string())
            })?;
        dll_args.push(windowed_win);
    }
    // Keyfix next; optional, so a staging failure doesn't abort the launch.
    if let Some(keyfix_win) = stage_keyfix(&game_dir).and_then(|p| to_win_path(&p)) {
        dll_args.push(keyfix_win);
    }
    dll_args.push(samp_win);
    if !omp_file.is_empty() {
        if let Some(omp_win) = to_win_path(&game_dir.join(OMP_CLIENT_DLL)) {
            dll_args.push(omp_win);
        }
    }
    // Last: the Local crowd, when it's switched on.
    if let Some(crowd_win) = stage_crowd(&game_dir).and_then(|p| to_win_path(&p)) {
        dll_args.push(crowd_win);
    }

    verify_launch_setup(cxstart, &bottle, &expect.borrow(), &game_dir, false);
    launch_still_wanted(launch_gen)?;
    let mut cmd = Command::new(cxstart);
    cmd.envs(locale_env)
        .arg("--bottle")
        .arg(&bottle)
        .arg(&injector_win)
        .args(["--spawn", &exe_win, &args_str])
        .args(&dll_args)
        .current_dir(&game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    info!(
        "[run_samp] cxstart bottle='{}' injector='{}' exe='{}' debug=off",
        bottle, injector_win, exe_win
    );

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| LauncherError::Process(format!("Failed to launch injector through Wine: {}", e)))
}

#[cfg(target_os = "windows")]
pub async fn run_samp(
    name: &str,
    ip: &str,
    port: i32,
    executable_dir: &str,
    dll_path: &str,
    omp_file: &str,
    password: &str,
    custom_game_exe: &str,
    _debug: bool,
    _detailed: bool,
    _audio_fix: bool,
    _render_fix: bool,
    _text_fix: bool,
    _windowed_mode: bool,
) -> Result<()> {
    // Prepare the command to spawn the executable
    let target_game_exe = if custom_game_exe.len() > 0 {
        custom_game_exe.to_string()
    } else {
        GTA_SA_EXECUTABLE.to_string()
    };

    let exe_path = PathBuf::from(executable_dir).join(&target_game_exe);

    let exe_path = exe_path.canonicalize().map_err(|e| {
        LauncherError::Process(format!("Invalid executable path {:?}: {}", exe_path, e))
    })?;

    let mut cmd = Command::new(&exe_path);

    let mut ready_for_exec = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .current_dir(executable_dir)
        .arg("-c")
        .arg("-n")
        .arg(name)
        .arg("-h")
        .arg(ip)
        .arg("-p")
        .arg(format!("{}", port));

    if !password.is_empty() {
        ready_for_exec = ready_for_exec.arg("-z").arg(password);
    }

    let process = ready_for_exec.current_dir(executable_dir).spawn();

    match process {
        Ok(p) => {
            inject_dll(p.id(), dll_path, 0, false)?;
            info!("[run_samp] omp_file.is_empty(): {}", omp_file.is_empty());
            if !omp_file.is_empty() {
                inject_dll(p.id(), omp_file, 0, false)?;
            }
            // The Local crowd, when it's switched on (a failure doesn't stop the game).
            if let Some(crowd) = stage_crowd(std::path::Path::new(executable_dir)) {
                if let Some(crowd) = crowd.to_str() {
                    if let Err(e) = inject_dll(p.id(), crowd, 0, false) {
                        info!("[run_samp] omp-crowd.dll not injected: {:?}", e);
                    }
                }
            }
            Ok(())
        }
        Err(e) => {
            info!("[injector.rs] Process creation failed: {}", e);

            match e.raw_os_error() {
                Some(ERROR_ELEVATION_REQUIRED) => Err(LauncherError::AccessDenied(
                    "Unable to open game process".to_string(),
                )),
                Some(ERROR_ACCESS_DENIED) => Err(LauncherError::AccessDenied(
                    "Unable to open game process".to_string(),
                )),
                _ => Err(LauncherError::Process(format!(
                    "Failed to spawn process: {}",
                    e
                ))),
            }
        }
    }
}

/// Polls at INJECTION_RETRY_DELAY_MS, so ~30 s for the game to load vorbisFile.dll.
#[cfg(target_os = "windows")]
const VORBIS_WAIT_MAX_TRIES: u32 = 60;

#[cfg(target_os = "windows")]
pub fn inject_dll(child: u32, dll_path: &str, times: u32, waiting_for_vorbis: bool) -> Result<()> {
    use winapi::{
        shared::minwindef::{FALSE, HMODULE},
        um::{
            handleapi::CloseHandle,
            processthreadsapi::OpenProcess,
            psapi::{EnumProcessModulesEx, GetModuleFileNameExA},
            winnt::PROCESS_ALL_ACCESS,
        },
    };

    match OwnedProcess::from_pid(child) {
        Ok(p) => {
            if waiting_for_vorbis {
                let mut tries = 0;
                loop {
                    // SAFETY: plain Win32 calls on the child's pid; the handle is null-checked and closed before leaving the block.
                    let found_vorbis = unsafe {
                        let handle = OpenProcess(PROCESS_ALL_ACCESS, FALSE, child);
                        if handle.is_null() {
                            return Err(LauncherError::Injection(
                                "Game exited before vorbisFile.dll loaded".to_string(),
                            ));
                        }
                        let mut module_handles: [HMODULE; PROCESS_MODULE_BUFFER_SIZE] =
                            [0 as *mut _; PROCESS_MODULE_BUFFER_SIZE];
                        let mut found = 0;

                        EnumProcessModulesEx(
                            handle,
                            module_handles.as_mut_ptr(),
                            std::mem::size_of_val(&module_handles) as _,
                            &mut found,
                            0x03,
                        );

                        let mut bytes = [0i8; PROCESS_MODULE_BUFFER_SIZE];
                        // `found` is in bytes and may exceed the buffer when there are more modules.
                        let count = (found as usize / std::mem::size_of::<HMODULE>())
                            .min(module_handles.len());

                        let mut found_vorbis = false;
                        for module in &module_handles[..count] {
                            if GetModuleFileNameExA(
                                handle,
                                *module,
                                bytes.as_mut_ptr(),
                                PROCESS_MODULE_BUFFER_SIZE as u32,
                            ) != 0
                            {
                                let string = std::ffi::CStr::from_ptr(bytes.as_ptr());
                                if string.to_string_lossy().contains("vorbis") {
                                    found_vorbis = true;
                                    break;
                                }
                            }
                        }
                        CloseHandle(handle);
                        found_vorbis
                    };

                    if found_vorbis {
                        break;
                    }
                    tries += 1;
                    if tries >= VORBIS_WAIT_MAX_TRIES {
                        return Err(LauncherError::Injection(
                            "Game exited or vorbisFile.dll never loaded".to_string(),
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(INJECTION_RETRY_DELAY_MS));
                }
            }

            // create a new syringe for the target process
            let syringe = Syringe::for_process(p);

            // inject the payload into the target process
            match syringe.inject(dll_path) {
                Ok(_) => Ok(()),
                Err(e) => {
                    let delay = std::time::Duration::from_millis(INJECTION_RETRY_DELAY_MS);
                    std::thread::sleep(delay);

                    if times >= INJECTION_MAX_RETRIES {
                        info!(
                            "[injector.rs] DLL {} injection failed after {} attempts: {}",
                            dll_path, INJECTION_MAX_RETRIES, e
                        );

                        if !waiting_for_vorbis {
                            return inject_dll(child, dll_path, 0, true);
                        }
                        return Err(LauncherError::Injection(format!(
                            "DLL injection failed: {}",
                            e
                        )));
                    }

                    inject_dll(child, dll_path, times + 1, waiting_for_vorbis)
                }
            }
        }
        Err(e) => {
            info!("[injector.rs] Failed to access process: {}", e);

            match e.raw_os_error() {
                Some(ERROR_ELEVATION_REQUIRED) => Err(LauncherError::AccessDenied(
                    "Unable to open game process".to_string(),
                )),
                Some(ERROR_ACCESS_DENIED) => Err(LauncherError::AccessDenied(
                    "Unable to open game process".to_string(),
                )),
                _ => Err(LauncherError::Process(format!(
                    "Failed to access process: {}",
                    e
                ))),
            }
        }
    }
}
