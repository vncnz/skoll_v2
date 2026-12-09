use cairo::Context;

use crate::{config::Config, data::CountdownData, dbg_println, utils::{cr_color, cr_text_aligned, cr_text_aligned_pango, get_color_gradient}};
use colored::Colorize;

pub struct ExtraModule {
    countdown_data: CountdownData,
    dirty_ui: bool
}

impl ExtraModule {
    pub fn new() -> ExtraModule {
        return ExtraModule {
            countdown_data: CountdownData {
                active: false,
                direction: crate::data::CountdownDirection::Down,
                passed: false,
                progress: 0.0,
                remaining_secs: 0,
                text: "".to_string(),
                warn: 0.0
            },
            dirty_ui: true
        }
    }

    pub fn needs_redraw(&self) -> bool {
        self.dirty_ui
    }

    pub fn update_countdown (&mut self, data: CountdownData) {
        // dbg_println!("{} {:?}", "Update countdown".yellow(), data);
        self.countdown_data = data;
        self.dirty_ui = true;
    }

    pub fn draw (&mut self, _config: &Config, cr: &Context, _rect_width: f64, _rect_height: f64, x_alignment: f64, y_alignment: f64) {

        let mut y = y_alignment + 5.0;

        if self.countdown_data.active {
            let passed = self.countdown_data.passed;
            let color = if passed { get_color_gradient(1.0) } else { get_color_gradient(self.countdown_data.warn) };
            cr_color(cr, color);
            cr.set_font_size(14.0);
            let text = format!("{} {}", if passed { "󱫍" } else { "󱫡" }, self.countdown_data.text);
            let _ = cr_text_aligned_pango(cr, text, 14.0, x_alignment, y, 1.0, 0.0);
        }

        self.dirty_ui = false;
    }
}