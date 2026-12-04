# Benchmark plan

## Primary target

- Device: Helio G99, arm64, 8 GB RAM, Vulkan 1.1 (`1.1.177` driver reported)
- Game: Conflict: Desert Storm 2 (GameCube)
- Primary metric: average FPS
- Quality gate: no visible corruption; game must remain playable

## Baseline first

Do not claim a win over Dolphin before measuring Dolphin itself on the same device.

1. Use the same disc region/version and save state.
2. Use Vulkan on both engines.
3. Use native GameCube resolution.
4. Use the same scene, duration, audio setting, and controller input.
5. Disable background apps and keep thermal state consistent.
6. Record 5 runs after warmup.
7. Capture screenshots/video for the quality gate.

## CSV fields

```csv
engine,game,scene,run,duration_sec,avg_fps,min_fps,p1_fps,frames,resolution,vulkan_driver,thermal_state,quality_gate
```

## Reporting

Report at least:

- average FPS across runs;
- median average FPS;
- minimum and 1% low as sanity checks;
- resolution and renderer settings;
- device/driver/thermal state;
- quality-gate result.

Higher FPS with visible corruption does not count as a pass.

## Current state

The repository does not yet have a playable renderer or a benchmark scene. The
benchmark harness comes after the baseline capture and first playable milestone.
