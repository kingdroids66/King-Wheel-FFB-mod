![WheelFFB v3.2.0 Banner](wheel_ffb_github_banner.jpeg)

# WheelFFB (v3.2.0-rc.1)

Universal DirectInput steering wheel, multi-device pedal/H-shifter/handbrake, physics Force Feedback, realistic clutch/gearbox, dynamic camera (including First-Person cockpit DriveCam with VODKA FOV sync and per-vehicle presets), and draggable telemetry HUD mod (`WheelFFB.asi`) for game (`1.0.2.1` on `vodka` / `larp`).

---

## Features

### Universal Wheel, Pedal, Shifter & Handbrake Support
- **Any DirectInput (DI8) Force Feedback Wheel**: Automatically detects `DIDC_FORCEFEEDBACK` wheels (`Logitech` DFGT / G25 / G27 / G29 / G920 / G923 / G Pro, `Thrustmaster` T150 / T248 / T300 / T500 / T818 / TMX / T-GT / TS-PC / TS-XW, `Fanatec` CSL / ClubSport / Podium, `Moza`, `Simagic`, `Simucube`, `Cammus`, `Asetek`, `VRS`, `AccuForce`, `OpenFFBoard`, `PXN`, etc.).
- **Up to 8 Simultaneous USB Devices**: Mix and match any wheel base, standalone pedals, USB H-shifter, and standalone USB handbrake (`128` buttons & `8` axes per device), with secondary-device slot isolation so USB handbrakes or shifters at `devs[1]` never pin unbound clutch axes or trigger accidental shifts.
- **Interactive Binding + 6-Speed H-Shifter Wizard**: Bind any axis/button (including **analog or button handbrakes** like Moza HBP, Simjack, or load-cell levers) or run the step-by-step `R -> 1..6` Shifter Wizard in `F8 -> Device Bindings`.
- **Standalone USB Analog Handbrake Overhaul**: Supports persisted Wizard calibration (`calib_handbrake`), live resting-zero and short-throw auto-ranging for uncalibrated `32768`-midpoint or stiff load-cell levers, and frame-safe `64 ms` proportional `Space` PWM across partial pulls (`5%–92%`, latching solid at `92%+`) for smooth rear-tire feathering without triggering drive-by/gesture inputs.
- **Instant Map & Pause Menu Isolation**: Verifies `1.0.2.1` title pause/frontend flags and an armed time-scale float (`0x06DF_5B80`) to detect Map/Pause immediately (including in EVs and boats), blocking wheel/pedal input from interfering with UI navigation while holding the wheel steady with light damping and suppressing false crash jolts during weapon-wheel or drive-by slow motion.
- **Live Wheel & FFB Toggle**: Toggle **Wheel & FFB Active** in `F8 -> FFB & Steering` to immediately enable or disable wheel steering, pedals, and force feedback in real time without restarting the game (threads spawn unconditionally so `F8` stays accessible even if `enabled=0`).
- **Latched Controller + Wheel Takeover & No-Wheel Mode**: Moving a USB or Bluetooth PlayStation/Xbox controller's left stick past `16%` during unpaused driving latches the wheel into standby (`PAD_TAKEOVER`)—muting FFB torque, blanking hardware RPM LEDs, and yielding `ioPad`, direct `1:1` steering, speed-steer curves, cabin wheel animation, and pedal/creep injection even when the thumbstick returns to center on straightaways—until you turn the wheel, press a pedal, pull the handbrake, or click a paddle. Also runs cleanly with no wheel connected so HUD, camera presets, Zones, and SimHub stay active.
- **Hardware Shift LEDs**: Native Windows HID / USB serial driver for **Logitech** `G27`, `G29`, `G923`, `G Pro` and **MOZA** `R3`/`R5`/`R9`/`R12`/`R16`/`R21` physical RPM shift LEDs (flashes at redline; blanks cleanly on pause, exit, or controller takeover).
- **7 Languages Built In**: `Auto` (Windows display language), **English**, **Français**, **Español**, **Deutsch**, **Polski**, **Português**, and **Português (BR)** — switch live in the `F8` Main Menu.
- **Dedicated Road-Texture Channel, Water/Puddles & Boat FFB**: Separate 3rd periodic sine effect for road grain/offroad/puddles (never drowned out by ABS/engine/shift vibrations), directional puddle splash tug & hydroplane lightness, plus boat wave helm sway, landing slams, and hull chop.
- **Turn Signals & Hazards**: Bindable `Left Turn Signal`, `Right Turn Signal`, and `Hazard Lights` with auto-cancel after turns and blinking arrows on all 4 HUD themes.
- **Standout Quality-of-Life & Sim Features**:
  - **One-Click Pedal & Handbrake Calibration Wizard** (`F8 -> Device Bindings`): release -> floor pedals & pull handbrake -> auto-saves min/max range, polarity & deadzone (`calib_gas`, `calib_brake`, `calib_clutch`, `calib_handbrake`).
  - **4 HUD Themes + Compact Pill Mode** (`Obsidian Carbon`, `Vice Neon`, `GT3 Pro`, `Compact Pill`) with live switching and windowed/multi-monitor viewport alignment (`EnumWindows` + `ClientToScreen`).
  - **0–100 km/h (0–60 mph) & Quarter-Mile (`402 m`) Timer + Trap Speed** plus **Live Drift Score & Combo Counter** (`x1–x4`) with saved personal bests (`best_drift_score`, `best_0_100` in `WheelFFB.ini`).
  - **Pop & Bang / Backfire Wheel Kick** on high-RPM throttle lift-off and 2-step launch cut (`F8 -> Fun & Assists`).
  - **One-Button Burnout / Line Lock** & **Headlight Flash-to-Pass** double high-beam burst (`F8 -> Device Bindings`).
  - **Redline Shift-Light Beep** (`F8 -> Gearbox & Clutch`, warm dual-harmonic GT3 cockpit chime at `>= 88%` RPM).
  - **Built-in Realistic Cabin Sound FX Synth (`44.1 kHz` `waveOut` mixer)** — Bosch-style asymmetric turn-signal relay tick-tock, GT3 shift chime, dog-ring synchro gear grind, copper starter solenoid clack, handbrake click, and ascending timing gate chimes (no external audio files; toggle & volume in `F8 -> HUD & Speedometer`).
  - **USB Hot-Reconnect** & manual **`Rescan USB Devices`** — plug in or wake up a sleeping wheel/shifter/handbrake mid-game without restarting.
  - **Cockpit Glance (`Look Left / Right / Back`) & Auto Reverse Camera** (`F8 -> Camera` + `Device Bindings`).
  - **Live FFB Test Tool** (`Left Kick`, `Right Kick`, `Sine Sweep` in `F8 -> FFB & Steering`).
  - **Sim-Style TC (`1–5`) & ABS**, **Progressive Analog Handbrake Curve**, and **Per-Car Full Driving Presets** (`Transmission`, `Drift Mode`, `Auto-Blip`, `Lock`, `Launch RPM`).
  - **Draggable & Resizable HUD (`75%–150%`) + Session & Lifetime Stats Card** (`Vmax`, `Peak G`, `0–100`, `1/4 mi`, `Best Drift`, `FFB Clip %`, `Odometer km`) — drag the HUD freely anywhere on screen with your mouse while `F8` is open.
  - **Custom Point-to-Point Drift & Sprint Zones** — drop Gate `A` (Start) and Gate `B` (Finish) anywhere on the map with non-blocking saved personal bests.
  - **Wheel-Rotation Flat-Tire FFB & `FLAT` HUD Alert** — reads real puncture/burst/missing wheel flags, drives a speed-synced once-per-wheel-revolution directional `ConstantForce` rim clunk (with `2.2 rad` L/R phase offset for dual flats) plus low-frequency rumble, and flashes a red **`FLAT FL/FR/RL/RR`** (or **`FLAT xN`**) badge across all 4 HUD themes alongside the hollow flashing rim on the 4-corner tire diagram.
  - **Smart Auto-Class FFB Profiles** (`Supercar`, `Sports`, `Sedan`, `SUV`, `Truck`, `Boat`).
  - **Hill-Hold Assist** (auto-holds brake briefly on slope launches) + bindable **`Cruise +5 / -5`** speed buttons.
  - **One-Click Diagnostics Exporter** (`F8 -> Export Diagnostics Report` -> `WheelFFB_diag.txt`).
  - **Wheel D-Pad & Button Menu Navigation** — operate `F8` directly from your rig (`POV`, `B0/Paddles`).
  - **8 Hardware Presets** — `Logitech DFGT/G29`, `G923`, `Thrustmaster T300`, `Moza R3/R5`, `Moza R9/R12`, `Fanatec CSL DD`, `Simucube/DD15+`, and `Drift Spec`.
  - **Clean Assetto-Style Drift Mode** (`Off` / `Street` / `Pro` / `Angle King`) — quick-ratio steering, velocity slip-angle counter-steer stabilizer via the direct steering hook, and automatic `75 ms` clutch-kick initiation (no broken `CWheel` friction hacks or auto-handbrake).
  - **Directional Crash / Curb-Slam Kick** & **Simulated Tire Temps / Heat-Fade** (blue cold → green optimal → amber hot → red overheated, hollow flashing red for flat/burst tires).
  - **Shareable Setup Codes** (`WFFB1:...` via `WheelFFB_setup.txt`), **25 Hz CSV Telemetry Logger** (`WheelFFB_telemetry.csv`), and **Opt-In GitHub Update Check** (`F8 -> Check for Updates`).
  - **SimHub UDP Telemetry Exporter** (`F8 -> HUD & Speedometer`): native 324-byte Forza Horizon 5 "Data Out" stream (`127.0.0.1:9999` default, ~62.5 Hz) for ShakeIt Wind, Bass Shakers, and external dashboards — uses real computed lateral slip ratio, proportional analog handbrake slip & slip angle, and silences cleanly when paused/on-foot (even without an FFB wheel).
  - **Non-Blocking Config I/O, Manual Ignition & Full `F8` Isolation**: `Arc<Config>` reads with debounced atomic `.ini.tmp` saves, single-stage `dt`-aware FFB smoothing (`0–95%`), **Manual Ignition Only** + **Keep Engine On Exit** toggles with localized `ENG OFF` badges, **Clear All Bindings**, **D-Pad / POV Button Binding**, **Gamepad Auto-Filter**, true `D / R` **Auto Reverse Toggle** bind, and **full `F8` mouse/keyboard isolation** (swallows runner `F8` auto-center hotkey, unlocks cursor across the full monitor, redirects HID Mouse Raw Input, and freezes camera rotation while `F8` is open).

### Physics-Based Force Feedback
- **Progressive Steering-Rack, Cubic Center Stability & Drift Counter-Steer**: Speed-weighted self-centering with a cubic Hermite soft-knee (`center_ease`) over the first `3.5%` of lock to prevent near-center oscillation, front-axle lateral slip & smoothed suspension load transfer (including trail-braking front bite), understeer washout lightening, 12-tick telemetry dropout holds, and smooth slip-angle counter-steer during drifts.
- **FFB Soft-Clip Guard & Auto-FFB Clipping Tuner**: Optional `tanh` compression above `80%` torque plus automatic gain tuning to maximize detail without flat-top clipping.
- **Hardware Tire Scrub Damper**: Heavy dry-steering resistance at standstill (`0–3.5 m/s`) that frees up while rolling and stiffens gently at highway speed.
- **Clean Mechanical & Surface Feedback**:
  - Soft-lock endstop spring when `Wheel Range (HW) > Steer Lock (Game)`
  - Speed-synced wheel-rotation flat-tire directional rim clunk & pull
  - Hard-braking ABS / front-lockup pulse
  - Gear-grind clunk, pre-stall lugging shudder, and starter crank pulse
  - Smoothed asymmetric suspension bumps & dirt / gravel / water surface texture (smooth asphalt stays calm)
- **FFB Polarity Toggle, Smoothing & 8 Presets**: Instant polarity invert, single-stage `dt`-aware **FFB Smoothing** (`0–95%`, default `55%`), and 8 wheel-specific presets (`Logitech DFGT/G29`, `G923`, `Thrustmaster T300`, `Moza R3/R5`, `Moza R9/R12`, `Fanatec CSL DD`, `Simucube/DD15+`, and `Drift Spec`).
- **High-Speed Understeer Unlock**: Bypasses GTA's high-speed steering curve & boosts high-speed turn-in authority cleanly while wheel control is active.

### Realistic Gearbox, Clutch & Pedals
- **3 Transmission Modes**: `Automatic`, `Sequential` (paddles), and `H-Shifter` (`R` + `1..6`).
- **Assetto-Style Realistic Clutch & True Engine Stall**:
  - Progressive clutch bite point (`DRIVE_CLUTCH`), clutch-bite creep in 1st/2nd/R, and gear grinding when shifting without clutch.
  - **True Engine Shutoff on Stall**: Calls `SetVehicleEngineOnInternal` so the engine actually dies (`0 RPM`, audio stops) until restarted by pressing the clutch / shifting to Neutral (or pressing your bound Starter button) with realistic starter cranking.
- **True Analog Pedals & 250 Hz Delta-Sigma PWM**: Choose **Direct Analog** (`Pedals as Keys = Off`, writing straight to the game's analog triggers) or **250 Hz Delta-Sigma PWM** with adjustable `Pedal Deadzone` (`0–15%`) and `Clutch Bite Point` (`40–92%`). In Reverse gear, Gas drives backwards and Brake stops the car.
- **Fun & Assists**:
  - **2-Step Launch Control** (`2500–6500 RPM`)
  - **Auto-Blip Downshift** (130 ms rev-match blip)
  - **Ignition-Cut Upshift** (75 ms race-gearbox throttle cut)
  - **Drift Counter-Steer Boost** (`0–100%`)
  - **Cruise Control** & **City Speed Limiter** (`30–220 km/h`)
  - Bindable **Horn (`E`)**, **Headlights (`H`)**, **Starter**, **Cruise**, and **Center View** buttons.

### Camera Modes & Live HUD
- **4 Camera Modes**:
  - `Off (Game)`
  - `Chase Follow`
  - `Drift + Apex` (`0–40 deg` look-to-apex)
  - `First Person` (dynamic cockpit DriveCam with hands-off latch-and-release auto-center, runner auto-center call-site bypass router, 3D interior rearview-mirror pass rejection, true `1:1` physical `Cabin Wheel Sync`, look-ahead, drift slip yaw, G-force roll/surge, dynamic speed FOV, masked binocular zoom body restoration without flashing 3rd Person, and `Seat Fore/Aft`, `Seat Height`, and `Dynamic FOV` sliders)
- **VODKA First-Person FOV Auto-Sync & Per-Vehicle Camera Presets**: Automatically discovers your runner's `settings.ini` (`first_person_fov` / `LARP_FIRST_PERSON_FOV`, or custom `vodka_settings_path`) and recognizes each vehicle model you enter, smoothly gliding to your saved cockpit **FOV (`60–125 deg` 16:9 horizontal)**, **Seat Fore/Aft**, and **Seat Height** (`WheelFFB.ini`). Adjust on the fly while seated using Vodka-safe Numpad hotkeys *(keep NumLock ON, auto-saves per vehicle)*:
  - **`Numpad 5`**: Toggle First-Person camera (works **in-car and on-foot**, with NumLock on or off)
  - **`Numpad -` / `Numpad +`**: Narrow / widen FOV (`1 deg` steps)
  - **`Numpad 8` / `Numpad 2`**: Raise / lower seat height
  - **`Numpad 6` / `Numpad 4`**: Move seat forward / back
  - **`Numpad *`**: Reset current vehicle's FOV override back to VODKA / Default Car FP FOV (preserves seat offsets)
  - Also adjustable via **F8 -> Camera** (`Match VODKA FP FOV`, `Default Car FP FOV`, `FP Car FOV (This Car)`, `FP Seat Fore / Aft`, and `FP Seat Height`), with saved car presets preserved on Reset to Defaults.
- **GTA-Style `F8` Menu**: Compact double-buffered side panel (`Up/Down` or `Mouse Wheel` navigate, `Left/Right` or `Mouse Drag` adjust, `Enter`/`Click` select, `Backspace/Esc/Right-Click` back, `Del` clear binding/reset car preset, `PgUp/PgDn` switch pages) with full-screen cursor unlock, HID Mouse Raw Input redirection, frozen camera view, and `WH_KEYBOARD_LL` game-key locking while open.
- **Draggable Sim HUD**: Gear indicator, `KM/H` / `MPH` speedometer, segmented RPM bar with shift-light flash (`>= 88%`), `CRANKING` / `STALLED` / `ENG OFF` / `FLAT` / `CRU` / `LIM` status badges, turn-signal arrows, **Pedal & FFB clipping bars**, **4-corner Tire Grip/Slip/Burst indicators**, and live **G-Force ball**, aligned automatically to the active game window.

---

## Installation

1. Download **`WheelFFB.asi`** (or **`WheelFFB-v3.2.0-rc.1.zip`**) from Releases.
2. Drop **`WheelFFB.asi`** into your runner's `mods\` folder (e.g. `vodka_bin\mods\`). `WheelFFB.ini` is generated or upgraded automatically on first launch.
3. Ensure `LARP_NO_MODS=0` (and `LARP_VEHICLE_AUTO_CENTER=auto` for Chase/Drift Apex camera) in your launcher `.cmd`.
4. Press **`F8`** in-game to open the settings menu, bind your wheel/pedals/shifter/handbrake, run **`Calibrate Pedals (Wizard)`**, and click **Save Config (WheelFFB.ini)**.
5. *(Optional) SimHub Setup*: Enable **SimHub UDP Telemetry** in `F8 -> HUD & Speedometer` (default port `9999`), open SimHub, select **Forza Horizon 5**, and set its UDP telemetry port to match (`9999`).

---

## Building from Source

Requires Rust (`edition = "2024"`, MSVC target on Windows):

```sh
cargo build --release --lib
```

Output DLL is at `target/release/wheel_ffb.dll` — rename to `WheelFFB.asi`.

---

## Credits

- **[@gorys4121](https://github.com/gorys4121)** — For original Repo, source and ongoing updates!
- **[@kingdroids66](https://github.com/kingdroids66)** — Map/Pause isolation, live Wheel & FFB toggle, FP auto-center & Center View bind, per-vehicle FP camera presets, and binoculars/steering stability fixes ([#7](https://github.com/gorys4121/Larp-FFB-mod/pull/7)); SimHub FH5 UDP telemetry bridge, FFB smoothing, manual ignition/keep-engine-on-exit, D-Pad binding, gamepad filter, Clear All Bindings, Numpad camera hotkeys, and single-owner view-mode state machine ([#11](https://github.com/gorys4121/Larp-FFB-mod/pull/11)); plus latched controller takeover (`PAD_TAKEOVER`), standalone USB analog handbrake calibration & proportional PWM, wheel-rotation flat-tire FFB & `FLAT` HUD alerts, full `F8` mouse/camera isolation, windowed HUD viewport alignment, VODKA `settings.ini` degree FOV sync, 1:1 cabin wheel scaling fix, masked binocular body restore, and non-blocking `Arc<Config>` atomic INI saves (`v3.2.0-rc.1`).
- **[kipavy/gta6-wheel](https://github.com/kipavy/gta6-wheel)** (`GPL-3.0-or-later`) — Research for the exact `vehicle -> drivetrain -> gearbox` ECS link (`comp 0x32`), direct steering hook (`0x0513_5CA0`), vehicle lock/mass offsets, cabin steering wheel animation call site (`0x03D0_0CA0`), water/flat wheel offsets, `1.0.2.1` pause/time-scale & latched takeover concepts, freewheel coast-trigger approach, and FFB safety guard concept.
- **[maruyamajin/wheel-bridge](https://github.com/maruyamajin/wheel-bridge)** (`GPL-3.0-or-later`) — MOZA serial shift-LED protocol (crediting Monocoque & Boxflat) and FFB safety guard concept.
- **[jackonick/Manual-6](https://github.com/jackonick/Manual-6)** (`GPL-3.0-or-later`) — Base gearbox hook (`0x0519_9c60`) and transmission offsets.