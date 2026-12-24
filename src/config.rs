//! Configuration, bindings, and `WheelFFB.ini` persistence.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CameraFollowMode {
    Off = 0,
    Chase = 1,
    DriftApex = 2,
    FirstPerson = 3,
}

impl CameraFollowMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off (Game)",
            Self::Chase => "Chase Follow",
            Self::DriftApex => "Drift + Apex",
            Self::FirstPerson => "First Person",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "game" => Self::Off,
            "2" | "drift" | "apex" | "drift+apex" | "driftapex" => Self::DriftApex,
            "3" | "fp" | "first" | "firstperson" | "first person" => Self::FirstPerson,
            _ => Self::Chase,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransmissionMode {
    Automatic = 0,
    Sequential = 1,
    HShifter = 2,
}

impl TransmissionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Sequential => "Sequential",
            Self::HShifter => "H-Shifter",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "sequential" | "seq" | "1" => Self::Sequential,
            "hshifter" | "h-shifter" | "h" | "2" => Self::HShifter,
            _ => Self::Automatic,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AxisId {
    X = 0,
    Y = 1,
    Z = 2,
    Rx = 3,
    Ry = 4,
    Rz = 5,
    Slider0 = 6,
    Slider1 = 7,
}

impl AxisId {
    pub fn name(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::Rx => "Rx",
            Self::Ry => "Ry",
            Self::Rz => "Rz",
            Self::Slider0 => "Slider0",
            Self::Slider1 => "Slider1",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "x" => Self::X,
            "y" => Self::Y,
            "z" => Self::Z,
            "rx" => Self::Rx,
            "ry" => Self::Ry,
            "rz" => Self::Rz,
            "slider0" => Self::Slider0,
            "slider1" => Self::Slider1,
            _ => return None,
        })
    }

    pub const ALL: [Self; 8] = [
        Self::X,
        Self::Y,
        Self::Z,
        Self::Rx,
        Self::Ry,
        Self::Rz,
        Self::Slider0,
        Self::Slider1,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AxisBind {
    pub dev: usize,
    pub axis: AxisId,
    pub invert: bool,
}

impl AxisBind {
    pub fn fmt_ini(self) -> String {
        format!("{}:{}:{}", self.dev, self.axis.name(), if self.invert { 1 } else { 0 })
    }

    pub fn parse_ini(s: &str) -> Option<Self> {
        let mut parts = s.trim().split(':');
        let dev = parts.next()?.parse::<usize>().ok()?;
        let axis = AxisId::from_str(parts.next()?)?;
        let invert = parts.next().is_some_and(|v| v == "1" || v == "true");
        Some(Self { dev, axis, invert })
    }

    pub fn label(self) -> String {
        format!("Dev{} {} {}", self.dev, self.axis.name(), if self.invert { "(Inv)" } else { "" })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ButtonBind {
    pub dev: usize,
    pub btn: usize,
}

impl ButtonBind {
    pub fn fmt_ini(self) -> String {
        format!("{}:{}", self.dev, self.btn)
    }

    pub fn parse_ini(s: &str) -> Option<Self> {
        let (d, b) = s.trim().split_once(':')?;
        Some(Self {
            dev: d.parse::<usize>().ok()?,
            btn: b.parse::<usize>().ok()?,
        })
    }

    pub fn label(self) -> String {
        format!("Dev{} Btn {}", self.dev, self.btn + 1)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VehCamPreset {
    pub fov: f32,
    pub seat_y: f32,
    pub seat_z: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct VehDrivePreset {
    pub transmission: TransmissionMode,
    pub drift_mode: u8,
    pub auto_blip: bool,
    pub lock_angle: f32,
    pub launch_rpm: f32,
}

#[derive(Clone)]
pub struct Config {
    pub enabled: bool,
    pub hw_angle: f32,
    pub lock_angle: f32,
    pub anti_deadzone: f32,
    pub min_force: f32,
    pub ffb_gain: f32,
    pub sat_gain: f32,
    pub road_gain: f32,
    pub vibe_gain: f32,
    pub damper: f32,
    pub ffb_invert: bool,
    pub ffb_soft_clip: bool,
    pub ffb_safety: bool,
    pub ffb_smoothing: f32,
    pub simhub_enabled: bool,
    pub simhub_port: u16,
    pub manual_ignition_only: bool,
    pub keep_engine_on_exit: bool,
    pub direct_steer: bool,
    pub auto_lock: bool,
    pub mass_weight: bool,
    pub auto_class_ffb: bool,
    pub hill_hold: bool,
    pub engine_brake: f32,
    pub auto_ffb: bool,
    pub pedal_deadzone: f32,
    pub clutch_bite: f32,
    pub drift_mode: u8,
    pub drift_assist: f32,
    pub pop_bang: bool,
    pub shift_beep: bool,
    pub sfx_enabled: bool,
    pub sfx_volume: f32,
    pub auto_reverse_cam: bool,
    pub tc_level: u8,
    pub abs_enabled: bool,
    pub handbrake_curve: f32,
    pub hud_scale: f32,
    pub hud_custom_x: i32,
    pub hud_custom_y: i32,
    pub hud_stats: bool,
    pub best_drift_score: u32,
    pub best_0_100: f32,
    pub best_qmile_s: f32,
    pub best_qmile_trap: f32,
    pub odometer_km: f32,
    pub best_zone_s: f32,
    pub best_zone_drift: u32,
    pub launch_rpm: f32,
    pub auto_blip: bool,
    pub ign_cut_shift: bool,
    pub rack_weight: f32,
    pub dry_steer_scrub: bool,
    pub speed_limiter_kmh: f32,
    pub transmission: TransmissionMode,
    pub realistic_clutch: bool,
    pub clutch_realism: f32,
    pub pedals_as_keys: bool,
    pub cam_mode: CameraFollowMode,
    pub cam_follow: f32,
    pub cam_apex: f32,
    pub fp_seat_y: f32,
    pub fp_seat_z: f32,
    pub fp_fov_boost: f32,
    pub fp_fov_match_vodka: bool,
    pub fp_car_fov: f32,
    pub hud_enabled: bool,
    pub hud_mph: bool,
    pub hud_telemetry: bool,
    pub hud_tach: bool,
    pub hud_steer_bar: bool,
    pub hud_shift_strip: bool,
    pub hud_pedals: bool,
    pub hud_tires: bool,
    pub hud_g_meter: bool,
    pub hud_ffb_graph: bool,
    pub hud_perf: bool,
    pub hud_theme: u8,
    pub hud_pos: u8,
    pub hud_alpha: f32,
    pub shift_pulse: bool,
    pub freewheel: bool,
    pub cabin_wheel_anim: bool,
    pub csv_log: bool,
    pub language: i32,
    pub log: bool,
    // Axis bindings (None = auto-detect)
    pub bind_steer: Option<AxisBind>,
    pub bind_gas: Option<AxisBind>,
    pub bind_brake: Option<AxisBind>,
    pub bind_clutch: Option<AxisBind>,
    // Button bindings
    pub bind_shift_up: Option<ButtonBind>,
    pub bind_shift_down: Option<ButtonBind>,
    pub bind_handbrake: Option<ButtonBind>,
    pub bind_handbrake_axis: Option<AxisBind>,
    pub bind_clutch_btn: Option<ButtonBind>,
    pub bind_starter: Option<ButtonBind>,
    pub bind_horn: Option<ButtonBind>,
    pub bind_lights: Option<ButtonBind>,
    pub bind_cruise: Option<ButtonBind>,
    pub bind_center_view: Option<ButtonBind>,
    pub bind_signal_left: Option<ButtonBind>,
    pub bind_signal_right: Option<ButtonBind>,
    pub bind_hazards: Option<ButtonBind>,
    pub bind_cruise_up: Option<ButtonBind>,
    pub bind_cruise_down: Option<ButtonBind>,
    pub bind_line_lock: Option<ButtonBind>,
    pub bind_flash_lights: Option<ButtonBind>,
    pub bind_look_left: Option<ButtonBind>,
    pub bind_look_right: Option<ButtonBind>,
    pub bind_look_back: Option<ButtonBind>,
    pub bind_zone_a: Option<ButtonBind>,
    pub bind_zone_b: Option<ButtonBind>,
    pub bind_auto_reverse: Option<ButtonBind>,
    pub calib_gas: Option<(i32, i32, f32)>,
    pub calib_brake: Option<(i32, i32, f32)>,
    pub calib_clutch: Option<(i32, i32, f32)>,
    pub calib_handbrake: Option<(i32, i32, f32)>,
    // H-shifter gears 1..=6 and reverse (index 0 = R, 1..=6 = 1st..6th)
    pub bind_gears: [Option<ButtonBind>; 7],
    pub veh_cams: BTreeMap<u64, VehCamPreset>,
    pub veh_ffb: BTreeMap<u64, f32>,
    pub veh_drive: BTreeMap<u64, VehDrivePreset>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            hw_angle: 900.0,
            lock_angle: 900.0,
            anti_deadzone: 0.15,
            min_force: 0.06,
            ffb_gain: 1.0,
            sat_gain: 1.0,
            road_gain: 0.0,
            vibe_gain: 0.0,
            damper: 0.25,
            ffb_invert: false,
            ffb_soft_clip: true,
            ffb_safety: true,
            ffb_smoothing: 0.55,
            simhub_enabled: false,
            simhub_port: 9999,
            manual_ignition_only: false,
            keep_engine_on_exit: false,
            direct_steer: true,
            auto_lock: true,
            mass_weight: true,
            auto_class_ffb: true,
            hill_hold: true,
            engine_brake: 0.35,
            auto_ffb: false,
            pedal_deadzone: 0.03,
            clutch_bite: 0.78,
            drift_mode: 0,
            drift_assist: 0.0,
            pop_bang: true,
            shift_beep: false,
            sfx_enabled: true,
            sfx_volume: 0.70,
            auto_reverse_cam: true,
            tc_level: 0,
            abs_enabled: true,
            handbrake_curve: 1.20,
            hud_scale: 1.0,
            hud_custom_x: -1,
            hud_custom_y: -1,
            hud_stats: true,
            best_drift_score: 0,
            best_0_100: 0.0,
            best_qmile_s: 0.0,
            best_qmile_trap: 0.0,
            odometer_km: 0.0,
            best_zone_s: 0.0,
            best_zone_drift: 0,
            launch_rpm: 0.0,
            auto_blip: false,
            ign_cut_shift: true,
            rack_weight: 1.0,
            dry_steer_scrub: true,
            speed_limiter_kmh: 0.0,
            transmission: TransmissionMode::Automatic,
            realistic_clutch: true,
            clutch_realism: 0.70,
            pedals_as_keys: false,
            cam_mode: CameraFollowMode::Chase,
            cam_follow: 1.0,
            cam_apex: 22.0,
            fp_seat_y: 0.0,
            fp_seat_z: 0.0,
            fp_fov_boost: 0.15,
            fp_fov_match_vodka: true,
            fp_car_fov: 0.0,
            hud_enabled: true,
            hud_mph: false,
            hud_telemetry: true,
            hud_tach: true,
            hud_steer_bar: true,
            hud_shift_strip: true,
            hud_pedals: true,
            hud_tires: true,
            hud_g_meter: true,
            hud_ffb_graph: true,
            hud_perf: true,
            hud_theme: 0,
            hud_pos: 0,
            hud_alpha: 0.93,
            shift_pulse: true,
            freewheel: true,
            cabin_wheel_anim: true,
            csv_log: false,
            language: 0,
            log: false,
            bind_steer: None,
            bind_gas: None,
            bind_brake: None,
            bind_clutch: None,
            bind_shift_up: None,
            bind_shift_down: None,
            bind_handbrake: None,
            bind_handbrake_axis: None,
            bind_clutch_btn: None,
            bind_starter: None,
            bind_horn: None,
            bind_lights: None,
            bind_cruise: None,
            bind_center_view: None,
            bind_signal_left: None,
            bind_signal_right: None,
            bind_hazards: None,
            bind_cruise_up: None,
            bind_cruise_down: None,
            bind_line_lock: None,
            bind_flash_lights: None,
            bind_look_left: None,
            bind_look_right: None,
            bind_look_back: None,
            bind_zone_a: None,
            bind_zone_b: None,
            bind_auto_reverse: None,
            calib_gas: None,
            calib_brake: None,
            calib_clutch: None,
            calib_handbrake: None,
            bind_gears: [None; 7],
            veh_cams: BTreeMap::new(),
            veh_ffb: BTreeMap::new(),
            veh_drive: BTreeMap::new(),
        }
    }
}

pub static INI_DIR: OnceLock<PathBuf> = OnceLock::new();
pub static LIVE_CONFIG: Mutex<Option<Arc<Config>>> = Mutex::new(None);
static SAVE_DIRTY: AtomicBool = AtomicBool::new(false);
static LAST_SAVE_REQ: Mutex<Option<Instant>> = Mutex::new(None);

pub fn get_config() -> Arc<Config> {
    if let Ok(mut g) = LIVE_CONFIG.lock() {
        return g.get_or_insert_with(|| Arc::new(Config::default())).clone();
    }
    Arc::new(Config::default())
}

pub fn update_config(f: impl FnOnce(&mut Config)) {
    if let Ok(mut g) = LIVE_CONFIG.lock() {
        let arc = g.get_or_insert_with(|| Arc::new(Config::default()));
        f(Arc::make_mut(arc));
    }
}

/// Marks config dirty for background disk flush (avoids synchronous disk I/O in 250 Hz FFB/driving loop).
pub fn request_save() {
    SAVE_DIRTY.store(true, Relaxed);
    if let Ok(mut t) = LAST_SAVE_REQ.lock() {
        *t = Some(Instant::now());
    }
}

/// Flushes dirty config to `WheelFFB.ini` once changes settle for 400 ms (or immediately if `force` is true).
pub fn flush_pending_save(force: bool) {
    if !SAVE_DIRTY.load(Relaxed) {
        return;
    }
    if !force {
        let ready = LAST_SAVE_REQ
            .lock()
            .ok()
            .is_some_and(|g| g.is_none_or(|t| t.elapsed() >= Duration::from_millis(400)));
        if !ready {
            return;
        }
    }
    if SAVE_DIRTY.swap(false, Relaxed) {
        save_config(&get_config());
    }
}

pub const FP_FOV_MIN_DEG: f32 = 60.0;
pub const FP_FOV_MAX_DEG: f32 = 125.0;
/// GTA VI's native 54 deg vertical First-Person FOV expressed as horizontal 16:9 degrees (~84.3 deg).
pub const DEFAULT_RUNNER_FP_FOV_DEG: f32 = 84.0;

static RUNNER_FOV_DEG_BITS: AtomicU32 = AtomicU32::new(0x42a8_0000); // 84.0f32
static RUNNER_FOV_IS_CUSTOM: AtomicBool = AtomicBool::new(false);
static RUNNER_INI_CACHE: Mutex<Option<(PathBuf, Option<SystemTime>, Instant)>> = Mutex::new(None);

/// Returns `(vodka_fov_deg, is_explicitly_set_in_vodka)`.
pub fn runner_fp_fov() -> (f32, bool) {
    let deg = f32::from_bits(RUNNER_FOV_DEG_BITS.load(Relaxed));
    let clean = if deg.is_finite() && (FP_FOV_MIN_DEG..=FP_FOV_MAX_DEG).contains(&deg) {
        deg
    } else {
        DEFAULT_RUNNER_FP_FOV_DEG
    };
    (clean, RUNNER_FOV_IS_CUSTOM.load(Relaxed))
}

/// Baseline First-Person FOV (in 16:9 horizontal degrees) for cars without a saved per-car override.
pub fn default_car_fp_fov_deg(cfg: &Config) -> f32 {
    let (runner_deg, _) = runner_fp_fov();
    if cfg.fp_fov_match_vodka || cfg.fp_car_fov < FP_FOV_MIN_DEG {
        runner_deg
    } else {
        cfg.fp_car_fov.round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG)
    }
}

fn parse_runner_fov_from_text(text: &str) -> Option<(f32, bool)> {
    let mut saw_picture_or_key = false;
    let mut result = (DEFAULT_RUNNER_FP_FOV_DEG, false);
    for raw in text.lines() {
        let line = raw.split([';', '#']).next().unwrap_or("").trim();
        if line.eq_ignore_ascii_case("[picture]") {
            saw_picture_or_key = true;
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case("first_person_fov") {
            saw_picture_or_key = true;
            let val = v.trim();
            if val.eq_ignore_ascii_case("default") || val.is_empty() {
                result = (DEFAULT_RUNNER_FP_FOV_DEG, false);
            } else if let Ok(deg) = val.parse::<f32>()
                && deg.is_finite()
                && (55.0..=135.0).contains(&deg)
            {
                result = (deg.round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG), true);
            }
        }
    }
    saw_picture_or_key.then_some(result)
}

static CUSTOM_RUNNER_INI: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn runner_settings_path() -> Option<PathBuf> {
    RUNNER_INI_CACHE
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|(p, _, _)| p.clone()))
        .filter(|p| !p.as_os_str().is_empty())
}

fn push_ancestors(start: &Path, roots: &mut Vec<PathBuf>) {
    let mut cur = Some(start);
    while let Some(p) = cur {
        if p.parent().is_none() {
            break; // skip bare drive root like `G:\`
        }
        if !roots.iter().any(|r| r == p) {
            roots.push(p.to_path_buf());
        }
        cur = p.parent();
    }
}

fn push_data_dir_candidates(data_dir: &Path, out: &mut Vec<PathBuf>) {
    out.push(data_dir.join("settings.ini"));
    if let Ok(entries) = std::fs::read_dir(data_dir) {
        for e in entries.flatten().take(32) {
            let p = e.path();
            if p.is_dir() {
                // Covers title-hash folders like `...\Vodka\data\7952987A\settings.ini`
                out.push(p.join("settings.ini"));
            }
        }
    }
}

fn push_settings_candidates_under(root: &Path, out: &mut Vec<PathBuf>) {
    out.push(root.join("settings.ini"));
    for sub in ["profile", "saves", "larp", "vodka", "Vodka", "Larp"] {
        let s = root.join(sub);
        out.push(s.join("settings.ini"));
        push_data_dir_candidates(&s.join("data"), out);
    }
    push_data_dir_candidates(&root.join("data"), out);

    if let Ok(entries) = std::fs::read_dir(root) {
        for e in entries.flatten().take(32) {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if matches!(name.as_str(), "target" | ".git" | "src" | "crates" | "node_modules") {
                continue;
            }
            out.push(p.join("settings.ini"));
            push_data_dir_candidates(&p.join("data"), out);
        }
    }
}

fn discover_runner_settings_ini() -> Option<(PathBuf, Option<SystemTime>, (f32, bool))> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut roots: Vec<PathBuf> = Vec::new();

    if let Ok(g) = CUSTOM_RUNNER_INI.lock()
        && let Some(ref custom) = *g
    {
        if custom.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
            candidates.push(custom.clone());
        } else {
            candidates.push(custom.join("settings.ini"));
            push_data_dir_candidates(custom, &mut candidates);
        }
    }

    for (k, val) in std::env::vars() {
        let ku = k.to_ascii_uppercase();
        if ku.starts_with("LARP_") || ku.starts_with("VODKA_") {
            let p = PathBuf::from(val.trim().trim_matches('"'));
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
                candidates.push(p);
            } else if p.exists() {
                let dir = if p.is_file() { p.parent().unwrap_or(&p) } else { p.as_path() };
                push_data_dir_candidates(dir, &mut candidates);
                push_ancestors(dir, &mut roots);
            }
        }
    }

    // Check paths passed on vodka.exe's command line (game dir, data dir, --settings, etc.).
    for arg in std::env::args_os().skip(1) {
        let s = arg.to_string_lossy();
        let cleaned = s.trim().trim_matches('"');
        let path_part = cleaned.split_once('=').map_or(cleaned, |(_, rhs)| rhs.trim_matches('"'));
        let p = PathBuf::from(path_part);
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) && p.is_file() {
            candidates.push(p);
        } else if p.exists() {
            let dir = if p.is_file() { p.parent().unwrap_or(&p) } else { p.as_path() };
            push_data_dir_candidates(dir, &mut candidates);
            push_ancestors(dir, &mut roots);
        }
    }

    if let Some(ini_dir) = INI_DIR.get() {
        push_ancestors(ini_dir.as_path(), &mut roots);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(p) = exe.parent()
    {
        push_ancestors(p, &mut roots);
    }
    if let Ok(cwd) = std::env::current_dir() {
        push_ancestors(&cwd, &mut roots);
    }
    for env_dir in ["LOCALAPPDATA", "APPDATA"] {
        if let Ok(base) = std::env::var(env_dir) {
            let b = PathBuf::from(base);
            if let Ok(entries) = std::fs::read_dir(&b) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                    if (name.contains("vodka") || name.contains("larp")) && e.path().is_dir() {
                        roots.push(e.path());
                    }
                }
            }
        }
    }

    for r in &roots {
        push_settings_candidates_under(r, &mut candidates);
    }

    let mut best: Option<(PathBuf, Option<SystemTime>, (f32, bool))> = None;
    for path in candidates {
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !meta.is_file() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Some(parsed) = parse_runner_fov_from_text(&text) else { continue };
        let mtime = meta.modified().ok();
        let is_newer = match (&best, mtime) {
            (None, _) => true,
            (Some((_, None, _)), Some(_)) => true,
            (Some((_, Some(prev_t), _)), Some(cur_t)) => cur_t > *prev_t,
            _ => false,
        };
        if is_newer {
            best = Some((path, mtime, parsed));
        }
    }
    best
}

/// Refreshes VODKA's `first_person_fov` from env / `settings.ini`.
/// Returns `Some((deg, is_custom, source_path))` whenever the detected value changes.
pub fn refresh_runner_fp_fov() -> Option<(f32, bool, PathBuf)> {
    let apply = |deg: f32, is_custom: bool, src: PathBuf| -> Option<(f32, bool, PathBuf)> {
        let prev_deg = f32::from_bits(RUNNER_FOV_DEG_BITS.swap(deg.to_bits(), Relaxed));
        let prev_cust = RUNNER_FOV_IS_CUSTOM.swap(is_custom, Relaxed);
        if (prev_deg - deg).abs() > 0.05 || prev_cust != is_custom {
            Some((deg, is_custom, src))
        } else {
            None
        }
    };

    if let Ok(env_v) = std::env::var("LARP_FIRST_PERSON_FOV") {
        let s = env_v.trim();
        if s.eq_ignore_ascii_case("default") {
            return apply(DEFAULT_RUNNER_FP_FOV_DEG, false, PathBuf::from("env:LARP_FIRST_PERSON_FOV"));
        } else if let Ok(deg) = s.parse::<f32>()
            && deg.is_finite()
            && (55.0..=135.0).contains(&deg)
        {
            return apply(
                deg.round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG),
                true,
                PathBuf::from("env:LARP_FIRST_PERSON_FOV"),
            );
        }
    }

    let mut guard = RUNNER_INI_CACHE.lock().ok()?;
    if let Some((ref path, ref mut last_mtime, ref mut last_scan)) = *guard {
        if let Ok(meta) = std::fs::metadata(path) {
            let cur_mtime = meta.modified().ok();
            if cur_mtime != *last_mtime {
                *last_mtime = cur_mtime;
                *last_scan = Instant::now();
                if let Ok(text) = std::fs::read_to_string(path)
                    && let Some((deg, cust)) = parse_runner_fov_from_text(&text)
                {
                    return apply(deg, cust, path.clone());
                }
            }
            return None;
        }
        if last_scan.elapsed() < Duration::from_secs(10) {
            return None;
        }
    }

    if let Some((path, mtime, (deg, cust))) = discover_runner_settings_ini() {
        *guard = Some((path.clone(), mtime, Instant::now()));
        return apply(deg, cust, path);
    } else {
        *guard = Some((PathBuf::new(), None, Instant::now()));
    }
    None
}

fn normalize_loaded_veh_fov(raw_fov: f32, runner_deg: f32) -> f32 {
    if !raw_fov.is_finite() || raw_fov <= 0.05 || (raw_fov - 1.0).abs() < 0.005 {
        0.0
    } else if raw_fov <= 3.0 {
        let mult = raw_fov.clamp(0.60, 1.60);
        let half_tan = (runner_deg.to_radians() * 0.5).tan() * mult;
        (2.0 * half_tan.atan()).to_degrees().round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG)
    } else {
        raw_fov.round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG)
    }
}

pub fn get_veh_cam(model: u64) -> VehCamPreset {
    let cfg = get_config();
    if model != 0 {
        if let Some(&p) = cfg.veh_cams.get(&model) {
            return p;
        }
    }
    VehCamPreset {
        fov: 0.0,
        seat_y: cfg.fp_seat_y,
        seat_z: cfg.fp_seat_z,
    }
}

pub fn set_veh_cam(model: u64, preset: VehCamPreset) {
    if model == 0 {
        return;
    }
    let clean_fov = if !preset.fov.is_finite() || preset.fov < FP_FOV_MIN_DEG * 0.5 {
        0.0
    } else {
        preset.fov.round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG)
    };
    let clamped = VehCamPreset {
        fov: clean_fov,
        seat_y: preset.seat_y.clamp(-0.20, 0.20),
        seat_z: preset.seat_z.clamp(-0.15, 0.15),
    };
    update_config(|cfg| {
        let is_default = clamped.fov == 0.0
            && (clamped.seat_y - cfg.fp_seat_y).abs() < 0.005
            && (clamped.seat_z - cfg.fp_seat_z).abs() < 0.005;
        if is_default {
            cfg.veh_cams.remove(&model);
        } else {
            cfg.veh_cams.insert(model, clamped);
        }
    });
    request_save();
}

pub fn load_from_dir(dir: PathBuf) -> Config {
    let _ = INI_DIR.set(dir.clone());
    let _ = refresh_runner_fp_fov();
    let (runner_deg, _) = runner_fp_fov();
    let ini_path = dir.join("WheelFFB.ini");
    let mut cfg = Config::default();

    if let Ok(text) = std::fs::read_to_string(&ini_path) {
        for raw in text.lines() {
            let line = raw.split([';', '#']).next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            match k.as_str() {
                "enabled" => cfg.enabled = matches!(v, "1" | "true" | "on"),
                "hw_angle" => if let Ok(n) = v.parse::<f32>() { cfg.hw_angle = n.clamp(180.0, 1440.0); },
                "lock_angle" => if let Ok(n) = v.parse::<f32>() { cfg.lock_angle = n.clamp(180.0, 1080.0); },
                "anti_deadzone" => if let Ok(n) = v.parse::<f32>() { cfg.anti_deadzone = n.clamp(0.0, 0.45); },
                "min_force" => if let Ok(n) = v.parse::<f32>() { cfg.min_force = n.clamp(0.0, 0.25); },
                "ffb_gain" => if let Ok(n) = v.parse::<f32>() { cfg.ffb_gain = n.clamp(0.0, 2.0); },
                "sat_gain" | "spring" => if let Ok(n) = v.parse::<f32>() { cfg.sat_gain = n.clamp(0.0, 2.0); },
                "road_gain" => if let Ok(n) = v.parse::<f32>() { cfg.road_gain = n.clamp(0.0, 2.0); },
                "vibe_gain" => if let Ok(n) = v.parse::<f32>() { cfg.vibe_gain = n.clamp(0.0, 2.0); },
                "damper" => if let Ok(n) = v.parse::<f32>() { cfg.damper = n.clamp(0.0, 1.0); },
                "ffb_invert" => cfg.ffb_invert = matches!(v, "1" | "true" | "on"),
                "ffb_soft_clip" => cfg.ffb_soft_clip = matches!(v, "1" | "true" | "on"),
                "ffb_safety" => cfg.ffb_safety = matches!(v, "1" | "true" | "on"),
                "ffb_smoothing" => if let Ok(n) = v.parse::<f32>() { cfg.ffb_smoothing = n.clamp(0.0, 0.95); },
                "simhub_enabled" => cfg.simhub_enabled = matches!(v, "1" | "true" | "on"),
                "simhub_port" => if let Ok(n) = v.parse::<u16>() { cfg.simhub_port = if n == 0 { 9999 } else { n }; },
                "manual_ignition_only" => cfg.manual_ignition_only = matches!(v, "1" | "true" | "on"),
                "keep_engine_on_exit" => cfg.keep_engine_on_exit = matches!(v, "1" | "true" | "on"),
                "direct_steer" => cfg.direct_steer = matches!(v, "1" | "true" | "on"),
                "auto_lock" => cfg.auto_lock = matches!(v, "1" | "true" | "on"),
                "mass_weight" => cfg.mass_weight = matches!(v, "1" | "true" | "on"),
                "auto_class_ffb" => cfg.auto_class_ffb = matches!(v, "1" | "true" | "on"),
                "hill_hold" => cfg.hill_hold = matches!(v, "1" | "true" | "on"),
                "engine_brake" => if let Ok(n) = v.parse::<f32>() { cfg.engine_brake = n.clamp(0.0, 1.0); },
                "auto_ffb" => cfg.auto_ffb = matches!(v, "1" | "true" | "on"),
                "pedal_deadzone" => if let Ok(n) = v.parse::<f32>() { cfg.pedal_deadzone = n.clamp(0.0, 0.15); },
                "clutch_bite" => if let Ok(n) = v.parse::<f32>() { cfg.clutch_bite = n.clamp(0.40, 0.92); },
                "drift_mode" => if let Ok(n) = v.parse::<u8>() { cfg.drift_mode = n.min(3); },
                "drift_assist" => if let Ok(n) = v.parse::<f32>() { cfg.drift_assist = n.clamp(0.0, 1.0); },
                "pop_bang" => cfg.pop_bang = matches!(v, "1" | "true" | "on"),
                "shift_beep" => cfg.shift_beep = matches!(v, "1" | "true" | "on"),
                "sfx_enabled" => cfg.sfx_enabled = matches!(v, "1" | "true" | "on"),
                "sfx_volume" => if let Ok(n) = v.parse::<f32>() { cfg.sfx_volume = n.clamp(0.0, 1.5); },
                "auto_reverse_cam" => cfg.auto_reverse_cam = matches!(v, "1" | "true" | "on"),
                "tc_level" => if let Ok(n) = v.parse::<u8>() { cfg.tc_level = n.min(5); },
                "abs_enabled" => cfg.abs_enabled = matches!(v, "1" | "true" | "on"),
                "handbrake_curve" => if let Ok(n) = v.parse::<f32>() { cfg.handbrake_curve = n.clamp(0.5, 2.0); },
                "hud_scale" => if let Ok(n) = v.parse::<f32>() { cfg.hud_scale = n.clamp(0.75, 1.50); },
                "hud_custom_x" => if let Ok(n) = v.parse::<i32>() { cfg.hud_custom_x = n; },
                "hud_custom_y" => if let Ok(n) = v.parse::<i32>() { cfg.hud_custom_y = n; },
                "hud_stats" => cfg.hud_stats = matches!(v, "1" | "true" | "on"),
                "best_drift_score" => if let Ok(n) = v.parse::<u32>() { cfg.best_drift_score = n; },
                "best_0_100" => if let Ok(n) = v.parse::<f32>() { cfg.best_0_100 = n.max(0.0); },
                "best_qmile_s" => if let Ok(n) = v.parse::<f32>() { cfg.best_qmile_s = n.max(0.0); },
                "best_qmile_trap" => if let Ok(n) = v.parse::<f32>() { cfg.best_qmile_trap = n.max(0.0); },
                "odometer_km" => if let Ok(n) = v.parse::<f32>() { cfg.odometer_km = n.max(0.0); },
                "best_zone_s" => if let Ok(n) = v.parse::<f32>() { cfg.best_zone_s = n.max(0.0); },
                "best_zone_drift" => if let Ok(n) = v.parse::<u32>() { cfg.best_zone_drift = n; },
                "launch_rpm" => if let Ok(n) = v.parse::<f32>() { cfg.launch_rpm = n.clamp(0.0, 7000.0); },
                "auto_blip" => cfg.auto_blip = matches!(v, "1" | "true" | "on"),
                "ign_cut_shift" => cfg.ign_cut_shift = matches!(v, "1" | "true" | "on"),
                "rack_weight" => if let Ok(n) = v.parse::<f32>() { cfg.rack_weight = n.clamp(0.50, 1.50); },
                "dry_steer_scrub" => cfg.dry_steer_scrub = matches!(v, "1" | "true" | "on"),
                "speed_limiter_kmh" => if let Ok(n) = v.parse::<f32>() { cfg.speed_limiter_kmh = n.clamp(0.0, 220.0); },
                "transmission" => cfg.transmission = TransmissionMode::from_str(v),
                "realistic_clutch" => cfg.realistic_clutch = matches!(v, "1" | "true" | "on"),
                "clutch_realism" => if let Ok(n) = v.parse::<f32>() { cfg.clutch_realism = n.clamp(0.0, 1.0); },
                "pedals_as_keys" => cfg.pedals_as_keys = matches!(v, "1" | "true" | "on"),
                "cam_mode" => cfg.cam_mode = CameraFollowMode::from_str(v),
                "cam_follow" => if let Ok(n) = v.parse::<f32>() { cfg.cam_follow = n.clamp(0.1, 2.0); },
                "cam_apex" => if let Ok(n) = v.parse::<f32>() { cfg.cam_apex = n.clamp(0.0, 40.0); },
                "fp_seat_y" => if let Ok(n) = v.parse::<f32>() { cfg.fp_seat_y = n.clamp(-0.20, 0.20); },
                "fp_seat_z" => if let Ok(n) = v.parse::<f32>() { cfg.fp_seat_z = n.clamp(-0.15, 0.15); },
                "fp_fov_boost" => if let Ok(n) = v.parse::<f32>() { cfg.fp_fov_boost = n.clamp(0.0, 0.30); },
                "vodka_settings_path" | "runner_settings_path" => {
                    let p = PathBuf::from(v.trim_matches('"'));
                    if !p.as_os_str().is_empty() {
                        if let Ok(mut g) = CUSTOM_RUNNER_INI.lock() {
                            *g = Some(p);
                        }
                        if let Ok(mut cache) = RUNNER_INI_CACHE.lock() {
                            *cache = None;
                        }
                        let _ = refresh_runner_fp_fov();
                    }
                }
                "fp_fov_match_vodka" => cfg.fp_fov_match_vodka = matches!(v, "1" | "true" | "on"),
                "fp_car_fov" => if let Ok(n) = v.parse::<f32>() {
                    cfg.fp_car_fov = if n < 1.0 { 0.0 } else { n.round().clamp(FP_FOV_MIN_DEG, FP_FOV_MAX_DEG) };
                },
                "hud_enabled" => cfg.hud_enabled = matches!(v, "1" | "true" | "on"),
                "hud_mph" => cfg.hud_mph = matches!(v, "1" | "true" | "on" | "mph"),
                "hud_telemetry" => cfg.hud_telemetry = matches!(v, "1" | "true" | "on"),
                "hud_tach" => cfg.hud_tach = matches!(v, "1" | "true" | "on"),
                "hud_steer_bar" => cfg.hud_steer_bar = matches!(v, "1" | "true" | "on"),
                "hud_shift_strip" => cfg.hud_shift_strip = matches!(v, "1" | "true" | "on"),
                "hud_pedals" => cfg.hud_pedals = matches!(v, "1" | "true" | "on"),
                "hud_tires" => cfg.hud_tires = matches!(v, "1" | "true" | "on"),
                "hud_g_meter" => cfg.hud_g_meter = matches!(v, "1" | "true" | "on"),
                "hud_ffb_graph" => cfg.hud_ffb_graph = matches!(v, "1" | "true" | "on"),
                "hud_perf" => cfg.hud_perf = matches!(v, "1" | "true" | "on"),
                "hud_theme" => if let Ok(n) = v.parse::<u8>() { cfg.hud_theme = if n >= 4 { 0 } else { n }; },
             "hud_pos" => if let Ok(n) = v.parse::<u8>() { cfg.hud_pos = if n >= 6 { 0 } else { n }; },
                "hud_alpha" => if let Ok(n) = v.parse::<f32>() { cfg.hud_alpha = n.clamp(0.40, 1.0); },
                "shift_pulse" => cfg.shift_pulse = matches!(v, "1" | "true" | "on"),
                "freewheel" => cfg.freewheel = matches!(v, "1" | "true" | "on"),
                "cabin_wheel_anim" => cfg.cabin_wheel_anim = matches!(v, "1" | "true" | "on"),
                "csv_log" => cfg.csv_log = matches!(v, "1" | "true" | "on"),
                "language" => cfg.language = crate::i18n::Language::from_str(v) as i32,
                "log" => cfg.log = matches!(v, "1" | "true" | "on"),
                "bind_steer" => cfg.bind_steer = AxisBind::parse_ini(v),
                "bind_gas" => cfg.bind_gas = AxisBind::parse_ini(v),
                "bind_brake" => cfg.bind_brake = AxisBind::parse_ini(v),
                "bind_clutch" => cfg.bind_clutch = AxisBind::parse_ini(v),
                "bind_shift_up" => cfg.bind_shift_up = ButtonBind::parse_ini(v),
                "bind_shift_down" => cfg.bind_shift_down = ButtonBind::parse_ini(v),
                "bind_handbrake" => cfg.bind_handbrake = ButtonBind::parse_ini(v),
                "bind_handbrake_axis" => cfg.bind_handbrake_axis = AxisBind::parse_ini(v),
                "bind_clutch_btn" => cfg.bind_clutch_btn = ButtonBind::parse_ini(v),
                "bind_starter" => cfg.bind_starter = ButtonBind::parse_ini(v),
                "bind_horn" => cfg.bind_horn = ButtonBind::parse_ini(v),
                "bind_lights" => cfg.bind_lights = ButtonBind::parse_ini(v),
                "bind_cruise" => cfg.bind_cruise = ButtonBind::parse_ini(v),
                "bind_center_view" => cfg.bind_center_view = ButtonBind::parse_ini(v),
                "bind_signal_left" => cfg.bind_signal_left = ButtonBind::parse_ini(v),
                "bind_signal_right" => cfg.bind_signal_right = ButtonBind::parse_ini(v),
                "bind_hazards" => cfg.bind_hazards = ButtonBind::parse_ini(v),
                "bind_cruise_up" => cfg.bind_cruise_up = ButtonBind::parse_ini(v),
                "bind_cruise_down" => cfg.bind_cruise_down = ButtonBind::parse_ini(v),
                "bind_line_lock" => cfg.bind_line_lock = ButtonBind::parse_ini(v),
                "bind_flash_lights" => cfg.bind_flash_lights = ButtonBind::parse_ini(v),
                "bind_look_left" => cfg.bind_look_left = ButtonBind::parse_ini(v),
                "bind_look_right" => cfg.bind_look_right = ButtonBind::parse_ini(v),
                "bind_look_back" => cfg.bind_look_back = ButtonBind::parse_ini(v),
                "bind_zone_a" => cfg.bind_zone_a = ButtonBind::parse_ini(v),
                "bind_zone_b" => cfg.bind_zone_b = ButtonBind::parse_ini(v),
                "bind_auto_reverse" => cfg.bind_auto_reverse = ButtonBind::parse_ini(v),
                "calib_gas" => cfg.calib_gas = parse_calib(v),
                "calib_brake" => cfg.calib_brake = parse_calib(v),
                "calib_clutch" => cfg.calib_clutch = parse_calib(v),
                "calib_handbrake" => cfg.calib_handbrake = parse_calib(v),
                "bind_gear_r" => cfg.bind_gears[0] = ButtonBind::parse_ini(v),
                "bind_gear_1" => cfg.bind_gears[1] = ButtonBind::parse_ini(v),
                "bind_gear_2" => cfg.bind_gears[2] = ButtonBind::parse_ini(v),
                "bind_gear_3" => cfg.bind_gears[3] = ButtonBind::parse_ini(v),
                "bind_gear_4" => cfg.bind_gears[4] = ButtonBind::parse_ini(v),
                "bind_gear_5" => cfg.bind_gears[5] = ButtonBind::parse_ini(v),
                "bind_gear_6" => cfg.bind_gears[6] = ButtonBind::parse_ini(v),
                // Unknown key, check for vehicle FOV overrides
                _ => {
                    if let Some(hex) = k.strip_prefix("veh_cam_0x") {
                        let mut parts = v.split(':');
                        if let (Ok(model), Some(Ok(fov)), Some(Ok(sy)), Some(Ok(sz))) = (
                            u64::from_str_radix(hex, 16),
                            parts.next().map(str::parse::<f32>),
                            parts.next().map(str::parse::<f32>),
                            parts.next().map(str::parse::<f32>),
                        ) {
                            let norm_fov = normalize_loaded_veh_fov(fov, runner_deg);
                            let sy_c = sy.clamp(-0.20, 0.20);
                            let sz_c = sz.clamp(-0.15, 0.15);
                            if norm_fov > 0.0 || (sy_c - cfg.fp_seat_y).abs() >= 0.005 || (sz_c - cfg.fp_seat_z).abs() >= 0.005 {
                                cfg.veh_cams.insert(
                                    model,
                                    VehCamPreset {
                                        fov: norm_fov,
                                        seat_y: sy_c,
                                        seat_z: sz_c,
                                    },
                                );
                            }
                        }
                    } else if let Some(hex) = k.strip_prefix("veh_ffb_0x") {
                        if let (Ok(model), Ok(g)) =
                            (u64::from_str_radix(hex, 16), v.parse::<f32>())
                        {
                            cfg.veh_ffb.insert(model, g.clamp(0.40, 1.60));
                        }
                    } else if let Some(hex) = k.strip_prefix("veh_drv_0x") {
                        let p: Vec<&str> = v.split(':').collect();
                        if p.len() >= 5
                            && let (Ok(model), Ok(dr), Ok(bl), Ok(lk), Ok(lr)) = (
                                u64::from_str_radix(hex, 16),
                                p[1].parse::<u8>(),
                                p[2].parse::<u8>(),
                                p[3].parse::<f32>(),
                                p[4].parse::<f32>(),
                            )
                        {
                            cfg.veh_drive.insert(
                                model,
                                VehDrivePreset {
                                    transmission: TransmissionMode::from_str(p[0]),
                                    drift_mode: dr.min(3),
                                    auto_blip: bl != 0,
                                    lock_angle: lk.clamp(180.0, 1080.0),
                                    launch_rpm: lr.clamp(0.0, 7000.0),
                                },
                            );
                        }
                    } else if let Some(hex) = k.strip_prefix("veh_fov_0x") {
                        if let (Ok(model), Ok(fov)) =
                            (u64::from_str_radix(hex, 16), v.parse::<f32>())
                        {
                            let norm_fov = normalize_loaded_veh_fov(fov, runner_deg);
                            if norm_fov > 0.0 {
                                cfg.veh_cams.insert(
                                    model,
                                    VehCamPreset {
                                        fov: norm_fov,
                                        seat_y: cfg.fp_seat_y,
                                        seat_z: cfg.fp_seat_z,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    } else if std::fs::metadata(&ini_path).err().is_some_and(|e| e.kind() == ErrorKind::NotFound) {
        save_config(&cfg);
    }

    if let Ok(mut g) = LIVE_CONFIG.lock() {
        *g = Some(Arc::new(cfg.clone()));
    }
    cfg
}

fn parse_calib(s: &str) -> Option<(i32, i32, f32)> {
    let mut parts = s.trim().split(':');
    let lo = parts.next()?.parse::<i32>().ok()?;
    let hi = parts.next()?.parse::<i32>().ok()?;
    let dz = parts.next().and_then(|p| p.parse::<f32>().ok()).unwrap_or(0.03).clamp(0.0, 0.20);
    if lo == hi { None } else { Some((lo, hi, dz)) }
}

fn fmt_calib(c: Option<(i32, i32, f32)>) -> String {
    match c {
        Some((lo, hi, dz)) => format!("{lo}:{hi}:{dz:.3}"),
        None => "auto".to_owned(),
    }
}

pub fn save_config(cfg: &Config) {
    let path = INI_DIR
        .get()
        .map(|d| d.join("WheelFFB.ini"))
        .unwrap_or_else(|| PathBuf::from("WheelFFB.ini"));

    let fmt_ax = |b: Option<AxisBind>| b.map_or_else(|| "auto".to_owned(), |x| x.fmt_ini());
    let fmt_btn = |b: Option<ButtonBind>| b.map_or_else(|| "auto".to_owned(), |x| x.fmt_ini());

    let mut text = format!(
        "[WheelFFB]\n\
         enabled={}\n\
         hw_angle={:.0}\n\
         lock_angle={:.0}\n\
         anti_deadzone={:.2}\n\
         min_force={:.2}\n\
         ffb_gain={:.2}\n\
         sat_gain={:.2}\n\
         road_gain={:.2}\n\
         vibe_gain={:.2}\n\
         damper={:.2}\n\
         ffb_invert={}\n\
         ffb_soft_clip={}\n\
         ffb_safety={}\n\
         ffb_smoothing={:.2}\n\
         simhub_enabled={}\n\
         simhub_port={}\n\
         manual_ignition_only={}\n\
         keep_engine_on_exit={}\n\
         direct_steer={}\n\
         auto_lock={}\n\
         mass_weight={}\n\
         auto_class_ffb={}\n\
         hill_hold={}\n\
         engine_brake={:.2}\n\
         auto_ffb={}\n\
         pedal_deadzone={:.2}\n\
         clutch_bite={:.2}\n\
         drift_mode={}\n\
         drift_assist={:.2}\n\
         pop_bang={}\n\
         shift_beep={}\n\
         sfx_enabled={}\n\
         sfx_volume={:.2}\n\
         auto_reverse_cam={}\n\
         tc_level={}\n\
         abs_enabled={}\n\
         handbrake_curve={:.2}\n\
         hud_scale={:.2}\n\
         hud_custom_x={}\n\
         hud_custom_y={}\n\
         hud_stats={}\n\
         best_drift_score={}\n\
         best_0_100={:.2}\n\
         best_qmile_s={:.2}\n\
         best_qmile_trap={:.2}\n\
         odometer_km={:.2}\n\
         best_zone_s={:.2}\n\
         best_zone_drift={}\n\
         launch_rpm={:.0}\n\
         auto_blip={}\n\
         ign_cut_shift={}\n\
         rack_weight={:.2}\n\
         dry_steer_scrub={}\n\
         speed_limiter_kmh={:.0}\n\
         transmission={}\n\
         realistic_clutch={}\n\
         clutch_realism={:.2}\n\
         pedals_as_keys={}\n\
         cam_mode={}\n\
         cam_follow={:.2}\n\
         cam_apex={:.0}\n\
         fp_seat_y={:.2}\n\
         fp_seat_z={:.2}\n\
         fp_fov_boost={:.2}\n\
         fp_fov_match_vodka={}\n\
         fp_car_fov={:.0}\n\
         hud_enabled={}\n\
         hud_mph={}\n\
         hud_telemetry={}\n\
         hud_tach={}\n\
         hud_steer_bar={}\n\
         hud_shift_strip={}\n\
         hud_pedals={}\n\
         hud_tires={}\n\
         hud_g_meter={}\n\
         hud_ffb_graph={}\n\
         hud_perf={}\n\
         hud_theme={}\n\
         hud_pos={}\n\
         hud_alpha={:.2}\n\
         shift_pulse={}\n\
         freewheel={}\n\
         cabin_wheel_anim={}\n\
         csv_log={}\n\
         language={}\n\
         log={}\n\
         bind_steer={}\n\
         bind_gas={}\n\
         bind_brake={}\n\
         bind_clutch={}\n\
         bind_shift_up={}\n\
         bind_shift_down={}\n\
         bind_handbrake={}\n\
         bind_handbrake_axis={}\n\
         bind_clutch_btn={}\n\
         bind_starter={}\n\
         bind_horn={}\n\
         bind_lights={}\n\
         bind_cruise={}\n\
         bind_center_view={}\n\
         bind_signal_left={}\n\
         bind_signal_right={}\n\
         bind_hazards={}\n\
         bind_cruise_up={}\n\
         bind_cruise_down={}\n\
         bind_line_lock={}\n\
         bind_flash_lights={}\n\
         bind_look_left={}\n\
         bind_look_right={}\n\
         bind_look_back={}\n\
         bind_zone_a={}\n\
         bind_zone_b={}\n\
         bind_auto_reverse={}\n\
         calib_gas={}\n\
         calib_brake={}\n\
         calib_clutch={}\n\
         calib_handbrake={}\n\
         bind_gear_r={}\n\
         bind_gear_1={}\n\
         bind_gear_2={}\n\
         bind_gear_3={}\n\
         bind_gear_4={}\n\
         bind_gear_5={}\n\
         bind_gear_6={}\n",
        u8::from(cfg.enabled),
        cfg.hw_angle,
        cfg.lock_angle,
        cfg.anti_deadzone,
        cfg.min_force,
        cfg.ffb_gain,
        cfg.sat_gain,
        cfg.road_gain,
        cfg.vibe_gain,
        cfg.damper,
        u8::from(cfg.ffb_invert),
        u8::from(cfg.ffb_soft_clip),
        u8::from(cfg.ffb_safety),
        cfg.ffb_smoothing,
        u8::from(cfg.simhub_enabled),
        cfg.simhub_port,
        u8::from(cfg.manual_ignition_only),
        u8::from(cfg.keep_engine_on_exit),
        u8::from(cfg.direct_steer),
        u8::from(cfg.auto_lock),
        u8::from(cfg.mass_weight),
        u8::from(cfg.auto_class_ffb),
        u8::from(cfg.hill_hold),
        cfg.engine_brake,
        u8::from(cfg.auto_ffb),
        cfg.pedal_deadzone,
        cfg.clutch_bite,
        cfg.drift_mode,
        cfg.drift_assist,
        u8::from(cfg.pop_bang),
        u8::from(cfg.shift_beep),
        u8::from(cfg.sfx_enabled),
        cfg.sfx_volume,
        u8::from(cfg.auto_reverse_cam),
        cfg.tc_level,
        u8::from(cfg.abs_enabled),
        cfg.handbrake_curve,
        cfg.hud_scale,
        cfg.hud_custom_x,
        cfg.hud_custom_y,
        u8::from(cfg.hud_stats),
        cfg.best_drift_score,
        cfg.best_0_100,
        cfg.best_qmile_s,
        cfg.best_qmile_trap,
        cfg.odometer_km,
        cfg.best_zone_s,
        cfg.best_zone_drift,
        cfg.launch_rpm,
        u8::from(cfg.auto_blip),
        u8::from(cfg.ign_cut_shift),
        cfg.rack_weight,
        u8::from(cfg.dry_steer_scrub),
        cfg.speed_limiter_kmh,
        cfg.transmission.label(),
        u8::from(cfg.realistic_clutch),
        cfg.clutch_realism,
        u8::from(cfg.pedals_as_keys),
        cfg.cam_mode as i32,
        cfg.cam_follow,
        cfg.cam_apex,
        cfg.fp_seat_y,
        cfg.fp_seat_z,
        cfg.fp_fov_boost,
        u8::from(cfg.fp_fov_match_vodka),
        cfg.fp_car_fov,
        u8::from(cfg.hud_enabled),
        u8::from(cfg.hud_mph),
        u8::from(cfg.hud_telemetry),
        u8::from(cfg.hud_tach),
        u8::from(cfg.hud_steer_bar),
        u8::from(cfg.hud_shift_strip),
        u8::from(cfg.hud_pedals),
        u8::from(cfg.hud_tires),
        u8::from(cfg.hud_g_meter),
        u8::from(cfg.hud_ffb_graph),
        u8::from(cfg.hud_perf),
        cfg.hud_theme,
        cfg.hud_pos,
        cfg.hud_alpha,
        u8::from(cfg.shift_pulse),
        u8::from(cfg.freewheel),
        u8::from(cfg.cabin_wheel_anim),
        u8::from(cfg.csv_log),
        crate::i18n::Language::from_i32(cfg.language).ini_key(),
        u8::from(cfg.log),
        fmt_ax(cfg.bind_steer),
        fmt_ax(cfg.bind_gas),
        fmt_ax(cfg.bind_brake),
        fmt_ax(cfg.bind_clutch),
        fmt_btn(cfg.bind_shift_up),
        fmt_btn(cfg.bind_shift_down),
        fmt_btn(cfg.bind_handbrake),
        fmt_ax(cfg.bind_handbrake_axis),
        fmt_btn(cfg.bind_clutch_btn),
        fmt_btn(cfg.bind_starter),
        fmt_btn(cfg.bind_horn),
        fmt_btn(cfg.bind_lights),
        fmt_btn(cfg.bind_cruise),
        fmt_btn(cfg.bind_center_view),
        fmt_btn(cfg.bind_signal_left),
        fmt_btn(cfg.bind_signal_right),
        fmt_btn(cfg.bind_hazards),
        fmt_btn(cfg.bind_cruise_up),
        fmt_btn(cfg.bind_cruise_down),
        fmt_btn(cfg.bind_line_lock),
        fmt_btn(cfg.bind_flash_lights),
        fmt_btn(cfg.bind_look_left),
        fmt_btn(cfg.bind_look_right),
        fmt_btn(cfg.bind_look_back),
        fmt_btn(cfg.bind_zone_a),
        fmt_btn(cfg.bind_zone_b),
        fmt_btn(cfg.bind_auto_reverse),
        fmt_calib(cfg.calib_gas),
        fmt_calib(cfg.calib_brake),
        fmt_calib(cfg.calib_clutch),
        fmt_calib(cfg.calib_handbrake),
        fmt_btn(cfg.bind_gears[0]),
        fmt_btn(cfg.bind_gears[1]),
        fmt_btn(cfg.bind_gears[2]),
        fmt_btn(cfg.bind_gears[3]),
        fmt_btn(cfg.bind_gears[4]),
        fmt_btn(cfg.bind_gears[5]),
        fmt_btn(cfg.bind_gears[6]),
    );
    for (&model, p) in &cfg.veh_cams {
        text.push_str(&format!(
            "veh_cam_0x{model:016X}={:.0}:{:.2}:{:.2}\n",
            p.fov, p.seat_y, p.seat_z
        ));
    }
    for (&model, &g) in &cfg.veh_ffb {
        text.push_str(&format!("veh_ffb_0x{model:016X}={g:.2}\n"));
    }
    for (&model, p) in &cfg.veh_drive {
        text.push_str(&format!(
            "veh_drv_0x{model:016X}={}:{}:{}:{:.0}:{:.0}\n",
            p.transmission.label(),
            p.drift_mode,
            u8::from(p.auto_blip),
            p.lock_angle,
            p.launch_rpm
        ));
    }
    SAVE_DIRTY.store(false, Relaxed);
    let tmp = path.with_extension("ini.tmp");
    if std::fs::write(&tmp, &text).is_ok() {
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::write(&path, &text);
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::write(&path, &text);
    }
}
