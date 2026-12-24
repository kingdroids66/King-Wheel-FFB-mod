//! Wheel-friendly vehicle camera follow mode (`camFollowAutoCenter::Update` + `camFinalize` hooks).
//! Supports Chase Follow, Drift + Look-to-Apex, and First Person dynamic cockpit drivecam.

use std::ffi::c_void;
use std::sync::LazyLock;
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed,
};
use std::time::Instant;

use windows::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc, VirtualProtect, VirtualQuery,
};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::config::{CameraFollowMode, get_config};

// `camFollowAutoCenter::Update` (`0x00b6_9900` on build 1.0.2.1) & follow-cam call site (`0x007c_5ee1`):
const CAM_AOB: [u8; 28] = [
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x81, 0xD8, 0x00, 0x00, 0x00,
    0x48, 0x89, 0xCE, 0x48, 0x8B, 0x89, 0xE0, 0x00, 0x00, 0x00, 0xC5, 0xFA, 0x10, 0x00,
];
const PROLOGUE_LEN: usize = 14;
const AUTO_CENTER_CALL_SITE: usize = 0x007c_5ee1;
const AUTO_CENTER_UPDATE_RVA: usize = 0x00b6_9900;

// Build 1.0.2.1 First-Person camera finalize call site & view state offsets (from `fp-drivecam`)
const CAM_FINALIZE_CALL_SITE: usize = 0x0420_c5a1;
const CAM_FINALIZE_CALL_TARGET: usize = 0x00fb_cf70;
const CAM_FINALIZE_CALL_BYTES: [u8; 5] = [0xe8, 0xca, 0x09, 0xdb, 0xfc];
const GET_VIEW_STATE_FN: usize = 0x0507_3c20;
const VIEW_STATE_MODE_AT: usize = 0x98;
const FIRST_PERSON_MODE: u32 = 2;

const CAM_RIGHT_AT: usize = 0x20;
const CAM_FWD_AT: usize = 0x30;
const CAM_UP_AT: usize = 0x40;
const CAM_POS_AT: usize = 0x50;
const CAM_ZOOM_X_AT: usize = 0x1b20;

const VEH_RIGHT_AT: usize = 0x40;
const VEH_FWD_AT: usize = 0x50;
const VEH_UP_AT: usize = 0x60;
const VEH_ECS_ID_AT: usize = 0x9C;

static HOOKED: AtomicBool = AtomicBool::new(false);
static FP_HOOKED: AtomicBool = AtomicBool::new(false);
static CUR_VEH_MODEL: AtomicU64 = AtomicU64::new(0);
static FP_BASE_FOV_BITS: AtomicU32 = AtomicU32::new(0); // 0.0 = inherit VODKA / Default Car FP FOV
static FP_SEAT_Y_BITS: AtomicU32 = AtomicU32::new(0);
static FP_SEAT_Z_BITS: AtomicU32 = AtomicU32::new(0);
static FP_SEAT_Y_SMOOTH_BITS: AtomicU32 = AtomicU32::new(0);
static FP_SEAT_Z_SMOOTH_BITS: AtomicU32 = AtomicU32::new(0);
static TITLE_BASE: AtomicUsize = AtomicUsize::new(0);
static TITLE_SIZE: AtomicUsize = AtomicUsize::new(0);
static PLAYER_VEH_PTR: AtomicUsize = AtomicUsize::new(0);
static mut ORIG_CAM_UPDATE: usize = 0;

static VEH_VALID: AtomicBool = AtomicBool::new(false);
static FWD_X_BITS: AtomicU32 = AtomicU32::new(0);
static FWD_Y_BITS: AtomicU32 = AtomicU32::new(0);
static VEL_X_BITS: AtomicU32 = AtomicU32::new(0);
static VEL_Y_BITS: AtomicU32 = AtomicU32::new(0);
static SPEED_BITS: AtomicU32 = AtomicU32::new(0);
static STEER_BITS: AtomicU32 = AtomicU32::new(0);

static FP_VFWD_BITS: AtomicU32 = AtomicU32::new(0);
static FP_VLAT_BITS: AtomicU32 = AtomicU32::new(0);
static FP_YAW_BITS: AtomicU32 = AtomicU32::new(0);
static FP_GAS_BITS: AtomicU32 = AtomicU32::new(0);
static FP_BRAKE_BITS: AtomicU32 = AtomicU32::new(0);

static FP_YAW_OFF_BITS: AtomicU32 = AtomicU32::new(0);
static FP_ROLL_OFF_BITS: AtomicU32 = AtomicU32::new(0);
static FP_SURGE_OFF_BITS: AtomicU32 = AtomicU32::new(0);
static FP_SWAY_OFF_BITS: AtomicU32 = AtomicU32::new(0);
static FP_FOV_BITS: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
static FP_SAVED_MODE: AtomicU32 = AtomicU32::new(0);
static SAVED_3P_CFG_MODE: AtomicU32 = AtomicU32::new(CameraFollowMode::Chase as u32);
static TOGGLE_FP_REQ: AtomicBool = AtomicBool::new(false);
static AUTO_REV_LOGGED: AtomicBool = AtomicBool::new(false);
static PAD_LOOK_X_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_CFG_MODE: AtomicU32 = AtomicU32::new(u32::MAX);
static LAST_VEH_FOR_MODE: AtomicBool = AtomicBool::new(false);
static RECENTER_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static LAST_VEH_EXIT_MS: AtomicU64 = AtomicU64::new(0);
static GLANCE_DIR: AtomicI32 = AtomicI32::new(0); // -1=left, 0=fwd, 1=right, 2=back
static REV_ACTIVE: AtomicBool = AtomicBool::new(false);
static REV_SINCE_MS: AtomicU64 = AtomicU64::new(0);
static GLANCE_SMOOTH_BITS: AtomicU32 = AtomicU32::new(0);

// Read-only binocular zoom state (pauses dynamic camera motion while zoomed; never writes ped/cam flags).
static BINOC_ZOOMING: AtomicBool = AtomicBool::new(false);

static MENU_LOCK_ACTIVE: AtomicBool = AtomicBool::new(false);
static MENU_LOCK_H_BITS: AtomicU32 = AtomicU32::new(0);
static MENU_LOCK_P_BITS: AtomicU32 = AtomicU32::new(0);
static MENU_CAM_LOCKED: AtomicBool = AtomicBool::new(false);
static MENU_CAM_MAT: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];

static STEER_SMOOTH_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_AC_PTR: AtomicUsize = AtomicUsize::new(0);
static HAS_SMOOTH_H: AtomicBool = AtomicBool::new(false);
static SMOOTH_H_BITS: AtomicU32 = AtomicU32::new(0);
static PREV_CAR_H_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_FRAME_MS: AtomicU64 = AtomicU64::new(0);
static LAST_FP_FIN_MS: AtomicU64 = AtomicU64::new(0);
static USER_ORBIT_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
// Binocular body fix: short blink + FP matrix lock across 2 -> 0 -> 2 so 3P never flashes.
const PULSE_OUT_DELAY_MS: u64 = 35; // black screen covers frame before switching to mode 0
const PULSE_HOLD_MS: u64 = 110; // ~3-4 frames in mode 0 to unhide FP body/arms
const PULSE_SETTLE_MS: u64 = 190; // hold FP eye matrix while GTA finishes 0 -> 2 swap
const PULSE_QUIET_MS: u64 = 1000; // ignore stale zoomed lens values afterwards
static PULSE_OUT_MS: AtomicU64 = AtomicU64::new(0);
static PULSE_BACK_MS: AtomicU64 = AtomicU64::new(0);
static PULSE_LOCK_CAM_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static PULSE_QUIET_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static FP_LAST_CAM_VALID: AtomicBool = AtomicBool::new(false);
static FP_LAST_CAM_MAT: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];
static FP_READY_FOR_BINOC: AtomicBool = AtomicBool::new(false);
static MOUSE_ORBIT_STREAK: AtomicU32 = AtomicU32::new(0);
static AC_CALLSITE_HOOKED: AtomicBool = AtomicBool::new(false);
static BYPASS_RUNNER_AC: AtomicU8 = AtomicU8::new(0);
static FP_NEEDS_CENTER: AtomicBool = AtomicBool::new(false);
static FP_HAS_REL: AtomicBool = AtomicBool::new(false);
static FP_PREV_REL_BITS: AtomicU32 = AtomicU32::new(0);
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

#[inline]
fn cam_log(msg: &str) {
    crate::log_msg(msg);
}

fn now_ms() -> u64 {
    START.elapsed().as_millis() as u64
}

#[inline]
fn ptr_ok(p: usize) -> bool {
    p >= 0x1_0000 && p < 0x7FFF_FFFF_FFFF && (p & 3) == 0
}

#[inline]
fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn exp_alpha(dt: f32, rate: f32) -> f32 {
    (1.0 - (-dt * rate).exp()).clamp(0.0, 1.0)
}

#[inline]
fn wrap_angle(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Reads the player vehicle's strict right-handed 3D chassis basis `(car_right, car_fwd, car_up)`
/// (`car_right = car_fwd × car_up`) on the game thread, falling back cleanly to 3D pitch-aligned
/// `car_fwd` + world `+Z` if `VEH_UP_AT` fails unit-orthogonality validation.
fn read_live_car_basis() -> Option<([f32; 3], [f32; 3], [f32; 3])> {
    let _ = VEH_RIGHT_AT;
    let veh = PLAYER_VEH_PTR.load(Relaxed);
    if ptr_ok(veh) {
        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        let q = unsafe {
            VirtualQuery(
                Some(veh as *const c_void),
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        let region_end = (mbi.BaseAddress as usize).saturating_add(mbi.RegionSize);
        if q != 0
            && mbi.State == MEM_COMMIT
            && (mbi.Protect.0 & 0x01) == 0
            && (mbi.Protect.0 & 0x100) == 0
            && region_end >= veh.saturating_add(0xA0)
        {
            unsafe {
                let base = veh as *const u8;
                let ecs_id = base.add(VEH_ECS_ID_AT).cast::<u32>().read_unaligned();
                if (ecs_id & 0x3E_0000) == 0x4_0000 {
                    let rd = |off: usize| -> [f32; 3] {
                        let p = base.add(off).cast::<f32>();
                        [p.read_unaligned(), p.add(1).read_unaligned(), p.add(2).read_unaligned()]
                    };
                    let f = rd(VEH_FWD_AT);
                    let f_len2 = dot3(f, f);
                    if f.iter().all(|v| v.is_finite()) && (0.70..=1.30).contains(&f_len2) && (f[0] * f[0] + f[1] * f[1]) > 1e-3 {
                        let cf = norm3(f);
                        let u = rd(VEH_UP_AT);
                        let u_len2 = dot3(u, u);
                        let u_valid = u.iter().all(|v| v.is_finite())
                            && (0.70..=1.30).contains(&u_len2)
                            && dot3(u, cf).abs() < 0.16
                            && u[2] > 0.25;
                        if u_valid {
                            let cu = norm3([
                                u[0] - cf[0] * dot3(u, cf),
                                u[1] - cf[1] * dot3(u, cf),
                                u[2] - cf[2] * dot3(u, cf),
                            ]);
                            let cr = norm3([
                                cf[1] * cu[2] - cf[2] * cu[1],
                                cf[2] * cu[0] - cf[0] * cu[2],
                                cf[0] * cu[1] - cf[1] * cu[0],
                            ]);
                            return Some((cr, cf, cu));
                        }
                        // Safe pitch-preserving fallback using 3D `cf` + world `+Z`
                        let cr = norm3([cf[1], -cf[0], 0.0]);
                        let cu = norm3([
                            cr[1] * cf[2] - cr[2] * cf[1],
                            cr[2] * cf[0] - cr[0] * cf[2],
                            cr[0] * cf[1] - cr[1] * cf[0],
                        ]);
                        return Some((cr, cf, cu));
                    }
                }
            }
        }
    }
    let fx = finite_or(f32::from_bits(FWD_X_BITS.load(Relaxed)), 0.0);
    let fy = finite_or(f32::from_bits(FWD_Y_BITS.load(Relaxed)), 0.0);
    let len = (fx * fx + fy * fy).sqrt();
    if len > 1e-3 {
        let cf = [fx / len, fy / len, 0.0];
        let cu = [0.0, 0.0, 1.0];
        let cr = [cf[1], -cf[0], 0.0];
        Some((cr, cf, cu))
    } else {
        None
    }
}

#[inline]
fn read_live_car_fwd() -> (f32, f32) {
    if let Some((_, cf, _)) = read_live_car_basis() {
        (cf[0], cf[1])
    } else {
        (0.0, 0.0)
    }
}

fn mode_from_u32(v: u32) -> CameraFollowMode {
    match v {
        0 => CameraFollowMode::Off,
        2 => CameraFollowMode::DriftApex,
        _ => CameraFollowMode::Chase,
    }
}

pub fn set_local_ped(_ped: usize) {
    // Intentionally unused: raw CPed visibility patching removed for stability.
}

pub fn set_player_veh_ptr(veh: usize) {
    PLAYER_VEH_PTR.store(veh, Relaxed);
}

fn reset_vehicle_smoothing() {
    STEER_SMOOTH_BITS.store(0, Relaxed);
    HAS_SMOOTH_H.store(false, Relaxed);
    FP_NEEDS_CENTER.store(false, Relaxed);
    FP_HAS_REL.store(false, Relaxed);
    FP_PREV_REL_BITS.store(0, Relaxed);
    FP_YAW_OFF_BITS.store(0, Relaxed);
    FP_ROLL_OFF_BITS.store(0, Relaxed);
    FP_SURGE_OFF_BITS.store(0, Relaxed);
    FP_SWAY_OFF_BITS.store(0, Relaxed);
    FP_FOV_BITS.store(1.0f32.to_bits(), Relaxed);
    FP_SEAT_Y_SMOOTH_BITS.store(0, Relaxed);
    FP_SEAT_Z_SMOOTH_BITS.store(0, Relaxed);
    GLANCE_SMOOTH_BITS.store(0, Relaxed);
    LAST_FRAME_MS.store(0, Relaxed);
    LAST_FP_FIN_MS.store(0, Relaxed);
    MENU_LOCK_ACTIVE.store(false, Relaxed);
    MENU_CAM_LOCKED.store(false, Relaxed);
}

pub fn set_vehicle_state(
    valid: bool,
    fwd_x: f32,
    fwd_y: f32,
    vel_x: f32,
    vel_y: f32,
    speed: f32,
    steer_norm: f32,
) {
    FWD_X_BITS.store(finite_or(fwd_x, 0.0).to_bits(), Relaxed);
    FWD_Y_BITS.store(finite_or(fwd_y, 0.0).to_bits(), Relaxed);
    VEL_X_BITS.store(finite_or(vel_x, 0.0).to_bits(), Relaxed);
    VEL_Y_BITS.store(finite_or(vel_y, 0.0).to_bits(), Relaxed);
    SPEED_BITS.store(finite_or(speed, 0.0).to_bits(), Relaxed);
    STEER_BITS.store(finite_or(steer_norm, 0.0).to_bits(), Relaxed);

    let was_valid = VEH_VALID.swap(valid, Relaxed);
    if valid != was_valid {
        REV_SINCE_MS.store(0, Relaxed);
        HAS_SMOOTH_H.store(false, Relaxed);
        BINOC_ZOOMING.store(false, Relaxed);
    }
    if !valid && was_valid {
        LAST_VEH_EXIT_MS.store(now_ms(), Relaxed);
    } else if valid && !was_valid {
        reset_vehicle_smoothing();
        let exit_ms = LAST_VEH_EXIT_MS.load(Relaxed);
        if exit_ms == 0 || now_ms().saturating_sub(exit_ms) > 500 {
            request_recenter();
        }
    }
    if !valid {
        PLAYER_VEH_PTR.store(0, Relaxed);
        CUR_VEH_MODEL.store(0, Relaxed);
        FP_BASE_FOV_BITS.store(0, Relaxed);
        FP_SEAT_Y_BITS.store(0, Relaxed);
        FP_SEAT_Z_BITS.store(0, Relaxed);
        PAD_LOOK_X_BITS.store(0, Relaxed);
        REV_ACTIVE.store(false, Relaxed);
        REV_SINCE_MS.store(0, Relaxed);
        reset_vehicle_smoothing();
    }
}

pub fn set_fp_dynamics(v_fwd: f32, v_lat: f32, yaw_rate: f32, gas: f32, brake: f32) {
    FP_VFWD_BITS.store(finite_or(v_fwd, 0.0).to_bits(), Relaxed);
    FP_VLAT_BITS.store(finite_or(v_lat, 0.0).to_bits(), Relaxed);
    FP_YAW_BITS.store(finite_or(yaw_rate, 0.0).to_bits(), Relaxed);
    FP_GAS_BITS.store(finite_or(gas, 0.0).to_bits(), Relaxed);
    FP_BRAKE_BITS.store(finite_or(brake, 0.0).to_bits(), Relaxed);
}

pub fn set_glance_and_reverse(glance_dir: i32, reverse_cam: bool) {
    GLANCE_DIR.store(glance_dir, Relaxed);
    REV_ACTIVE.store(reverse_cam, Relaxed);
    if !reverse_cam {
        REV_SINCE_MS.store(0, Relaxed);
    }
}

fn auto_rev_engaged(cfg_enabled: bool) -> bool {
    if !cfg_enabled || !REV_ACTIVE.load(Relaxed) {
        REV_SINCE_MS.store(0, Relaxed);
        if AUTO_REV_LOGGED.swap(false, Relaxed) {
            cam_log("camera: auto-reverse OFF");
        }
        return false;
    }
    let now = now_ms();
    let since = REV_SINCE_MS.load(Relaxed);
    let start = if since == 0 {
        REV_SINCE_MS.store(now, Relaxed);
        now
    } else {
        since
    };
    let held_ms = now.saturating_sub(start);
    let v_fwd = finite_or(f32::from_bits(FP_VFWD_BITS.load(Relaxed)), 0.0);
    let already_on = AUTO_REV_LOGGED.load(Relaxed);
    let engaged = if already_on {
        v_fwd < -0.08
    } else {
        v_fwd < -0.45 && held_ms >= 220
    };
    if engaged && !AUTO_REV_LOGGED.swap(true, Relaxed) {
        cam_log(&format!("camera: auto-reverse ON (v_fwd={v_fwd:.2}, held={held_ms}ms)"));
    } else if !engaged && already_on {
        AUTO_REV_LOGGED.store(false, Relaxed);
        cam_log("camera: auto-reverse OFF");
    }
    engaged
}

pub fn is_hooked() -> bool {
    HOOKED.load(Relaxed) || FP_HOOKED.load(Relaxed)
}

pub fn set_pad_look_x(rx: f32) {
    PAD_LOOK_X_BITS.store(finite_or(rx, 0.0).to_bits(), Relaxed);
}

pub fn notify_user_orbit() {
    USER_ORBIT_UNTIL_MS.store(now_ms() + 900, Relaxed);
    RECENTER_UNTIL_MS.store(0, Relaxed);
    HAS_SMOOTH_H.store(false, Relaxed);
    FP_NEEDS_CENTER.store(true, Relaxed);
    FP_HAS_REL.store(false, Relaxed);
}

pub fn request_recenter() {
    RECENTER_UNTIL_MS.store(now_ms() + 450, Relaxed);
    USER_ORBIT_UNTIL_MS.store(0, Relaxed);
    HAS_SMOOTH_H.store(false, Relaxed);
    FP_NEEDS_CENTER.store(false, Relaxed);
    FP_HAS_REL.store(false, Relaxed);
    FP_YAW_OFF_BITS.store(0, Relaxed);
    GLANCE_SMOOTH_BITS.store(0, Relaxed);
    REV_SINCE_MS.store(0, Relaxed);
}

pub fn toggle_fp() {
    TOGGLE_FP_REQ.store(true, Relaxed);
}

pub fn set_vehicle_model(model: u64) {
    let prev = CUR_VEH_MODEL.load(Relaxed);
    if prev != model {
        let p = crate::config::get_veh_cam(model);
        let raw_fov = finite_or(p.fov, 0.0);
        let clean_fov = if raw_fov < crate::config::FP_FOV_MIN_DEG * 0.5 {
            0.0
        } else {
            raw_fov.round().clamp(crate::config::FP_FOV_MIN_DEG, crate::config::FP_FOV_MAX_DEG)
        };
        FP_BASE_FOV_BITS.store(clean_fov.to_bits(), Relaxed);
        FP_SEAT_Y_BITS.store(finite_or(p.seat_y, 0.0).to_bits(), Relaxed);
        FP_SEAT_Z_BITS.store(finite_or(p.seat_z, 0.0).to_bits(), Relaxed);
        CUR_VEH_MODEL.store(model, Relaxed);
    }
}

pub fn current_vehicle_model() -> u64 {
    CUR_VEH_MODEL.load(Relaxed)
}

fn raw_saved_car_fov() -> f32 {
    finite_or(f32::from_bits(FP_BASE_FOV_BITS.load(Relaxed)), 0.0)
}

pub fn is_current_fov_custom() -> bool {
    raw_saved_car_fov() >= crate::config::FP_FOV_MIN_DEG * 0.5
}

pub fn current_car_fov_deg() -> f32 {
    let saved = raw_saved_car_fov();
    if saved >= crate::config::FP_FOV_MIN_DEG * 0.5 {
        saved.round().clamp(crate::config::FP_FOV_MIN_DEG, crate::config::FP_FOV_MAX_DEG)
    } else {
        crate::config::default_car_fp_fov_deg(&get_config())
    }
}

pub fn current_seat_y() -> f32 {
    finite_or(f32::from_bits(FP_SEAT_Y_BITS.load(Relaxed)), 0.0).clamp(-0.20, 0.20)
}

pub fn current_seat_z() -> f32 {
    finite_or(f32::from_bits(FP_SEAT_Z_BITS.load(Relaxed)), 0.0).clamp(-0.15, 0.15)
}

fn save_current_veh_cam(fov_deg_or_zero: f32, seat_y: f32, seat_z: f32) {
    let model = CUR_VEH_MODEL.load(Relaxed);
    if model == 0 {
        return;
    }
    let fov = if !fov_deg_or_zero.is_finite() || fov_deg_or_zero < crate::config::FP_FOV_MIN_DEG * 0.5 {
        0.0
    } else {
        fov_deg_or_zero
            .round()
            .clamp(crate::config::FP_FOV_MIN_DEG, crate::config::FP_FOV_MAX_DEG)
    };
    let seat_y = finite_or(seat_y, 0.0).clamp(-0.20, 0.20);
    let seat_z = finite_or(seat_z, 0.0).clamp(-0.15, 0.15);
    FP_BASE_FOV_BITS.store(fov.to_bits(), Relaxed);
    FP_SEAT_Y_BITS.store(seat_y.to_bits(), Relaxed);
    FP_SEAT_Z_BITS.store(seat_z.to_bits(), Relaxed);
    crate::config::set_veh_cam(model, crate::config::VehCamPreset { fov, seat_y, seat_z });
}

pub fn set_current_car_fov_deg(deg: f32) {
    save_current_veh_cam(deg, current_seat_y(), current_seat_z());
}

pub fn adjust_current_fov(delta_deg: f32) {
    set_current_car_fov_deg(current_car_fov_deg() + delta_deg);
}

pub fn adjust_current_seat_y(delta: f32) {
    save_current_veh_cam(raw_saved_car_fov(), current_seat_y() + delta, current_seat_z());
}

pub fn adjust_current_seat_z(delta: f32) {
    save_current_veh_cam(raw_saved_car_fov(), current_seat_y(), current_seat_z() + delta);
}

pub fn reset_current_fov() {
    // Clears this car's custom FOV override back to VODKA / Default Car FP FOV while keeping seat offsets.
    save_current_veh_cam(0.0, current_seat_y(), current_seat_z());
}

fn read_view_mode() -> Option<(*mut u32, u32)> {
    let base = TITLE_BASE.load(Relaxed);
    let size = TITLE_SIZE.load(Relaxed);
    if base == 0 || size <= GET_VIEW_STATE_FN || !FP_HOOKED.load(Relaxed) {
        return None;
    }
    unsafe {
        let get_vs: extern "C" fn() -> *mut u8 = std::mem::transmute(base + GET_VIEW_STATE_FN);
        let vs = get_vs();
        if !ptr_ok(vs as usize) {
            return None;
        }
        let mode_p = vs.add(VIEW_STATE_MODE_AT).cast::<u32>();
        Some((mode_p, mode_p.read_unaligned()))
    }
}

fn set_view_mode(want_fp: bool, reason: &str) {
    let Some((mode_p, cur)) = read_view_mode() else { return };
    let target = if want_fp {
        if cur != FIRST_PERSON_MODE {
            FP_SAVED_MODE.store(cur, Relaxed);
        }
        FIRST_PERSON_MODE
    } else {
        let saved = FP_SAVED_MODE.load(Relaxed);
        if saved == FIRST_PERSON_MODE { 1 } else { saved }
    };
    if cur != target {
        unsafe { mode_p.write_unaligned(target) };
        cam_log(&format!("camera: mode {cur} -> {target} ({reason})"));
    }
}

fn start_binoc_pulse() {
    let now = now_ms();
    let back = now + PULSE_OUT_DELAY_MS + PULSE_HOLD_MS;
    PULSE_OUT_MS.store(now + PULSE_OUT_DELAY_MS, Relaxed);
    PULSE_BACK_MS.store(back, Relaxed);
    PULSE_LOCK_CAM_UNTIL_MS.store(back + PULSE_SETTLE_MS, Relaxed);
    PULSE_QUIET_UNTIL_MS.store(back + PULSE_QUIET_MS, Relaxed);
    // Short ~275ms blink while FP matrix lock prevents any 3P flash before or after.
    crate::blink::show(PULSE_OUT_DELAY_MS + PULSE_HOLD_MS + 130);
    cam_log("camera: binoculars lowered, starting view pulse");
}

/// Returns true while a pulse is in progress.
fn tick_binoc_pulse() -> bool {
    let back = PULSE_BACK_MS.load(Relaxed);
    if back == 0 {
        return false;
    }
    // Num5 during a pulse cancels it, so the player's own choice wins.
    if TOGGLE_FP_REQ.load(Relaxed) {
        PULSE_OUT_MS.store(0, Relaxed);
        PULSE_BACK_MS.store(0, Relaxed);
        PULSE_LOCK_CAM_UNTIL_MS.store(0, Relaxed);
        return false;
    }
    let now = now_ms();
    let out = PULSE_OUT_MS.load(Relaxed);
    if out != 0 {
        if now >= out {
            PULSE_OUT_MS.store(0, Relaxed);
            set_view_mode(false, "binocular pulse out");
            // Measure the hold from the real switch, even after a long frame.
            let real_back = now + PULSE_HOLD_MS;
            PULSE_BACK_MS.store(real_back, Relaxed);
            PULSE_LOCK_CAM_UNTIL_MS.store(real_back + PULSE_SETTLE_MS, Relaxed);
        }
    } else if now >= back {
        PULSE_BACK_MS.store(0, Relaxed);
        set_view_mode(true, "binocular pulse back");
    }
    true
}

/// Single-owner view-mode state machine; call once per frame on the main game thread.
pub fn tick_view_mode() {
    if tick_binoc_pulse() {
        return;
    }
    let valid = VEH_VALID.load(Relaxed);
    let was_valid = LAST_VEH_FOR_MODE.swap(valid, Relaxed);
    let cfg = get_config();
    let in_fp_now = read_view_mode().is_some_and(|(_, cur)| cur == FIRST_PERSON_MODE);
    let bypass_runner = valid && (in_fp_now || cfg.cam_mode != CameraFollowMode::Off);
    BYPASS_RUNNER_AC.store(u8::from(bypass_runner), Relaxed);
    let cfg_mode = cfg.cam_mode as u32;
    let prev_cfg = LAST_CFG_MODE.swap(cfg_mode, Relaxed);

    if cfg.cam_mode != CameraFollowMode::FirstPerson && prev_cfg != u32::MAX && prev_cfg != cfg_mode {
        SAVED_3P_CFG_MODE.store(cfg_mode, Relaxed);
    }

    if TOGGLE_FP_REQ.swap(false, Relaxed) {
        if let Some((_, cur)) = read_view_mode() {
            let next_fp = cur != FIRST_PERSON_MODE;
            if next_fp && cfg.cam_mode != CameraFollowMode::FirstPerson {
                SAVED_3P_CFG_MODE.store(cfg_mode, Relaxed);
            }
            set_view_mode(next_fp, if valid { "num5 in-car" } else { "num5 on-foot" });
            if valid && next_fp {
                request_recenter();
            }
            let next_mode = if next_fp {
                CameraFollowMode::FirstPerson
            } else {
                mode_from_u32(SAVED_3P_CFG_MODE.load(Relaxed))
            };
            LAST_CFG_MODE.store(next_mode as u32, Relaxed);
            crate::config::update_config(|c| c.cam_mode = next_mode);
        }
        return;
    }

    if valid && !was_valid {
        if cfg.cam_mode == CameraFollowMode::FirstPerson {
            set_view_mode(true, "vehicle entry");
        } else if read_view_mode().is_some_and(|(_, cur)| cur == FIRST_PERSON_MODE) {
            SAVED_3P_CFG_MODE.store(cfg_mode, Relaxed);
            LAST_CFG_MODE.store(CameraFollowMode::FirstPerson as u32, Relaxed);
            crate::config::update_config(|c| c.cam_mode = CameraFollowMode::FirstPerson);
        }
        return;
    }

    if valid && prev_cfg != u32::MAX && prev_cfg != cfg_mode {
        if cfg.cam_mode == CameraFollowMode::FirstPerson {
            set_view_mode(true, "f8 menu");
            request_recenter();
        } else if prev_cfg == CameraFollowMode::FirstPerson as u32 {
            set_view_mode(false, "f8 menu");
        }
    }
}

unsafe extern "C" fn hook_cam_update(ac: *mut u8, flag: u64) {
    let orig: unsafe extern "C" fn(*mut u8, u64) = unsafe { std::mem::transmute(ORIG_CAM_UPDATE) };
    unsafe { orig(ac, flag) };

    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    let valid = VEH_VALID.load(Relaxed);
    if !valid || !ptr_ok(ac as usize) {
        HAS_SMOOTH_H.store(false, Relaxed);
        return;
    }

    if LAST_AC_PTR.swap(ac as usize, Relaxed) != ac as usize {
        HAS_SMOOTH_H.store(false, Relaxed);
    }

    let cfg = get_config();
    let in_fp = read_view_mode().is_some_and(|(_, cur)| cur == FIRST_PERSON_MODE);
    let now = now_ms();

    unsafe {
        let h_ptr = *((ac.add(0xD8)) as *const *mut f32);
        let p_ptr = *((ac.add(0xE0)) as *const *const f32);
        if !ptr_ok(h_ptr as usize) || !ptr_ok(p_ptr as usize) {
            return;
        }
        // Always read post-`orig` heading so user mouse/stick panning applied by GTA is seen immediately.
        let cur_h = h_ptr.read_unaligned();
        let cur_p = p_ptr.read_unaligned();
        if !cur_h.is_finite() || !cur_p.is_finite() {
            return;
        }

        let (fwd_x, fwd_y) = read_live_car_fwd();
        if (fwd_x * fwd_x + fwd_y * fwd_y) < 1e-4 {
            return;
        }
        let car_h = (-fwd_x).atan2(fwd_y);
        if !car_h.is_finite() {
            return;
        }

        let write_ac_heading = |h: f32| {
            if !h.is_finite() {
                return;
            }
            h_ptr.write_unaligned(h);
            let out_ptr = *((ac.add(0xE8)) as *const *mut [f32; 4]);
            if ptr_ok(out_ptr as usize) {
                out_ptr.write_unaligned([h, cur_p, 0.0, 0.0]);
            }
            (ac.add(0xF0) as *mut [f32; 4]).write_unaligned([h, cur_p, 0.0, 0.0]);
            (ac.add(0x80) as *mut f32).write_unaligned(h);
            (ac.add(0x90) as *mut f32).write_unaligned(h);
        };

        // Freeze camera heading & pitch while the F8 menu is open so moving the mouse cursor
        // to click sliders or drag the HUD never spins the in-game camera.
        if crate::menu::MENU_OPEN.load(Relaxed) {
            let (lh, lp) = if !MENU_LOCK_ACTIVE.swap(true, Relaxed) {
                MENU_LOCK_H_BITS.store(cur_h.to_bits(), Relaxed);
                MENU_LOCK_P_BITS.store(cur_p.to_bits(), Relaxed);
                (cur_h, cur_p)
            } else {
                (
                    finite_or(f32::from_bits(MENU_LOCK_H_BITS.load(Relaxed)), cur_h),
                    finite_or(f32::from_bits(MENU_LOCK_P_BITS.load(Relaxed)), cur_p),
                )
            };
            p_ptr.cast_mut().write_unaligned(lp);
            h_ptr.write_unaligned(lh);
            let out_ptr = *((ac.add(0xE8)) as *const *mut [f32; 4]);
            if ptr_ok(out_ptr as usize) {
                out_ptr.write_unaligned([lh, lp, 0.0, 0.0]);
            }
            (ac.add(0xF0) as *mut [f32; 4]).write_unaligned([lh, lp, 0.0, 0.0]);
            (ac.add(0x80) as *mut f32).write_unaligned(lh);
            (ac.add(0x90) as *mut f32).write_unaligned(lh);
            return;
        } else {
            MENU_LOCK_ACTIVE.store(false, Relaxed);
        }

        if (flag & 0xFF) != 0 || BINOC_ZOOMING.load(Relaxed) {
            HAS_SMOOTH_H.store(false, Relaxed);
            FP_HAS_REL.store(false, Relaxed);
            return;
        }
        let pad_rx = finite_or(f32::from_bits(PAD_LOOK_X_BITS.load(Relaxed)), 0.0);
        if GetAsyncKeyState(0x43) < 0 || GetAsyncKeyState(0x02) < 0 || pad_rx.abs() > 0.15 {
            RECENTER_UNTIL_MS.store(0, Relaxed);
            USER_ORBIT_UNTIL_MS.store(now + 750, Relaxed);
            MOUSE_ORBIT_STREAK.store(0, Relaxed);
            HAS_SMOOTH_H.store(false, Relaxed);
            FP_NEEDS_CENTER.store(true, Relaxed);
            FP_HAS_REL.store(false, Relaxed);
            return;
        }
        if !in_fp && cfg.cam_mode == CameraFollowMode::Off {
            HAS_SMOOTH_H.store(false, Relaxed);
            return;
        }

        if now < RECENTER_UNTIL_MS.load(Relaxed) {
            write_ac_heading(car_h);
            SMOOTH_H_BITS.store(car_h.to_bits(), Relaxed);
            PREV_CAR_H_BITS.store(car_h.to_bits(), Relaxed);
            HAS_SMOOTH_H.store(true, Relaxed);
            FP_NEEDS_CENTER.store(false, Relaxed);
            FP_PREV_REL_BITS.store(0.0f32.to_bits(), Relaxed);
            FP_HAS_REL.store(true, Relaxed);
            return;
        }

        let prev_ms = LAST_FRAME_MS.swap(now, Relaxed);
        let dt = if prev_ms == 0 {
            0.016
        } else {
            ((now.saturating_sub(prev_ms)) as f32 / 1000.0).clamp(0.001, 0.10)
        };

        let vel_x = finite_or(f32::from_bits(VEL_X_BITS.load(Relaxed)), 0.0);
        let vel_y = finite_or(f32::from_bits(VEL_Y_BITS.load(Relaxed)), 0.0);
        let speed = finite_or(f32::from_bits(SPEED_BITS.load(Relaxed)), 0.0);
        let v_fwd = finite_or(f32::from_bits(FP_VFWD_BITS.load(Relaxed)), 0.0);
        let steer = finite_or(f32::from_bits(STEER_BITS.load(Relaxed)), 0.0);
        let vel_h = (-vel_x).atan2(vel_y);
        let forward_dot = fwd_x * vel_x + fwd_y * vel_y;

        let glance = GLANCE_DIR.load(Relaxed);
        let auto_rev = auto_rev_engaged(cfg.auto_reverse_cam);

        // First-Person latch-and-release auto-center:
        // Stay 100% hands-off (`0` writes to `ac + 0xD8`, matching Gorys's baseline) whenever
        // already centered so GTA's native 1:1 cockpit lock never fights physics/camera tick skew;
        // arm only when the player actually pans off-center, smoothly glide back, and disarm.
        if in_fp {
            HAS_SMOOTH_H.store(false, Relaxed);
            let rel_h = wrap_angle(cur_h - car_h);

            if FP_HAS_REL.load(Relaxed) {
                let prev_rel = f32::from_bits(FP_PREV_REL_BITS.load(Relaxed));
                let d_rel = wrap_angle(rel_h - prev_rel).abs();
                let thresh = 0.038 + dt * 0.50;
                if glance == 0 && !auto_rev && d_rel > thresh {
                    let streak = MOUSE_ORBIT_STREAK.fetch_add(1, Relaxed) + 1;
                    if streak >= 2 || d_rel > 0.095 {
                        MOUSE_ORBIT_STREAK.store(0, Relaxed);
                        USER_ORBIT_UNTIL_MS.store(now + 750, Relaxed);
                        FP_NEEDS_CENTER.store(true, Relaxed);
                        FP_PREV_REL_BITS.store(rel_h.to_bits(), Relaxed);
                        return;
                    }
                } else {
                    MOUSE_ORBIT_STREAK.store(0, Relaxed);
                }
            } else {
                MOUSE_ORBIT_STREAK.store(0, Relaxed);
                FP_HAS_REL.store(true, Relaxed);
            }

            if cfg.cam_mode == CameraFollowMode::Off || now < USER_ORBIT_UNTIL_MS.load(Relaxed) {
                if rel_h.abs() > 0.025 {
                    FP_NEEDS_CENTER.store(true, Relaxed);
                }
                FP_PREV_REL_BITS.store(rel_h.to_bits(), Relaxed);
                return;
            }

            if rel_h.abs() > 0.095 || auto_rev {
                FP_NEEDS_CENTER.store(true, Relaxed);
            }

            if !FP_NEEDS_CENTER.load(Relaxed) {
                FP_PREV_REL_BITS.store(rel_h.to_bits(), Relaxed);
                return;
            }

            let driving_fwd = speed > 1.0 && v_fwd > 0.45;
            if !driving_fwd && !auto_rev {
                FP_PREV_REL_BITS.store(rel_h.to_bits(), Relaxed);
                return;
            }

            let err = -rel_h;
            if err.abs() < 0.012 {
                write_ac_heading(car_h);
                if !auto_rev {
                    FP_NEEDS_CENTER.store(false, Relaxed);
                }
                FP_PREV_REL_BITS.store(0.0f32.to_bits(), Relaxed);
                return;
            }

            let rate = if auto_rev { 4.2 } else { 2.6 * cfg.cam_follow.clamp(0.1, 2.0) };
            let alpha = exp_alpha(dt, rate).clamp(0.01, 0.22);
            let max_step = dt * if auto_rev { 3.4 } else { 2.2 * cfg.cam_follow.clamp(0.5, 2.0) };
            let step = (err * alpha).clamp(-max_step, max_step);
            let new_h = wrap_angle(cur_h + step);
            let new_rel = wrap_angle(new_h - car_h);

            FP_PREV_REL_BITS.store(new_rel.to_bits(), Relaxed);
            write_ac_heading(new_h);
            return;
        }

        if cfg.cam_mode == CameraFollowMode::Off || now < USER_ORBIT_UNTIL_MS.load(Relaxed) {
            HAS_SMOOTH_H.store(false, Relaxed);
            return;
        }

        // Third-Person mouse-look detection:
        let base_h = if HAS_SMOOTH_H.load(Relaxed) {
            let prev_h = f32::from_bits(SMOOTH_H_BITS.load(Relaxed));
            let prev_car_h = f32::from_bits(PREV_CAR_H_BITS.load(Relaxed));
            let d_car = wrap_angle(car_h - prev_car_h);
            let diff_world = wrap_angle(cur_h - prev_h).abs();
            let diff_rel = wrap_angle(cur_h - (prev_h + d_car)).abs();
            let thresh = 0.035 + dt * 0.50;
            if glance == 0 && !auto_rev && diff_world > thresh && diff_rel > thresh {
                let streak = MOUSE_ORBIT_STREAK.fetch_add(1, Relaxed) + 1;
                if streak >= 2 || diff_rel > 0.09 {
                    MOUSE_ORBIT_STREAK.store(0, Relaxed);
                    USER_ORBIT_UNTIL_MS.store(now + 750, Relaxed);
                    HAS_SMOOTH_H.store(false, Relaxed);
                    return;
                }
            } else {
                MOUSE_ORBIT_STREAK.store(0, Relaxed);
            }
            prev_h
        } else {
            MOUSE_ORBIT_STREAK.store(0, Relaxed);
            cur_h
        };

        // Third-Person Chase / DriftApex heading target
        let mut target_h = car_h;
        if glance == 2 || auto_rev {
            target_h = wrap_angle(car_h + std::f32::consts::PI);
        } else if glance == -1 {
            target_h = wrap_angle(car_h + 1.25);
        } else if glance == 1 {
            target_h = wrap_angle(car_h - 1.25);
        } else if speed > 8.0 && forward_dot > 4.0 && vel_h.is_finite() {
            let fwd_ratio = (forward_dot / speed).clamp(0.0, 1.0);
            let max_blend = match cfg.cam_mode {
                CameraFollowMode::Chase => 0.12,
                CameraFollowMode::DriftApex => 0.15,
                CameraFollowMode::Off | CameraFollowMode::FirstPerson => 0.0,
            };
            let vel_blend = ((speed - 8.0) / 14.0).clamp(0.0, 1.0) * fwd_ratio * max_blend;
            let slip_h = wrap_angle(vel_h - car_h).clamp(-0.45, 0.45);
            target_h = wrap_angle(car_h + slip_h * vel_blend);
        }

        if cfg.cam_mode == CameraFollowMode::DriftApex {
            let prev_s = finite_or(f32::from_bits(STEER_SMOOTH_BITS.load(Relaxed)), 0.0);
            let s_alpha = exp_alpha(dt, 3.2);
            let smooth_s = prev_s + (steer - prev_s) * s_alpha;
            STEER_SMOOTH_BITS.store(smooth_s.to_bits(), Relaxed);
            let apex_rad = cfg.cam_apex.clamp(0.0, 40.0).to_radians();
            let speed_scale = ((speed - 2.5) / 10.0).clamp(0.0, 1.0);
            target_h = wrap_angle(target_h - smooth_s * apex_rad * speed_scale);
        }

        let alpha = exp_alpha(dt, 2.8 * cfg.cam_follow.clamp(0.1, 2.0)).clamp(0.01, 0.24);
        let max_step = dt * 2.4;
        let step = (wrap_angle(target_h - base_h) * alpha).clamp(-max_step, max_step);
        let new_h = wrap_angle(base_h + step);

        SMOOTH_H_BITS.store(new_h.to_bits(), Relaxed);
        PREV_CAR_H_BITS.store(car_h.to_bits(), Relaxed);
        HAS_SMOOTH_H.store(true, Relaxed);
        write_ac_heading(new_h);
    }
    }));
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = dot3(v, v).sqrt();
    if l.is_finite() && l > 1e-5 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

#[inline]
fn rot_axis(v: [f32; 3], axis: [f32; 3], angle: f32) -> [f32; 3] {
    let (s, c) = angle.sin_cos();
    let d = dot3(axis, v);
    let cr = [
        axis[1] * v[2] - axis[2] * v[1],
        axis[2] * v[0] - axis[0] * v[2],
        axis[0] * v[1] - axis[1] * v[0],
    ];
    [
        v[0] * c + cr[0] * s + axis[0] * d * (1.0 - c),
        v[1] * c + cr[1] * s + axis[1] * d * (1.0 - c),
        v[2] * c + cr[2] * s + axis[2] * d * (1.0 - c),
    ]
}

unsafe extern "C" fn on_cam_finalize(cam: *mut u8, focal: *mut f32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    if !ptr_ok(cam as usize) {
        return;
    }

    let zoom_x = unsafe { cam.add(CAM_ZOOM_X_AT).cast::<f32>().read_unaligned() };
    let lens = if !focal.is_null() {
        unsafe { focal.read_unaligned() }
    } else {
        0.0
    };

    let now = now_ms();
    // Freeze the last First-Person eye matrix throughout the 2 -> 0 -> 2 pulse + settle window
    // so Third Person never flashes even for a single frame.
    if now < PULSE_LOCK_CAM_UNTIL_MS.load(Relaxed) && FP_LAST_CAM_VALID.load(Relaxed) {
        unsafe {
            let offs = [CAM_RIGHT_AT, CAM_FWD_AT, CAM_UP_AT, CAM_POS_AT];
            for (i, off) in offs.iter().enumerate() {
                let p = cam.add(*off).cast::<f32>();
                let x = f32::from_bits(FP_LAST_CAM_MAT[i * 3].load(Relaxed));
                let y = f32::from_bits(FP_LAST_CAM_MAT[i * 3 + 1].load(Relaxed));
                let z = f32::from_bits(FP_LAST_CAM_MAT[i * 3 + 2].load(Relaxed));
                if x.is_finite() && y.is_finite() && z.is_finite() {
                    p.write_unaligned(x);
                    p.add(1).write_unaligned(y);
                    p.add(2).write_unaligned(z);
                }
            }
        }
        return;
    }

    let valid = VEH_VALID.load(Relaxed);
    let in_fp = read_view_mode().is_some_and(|(_, cur)| cur == FIRST_PERSON_MODE);
    if !in_fp {
        FP_READY_FOR_BINOC.store(false, Relaxed);
        BINOC_ZOOMING.store(false, Relaxed);
        return;
    }

    // Arm binocular detection only after seeing at least one unzoomed FP frame (lens < 42.0),
    // preventing startup 3P lens (54.125) from false-triggering a pulse.
    if lens.is_finite() && lens > 1.0 && lens < 42.0 {
        FP_READY_FOR_BINOC.store(true, Relaxed);
        unsafe {
            let offs = [CAM_RIGHT_AT, CAM_FWD_AT, CAM_UP_AT, CAM_POS_AT];
            let mut all_ok = true;
            let mut vals = [0u32; 12];
            for (i, off) in offs.iter().enumerate() {
                let p = cam.add(*off).cast::<f32>();
                let (x, y, z) = (p.read_unaligned(), p.add(1).read_unaligned(), p.add(2).read_unaligned());
                if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                    all_ok = false;
                    break;
                }
                vals[i * 3] = x.to_bits();
                vals[i * 3 + 1] = y.to_bits();
                vals[i * 3 + 2] = z.to_bits();
            }
            if all_ok {
                for (dst, v) in FP_LAST_CAM_MAT.iter().zip(vals) {
                    dst.store(v, Relaxed);
                }
                FP_LAST_CAM_VALID.store(true, Relaxed);
            }
        }
    }

    // Read-only binocular detection: leave binoculars completely untouched so they never crash.
    let was_binoc = BINOC_ZOOMING.load(Relaxed);
    let quiet = now < PULSE_QUIET_UNTIL_MS.load(Relaxed);
    let binoc_zooming = !quiet
        && FP_READY_FOR_BINOC.load(Relaxed)
        && lens.is_finite()
        && if was_binoc { lens > 36.0 } else { lens >= 48.0 };
    if binoc_zooming {
        BINOC_ZOOMING.store(true, Relaxed);
        return;
    } else if was_binoc {
        BINOC_ZOOMING.store(false, Relaxed);
        start_binoc_pulse();
        return;
    }

    // Never apply First-Person vehicle seat, roll, or FOV transforms when on foot.
    if !valid {
        return;
    }

    let cfg = get_config();
    let prev_fin_ms = LAST_FP_FIN_MS.swap(now, Relaxed);
    let dt = if prev_fin_ms == 0 {
        0.016
    } else {
        ((now.saturating_sub(prev_fin_ms)) as f32 / 1000.0).clamp(0.001, 0.10)
    };

    unsafe {
        let read_v3 = |off: usize| -> [f32; 3] {
            let p = cam.add(off).cast::<f32>();
            [p.read_unaligned(), p.add(1).read_unaligned(), p.add(2).read_unaligned()]
        };
        let write_v3 = |off: usize, v: [f32; 3]| {
            let p = cam.add(off).cast::<f32>();
            p.write_unaligned(v[0]);
            p.add(1).write_unaligned(v[1]);
            p.add(2).write_unaligned(v[2]);
        };

        let right = read_v3(CAM_RIGHT_AT);
        let fwd = read_v3(CAM_FWD_AT);
        let up = read_v3(CAM_UP_AT);
        let pos = read_v3(CAM_POS_AT);
        if !right.iter().all(|x| x.is_finite())
            || !fwd.iter().all(|x| x.is_finite())
            || !up.iter().all(|x| x.is_finite())
            || !pos.iter().all(|x| x.is_finite())
        {
            return;
        }

        // Ignore secondary render passes (e.g., GTA VI's live 3D interior rearview mirror pass,
        // whose `lens` is outside normal cockpit range or whose `up` / handedness is mirrored)
        // so mirror renders never overwrite cockpit transforms!
        let cross_rf = [
            right[1] * fwd[2] - right[2] * fwd[1],
            right[2] * fwd[0] - right[0] * fwd[2],
            right[0] * fwd[1] - right[1] * fwd[0],
        ];
        // Right-handed cockpit basis has `right × fwd = +up` (`dot > 0.5`); rejects mirrored passes.
        if dot3(cross_rf, up) < 0.5 || up[2] < -0.2 {
            return;
        }

        let zoom_by_x = zoom_x.is_finite() && (0.05..0.95).contains(&zoom_x);

        // Freeze the rendered cockpit eye matrix while F8 is open so moving the mouse cursor
        // or bumping a stick never rotates the view while dragging the HUD, while still updating
        // `focal` live when adjusting FP Car FOV sliders in F8.
        if crate::menu::MENU_OPEN.load(Relaxed) && MENU_CAM_LOCKED.load(Relaxed) {
            let ld = |base: usize| -> [f32; 3] {
                [
                    f32::from_bits(MENU_CAM_MAT[base].load(Relaxed)),
                    f32::from_bits(MENU_CAM_MAT[base + 1].load(Relaxed)),
                    f32::from_bits(MENU_CAM_MAT[base + 2].load(Relaxed)),
                ]
            };
            let (lr, lf, lu, lp) = (ld(0), ld(3), ld(6), ld(9));
            if lr.iter().all(|v| v.is_finite())
                && lf.iter().all(|v| v.is_finite())
                && lu.iter().all(|v| v.is_finite())
                && lp.iter().all(|v| v.is_finite())
            {
                write_v3(CAM_RIGHT_AT, lr);
                write_v3(CAM_FWD_AT, lf);
                write_v3(CAM_UP_AT, lu);
                write_v3(CAM_POS_AT, lp);
            }
            if !focal.is_null() && !zoom_by_x && !(lens.is_finite() && lens > 36.0) {
                let (runner_deg, _) = crate::config::runner_fp_fov();
                let car_deg = current_car_fov_deg();
                let runner_tan = (runner_deg.clamp(50.0, 140.0).to_radians() * 0.5).tan();
                let car_tan = (car_deg.clamp(50.0, 140.0).to_radians() * 0.5).tan();
                let base_fov = if runner_tan > 1e-3 && car_tan.is_finite() {
                    (car_tan / runner_tan).clamp(0.45, 2.40)
                } else {
                    1.0
                };
                let spd = finite_or(f32::from_bits(SPEED_BITS.load(Relaxed)), 0.0);
                let boost = finite_or(cfg.fp_fov_boost, 0.15).clamp(0.0, 0.30);
                let fov_scale = base_fov * (1.0 + (spd / 45.0).clamp(0.0, 1.0) * boost);
                FP_FOV_BITS.store(fov_scale.to_bits(), Relaxed);
                if lens.is_finite() && lens.abs() > 1e-3 && fov_scale > 0.35 {
                    focal.write_unaligned(lens / fov_scale);
                }
            }
            return;
        } else if !crate::menu::MENU_OPEN.load(Relaxed) {
            MENU_CAM_LOCKED.store(false, Relaxed);
        }

        let aiming = zoom_by_x
            || GetAsyncKeyState(0x43) < 0
            || GetAsyncKeyState(0x02) < 0;
        if aiming {
            return;
        }

        let speed = finite_or(f32::from_bits(SPEED_BITS.load(Relaxed)), 0.0);
        let steer = finite_or(f32::from_bits(STEER_BITS.load(Relaxed)), 0.0);
        let v_fwd = finite_or(f32::from_bits(FP_VFWD_BITS.load(Relaxed)), 0.0);
        let v_lat = finite_or(f32::from_bits(FP_VLAT_BITS.load(Relaxed)), 0.0);
        let yaw_rate = finite_or(f32::from_bits(FP_YAW_BITS.load(Relaxed)), 0.0);
        let gas = finite_or(f32::from_bits(FP_GAS_BITS.load(Relaxed)), 0.0);
        let brake = finite_or(f32::from_bits(FP_BRAKE_BITS.load(Relaxed)), 0.0);

        let scale = finite_or(cfg.cam_follow, 1.0).clamp(0.1, 2.0);
        let spd_t = ((speed - 2.0) / 14.0).clamp(0.0, 1.0);
        // Deadzone normal straight-line micro-slip (< 0.08 rad / ~4.6 deg) and micro yaw-rate
        // so suspension rock and lane-keeping taps never wobble or tug the cockpit camera.
        let raw_slip = if speed > 4.5 && v_fwd > 2.5 {
            (-v_lat).atan2(v_fwd.abs().max(5.0)).clamp(-0.55, 0.55)
        } else {
            0.0
        };
        const SLIP_DZ: f32 = 0.08;
        let drift_slip = if raw_slip.abs() <= SLIP_DZ {
            0.0
        } else {
            raw_slip.signum() * ((raw_slip.abs() - SLIP_DZ) * (0.55 / (0.55 - SLIP_DZ))).min(0.55)
        };
        const YAW_DZ: f32 = 0.06;
        let clean_yaw_rate = if yaw_rate.abs() <= YAW_DZ {
            0.0
        } else {
            yaw_rate - yaw_rate.signum() * YAW_DZ
        };

        let (car_fx, car_fy) = read_live_car_fwd();
        let car_len = (car_fx * car_fx + car_fy * car_fy).sqrt();
        let look_off = if car_len > 0.01 && (fwd[0] * fwd[0] + fwd[1] * fwd[1]) > 0.01 {
            let car_h = (-car_fx).atan2(car_fy);
            let cam_h = (-fwd[0]).atan2(fwd[1]);
            wrap_angle(cam_h - car_h).abs()
        } else {
            0.0
        };
        // Use 100% render-interpolated `fwd`/`right` when looking straight ahead (matching Gorys's
        // baseline with zero physics-vs-render tick jitter), blending into chassis-projected
        // `car_fwd`/`car_right` only as you turn your head sideways past ~4.6 deg.
        let (car_fwd, car_right) = if car_len > 0.01 && look_off > 0.08 {
            let flat_f = [car_fx / car_len, car_fy / car_len, 0.0];
            let f_dot_u = dot3(flat_f, up);
            let cf = norm3([
                flat_f[0] - up[0] * f_dot_u,
                flat_f[1] - up[1] * f_dot_u,
                flat_f[2] - up[2] * f_dot_u,
            ]);
            let cr = norm3([
                cf[1] * up[2] - cf[2] * up[1],
                cf[2] * up[0] - cf[0] * up[2],
                cf[0] * up[1] - cf[1] * up[0],
            ]);
            let bt = ((look_off - 0.08) / 0.27).clamp(0.0, 1.0);
            (
                norm3([
                    fwd[0] * (1.0 - bt) + cf[0] * bt,
                    fwd[1] * (1.0 - bt) + cf[1] * bt,
                    fwd[2] * (1.0 - bt) + cf[2] * bt,
                ]),
                norm3([
                    right[0] * (1.0 - bt) + cr[0] * bt,
                    right[1] * (1.0 - bt) + cr[1] * bt,
                    right[2] * (1.0 - bt) + cr[2] * bt,
                ]),
            )
        } else {
            (fwd, right)
        };

        // Smooth angular fade (no abrupt 1->0->1 snap on orbit timer edges).
        let center_w = if cfg.cam_mode == CameraFollowMode::Off {
            0.0
        } else {
            1.0 - ((look_off - 0.18) / 0.42).clamp(0.0, 1.0)
        };

        let glance = GLANCE_DIR.load(Relaxed);
        let auto_rev = auto_rev_engaged(cfg.auto_reverse_cam);
        let glance_target = if glance == 2 || auto_rev {
            std::f32::consts::PI
        } else if glance == -1 {
            1.26
        } else if glance == 1 {
            -1.26
        } else {
            0.0
        };
        let prev_g = finite_or(f32::from_bits(GLANCE_SMOOTH_BITS.load(Relaxed)), 0.0);
        let g_alpha = exp_alpha(dt, if glance != 0 { 16.0 } else { 6.5 });
        let glance_yaw = prev_g + (glance_target - prev_g) * g_alpha;
        GLANCE_SMOOTH_BITS.store(glance_yaw.to_bits(), Relaxed);

        let target_yaw = if glance_target.abs() > 0.1 {
            0.0
        } else {
            ((-steer * 0.22) + drift_slip * 0.36) * spd_t * scale * center_w
        };
        let prev_yaw = finite_or(f32::from_bits(FP_YAW_OFF_BITS.load(Relaxed)), 0.0);
        // Time constants matched to Gorys's baseline `0.12 / 0.10 / 0.08` feel at ~30 FPS.
        let a_fast = exp_alpha(dt, 3.8);
        let a_med = exp_alpha(dt, 3.2);
        let a_seat = exp_alpha(dt, 2.5);

        let yaw_off = (prev_yaw + (target_yaw - prev_yaw) * a_fast).clamp(-0.42, 0.42);
        FP_YAW_OFF_BITS.store(yaw_off.to_bits(), Relaxed);
        let total_yaw = yaw_off + glance_yaw;

        let target_roll = (-clean_yaw_rate * 0.045 * spd_t * scale * center_w).clamp(-0.075, 0.075);
        let prev_roll = finite_or(f32::from_bits(FP_ROLL_OFF_BITS.load(Relaxed)), 0.0);
        let roll_off = prev_roll + (target_roll - prev_roll) * a_med;
        FP_ROLL_OFF_BITS.store(roll_off.to_bits(), Relaxed);

        let target_surge = ((brake * 0.032 - gas * 0.024) * spd_t * scale * center_w).clamp(-0.04, 0.04);
        let prev_surge = finite_or(f32::from_bits(FP_SURGE_OFF_BITS.load(Relaxed)), 0.0);
        let surge = prev_surge + (target_surge - prev_surge) * a_med;
        FP_SURGE_OFF_BITS.store(surge.to_bits(), Relaxed);

        let target_sway = (clean_yaw_rate * 0.018 * spd_t * scale * center_w).clamp(-0.03, 0.03);
        let prev_sway = finite_or(f32::from_bits(FP_SWAY_OFF_BITS.load(Relaxed)), 0.0);
        let sway = prev_sway + (target_sway - prev_sway) * a_med;
        FP_SWAY_OFF_BITS.store(sway.to_bits(), Relaxed);

        // Rotate around the camera's car-aligned `up` axis (like baseline `camera (1).rs`)
        // so hills, banked corners, and 180-deg reverse look stay level with the cockpit.
        let fwd_yawed = norm3(rot_axis(fwd, up, total_yaw));
        let right_yawed = norm3(rot_axis(right, up, total_yaw));
        let new_fwd = fwd_yawed;
        let new_right = norm3(rot_axis(right_yawed, new_fwd, roll_off));
        let new_up = norm3(rot_axis(up, new_fwd, roll_off));

        let target_sy = current_seat_y();
        let prev_sy = finite_or(f32::from_bits(FP_SEAT_Y_SMOOTH_BITS.load(Relaxed)), target_sy);
        let seat_y = prev_sy + (target_sy - prev_sy) * a_seat;
        FP_SEAT_Y_SMOOTH_BITS.store(seat_y.to_bits(), Relaxed);

        let target_sz = current_seat_z();
        let prev_sz = finite_or(f32::from_bits(FP_SEAT_Z_SMOOTH_BITS.load(Relaxed)), target_sz);
        let seat_z = prev_sz + (target_sz - prev_sz) * a_seat;
        FP_SEAT_Z_SMOOTH_BITS.store(seat_z.to_bits(), Relaxed);

        let new_pos = [
            pos[0] + car_fwd[0] * (surge + seat_y) + car_right[0] * sway + up[0] * seat_z,
            pos[1] + car_fwd[1] * (surge + seat_y) + car_right[1] * sway + up[1] * seat_z,
            pos[2] + car_fwd[2] * (surge + seat_y) + car_right[2] * sway + up[2] * seat_z,
        ];

        if new_right.iter().all(|x| x.is_finite())
            && new_fwd.iter().all(|x| x.is_finite())
            && new_up.iter().all(|x| x.is_finite())
            && new_pos.iter().all(|x| x.is_finite())
        {
            write_v3(CAM_RIGHT_AT, new_right);
            write_v3(CAM_FWD_AT, new_fwd);
            write_v3(CAM_UP_AT, new_up);
            write_v3(CAM_POS_AT, new_pos);

            for (i, v) in [new_right, new_fwd, new_up, new_pos].iter().enumerate() {
                MENU_CAM_MAT[i * 3].store(v[0].to_bits(), Relaxed);
                MENU_CAM_MAT[i * 3 + 1].store(v[1].to_bits(), Relaxed);
                MENU_CAM_MAT[i * 3 + 2].store(v[2].to_bits(), Relaxed);
            }
            if crate::menu::MENU_OPEN.load(Relaxed) {
                MENU_CAM_LOCKED.store(true, Relaxed);
            }
        }

        if !aiming && !focal.is_null() {
            let (runner_deg, _) = crate::config::runner_fp_fov();
            let car_deg = current_car_fov_deg();
            let runner_tan = (runner_deg.clamp(50.0, 140.0).to_radians() * 0.5).tan();
            let car_tan = (car_deg.clamp(50.0, 140.0).to_radians() * 0.5).tan();
            let base_fov = if runner_tan > 1e-3 && car_tan.is_finite() {
                (car_tan / runner_tan).clamp(0.45, 2.40)
            } else {
                1.0
            };
            let boost = finite_or(cfg.fp_fov_boost, 0.15).clamp(0.0, 0.30);
            let target_fov = base_fov * (1.0 + (speed / 45.0).clamp(0.0, 1.0) * boost);
            let prev_fov = finite_or(f32::from_bits(FP_FOV_BITS.load(Relaxed)), target_fov);
            let fov_scale = prev_fov + (target_fov - prev_fov) * a_seat;
            FP_FOV_BITS.store(fov_scale.to_bits(), Relaxed);
            if lens.is_finite() && lens.abs() > 1e-3 && fov_scale > 0.35 {
                focal.write_unaligned(lens / fov_scale);
            }
        }
    }
    }));
}

fn alloc_near(near: usize) -> Option<*mut u8> {
    let lo = near.saturating_sub(0x7000_0000);
    let hi = near.saturating_add(0x7000_0000).min(0x0000_7fff_f000_0000);
    let mut addr = lo.max(0x1000_0000);
    let mut mbi = MEMORY_BASIC_INFORMATION::default();
    while addr < hi {
        let queried = unsafe {
            VirtualQuery(
                Some(addr as *const c_void),
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if queried == 0 {
            break;
        }
        if mbi.State == MEM_FREE && mbi.RegionSize >= 0x1000 {
            let aligned = ((mbi.BaseAddress as usize) + 0xFFFF) & !0xFFFF;
            if aligned >= lo && aligned < hi {
                let p = unsafe {
                    VirtualAlloc(
                        Some(aligned as *const c_void),
                        4096,
                        MEM_RESERVE | MEM_COMMIT,
                        PAGE_READWRITE,
                    )
                };
                if !p.is_null() {
                    return Some(p.cast::<u8>());
                }
            }
        }
        let next = (mbi.BaseAddress as usize).saturating_add(mbi.RegionSize);
        if next <= addr {
            break;
        }
        addr = next;
    }
    None
}

fn install_fp_hook(base: usize, size: usize) {
    if FP_HOOKED.load(Relaxed) || base == 0 {
        return;
    }
    let min_req = CAM_FINALIZE_CALL_SITE
        .saturating_add(5)
        .max(CAM_FINALIZE_CALL_TARGET.saturating_add(16))
        .max(GET_VIEW_STATE_FN.saturating_add(16));
    if size < min_req {
        cam_log(&format!("camera: module size {size:#x} < {min_req:#x}, skipping fp hook"));
        return;
    }

    let site = base + CAM_FINALIZE_CALL_SITE;
    let target = base + CAM_FINALIZE_CALL_TARGET;
    let current = unsafe { std::slice::from_raw_parts(site as *const u8, 5) };
    if current != CAM_FINALIZE_CALL_BYTES {
        cam_log("camera: fp cam_finalize call bytes mismatch (skipping)");
        return;
    }
    let Some(page) = alloc_near(site) else {
        cam_log(&format!("camera: fp alloc_near failed for {site:#x}"));
        return;
    };
    let mut c = Vec::with_capacity(192);
    c.extend([0x9c, 0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53]);
    c.extend([0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00]);
    for x in 0..6u8 {
        c.extend([0xf3, 0x0f, 0x7f, 0x44 | (x << 3), 0x24, 0x20 + 0x10 * x]);
    }
    c.extend([0x48, 0x89, 0xf1, 0x48, 0x8d, 0x54, 0x24, 0x20]);
    c.extend([0x48, 0xb8]);
    c.extend((on_cam_finalize as *const () as usize as u64).to_le_bytes());
    c.extend([0xff, 0xd0]);
    for x in 0..6u8 {
        c.extend([0xf3, 0x0f, 0x6f, 0x44 | (x << 3), 0x24, 0x20 + 0x10 * x]);
    }
    c.extend([0x48, 0x81, 0xc4, 0x88, 0x00, 0x00, 0x00]);
    c.extend([0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58, 0x9d]);
    c.extend([0xff, 0x25, 0x00, 0x00, 0x00, 0x00]);
    c.extend((target as u64).to_le_bytes());

    let rel = (page as isize) - ((site + 5) as isize);
    let Ok(rel32) = i32::try_from(rel) else { return };
    let mut patch = [0xe8u8, 0, 0, 0, 0];
    patch[1..5].copy_from_slice(&rel32.to_le_bytes());

    unsafe {
        std::ptr::copy_nonoverlapping(c.as_ptr(), page, c.len());
        let mut old = windows::Win32::System::Memory::PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(page as *const c_void, 4096, PAGE_EXECUTE_READ, &mut old).is_err() {
            return;
        }
        let _ = FlushInstructionCache(GetCurrentProcess(), Some(page as *const c_void), c.len());
        if VirtualProtect(site as *const c_void, 5, PAGE_EXECUTE_READWRITE, &mut old).is_ok() {
            std::ptr::copy_nonoverlapping(patch.as_ptr(), site as *mut u8, 5);
            let _ = VirtualProtect(site as *const c_void, 5, old, &mut old);
            let _ = FlushInstructionCache(GetCurrentProcess(), Some(site as *const c_void), 5);
            FP_HOOKED.store(true, Relaxed);
            cam_log(&format!("camera: fp cam_finalize hooked at {site:#x}"));
        }
    }
}

pub fn install(base: usize, size: usize) {
    if base == 0 || size < CAM_AOB.len() {
        return;
    }
    TITLE_BASE.store(base, Relaxed);
    TITLE_SIZE.store(size, Relaxed);
    install_fp_hook(base, size);

    if HOOKED.load(Relaxed) {
        return;
    }
    let mem = unsafe { std::slice::from_raw_parts(base as *const u8, size) };
    let Some(off) = mem.windows(CAM_AOB.len()).position(|w| w == CAM_AOB) else {
        cam_log("camera: camFollowAutoCenter::Update AOB not found");
        return;
    };
    let target = base + off;
    let tramp = unsafe {
        VirtualAlloc(None, 64, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE)
    } as *mut u8;
    if tramp.is_null() {
        return;
    }
    let jump_abs = |dst: usize| -> [u8; 14] {
        let mut b = [0xFF, 0x25, 0x00, 0x00, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0];
        b[6..14].copy_from_slice(&(dst as u64).to_le_bytes());
        b
    };
    unsafe {
        std::ptr::copy_nonoverlapping(target as *const u8, tramp, PROLOGUE_LEN);
        let back = jump_abs(target + PROLOGUE_LEN);
        std::ptr::copy_nonoverlapping(back.as_ptr(), tramp.add(PROLOGUE_LEN), 14);
        ORIG_CAM_UPDATE = tramp as usize;

        let patch = jump_abs(hook_cam_update as *const () as usize);
        let mut old = windows::Win32::System::Memory::PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(target as *const c_void, PROLOGUE_LEN, PAGE_EXECUTE_READWRITE, &mut old).is_ok() {
            std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, PROLOGUE_LEN);
            let _ = VirtualProtect(target as *const c_void, PROLOGUE_LEN, old, &mut old);
            let _ = FlushInstructionCache(GetCurrentProcess(), Some(target as *const c_void), PROLOGUE_LEN);
            HOOKED.store(true, Relaxed);
            cam_log(&format!("camera: camFollowAutoCenter::Update hooked at {target:#x}"));
            install_ac_callsite_hook(base, size, target);
        }
    }
}

fn install_ac_callsite_hook(base: usize, size: usize, cam_target: usize) {
    if AC_CALLSITE_HOOKED.load(Relaxed) || base == 0 {
        return;
    }
    if cam_target != base.saturating_add(AUTO_CENTER_UPDATE_RVA)
        || size < AUTO_CENTER_CALL_SITE.saturating_add(5)
    {
        return;
    }
    let site = base + AUTO_CENTER_CALL_SITE;
    let cur = unsafe { std::slice::from_raw_parts(site as *const u8, 5) };
    if cur[0] != 0xE8 {
        cam_log(&format!("camera: ac call site at {site:#x} is not E8 ({:#x}), skipping", cur[0]));
        return;
    }
    let cur_rel = i32::from_le_bytes([cur[1], cur[2], cur[3], cur[4]]) as isize;
    let prev_callee = ((site + 5) as isize).wrapping_add(cur_rel) as usize;
    let Some(page) = alloc_near(site) else {
        cam_log(&format!("camera: ac call site alloc_near failed for {site:#x}"));
        return;
    };

    // Register-clean 49-byte call router: when BYPASS_RUNNER_AC != 0, jump straight to `cam_target`
    // (skipping Vodka/larp's `ac_returned` heading revert); when 0, preserve `prev_callee`.
    let flag_addr = (&BYPASS_RUNNER_AC as *const AtomicU8 as usize) as u64;
    let mut c = Vec::with_capacity(64);
    c.extend([0x50, 0x9C]); // push rax; pushfq
    c.extend([0x48, 0xB8]); // movabs rax, &BYPASS_RUNNER_AC
    c.extend(flag_addr.to_le_bytes());
    c.extend([0x80, 0x38, 0x00]); // cmp byte ptr [rax], 0
    c.extend([0x75, 0x10]); // jne +0x10 (to direct cam_target branch)
    // BYPASS == 0 -> delegate to runner's prev_callee (16 bytes):
    c.extend([0x9D, 0x58]); // popfq; pop rax
    c.extend([0xFF, 0x25, 0x00, 0x00, 0x00, 0x00]);
    c.extend((prev_callee as u64).to_le_bytes());
    // BYPASS != 0 -> direct to our hooked camFollowAutoCenter::Update:
    c.extend([0x9D, 0x58]); // popfq; pop rax
    c.extend([0xFF, 0x25, 0x00, 0x00, 0x00, 0x00]);
    c.extend((cam_target as u64).to_le_bytes());

    let rel = (page as isize) - ((site + 5) as isize);
    let Ok(rel32) = i32::try_from(rel) else { return };
    let mut patch = [0xE8u8, 0, 0, 0, 0];
    patch[1..5].copy_from_slice(&rel32.to_le_bytes());

    unsafe {
        std::ptr::copy_nonoverlapping(c.as_ptr(), page, c.len());
        let mut old = windows::Win32::System::Memory::PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(page as *const c_void, 4096, PAGE_EXECUTE_READ, &mut old).is_err() {
            return;
        }
        let _ = FlushInstructionCache(GetCurrentProcess(), Some(page as *const c_void), c.len());
        if VirtualProtect(site as *const c_void, 5, PAGE_EXECUTE_READWRITE, &mut old).is_ok() {
            std::ptr::copy_nonoverlapping(patch.as_ptr(), site as *mut u8, 5);
            let _ = VirtualProtect(site as *const c_void, 5, old, &mut old);
            let _ = FlushInstructionCache(GetCurrentProcess(), Some(site as *const c_void), 5);
            AC_CALLSITE_HOOKED.store(true, Relaxed);
            cam_log(&format!(
                "camera: ac call site hooked at {site:#x} (prev={prev_callee:#x}, direct={cam_target:#x})"
            ));
        }
    }
}