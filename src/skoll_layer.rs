use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState}, delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_registry, delegate_seat, delegate_shm, output::{OutputHandler, OutputState}, registry::{ProvidesRegistryState, RegistryState}, registry_handlers, seat::{Capability, SeatHandler, SeatState, keyboard::{KeyEvent, KeyboardHandler, Modifiers}}, shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure}, shm::{Shm, ShmHandler, slot::{Buffer, SlotPool}}
};
use wayland_client::{Connection, QueueHandle, protocol::{wl_compositor, wl_keyboard, wl_region, wl_seat, wl_shm}};
use cairo::{Context, Format, ImageSurface};
use xkbcommon::xkb::keysyms;

use std::{eprintln, num::NonZeroU32, time::{Duration, Instant}};

use smithay_client_toolkit::shell::WaylandSurface;

use wayland_client::Dispatch;
use colored::Colorize;

use crate::{config::Config, data::{CountdownData, PartialMsg, PipewireStatus}, dbg_println, module_ratatoskr::RatatoskrModule, time_of_scope::TimeOfScope, utils::{cr_color, log_to_file}};
use crate::mode_screensaver::BubbleScreensaver;

use crate::launcher_ui::Launcher;

static mut AVG_DUR: u128 = 0;
static mut AVG_CNT: i64 = 0-5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerCommand {
    Open,
    Close,
    Toggle
}

impl LayerCommand {
    pub fn from_input(cmd: &str) -> Option<Self> {
        match cmd.trim().to_ascii_lowercase().as_str() {
            "toggle" => Some(Self::Toggle),
            "open" => Some(Self::Open),
            "close" | "closed" | "hide" => Some(Self::Close),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreensaverCommand {
    On,
    Off,
    Toggle,
}

impl ScreensaverCommand {
    pub fn from_input(cmd: &str) -> Option<Self> {
        match cmd.trim().to_ascii_lowercase().as_str() {
            "screensaver" | "screensaver toggle" | "bubbles" | "bubbles toggle" => Some(Self::Toggle),
            "screensaver on" | "screensaver enable" | "bubbles on" | "bubbles enable" => Some(Self::On),
            "screensaver off" | "screensaver disable" | "bubbles off" | "bubbles disable" => Some(Self::Off),
            _ => None,
        }
    }
}

pub struct SkollLayer {
    pub(crate) registry_state: RegistryState,
    pub(crate) output_state: OutputState,
    pub(crate) seat_state: SeatState,
    pub(crate) shm: Shm,
    pub(crate) pool: Option<SlotPool>,
    pub(crate) layer: Option<LayerSurface>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) first_configure: bool,
    // pub(crate) input_region: Option<wl_region::WlRegion>,
    // pub(crate) icons: HashMap<String, AlarmIcon>,
    // pub(crate) battery_integrated: Option<crate::battery::BatteryStats>,
    pub(crate) needs_redraw: bool,
    pub(crate) last_redraw: Instant,
    pub(crate) redraw_interval: [Duration; 2],
    pub(crate) buffers: [Option<Buffer>; 2],
    pub(crate) current_buffer_idx: usize,
    pub(crate) config: crate::config::Config,
    // pub(crate) ratatoskr_connected: bool,
    // pub(crate) animator: Animator,
    // pub(crate) frame_model: FrameModel,
    pub(crate) is_waiting_for_frame: bool,
    // pub(crate) batteries: Vec<BatteryDevice>,
    // pub(crate) batteries_pristine: bool,
    // pub pill_container: Pill,
    pub(crate) pills_are_animating: bool,
    pub(crate) layer_visible: bool,
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) keyboard_focus: bool,
    pub(crate) launcher: Launcher,
    pub(crate) ratatoskr_module: RatatoskrModule,
    pub(crate) bubble_screensaver: BubbleScreensaver,
}

fn is_escape_key (keysym: u32) -> bool {
    keysym == keysyms::KEY_Escape || keysym == 0xFF1B
}
fn is_enter_key (keysym: u32) -> bool {
    keysym == keysyms::KEY_KP_Enter || keysym == keysyms::KEY_Return || keysym == 0xFF0D
}
fn is_home_key (keysym: u32) -> bool {
    keysym == keysyms::KEY_Home || keysym == keysyms::KEY_KP_Home || keysym == 0xFF50
}
fn is_char_key (keysym: u32) -> bool {
    (keysym >= keysyms::KEY_A && keysym <= keysyms::KEY_Z) ||
    (keysym >= keysyms::KEY_a && keysym <= keysyms::KEY_z)
}
fn is_number_key (keysym: u32) -> bool {
    keysym >= keysyms::KEY_0 && keysym <= keysyms::KEY_9
}

impl SkollLayer {
    pub fn new (
        registry_state: RegistryState,
        output_state: OutputState,
        seat_state: SeatState,
        shm: Shm,
        config: Config
    ) -> Self {
        // let pill = Pill::new(&config);

        SkollLayer {
            registry_state,
            output_state,
            seat_state,
            shm,
            pool: None,
            layer: None,
            width: 1,
            height: 1,
            first_configure: true,
            // input_region: Some(empty_region),
            // icons: HashMap::new(),
            // ratatoskr_connected: false,
            // battery_integrated: None,
            needs_redraw: true,
            last_redraw: Instant::now(),
            redraw_interval: [Duration::from_millis(16), Duration::from_millis(10_000)],
            buffers: [None, None],
            current_buffer_idx: 0,
            config,
            // animator: Animator::new(),
            // frame_model: FrameModel::new(),
            is_waiting_for_frame: false,
            // batteries: vec![],
            // batteries_pristine: false,
            // pill_container: pill,
            pills_are_animating: false,
            layer_visible: false,
            keyboard: None,
            keyboard_focus: false,
            launcher: Launcher::new(),
            ratatoskr_module: RatatoskrModule::new(),
            bubble_screensaver: BubbleScreensaver::new()
        }
    }

    fn choose_output(&self) -> Option<wayland_client::protocol::wl_output::WlOutput> {
        let _time = TimeOfScope::new("choose_output");
        let focused_output = crate::niri::get_focused_output_name();
        let mut first_output = None;
        let mut internal_output = None;

        for output in self.output_state.outputs() {
            if first_output.is_none() {
                first_output = Some(output.clone());
            }

            if let Some(info) = self.output_state.info(&output) {
                if let Some(name) = info.name {
                    if focused_output.as_deref() == Some(name.as_str()) {
                        return Some(output.clone());
                    }
                    if name.starts_with("eDP") && internal_output.is_none() {
                        internal_output = Some(output.clone());
                    }
                }
            }
        }

        internal_output.or(first_output)
    }

    pub fn open_layer(
        &mut self,
        qh: &QueueHandle<Self>,
        compositor: &CompositorState,
        layer_shell: &LayerShell,
        raw_compositor: &wl_compositor::WlCompositor,
    ) {
        if self.layer.is_some() {
            return;
        }

        // self.launcher.refresh_results();

        let chosen_output = self.choose_output();
        let surface = compositor.create_surface(qh);
        let layer = layer_shell.create_layer_surface(qh, surface, Layer::Overlay, Some("skoll"), chosen_output.as_ref());
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);

        let empty_region: wl_region::WlRegion = raw_compositor.create_region(qh, ());
        layer.wl_surface().set_input_region(Some(&empty_region));
        layer.set_size(0, 0);
        layer.commit();

        self.layer = Some(layer);
        self.layer_visible = true;
        self.keyboard_focus = false;
        self.width = 1;
        self.height = 1;
        self.pool = None;
        self.buffers = [None, None];
        self.current_buffer_idx = 0;
        self.first_configure = true;
        self.is_waiting_for_frame = false;
        self.needs_redraw = true;
        self.last_redraw = Instant::now();
        self.request_redraw("layer opened");

        self.launcher.on_activate();
    }

    pub fn close_layer(&mut self) {
        if let Some(layer) = self.layer.take() {
            layer.wl_surface().destroy();
        }

        self.keyboard_focus = false;

        self.bubble_screensaver.deactivate();

        self.layer_visible = false;
        self.pool = None;
        self.buffers = [None, None];
        self.current_buffer_idx = 0;
        self.width = 1;
        self.height = 1;
        self.first_configure = true;
        self.is_waiting_for_frame = false;
        self.needs_redraw = false;
        self.request_redraw("layer closed");
    }

    /* pub fn update_niri_data (&mut self, _data: Vec<WindowInfo>) {
        /*if self.pill_container.update_data_niri(data) {
            // self.pill_container.recalculate_normal_target();
            // self.request_redraw("pill_container animation (niri)");
        }*/
    } */

    pub fn check_redraw_timeout(&mut self) {
        /*if self.last_redraw.elapsed() > self.redraw_interval[1] {
        } else if self.pill_container.update_data_clock() {
            self.request_redraw("time");
        }*/
    }
    
    pub fn request_redraw(&mut self, _reason: &str) {
        self.needs_redraw = true;
        dbg_println!("{}", format!("Redraw requested by {}", _reason).yellow());
    }

    pub fn maybe_redraw(&mut self, qh: &QueueHandle<Self>) {
        // dbg_println!("{} {:?}", "MAYBE REDRAW".green(), self.needs_redraw);
        /* if self.launcher.needs_redraw()
        || self.ratatoskr_module.needs_redraw()
        || self.last_redraw.elapsed() > self.redraw_interval[1] {
            self.needs_redraw = true;
        } */

        if self.launcher.needs_redraw() {
            self.needs_redraw = true;
        }

        if self.bubble_screensaver.is_active() {
            self.needs_redraw = true;
        }

        match self.config.ratatoskr_update_logic {
            crate::config::RatatoskrUpdateLogic::OnUpdate => {
                self.needs_redraw |= self.ratatoskr_module.needs_redraw();
            },
            crate::config::RatatoskrUpdateLogic::Slow => {
                if self.last_redraw.elapsed() > self.redraw_interval[1] {
                    self.needs_redraw = true;
                }
            },
            crate::config::RatatoskrUpdateLogic::OnTime(t) => {
                if self.last_redraw.elapsed() > Duration::from_secs_f64(t) {
                    self.needs_redraw = true;
                }
            }
        }

        let animating = self.pills_are_animating;
        if !animating { // Now, we skip calling draw only if we are not animating something

            if !self.needs_redraw {
                return;
            }

            if self.last_redraw.elapsed() < self.redraw_interval[0] {
                return;
            }
        }

        self.needs_redraw = false;

        self.draw(qh);
    }

    fn acquire_buffer(buffers: &mut [Option<Buffer>; 2], width: u32, height: u32, current_buffer_idx: usize, pool: &mut SlotPool) -> Option<usize> {
        let stride = width as i32 * 4;
        let buffer_idx = current_buffer_idx;

        if buffers[buffer_idx].is_none() {
            let (new_buffer, _canvas) = pool
                .create_buffer(width as i32, height as i32, stride, wl_shm::Format::Argb8888)
                .expect("buffer creation failed");
            buffers[buffer_idx] = Some(new_buffer);
            dbg_println!("Buffer created");
        }
        if let Some(buffer) = buffers[buffer_idx].as_mut() {
            if buffer.canvas(pool).is_some() {
                return Some(buffer_idx);
            }
        }

        /*let other_idx = 1 - buffer_idx;
        if buffers[other_idx].is_none() {
            let (new_buffer, _canvas) = pool
                .create_buffer(width as i32, height as i32, stride, wl_shm::Format::Argb8888)
                .expect("buffer creation failed");
            buffers[other_idx] = Some(new_buffer);
        }
        if let Some(buffer) = buffers[other_idx].as_mut() {
            if buffer.canvas(pool).is_some() {
                return Some(other_idx);
            }
        }*/

        /* let (new_buffer, _canvas) = pool
            .create_buffer(width as i32, height as i32, stride, wl_shm::Format::Argb8888)
            .expect("buffer creation failed");
        buffers[buffer_idx] = Some(new_buffer);
        buffer_idx */
        None
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        if self.is_waiting_for_frame {
            return;
        }
        if self.layer.is_some() && self.pool.is_some() {
            self.needs_redraw = false;
            let _start = std::time::Instant::now();

            let pool = self.pool.as_mut().unwrap();
            let buffer_idx_opt = Self::acquire_buffer(&mut self.buffers, self.width, self.height, self.current_buffer_idx, pool);
            if let Some(buffer_idx) = buffer_idx_opt {
                let buffer = self.buffers[buffer_idx].as_ref().unwrap();
                let canvas = buffer.canvas(pool).expect("canvas should be available immediately");
                let surface = unsafe {
                    ImageSurface::create_for_data_unsafe(
                        canvas.as_mut_ptr(),
                        Format::ARgb32,
                        self.width as i32,
                        self.height as i32,
                        buffer.stride(),
                    )
                    .unwrap()
                };

                // self.update_timer_icon();

                let cr = Context::new(&surface).unwrap();

                self.draw_background(cr.clone());
                if self.bubble_screensaver.is_active() {
                    self.bubble_screensaver.draw(&cr, self.width as f64, self.height as f64);
                } else {
                    self.draw_launcher(&cr);
                    self.draw_ratatoskr(&cr);
                }

                // self.draw_myframe(cr.clone());

                // self.draw_test_pill(&cr);

                let layer = self.layer.clone().unwrap();
                let buffer = self.buffers[buffer_idx].as_ref().unwrap();
                buffer.attach_to(layer.wl_surface()).unwrap();
                layer.wl_surface().damage_buffer(0, 0, self.width as i32, self.height as i32);
                // layer.wl_surface().damage_buffer(0, 0, self.width as i32, 50);
                // layer.wl_surface().damage_buffer(0, 0, 50, self.height as i32);
                self.is_waiting_for_frame = true;
                layer.wl_surface().frame(qh, layer.wl_surface().clone());
                layer.commit();

                drop(surface);
                // self.current_buffer_idx = 1 - buffer_idx;
                self.current_buffer_idx = (buffer_idx + 1) % self.buffers.len();
                self.last_redraw = Instant::now();

                #[cfg(debug_assertions)] {
                    let end = std::time::Instant::now();
                    let dur = (end - _start).as_nanos();
                    unsafe {
                        AVG_CNT += 1;
                        if AVG_CNT - 1 > 0 {
                            AVG_DUR += dur;
                            dbg_println!("Draw ended ({:.2}ms avg {:.2}ms)", (dur as f64) / 1_000_000.0, ((AVG_DUR as f64)/(AVG_CNT as f64)) / 1_000_000.0); }
                        }
                }
            } else {
                dbg_println!("No available buffer to use");
            }
        }
    }

    fn draw_launcher(&mut self, cr: &Context) {
        if let Some(_layer) = &self.layer {
            // dbg_println!("{}", "DRAWING LAUNCHER IN LAYER".green());
            // let (width, height) = layer.current_size();
            self.launcher.draw(&self.config, &cr, self.width as f64, self.height as f64);
        }
    }

    fn draw_ratatoskr(&mut self, cr: &Context) {
        if let Some(_layer) = &self.layer {
            // dbg_println!("{}", "DRAWING LAUNCHER IN LAYER".green());
            // let (width, height) = layer.current_size();
            self.ratatoskr_module.draw(&self.config, &cr, self.width as f64, self.height as f64);
        }
    }

    fn draw_background(&mut self, cr: Context) {
        cr.set_operator(cairo::Operator::Source);

        // Clear with full transparency
        // cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
        // cr.set_operator(cairo::Operator::Clear);
        // cr.paint().unwrap();
        // cr.set_operator(cairo::Opeiuirator::Over);

        let w = self.width as f64;
        let h = self.height as f64;
        
        // cr.set_fill_rule(cairo::FillRule::EvenOdd);

        cr_color(&cr, self.config.background_color);
        cr.rectangle(0.0, 0.0, w, h);
        cr.fill().unwrap();
    }

    pub fn process_partial_msg(&mut self, data: PartialMsg) {
        match data.resource.as_str() {
            "countdown" => {
                if let Some(value) = data.data.as_ref() {
                    if let Ok(countdown) = serde_json::from_value::<CountdownData>(value.clone()) {
                        self.launcher.update_countdown(countdown);
                    }
                }
            },
            "pipewire" => {
                if let Some(value) = data.data.as_ref() {
                    if let Ok(pipewire) = serde_json::from_value::<PipewireStatus>(value.clone()) {
                        self.launcher.update_pipewire(pipewire);
                    }
                }
            },
            _ => {
                self.ratatoskr_module.process_new_message(data.clone(), self.config.hide_missing_ratatoskr);
                self.launcher.process_new_message(data, self.config.hide_missing_ratatoskr);
            }
        }
    }

    pub fn activate_screensaver(&mut self) {
        self.bubble_screensaver.activate();
        self.needs_redraw = true;
    }

    pub fn deactivate_screensaver(&mut self) {
        self.bubble_screensaver.deactivate();
    }
}

impl CompositorHandler for SkollLayer {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wayland_client::protocol::wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wayland_client::protocol::wl_surface::WlSurface, _: wayland_client::protocol::wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wayland_client::protocol::wl_surface::WlSurface, _: u32) {
        dbg_println!("SCTK Frame callback received");
        self.is_waiting_for_frame = false;
        self.maybe_redraw(qh);
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wayland_client::protocol::wl_surface::WlSurface, _: &wayland_client::protocol::wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wayland_client::protocol::wl_surface::WlSurface, _: &wayland_client::protocol::wl_output::WlOutput) {}
}

impl OutputHandler for SkollLayer {
    fn output_state(&mut self) -> &mut OutputState { &mut self.output_state }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wayland_client::protocol::wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wayland_client::protocol::wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wayland_client::protocol::wl_output::WlOutput) {}
}

impl LayerShellHandler for SkollLayer {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        eprintln!("LayerShell surface closed by compositor");
        log_to_file("LayerShell surface closed by compositor".to_string());
        self.layer = None;
        self.layer_visible = false;
        self.keyboard_focus = false;
        self.pool = None;
        self.buffers = [None, None];
        self.current_buffer_idx = 0;
        self.width = 1;
        self.height = 1;
        self.first_configure = true;
        self.is_waiting_for_frame = false;
        self.needs_redraw = false;
    }

    fn configure(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        eprintln!("LayerShell surface configured by compositor {:?}", configure.new_size);
        self.width = NonZeroU32::new(configure.new_size.0).map_or(1920, NonZeroU32::get);
        self.height = NonZeroU32::new(configure.new_size.1).map_or(1080, NonZeroU32::get);
        self.pool = Some(SlotPool::new((self.width * self.height * 4) as usize, &self.shm).expect("pool creation failed"));
        self.buffers = [None, None];
        self.current_buffer_idx = 0;
        if self.first_configure {
            self.first_configure = false;
            self.draw(qh);
        }
    }
}

impl ShmHandler for SkollLayer {
    fn shm_state(&mut self) -> &mut Shm { &mut self.shm }
}

delegate_compositor!(SkollLayer);
delegate_output!(SkollLayer);
delegate_shm!(SkollLayer);
delegate_seat!(SkollLayer);
delegate_keyboard!(SkollLayer);
delegate_layer!(SkollLayer);
delegate_registry!(SkollLayer);

impl ProvidesRegistryState for SkollLayer {
    fn registry(&mut self) -> &mut RegistryState { &mut self.registry_state }
    registry_handlers![OutputState, SeatState];
}

impl SeatHandler for SkollLayer {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat_state }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = Some(
                self.seat_state
                    .get_keyboard(qh, &seat, None)
                    .expect("Failed to create keyboard"),
            );
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            if let Some(keyboard) = self.keyboard.take() {
                keyboard.release();
            }
            self.keyboard_focus = false;
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for SkollLayer {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wayland_client::protocol::wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[xkbcommon::xkb::Keysym],
    ) {
        if self.layer.as_ref().is_some_and(|layer| layer.wl_surface() == surface) {
            self.keyboard_focus = true;
        }
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wayland_client::protocol::wl_surface::WlSurface,
        _: u32,
    ) {
        if self.layer.as_ref().is_some_and(|layer| layer.wl_surface() == surface) {
            self.keyboard_focus = false;
            self.close_layer();
        }
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        if self.keyboard_focus {
            dbg_println!("KEY pressed: {:?}", event);
            if self.bubble_screensaver.is_active() {
                self.close_layer();
            } else if is_escape_key(u32::from(event.keysym)) {
                self.close_layer();
            } else if is_enter_key(u32::from(event.keysym)) {
                let to_close = self.launcher.key_enter();
                if to_close { self.close_layer(); }
            } else if event.keysym == keysyms::KEY_BackSpace.into() {
                self.launcher.key_backspace();
            } else if event.keysym == keysyms::KEY_Delete.into() {
                self.launcher.key_reset_query();
            } else if event.keysym == keysyms::KEY_space.into() {
                self.launcher.handle_key_space();
            } else if event.keysym == keysyms::KEY_Tab.into() {
                self.launcher.key_tab();
            } else if event.keysym == keysyms::KEY_Down.into() {
                self.launcher.key_down();
            } else if event.keysym == keysyms::KEY_Up.into() {
                self.launcher.key_up();
            } else if is_home_key(u32::from(event.keysym)) {
                self.launcher.key_home();
            } else if is_char_key(u32::from(event.keysym)) && let Some(c) = event.keysym.key_char() {
                self.launcher.handle_key_char(c);
            } else if is_number_key(u32::from(event.keysym)) && let Some(c) = event.keysym.key_char() {
                self.launcher.handle_key_num(c);
            } else if let Some(c) = event.keysym.key_char() {
                if "+-*/().>".contains(c) { // TODO: ">" is an exception here, because it is not for math but for mode selection... Consider handling it separately
                    self.launcher.handle_key_num(c);
                } else {
                    dbg_println!("{} {:?}", "KEY PRESSED".red(), event);
                }
            } else {
                dbg_println!("{} {:?}", "KEY PRESSED".red(), event);
            }
        }
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: u32,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::{LayerCommand, ScreensaverCommand, is_escape_key};
    use xkbcommon::xkb::keysyms;

    #[test]
    fn layer_command_names_are_normalized() {
        assert_eq!(LayerCommand::from_input("open"), Some(LayerCommand::Open));
        assert_eq!(LayerCommand::from_input("close"), Some(LayerCommand::Close));
        assert_eq!(LayerCommand::from_input("closed"), Some(LayerCommand::Close));
        assert_eq!(LayerCommand::from_input("hide"), Some(LayerCommand::Close));
        assert_eq!(LayerCommand::from_input("timer 10"), None);
    }

    #[test]
    fn screensaver_command_names_are_normalized() {
        assert_eq!(ScreensaverCommand::from_input("screensaver"), Some(ScreensaverCommand::Toggle));
        assert_eq!(ScreensaverCommand::from_input("screensaver on"), Some(ScreensaverCommand::On));
        assert_eq!(ScreensaverCommand::from_input("bubbles off"), Some(ScreensaverCommand::Off));
        assert_eq!(ScreensaverCommand::from_input("timer 10"), None);
    }

    #[test]
    fn escape_keysyms_are_detected() {
        assert!(is_escape_key(keysyms::KEY_Escape));
        assert!(is_escape_key(0xFF1B));
        assert!(!is_escape_key(keysyms::KEY_Return));
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for SkollLayer {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &wayland_client::Connection,
        _qh: &wayland_client::QueueHandle<Self>,
    ) {
        dbg_println!("Dispatch wlcompositor called");
    }
}

impl Dispatch<wl_region::WlRegion, ()> for SkollLayer {
    fn event(
        _state: &mut Self,
        _proxy: &wl_region::WlRegion,
        _event: wl_region::Event,
        _data: &(),
        _conn: &wayland_client::Connection,
        _qh: &wayland_client::QueueHandle<Self>,
    ) {
        dbg_println!("Dispatch wlregion called");
    }
}