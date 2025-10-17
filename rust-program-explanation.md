# PDP-11/70 Front Panel Simulator - Rust Program Explanation

This is a Rust desktop application that simulates the front panel of a PDP-11/70 computer using the `egui` GUI framework. Let me break down the program structure and components:

## Program Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        PanelApp                                 │
├─────────────────────────────────────────────────────────────────┤
│ Hardware State:                                                 │
│ • addr_lamps[22]: Address bus lights (22-bit)                  │
│ • data_lamps[16]: Data bus lights (16-bit)                     │
│ • data_switches[16]: Toggle switches for data input            │
│ • run_lamp, pause_lamp: Status indicators                      │
│                                                                 │
│ Simulation:                                                     │
│ • pc: Program counter (22-bit)                                 │
│ • mem: Simulated memory (256KB)                                │
│ • running: Execution state                                     │
│                                                                 │
│ Visual Effects:                                                 │
│ • decay_tau_ms: Lamp fade timing                              │
│ • brightness, gamma: Visual adjustments                       │
└─────────────────────────────────────────────────────────────────┘
```

## Key Components

### 1. Action Enum (lines 8-19)
Defines all possible front panel operations:
- `Start/Halt`: Control program execution
- `Step`: Execute one instruction
- `LoadAddress`: Load address from switches
- `Examine/Deposit`: Memory operations
- `MasterClear`: Reset all indicators

### 2. PanelApp Struct (lines 21-49)
The main application state containing:

**Hardware Simulation:**
- `addr_lamps[22]`: 22 address bus indicator lamps
- `data_lamps[16]`: 16 data bus indicator lamps  
- `data_switches[16]`: Physical toggle switches

**Visual Effects:**
- `decay_tau_ms`: Controls how slowly lamps fade (simulates incandescent bulbs)
- `brightness/gamma`: Color adjustment for realistic lamp appearance

**Program Simulation:**
- `pc`: 22-bit program counter
- `mem`: 256KB of simulated memory
- Random instruction execution patterns

### 3. Core Functions

**`tick()` (lines 98-129):**
- Updates lamp decay using exponential smoothing
- Runs simulation steps at configurable speed
- Updates run/pause status indicators

**`sim_step()` (lines 131-165):**
- Fetches instruction from memory at PC
- Implements simplified instruction patterns (jumps, branches)
- Updates bus values for lamp display

**`set_bus_lamps()` (lines 167-176):**
- Illuminates address/data lamps based on bus values
- Converts binary values to lamp states

### 4. Visual Rendering

**`draw_lamps_row()` (lines 187-208):**
- Draws rows of circular indicator lamps
- Uses warm amber color to simulate incandescent bulbs
- Applies brightness and gamma correction

**`draw_switches_row()` (lines 210-245):**
- Renders clickable toggle switches
- Visual feedback when switched
- Knob position indicates on/off state

## Visual Layout

```
┌─────────────────────────────────────────────────────┐
│  Controls: Decay, Brightness, Speed, etc.          │
├─────────────────────────────────────────────────────┤
│  ADDRESS: ●●●○○●○●○○●●○●●○●○●●○○  (22 lamps)       │
│                                                     │
│  DATA:    ●○○●●○●○○●●○○●●○      (16 lamps)          │
│                                                     │
│  SWITCHES: ▲▼▲▲▼▼▲▼▼▲▲▼▼▲▲▼   (16 toggles)         │
│                                                     │
│  RUN: ● PAUSE: ○                                    │
├─────────────────────────────────────────────────────┤
│  [LOAD] [EXAM] [DEP] [START] [STEP] [CLEAR]        │
│  [MASTER CLEAR] [LAMP TEST] [Random] [Binary Clock] │
└─────────────────────────────────────────────────────┘
```

## Key Rust Concepts Used

1. **Structs & Enums**: Organize data and define operations
2. **Arrays**: Fixed-size collections for lamps and switches
3. **Pattern Matching**: `match` statements for instruction decoding
4. **Traits**: `impl eframe::App` provides the GUI interface
5. **Closures**: Used in GUI event handling
6. **Memory Safety**: No manual memory management needed

## Controls (Bottom Bar)

Actions available on the bottom bar:
- LOAD ADRS (L): Load address from switches (low 16 bits)
- EXAM (E): Show mem[PC] on DATA and increment PC by 2
- DEP (D): Write switches value to mem[PC] and increment PC by 2
- START (R) / HALT (H or R): Run/halt simulation
- STEP (S): Single simulated step; CONT (C): continue
- MASTER CLEAR (M): Clear lamps and counters; LAMP TEST: visual test pattern
- Random / Binary Clock: Toggle panel data display mode (see Operating Modes)

## Simulation Behavior

The program creates realistic PDP-11 behavior by:
- Generating random "instructions" in memory
- Implementing simplified control flow patterns
- Using exponential decay for lamp fade effects
- Providing authentic front panel controls

This creates a visually accurate simulation of operating a real PDP-11/70 front panel, complete with the characteristic amber indicator lamps and toggle switches that were used to monitor and control these historic computers.

## Operating Modes

- Random (default)
  - Address lamps: program counter (PC) in binary (MSB left), driven every frame
  - Data lamps: sampled bus data when running (with incandescent decay)

- Binary Clock (local time, pure binary)
  - Address lamps: program counter (PC) in binary (always driven)
  - Data lamps: 16‑bit packed binary time with two‑second resolution to fit 16 lamps
    - [15:11] hour (0–23)
    - [10:5] minute (0–59)
    - [4:0] seconds/2 (0–29)
  - Verification overlay: a small monospace “HH:MM:SS” text is drawn aligned with the DATA lamp row (right edge) using the same amber lamp color.

## Code Structure Details

### Dependencies
```rust
use eframe::{egui, egui::{Color32, Key}};
use rand::Rng;
use std::time::{Duration, Instant};
```

### Constants
- `ADDR_BITS: usize = 22`: PDP-11/70 physical address lines
- `DATA_BITS: usize = 16`: Data bus width

### Main Function Flow
1. Create native window options
2. Initialize PanelApp with default state
3. Run the eframe application loop
4. Handle GUI updates at ~60 FPS

### Memory Management
- Uses Rust's ownership system for memory safety
- Vec<u16> for simulated memory (growable array)
- Fixed-size arrays for hardware state
- No manual memory allocation/deallocation needed

### Event Processing
- Keyboard shortcuts for all front panel operations
- Mouse interaction for switch toggling
- Real-time lamp updates with exponential decay
- Configurable simulation speed (50-20,000 steps/second)

## Technical Implementation Notes

### Lamp Decay Algorithm
```rust
let alpha = (-(dt_ms / tau)).exp();
for lamp in lamps.iter_mut() { 
    *lamp *= alpha; 
}
```
This creates realistic incandescent bulb fade-out behavior.

### Color Calculation
```rust
let r = (255.0 * brightness) as u8;
let g = (120.0 * brightness) as u8;
let b = (30.0 * brightness) as u8;
```
Produces warm amber lighting characteristic of 1970s computer panels.

### Switch State Management
- Leftmost switch = MSB (bit 15)
- Rightmost switch = LSB (bit 0)
- Click interaction toggles individual bits
- Visual knob position indicates state

## Binary Clock Mode (Local Time)

The UI supports a Binary Clock display mode alongside Random.

- Mode Selection: bottom bar buttons — `Random`, `Binary Clock` — toggle the active mode.
- Address Lamps (22): always show the current program counter (PC), MSB on the left.
- Data Lamps (16): pure binary time packed into 16 bits with two‑second resolution:
  - [15:11] hour (0–23)
  - [10:5] minute (0–59)
  - [4:0] seconds/2 (0–29)
  - A small HH:MM:SS overlay is drawn aligned with the DATA lamp row (right edge), colored with the same amber lamp color, to quickly verify the packed bits

### Code Points
- Enum `Mode { Random, BinaryClock }` holds the current mode.
- `now_hms_local()` uses the `time` crate (`OffsetDateTime::now_local()`).
- `pack_time_binary(h, m, s)` packs H/M/S into a 16‑bit value per the layout above.
- Rendering:
  - Address lamps driven from `pc` each frame.
  - Data lamps use sampled bus data in Random, and `pack_time_binary()` in Binary Clock.

### Dependencies
```rust
use time::OffsetDateTime; // local time source
```
