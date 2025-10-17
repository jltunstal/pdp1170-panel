use eframe::{egui, egui::{Color32, Key}};
use rand::Rng;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

const ADDR_BITS: usize = 22; // PDP-11/70 physical address lines
const DATA_BITS: usize = 16; // data bus width

#[derive(Clone, Copy)]
enum Action {
    Start,
    Halt,
    Step,
    LoadAddress,
    Examine,
    Deposit,
    Continue,
    MasterClear,
    LampTest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Random,
    BinaryClock,
}

struct PanelApp {
    last_tick: Instant,
    // Lamp intensities [0.0..=1.0]
    addr_lamps: [f32; ADDR_BITS],
    data_lamps: [f32; DATA_BITS],
    // Data switches (UI-only)
    data_switches: [bool; DATA_BITS],
    // Status lamps
    run_lamp: f32,
    pause_lamp: f32,
    // Appearance
    decay_tau_ms: f32, // larger -> slower decay (filament glow)
    brightness: f32,   // 0..=1 multiplier
    gamma: f32,        // perceptual gamma
    show_grid: bool,
    day_mode: bool,

    // UI-only random program simulation
    running: bool,
    sim_speed_hz: f32, // simulated steps per second
    sim_accum: f32,    // accumulator in seconds
    pc: u32,           // 22-bit program counter (word addressable)
    mem: Vec<u16>,     // pseudo memory words

    // Lamp sampling: update lamps once per frame from the last simulated step
    sample_last_step: bool,
    bus_addr: u32,
    bus_data: u16,

    // Mode selection
    mode: Mode,
}

impl Default for PanelApp {
    fn default() -> Self {
        let mut app = Self {
            last_tick: Instant::now(),
            addr_lamps: [0.0; ADDR_BITS],
            data_lamps: [0.0; DATA_BITS],
            data_switches: [false; DATA_BITS],
            run_lamp: 0.0,
            pause_lamp: 1.0,
            decay_tau_ms: 90.0,
            brightness: 1.2,
            gamma: 1.2,
            show_grid: false,
            day_mode: false,
            running: true,
            sim_speed_hz: 600.0,
            sim_accum: 0.0,
            pc: 0,
            mem: vec![0; 131072], // 256 KiB of words
            sample_last_step: true,
            bus_addr: 0,
            bus_data: 0,
            mode: Mode::Random,
        };
        app.randomize_program();
        app
    }
}

impl PanelApp {
    fn randomize_program(&mut self) {
        let mut rng = rand::thread_rng();
        for w in &mut self.mem {
            *w = rng.gen();
        }
        // seed PC to a random 22-bit aligned address (word aligned)
        self.pc = (rng.gen::<u32>() & ((1 << ADDR_BITS) - 1)) & !1;
    }

    fn data_switches_value(&self) -> u16 {
        // Leftmost switch is MSB (bit 15)
        let mut v: u16 = 0;
        for i in 0..DATA_BITS {
            if self.data_switches[i] { v |= 1 << (DATA_BITS - 1 - i); }
        }
        v
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick);
        self.last_tick = now;

        // Decay lamps naturally
        let dt_ms = dt.as_secs_f32() * 1000.0;
        let tau = self.decay_tau_ms.max(1.0);
        let alpha = (-(dt_ms / tau)).exp();
        for a in self.addr_lamps.iter_mut() { *a *= alpha; }
        for d in self.data_lamps.iter_mut() { *d *= alpha; }
        self.run_lamp *= alpha.max(0.90);
        self.pause_lamp *= alpha.max(0.90);

        // Sim stepper
        if self.running {
            self.run_lamp = 1.0;
            self.pause_lamp *= 0.7;
            self.sim_accum += dt.as_secs_f32();
            let step_dt = 1.0 / self.sim_speed_hz.max(1.0);
            let max_steps = 10_000; // safety bound per frame
            let mut steps = 0;
            while self.sim_accum >= step_dt && steps < max_steps {
                self.sim_accum -= step_dt;
                self.sim_step();
                steps += 1;
            }
        } else {
            self.pause_lamp = 1.0;
            self.run_lamp *= 0.7;
        }
    }

    fn sim_step(&mut self) {
        // Fetch pseudo-instruction/data from memory; address is word-based
        let word_index = ((self.pc as usize) >> 1) % self.mem.len();
        let w = self.mem[word_index];
        // Latch bus values for this step; lamps will sample once per frame
        self.bus_addr = self.pc;
        self.bus_data = w;

        // Lightweight control flow to resemble execution patterns
        let op = (w >> 13) & 0x7;
        match op {
            0 => { self.pc = self.pc.wrapping_add(2) & ((1 << ADDR_BITS) - 1); } // sequential
            1 => { // local jump in a window
                let low = (w & 0x07FF) as u32; // 11 bits
                self.pc = (self.pc & !0x07FE) | ((low << 1) & 0x07FE);
            }
            2 => { // small relative branch +/- 64 words
                let off6 = ((w & 0x003F) as i16) << 10; // sign extend trick
                let delta = (off6 as i32 >> 10) as i32;
                self.pc = self.pc.wrapping_add(((delta as i32) * 2) as u32) & ((1 << ADDR_BITS) - 1);
            }
            3 => { // page-style field replace
                let field = ((w & 0x0FFF) as u32) << 2;
                self.pc = (self.pc & !0x0FFC) | (field & 0x0FFC);
            }
            4 => { // far jump (trap/interrupt flavor)
                let base = ((w as u32) << 5) & ((1 << ADDR_BITS) - 1);
                self.pc = base & !1;
            }
            _ => { // mix forward/backward flow
                if (w & 1) == 0 { self.pc = self.pc.wrapping_add(2) & ((1 << ADDR_BITS) - 1); }
                else { self.pc = self.pc.wrapping_sub(2) & ((1 << ADDR_BITS) - 1); }
            }
        }
    }

    fn set_bus_lamps(&mut self, addr: u32, data: u16) {
        for i in 0..ADDR_BITS {
            let bit = (addr >> (ADDR_BITS - 1 - i)) & 1;
            if bit == 1 { self.addr_lamps[i] = 1.0; }
        }
        for i in 0..DATA_BITS {
            let bit = (data >> (DATA_BITS - 1 - i)) & 1;
            if bit == 1 { self.data_lamps[i] = 1.0; }
        }
    }

    fn set_addr_lamps_from_value(&mut self, addr: u32) {
        for i in 0..ADDR_BITS {
            let bit = (addr >> (ADDR_BITS - 1 - i)) & 1;
            if bit == 1 { self.addr_lamps[i] = 1.0; }
        }
    }

    fn set_data_lamps_from_value(&mut self, value: u16) {
        for i in 0..DATA_BITS {
            let bit = (value >> (DATA_BITS - 1 - i)) & 1;
            if bit == 1 { self.data_lamps[i] = 1.0; }
        }
    }

    fn now_hms_local() -> (u32, u32, u32) {
        let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        (now.hour() as u32, now.minute() as u32, now.second() as u32)
    }

    // Pure-binary time packing helper
    // Layout across 16 data lamps (MSB on the left):
    // [15:11] hour (0..23)
    // [10:5]  minute (0..59)
    // [4:0]   seconds/2 (0..29)  // two-second resolution to fit 16 bits
    fn pack_time_binary(h: u32, m: u32, s: u32) -> u16 {
        let h5 = (h.min(23) & 0x1F) as u16;
        let m6 = (m.min(59) & 0x3F) as u16;
        let s5 = ((s / 2).min(29) & 0x1F) as u16;
        (h5 << 11) | (m6 << 5) | s5
    }

    fn lamp_color(&self, intensity: f32) -> Color32 {
        // Warm incandescent amber with brightness and gamma
        let b = (self.brightness * intensity).clamp(0.0, 1.0).powf(self.gamma);
        let r = (255.0 * b) as u8;
        let g = (120.0 * b) as u8;
        let bl = (30.0 * b) as u8;
        Color32::from_rgb(r, g, bl)
    }

    fn draw_lamps_row(
        &self,
        painter: &egui::Painter,
        top_left: egui::Pos2,
        count: usize,
        spacing: f32,
        radius: f32,
        values: &[f32],
    ) {
        for i in 0..count {
            let x = top_left.x + i as f32 * spacing;
            let center = egui::pos2(x, top_left.y);
            let rect = egui::Rect::from_center_size(center, egui::vec2(radius * 2.0, radius * 2.0));
            painter.rect_filled(rect, radius, self.lamp_color(values[i]));
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(radius.clamp(0.0, 255.0) as u8),
                egui::Stroke::new(1.0, Color32::from_gray(40)),
                egui::StrokeKind::Middle,
            );
        }
    }

    fn draw_switches_row(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        top_left: egui::Pos2,
        count: usize,
        spacing: f32,
        size: egui::Vec2,
    ) {
        for i in 0..count {
            let x = top_left.x + i as f32 * spacing;
            let center = egui::pos2(x, top_left.y);
            let rect = egui::Rect::from_center_size(center, size);
            let id = ui.make_persistent_id(format!("data_switch_{i}"));
            let resp = ui.interact(rect, id, egui::Sense::click());
            if resp.clicked() {
                self.data_switches[i] = !self.data_switches[i];
                self.data_lamps[i] = 1.0; // visual acknowledge
            }
            let on = self.data_switches[i];
            let base = if on { Color32::from_gray(70) } else { Color32::from_gray(35) };
            painter.rect_filled(rect, 2.0, base);
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, Color32::from_gray(10)),
                egui::StrokeKind::Middle,
            );
            // knob
            let knob_size = egui::vec2(size.x * 0.7, size.y * 0.18);
            let offset_y = if on { -size.y * 0.25 } else { size.y * 0.25 };
            let knob_center = egui::pos2(center.x, center.y + offset_y);
            let knob_rect = egui::Rect::from_center_size(knob_center, knob_size);
            painter.rect_filled(knob_rect, 1.5, Color32::from_gray(200));
        }
    }

    fn handle_action(&mut self, action: Action) {
        match action {
            Action::Start | Action::Continue => {
                self.running = true;
                self.run_lamp = 1.0;
            }
            Action::Halt => {
                self.running = false;
                self.pause_lamp = 1.0;
            }
            Action::Step => {
                self.sim_step();
            }
            Action::LoadAddress => {
                let lo16 = self.data_switches_value() as u32;
                self.pc = ((self.pc & !0x3FFFFF) | (lo16 as u32)) & ((1 << ADDR_BITS) - 1);
                // brief visual: show address bus of new PC
                let word_index = ((self.pc as usize) >> 1) % self.mem.len();
                let w = self.mem[word_index];
                self.set_bus_lamps(self.pc, w);
            }
            Action::Examine => {
                let word_index = ((self.pc as usize) >> 1) % self.mem.len();
                let w = self.mem[word_index];
                self.set_bus_lamps(self.pc, w);
                self.pc = self.pc.wrapping_add(2) & ((1 << ADDR_BITS) - 1);
            }
            Action::Deposit => {
                let word_index = ((self.pc as usize) >> 1) % self.mem.len();
                let v = self.data_switches_value();
                self.mem[word_index] = v;
                self.set_bus_lamps(self.pc, v);
                self.pc = self.pc.wrapping_add(2) & ((1 << ADDR_BITS) - 1);
            }
            Action::MasterClear => {
                self.addr_lamps.fill(0.0);
                self.data_lamps.fill(0.0);
                self.run_lamp = 0.0;
                self.pause_lamp = 1.0;
                self.sim_accum = 0.0;
            }
            Action::LampTest => {
                let addr_len = self.addr_lamps.len() as f32;
                for (i, a) in self.addr_lamps.iter_mut().enumerate() {
                    *a = (i as f32 / addr_len).sin().abs();
                }
                let data_len = self.data_lamps.len() as f32;
                for (i, d) in self.data_lamps.iter_mut().enumerate() {
                    *d = (i as f32 / data_len).cos().abs();
                }
                self.run_lamp = 1.0;
                self.pause_lamp = 1.0;
            }
        }
    }

    fn process_shortcuts(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Key{ key, pressed, repeat, .. } = e {
                    if !*pressed || *repeat { continue; }
                    match key {
                        Key::R => { self.handle_action(if self.running { Action::Halt } else { Action::Start }); }
                        Key::S => { self.handle_action(Action::Step); }
                        Key::L => { self.handle_action(Action::LoadAddress); }
                        Key::E => { self.handle_action(Action::Examine); }
                        Key::D => { self.handle_action(Action::Deposit); }
                        Key::C => { self.handle_action(Action::Continue); }
                        Key::H => { self.handle_action(Action::Halt); }
                        Key::M => { self.handle_action(Action::MasterClear); }
                        _ => {}
                    }
                }
            }
        });
    }

    fn action_button(&mut self, ui: &mut egui::Ui, label: &str, action: Action) {
        if ui.add_sized([110.0, 28.0], egui::Button::new(label)).clicked() {
            self.handle_action(action);
        }
    }
}

impl eframe::App for PanelApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_shortcuts(ctx);
        self.tick();

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.heading("PDP-11/70 Front-Panel (UI-Only)");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Lamp decay τ (ms)");
                ui.add(egui::Slider::new(&mut self.decay_tau_ms, 40.0..=400.0).logarithmic(true));
                ui.label("Brightness");
                ui.add(egui::Slider::new(&mut self.brightness, 0.1..=1.5));
                ui.label("Gamma");
                ui.add(egui::Slider::new(&mut self.gamma, 0.8..=2.2));
                ui.checkbox(&mut self.day_mode, "Day mode");
                ui.checkbox(&mut self.show_grid, "Grid");
                ui.checkbox(&mut self.sample_last_step, "Sample last step");
                ui.separator();
                ui.label("Speed (steps/s)");
                ui.add(egui::Slider::new(&mut self.sim_speed_hz, 50.0..=20000.0).logarithmic(true).fixed_decimals(0));
            });
        });

        egui::TopBottomPanel::bottom("controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                self.action_button(ui, "LOAD ADRS (L)", Action::LoadAddress);
                self.action_button(ui, "EXAM (E)", Action::Examine);
                self.action_button(ui, "DEP (D)", Action::Deposit);
                ui.separator();
                if self.running {
                    self.action_button(ui, "HALT (H/R)", Action::Halt);
                    self.action_button(ui, "STEP (S)", Action::Step);
                    self.action_button(ui, "CONT (C)", Action::Continue);
                } else {
                    self.action_button(ui, "START (R)", Action::Start);
                    self.action_button(ui, "STEP (S)", Action::Step);
                    self.action_button(ui, "CONT (C)", Action::Continue);
                }
                ui.separator();
                self.action_button(ui, "MASTER CLEAR (M)", Action::MasterClear);
                self.action_button(ui, "LAMP TEST", Action::LampTest);

                ui.separator();
                // Mode buttons (selectable buttons)
                let is_random = self.mode == Mode::Random;
                let is_clock = self.mode == Mode::BinaryClock;
                if ui.add_sized([140.0, 28.0], egui::Button::new("Random").selected(is_random)).clicked() {
                    self.mode = Mode::Random;
                }
                if ui.add_sized([140.0, 28.0], egui::Button::new("Binary Clock").selected(is_clock)).clicked() {
                    self.mode = Mode::BinaryClock;
                }
                // No extra Binary Clock label needed in pure-binary mode
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let available = ui.available_rect_before_wrap();
            let painter = ui.painter_at(available);

            // Faceplate background
            let face = available.shrink2(egui::vec2(8.0, 8.0));
            let face_color = if self.day_mode { Color32::from_gray(40) } else { Color32::from_rgb(10, 20, 45) };
            painter.rect_filled(face, 6.0, face_color);

            let panel_w = face.width() - 40.0;
            let left = face.left() + 20.0;
            let mut y = face.top() + 36.0;

            // Per-frame lamp driving
            // Address lamps always display PC
            self.set_addr_lamps_from_value(self.pc);

            match self.mode {
                Mode::Random => {
                    // In Random mode, optionally sample the last bus DATA for data lamps
                    if self.sample_last_step && self.running {
                        self.set_data_lamps_from_value(self.bus_data);
                    }
                }
                Mode::BinaryClock => {
                    // Data lamps show local time in pure binary packed into 16 bits
                    let (h, m, s) = Self::now_hms_local();
                    let v = Self::pack_time_binary(h, m, s);
                    self.set_data_lamps_from_value(v);
                }
            }

            // Section: ADDRESS lamps
            painter.text(
                egui::pos2(left, y - 18.0),
                egui::Align2::LEFT_BOTTOM,
                "ADDRESS",
                egui::FontId::proportional(14.0),
                Color32::from_gray(220),
            );
            let addr_spacing = panel_w / ADDR_BITS as f32;
            let addr_radius = addr_spacing.min(24.0) * 0.38;
            self.draw_lamps_row(&painter, egui::pos2(left, y), ADDR_BITS, addr_spacing, addr_radius, &self.addr_lamps);
            y += addr_radius * 2.0 + 26.0;

            // Section: DATA lamps
            painter.text(
                egui::pos2(left, y - 18.0),
                egui::Align2::LEFT_BOTTOM,
                "DATA",
                egui::FontId::proportional(14.0),
                Color32::from_gray(220),
            );
            // Tiny overlay of current time aligned with the DATA lamps
            if self.mode == Mode::BinaryClock {
                let (hh, mm, ss) = Self::now_hms_local();
                let overlay = format!("{:02}:{:02}:{:02}", hh, mm, ss);
                let pos = egui::pos2(face.right() - 12.0, y);
                painter.text(
                    pos,
                    egui::Align2::RIGHT_CENTER,
                    overlay,
                    egui::FontId::monospace(12.0),
                    self.lamp_color(1.0),
                );
            }
            let data_spacing = panel_w / DATA_BITS as f32;
            let data_radius = data_spacing.min(28.0) * 0.40;
            self.draw_lamps_row(&painter, egui::pos2(left, y), DATA_BITS, data_spacing, data_radius, &self.data_lamps);
            y += data_radius * 2.0 + 30.0;

            // Section: DATA SWITCHES
            painter.text(
                egui::pos2(left, y - 18.0),
                egui::Align2::LEFT_BOTTOM,
                "DATA SWITCHES",
                egui::FontId::proportional(14.0),
                Color32::from_gray(220),
            );
            let sw_size = egui::vec2(data_spacing * 0.7, 28.0);
            self.draw_switches_row(ui, &painter, egui::pos2(left, y + 16.0), DATA_BITS, data_spacing, sw_size);
            y += sw_size.y + 44.0;

            // Status indicators
            let label_h = 16.0;
            let run_rect = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(90.0, label_h));
            painter.text(run_rect.left_top(), egui::Align2::LEFT_TOP, "RUN", egui::FontId::proportional(14.0), Color32::from_gray(220));
            let lamp_r = 8.0;
            let lamp_center = egui::pos2(run_rect.right() + 12.0, y + lamp_r);
            painter.circle_filled(lamp_center, lamp_r, self.lamp_color(self.run_lamp));

            let pause_x = lamp_center.x + 90.0;
            painter.text(egui::pos2(pause_x, y), egui::Align2::LEFT_TOP, "PAUSE", egui::FontId::proportional(14.0), Color32::from_gray(220));
            let pause_center = egui::pos2(pause_x + 70.0, y + lamp_r);
            painter.circle_filled(pause_center, lamp_r, self.lamp_color(self.pause_lamp));

            if self.show_grid {
                painter.rect_stroke(
                    face,
                    egui::CornerRadius::same(6),
                    egui::Stroke::new(1.0, Color32::from_gray(60)),
                    egui::StrokeKind::Middle,
                );
            }
        });

        ctx.request_repaint_after(Duration::from_millis(16)); // ~60 FPS
    }
}

fn main() -> eframe::Result<()> {
    let mut native_opts = eframe::NativeOptions::default();
    native_opts.viewport = egui::ViewportBuilder::default()
        .with_inner_size(egui::vec2(1180.0, 520.0));
    eframe::run_native(
        "PDP-11/70 Front-Panel (UI-Only)",
        native_opts,
        Box::new(|_cc| Ok(Box::new(PanelApp::default()))),
    )
}
