---
name: Bug Report (Pre-Release Testing)
about: Report an FFB, controller takeover, handbrake, flat-tire, steering, camera, HUD, or SimHub issue
title: "[Bug] "
labels: ["bug", "pre-release"]
assignees: ""
---

## Summary
<!-- A brief 1–2 sentence description of what happened. -->


## Subsystem(s) Affected
<!-- Mark all that apply with an [x] -->
- [ ] Force Feedback (center feel, road bumps, flat-tire rim clunk, slow-mo/crash kicks, smoothing, safety cutout)
- [ ] Wheel + Controller Coexistence / Takeover (USB or Bluetooth gamepad hot-switching)
- [ ] Standalone USB Handbrake / Pedals (calibration wizard, proportional pull, resting deadzone, device-slot conflicts)
- [ ] Steering / Gearbox / Ignition (`Direct 1:1 Steering`, `Cabin Wheel Sync`, clutch, H-shifter, `Manual Ignition Only`, `Auto Reverse Toggle`)
- [ ] Camera & First-Person (`Match VODKA FP FOV`, per-car FOV/seat, auto-center, binoculars)
- [ ] `F8` Menu & Draggable HUD (mouse cursor, HUD dragging, `FLAT` / `ENG OFF` badges, windowed/multi-monitor alignment)
- [ ] SimHub UDP Telemetry / Hardware Shift LEDs

## Hardware & Runner Environment
- **WheelFFB Version:** `v3.2.0-rc.1`
- **Runner & Display Mode:** <!-- e.g., VODKA 1.0.2.1 — Windowed / Borderless / Fullscreen, resolution, single or multi-monitor -->
- **Wheelbase & Driver Software:** <!-- e.g., Logitech G923 (G HUB), MOZA R9 (Pit House), Thrustmaster T300, or None (Controller-only) -->
- **Pedals / Shifter / Handbrake:** <!-- Integrated into wheelbase or separate USB devices (brand/model)? -->
- **Controller Connected:** <!-- None, Xbox (USB / Wireless), DualSense / DualShock (USB / Bluetooth), etc. -->
- **Other `.asi` Mods or Overlays:** <!-- e.g., Kerosene, trainers, RivaTuner / Discord overlay -->

## Reproduction Steps
1. **Vehicle & Transmission Mode:** <!-- e.g., Gas car / EV / Motorcycle / Boat — Automatic / Sequential / H-Shifter -->
2. 
3. 
4. 

## Expected vs. Actual Behavior
- **Expected:** 
- **Actual:** 

## Diagnostics Report (`WheelFFB_diag.txt`)
<!--
How to generate:
1. (Recommended) Open `mods\WheelFFB.ini`, set `log=1`, and reproduce the issue once in-game so trace events are captured.
2. Press `F8` -> `Main Menu` -> `Export Diagnostics Report` (creates `mods\WheelFFB_diag.txt` with your detected devices, hook status, pedal/handbrake calibration, and recent log lines).
3. Drag and drop `WheelFFB_diag.txt` onto this issue box, OR paste its contents inside the collapsible block below.
-->

<details>
<summary>Click to expand <code>WheelFFB_diag.txt</code></summary>

```text
Paste WheelFFB_diag.txt here (or attach the file directly to the issue)
```

</details>

## Screenshots / Video Clip (Optional)
<!-- Drag and drop a short clip or screenshot here—especially helpful for FFB oscillation, handbrake travel, camera, or HUD layout issues. -->