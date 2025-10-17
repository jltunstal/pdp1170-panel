# PDP-11/70 Front-Panel (UI-Only)

A desktop UI replica of the PDP-11/70 front panel using Rust + egui/eframe. This build focuses on visual fidelity and interaction only (no emulator control).

## Status
- UI-only prototype with address/data lamps, 16 data switches, and RUN/PAUSE indicators.
- Lamp decay simulates incandescent “glow” via exponential smoothing, with brightness and gamma controls.
- Random program simulation creates plausible activity on address/data buses.
- Labeled sections and front-panel action buttons with keyboard shortcuts.
- New selectable modes: Random (default) and Binary Clock (local time).

## Build
Requires Rust toolchain. First build fetches crates.

```bash
cd /mnt/data1/dev/pdp1170-panel
cargo run -p pdp1170-desktop
```

## Controls
- Data switches: click to toggle (leftmost is MSB, bit 15).
- Top bar:
  - Lamp decay `τ`, Brightness, Gamma
  - Day mode, Grid overlay
  - Speed (steps/s) for the simulation
- Bottom bar (actions):
  - LOAD ADRS (L): Load address from switches (low 16 bits)
  - EXAM (E): Show mem[PC] on DATA and increment PC by 2
  - DEP (D): Write switches value to mem[PC], increment PC by 2
  - START (R) / HALT (H or R): Run/halt simulation
  - STEP (S): Single simulated step
  - CONT (C): Continue (same as START)
  - MASTER CLEAR (M): Clear lamps and counters
  - LAMP TEST: Visual test pattern
  - Random: Return to simulated bus activity (default)
- Binary Clock: Show local time on DATA lamps in pure binary (see below)

### Modes
- Random (default)
  - Address lamps: program counter (PC) in binary
  - Data lamps: sampled bus data when running (with decay)
- Binary Clock (local time, pure binary)
  - Address lamps: program counter (PC) in binary (always driven)
  - Data lamps: 16-bit packed binary time with two‑second resolution:
    - [15:11] hour (0–23)
    - [10:5] minute (0–59)
    - [4:0] seconds/2 (0–29)  // halves seconds to fit 16 bits
  - A tiny HH:MM:SS overlay is drawn aligned with the DATA lamp row (right side), using the same amber lamp color

## Keyboard Shortcuts
- R: Start/Halt toggle
- H: Halt
- S: Step
- C: Continue
- L: Load Address
- E: Examine
- D: Deposit
- M: Master Clear

## Next Steps
- Drive layout from JSON (`assets/layouts/pdp11-70-panel.json`) for exact geometry and labels.
- Add authentic faceplate labels and spacing based on reference measurements.
- Optional: theme profiles (day/night/high-contrast), keyboard bindings config.
- Extract panel model for unit tests and snapshot-render tests.

## License
MIT OR Apache-2.0
