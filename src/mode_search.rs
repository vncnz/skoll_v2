use cairo::Context;
use colored::Colorize;
use std::collections::HashMap;

use crate::config::Config;
use crate::launcher_data::{AppEntry, launch_detached, update_launch_history};
use crate::launcher_ui::{LauncherModule};
use crate::niri::{NiriWindow, focus_niri_window, get_niri_windows};
// use crate::time_of_scope::TimeOfScope;
use crate::utils::{cr_draw_image, cr_text_aligned, cr_text_aligned_pango, cr_color};
use crate::launcher_data::{load_app_entries, get_apps};

pub struct Search {
    dirty_ui: bool,
    query: String,
    apps: Vec<AppEntry>,
    results: Vec<AppEntry>,
    results_index: usize,
    option_index: usize,
    options: Vec<String>,
    niri_windows: HashMap<String,Vec<NiriWindow>>,

    info_units: HashMap<String, RatatoskrItem>,
    sorted_keys: Vec<String>,

    ratatoskr_results: Vec<RatatoskrResult>,
}

impl LauncherModule for Search {
    fn new () -> Search {
        let apps = load_app_entries().unwrap_or_default();
        let results = get_apps(&apps, &"".to_string());

        let info_units = HashMap::new();
        let sorted_keys = vec!["loadavg", "ram", "disk", "temperature", "volume", "weather", "display"].iter().map(|s| s.to_string()).collect();

        Search {
            query: String::new(),
            dirty_ui: true,
            apps,
            results,
            results_index: 0,
            option_index: 0,
            options: vec![],
            niri_windows: HashMap::new(),
            info_units,
            sorted_keys,
            ratatoskr_results: vec![],
        }
    }
    fn needs_redraw (&self) -> bool {
        self.dirty_ui
    }

    fn on_activate (&mut self, query: &str) {
        let windows = get_niri_windows();
        // eprintln!("{windows:?}");
        let mut windows_map: HashMap<String,Vec<NiriWindow>> = HashMap::new();
        for w in windows {
            if !windows_map.contains_key(&w.app_id) {
                windows_map.insert(w.app_id.to_owned(), vec![w.clone()]);
            } else if let Some(arr) = windows_map.get_mut(&w.app_id) {
                arr.push(w);
            }
        }
        // eprintln!("{windows_map:?}");
        self.niri_windows = windows_map;
        // self.results_index = 0;
        self.update_query(query);
        self.reset_options();
    }

    fn key_tab (&mut self) {
        if self.options.len() > 0 {
            self.option_index = (self.option_index + 1) % self.options.len();
            self.dirty_ui = true;
        }
    }

    fn key_home (&mut self) {
        self.results_index = 0;
        self.dirty_ui = true;
    }

    fn key_down (&mut self) {
        let result_count = self.current_result_count();
        if self.results_index < result_count.saturating_sub(1) {
            self.results_index += 1;
            self.reset_options();
            self.dirty_ui = true;
        }
    }

    fn key_up (&mut self) {
        if self.results_index > 0 {
            self.results_index -= 1;
            self.reset_options();
            self.dirty_ui = true;
        }
    }

    fn key_enter (&mut self) -> bool {
        if is_ratatoskr_query(&self.query) {
            return false;
        }

        if self.results_index >= self.results.len() {
            return false;
        }
        let entry: &AppEntry = &self.results[self.results_index];
        eprintln!("{} {:?}", "ENTER PRESSED".yellow(), entry);
        eprintln!("self.option_index: {}", self.option_index);
        eprintln!("{:?}", self.niri_windows.get(&entry.appid));

        if self.option_index > 0 {
            if let Some(windows) = self.niri_windows.get(&entry.appid) {
                // eprintln!("{windows:?}");
                if self.option_index - 1 < windows.len() {
                    let res = focus_niri_window(windows[self.option_index - 1].id);
                    eprintln!("Result {res:?}");
                }
            }
        } else {
            update_launch_history(&entry);
            let _ = launch_detached(&entry.exec);
            eprintln!("launch_detached ran!");
        }
        true
    }

    /// Update the query, reset candidate options, requires UI redraw
    fn update_query (&mut self, query: &str) {
        self.query = query.to_string();
        self.results = get_apps(&self.apps, &self.query);
        self.update_ratatoskr_results();
        self.results_index = 0;
        self.reset_options();
        self.dirty_ui = true;
    }

    fn draw (&mut self, config: &Config, cr: &Context, _rect_width: f64, _rect_height: f64, x_alignment: f64, y_alignment: f64) {

        eprintln!("{} {:?}", "DRAWING SEARCH".green(), self.query);

        if is_ratatoskr_query(&self.query) {
            self.draw_ratatoskr_results(config, cr, x_alignment, y_alignment);
            self.dirty_ui = false;
            return;
        }

        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        cr.set_font_size(18.0);
        cr_text_aligned(cr, "execute".into(), x_alignment, y_alignment, 1.0, 0.0);

        // let accent = (1.0, 0.2, 0.5, 1.0);
        // let white = (1.0, 1.0, 1.0, 1.0);
        let gray0 = (0.7, 0.7, 0.7, 1.0);
        let gray1 = (0.5, 0.5, 0.5, 1.0);

        if self.results.len() > 0 {

            cr.set_font_size(18.0);

            // Previous option (if any)
            if self.results_index > 0 {
                let (_xt, _yt) = self.draw_app_result(&cr, self.results_index - 1, true, x_alignment, y_alignment - 24.0, gray1);
            }

            // Selected option
            let (xt, _yt) = self.draw_app_result(&cr, self.results_index, false, x_alignment, y_alignment, gray0);

            // Draw options for the selected line
            let mut xx = x_alignment + xt + 20.0;
            let opts = self.options.len();
            for opt in 0..opts {
                cr_color(&cr, if self.option_index == opt { config.accent_color } else { gray1 });
                let (lx, _) = cr_text_aligned(cr, self.options[opt].clone().into(), xx, y_alignment, 0.0, 0.0);
                xx += lx + 8.0;
            }

            // Next options (if any)
            for idx in 1..=3 {
                if self.results_index + idx < self.results.len() {
                    let (_xt, _yt) = self.draw_app_result(&cr, self.results_index + idx, true, x_alignment, y_alignment + (24.0 * idx as f64), gray1);
                }
            }

            // rounded_rect_gradient(cr, sep, 0.0, 10.0, 30.0, 0.0, vec![(0.0, (1.0, 0.0, 0.0, 0.4))], crate::utils::GradientDirection::Horizontal, false, None);

        } else {
            cr_text_aligned(cr, "No results".into(), x_alignment + 80.0, y_alignment, 0.0, 0.0);
        }

        self.dirty_ui = false;
    }
}

impl Search {

    /// Draw the single query result on the cairo::Context
    fn draw_app_result (&mut self, cr: &Context, idx: usize, plain: bool, x: f64, y: f64, color: (f64, f64, f64, f64)) -> (f64, f64) {
        let entry: &AppEntry = &self.results[idx];
        let (s1, s2) = if plain {
            ("".to_string(), entry.name.clone())
        } else if entry.name.to_lowercase().starts_with(&self.query.to_lowercase()) {
            (self.query.clone(), entry.name[self.query.len()..entry.name.len()].to_string())
        } else {
            (self.query.clone(), format!(" ({})", entry.name.to_string()))
        };
        // let result_text = format!("{} - {}", entry.name, entry.comment);
        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        let (xt, yt) = cr_text_aligned(cr, s1, x + 36.0, y, 0.0, 0.0);
        cr.set_source_rgba(color.0, color.1, color.2, color.3);
        let (xt1, yt1) = cr_text_aligned(cr, s2, x + 36.0 + xt + 2.0, y, 0.0, 0.0);

        if let Some(icon_path) = entry.icon_path.as_ref() {
            cr_draw_image(&cr, &icon_path, x + 10.0, y - 16.0, 20.0, 20.0);
            // eprintln!("{icon_path:?}");
        }
        (36.0 + xt + 2.0 + xt1, yt.max(yt1))
    }

    /// Recalc options for candidate-for-launch application
    fn reset_options (&mut self) {
        self.option_index = 0;
        self.options = vec![];
        if self.results_index < self.results.len() {
            let key = &self.results[self.results_index].appid;
            if self.niri_windows.contains_key(key) {
                self.options.push("[new]".to_string());
                for w in self.niri_windows.get(key).expect("niri_windows missing key") {
                    self.options.push(format!("[ws {}]", w.workspace_id));
                }
            }
        }
    }

    fn draw_ratatoskr_results(&mut self, _config: &Config, cr: &Context, x_alignment: f64, y_alignment: f64) {
        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        cr.set_font_size(18.0);
        cr_text_aligned(cr, "execute".into(), x_alignment, y_alignment, 1.0, 0.0);

        if self.results_index > 0 {
            self.draw_ratatoskr_result(self.results_index - 1, true, cr, x_alignment, y_alignment - 24.0);
        }

        self.draw_ratatoskr_result(self.results_index, false, cr, x_alignment, y_alignment);

        for idx in 1..=3 {
            if self.results_index + idx < self.ratatoskr_results.len() {
                self.draw_ratatoskr_result(self.results_index + idx, true, cr, x_alignment, y_alignment + 24.0 * idx as f64);
            }
        }
    }

    fn draw_ratatoskr_result(&mut self, idx: usize, plain: bool, cr: &Context, x: f64, y: f64) {
        let Some(result) = self.ratatoskr_results.get(idx) else {
            return;
        };

        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        cr.set_font_size(18.0);
        cr_color(cr, result.color);
        cr_text_aligned_pango(cr, result.icon.clone().into(), 18.0, x + 15.0, y, 0.5, 0.5).ok();

        if plain {
            let (r,g,b, _a) = result.color;
            cr_color(cr, (r*0.7,g*0.7,b*0.7, 1.0));
            cr_text_aligned(cr, result.name.clone().into(), x + 36.0, y, 0.0, 0.0);
        } else {
            cr_color(cr, (1.0, 1.0, 1.0, 1.0));
            let (query_width, _query_height) = cr_text_aligned(cr, self.query.clone().into(), x + 36.0, y, 0.0, 0.0);
            cr_color(cr, result.color);
            let mut text_x = x + 36.0 + query_width + 2.0;

            if result.text_segments.is_empty() {
                cr_text_aligned(cr, format!(" · {} · {}", result.name, result.text).into(), text_x, y, 0.0, 0.0);
            } else {
                let (prefix_width, _prefix_height) = cr_text_aligned(cr, format!(" · {} · ", result.name).into(), text_x, y, 0.0, 0.0);
                text_x += prefix_width;

                cr_color(cr, (0.7, 0.7, 0.7, 1.0));
                for (idx, segment) in result.text_segments.iter().enumerate() {
                    if idx > 0 {
                        let (separator_width, _separator_height) = cr_text_aligned(cr, "  ·  ".into(), text_x, y, 0.0, 0.0);
                        text_x += separator_width;
                    }
                    cr_color(cr, segment.color);
                    let (segment_width, _segment_height) = cr_text_aligned(cr, segment.text.clone(), text_x, y, 0.0, 0.0);
                    text_x += segment_width;
                }
            }
        }
    }

    fn current_result_count(&self) -> usize {
        if is_ratatoskr_query(&self.query) {
            self.ratatoskr_results.len()
        } else {
            self.results.len()
        }
    }

    fn update_ratatoskr_results(&mut self) {
        self.ratatoskr_results.clear();
        if !is_ratatoskr_query(&self.query) {
            return;
        }

        if let Some(unit) = self.info_units.get("network") {
            self.ratatoskr_results.push(RatatoskrResult {
                name: "Network".into(),
                icon: unit.icon.clone(),
                text: unit.text.clone(),
                text_segments: vec![],
                color: unit.color,
            });
        }

        if let Some(unit) = self.info_units.get("battery") {
            self.ratatoskr_results.push(RatatoskrResult {
                name: "Internal battery".into(),
                icon: unit.icon.clone(),
                text: unit.text.clone(),
                text_segments: vec![],
                color: unit.color,
            });
        }

        if let Some(unit) = self.info_units.get("bt-batteries") {
            self.ratatoskr_results.push(RatatoskrResult {
                name: "External batteries".into(),
                icon: unit.icon.clone(),
                text: unit.text.clone(),
                text_segments: vec![],
                color: unit.color,
            });
        }

        let mut metrics: Vec<String> = Vec::new();
        let mut text_segments: Vec<RatatoskrTextSegment> = Vec::new();
        for key in &self.sorted_keys {
            if matches!(key.as_str(), "network" | "bt-batteries" | "ratatoskr" | "battery") {
                continue;
            }
            if let Some(unit) = self.info_units.get(key) {
                let text = format!("{} {}", unit.icon, unit.text);
                metrics.push(text.clone());
                text_segments.push(RatatoskrTextSegment {
                    text,
                    color: unit.color,
                });
            }
        }
        if !metrics.is_empty() {
            self.ratatoskr_results.push(RatatoskrResult {
                name: "Metrics".into(),
                icon: "󰬢".into(),
                text: metrics.join("  ·  "),
                text_segments,
                color: (0.7, 0.7, 0.7, 1.0),
            });
        }
    }
}


use crate::data::PartialMsg;
use crate::utils::get_color_gradient;
use crate::data::UPowerDeviceKind;
use crate::data::BluetoothStats;
use crate::utils::select_icon;
use serde::Deserialize;
use crate::jstr;

pub struct RatatoskrItem {
    icon: String,
    text: String,
    color: (f64, f64, f64, f64),
    warning: f64
}
impl RatatoskrItem {
    pub fn new (icon: String, text: String, color: (f64, f64, f64, f64), warning: f64) -> RatatoskrItem {
        return RatatoskrItem { icon, text, color, warning }
    }
}

pub struct RatatoskrResult {
    name: String,
    icon: String,
    text: String,
    color: (f64, f64, f64, f64),
    text_segments: Vec<RatatoskrTextSegment>,
}

pub struct RatatoskrTextSegment {
    pub text: String,
    pub color: (f64, f64, f64, f64),
}

impl Search { // for ratatoskr stuff
    pub fn process_new_message(&mut self, data: PartialMsg, hide_missing_ratatoskr: bool) {
        let res = data.resource.as_str();

        let mut toadd: Option<(String, RatatoskrItem)> = None;
        let mut reset = false;
        let mut color = get_color_gradient(data.warning);
        let div = 1.0; // 0.5 + 0.5*data.warning.powf(0.5);
        color = (color.0 * div, color.1 * div, color.2 * div, 1.0);
        match res {
            "loadavg" => {
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new("󰬢".into(), format!("{} {} {}", info["m1"], info["m5"], info["m15"]), color, data.warning)));
                }
            },
            "ram" => {
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new("󰍛".into(), format!("{}% / {}%", info["mem_percent"], info["swap_percent"]), color, data.warning)));
                }
            },
            "disk" => {
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new("󰋊".into(), format!("{}%", info["used_percent"]), color, data.warning)));
                }
            },
            "network" => {
                if let Some(info) = &data.data {
                    if info["conn_type"] == "ethernet" {
                        toadd = Some((res.to_string(), RatatoskrItem::new("󰈀".into(), format!("(ETH) {}", info["ip"].as_str().unwrap_or("unknown")), color, data.warning)));
                    } else {
                        let icon = info["icon"].as_str().unwrap_or("󰤨");
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), format!("{}% {} {}", info["signal"], info["ip"].as_str().unwrap_or("unknown"), info["ssid"].as_str().unwrap_or("")), color, data.warning)));
                    }
                }
            },
            "temperature" => {
                if let Some(info) = &data.data {
                    let v = info["value"].as_f64().unwrap_or(0.0);
                    let icon = info["icon"].as_str().unwrap_or("TEMP");
                    if v > 0.0 {
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), format!("{v:.0}°C"), color, data.warning)));
                    } else {
                        // toadd = Some((res.to_string(), RatatoskrItem::new("(NO TEMP)".to_owned(), (0.4, 0.4, 0.4, 1.0))));
                    }
                }
            },
            "volume" => {
                if let Some(info) = &data.data {
                    let v = info["value"].as_f64().unwrap_or(0.0);
                    let icon: &str;

                    if info.get("headphones").unwrap().as_i64().unwrap() == 1 { icon = ""; }
                    else {
                        let slice: &[&str] = &["", "", ""].as_slice();
                        icon = select_icon(0.0, 100.0, v, slice).unwrap();
                    }

                    if v > 0.0 {
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), format!("{:.0}%", v), color, data.warning)));
                    } else {
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), "[MUTED]".to_owned(),  (0.4, 0.4, 0.4, 1.0), data.warning)));
                    }
                }
            },
            "battery" => {
                if let Some(info) = &data.data {
                    let (bat_symb, mut color) = match info["state"].as_str() {
                        Some("Charging") => { ("󱐋", get_color_gradient(data.warning)) },
                        Some("Discharging") => { ("󰯆", get_color_gradient(data.warning.max(0.5))) },
                        _ => { ("󱞜", get_color_gradient(data.warning)) }
                    };
                    // let icon = info["icon"].as_str().unwrap_or("BAT");
                    let eta = info["eta"].as_f64().unwrap_or_default().round() as i32;
                    let h = eta / 60;
                    let m = eta % 60;
                    let div = 1.0; // 2.0 - data.warning;
                    color = (color.0 / div, color.1 / div, color.2 / div, 1.0);
                    let perc = info["percentage"].as_f64().unwrap_or(0.0);
                    let watt = info["watt"].as_f64().unwrap_or(0.0);
                    let text: String = if eta > 0 { format!("{perc:.0}% / {watt:.0}W / {h}h{m}m").to_string() }
                                             else { format!("{perc:.0}% / stable").to_string() };
                    toadd = Some((res.to_string(), RatatoskrItem::new(bat_symb.into(), text, color, data.warning)));
                }
            },
            "ratatoskr" => {
                if data.warning == 1.0 && !hide_missing_ratatoskr {
                    toadd = Some((res.to_string(), RatatoskrItem::new("R".into(), format!("[RATATOSKR DISCONNECTED]"), color, data.warning)));
                }
                reset = true;
            },
            // "display" => {},
            // "pipewire" => {},
            "weather" => {
                // {"icon": "", "text": "Fog", "temp": 8, "temp_real": 9, "temp_unit": "°C", "day": "0", "icon_name": "fog.svg", "sunrise": "07:15", "sunset": "16:48", "sunrise_mins": 435, "sunset_mins": 1008, "daylight": 34385.75, "locality": "Desenzano Del Garda", "humidity": 99}
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new(jstr!(info, "icon", "").into(), format!("{} {:.0}{}", jstr!(info, "text", ""), info["temp"], jstr!(info, "temp_unit", "")), color, data.warning)));
                }
            },
            "bt-batteries" => {
                if let Some(blue) = &data.data {
                    if let Ok(b) = BluetoothStats::deserialize(blue.clone()) {
                        let mut sp = "".to_string();
                        // log_to_file(format!("{:?}", b));
                        for dev in b.devices.clone().iter() { // .filter(|dv| dv.is_bluetooth) {
                            let icon = match (&dev.kind, dev.is_bluetooth) {
                                (UPowerDeviceKind::Mouse, true) => "󰦋",
                                (UPowerDeviceKind::Mouse, false) => "󰍽",
                                (UPowerDeviceKind::Phone, true) => "󰏳",
                                (UPowerDeviceKind::Phone, false) => "󰏲",
                                (UPowerDeviceKind::Tablet, _) => "",
                                (UPowerDeviceKind::RemoteControl, _) => "󰻅",
                                (UPowerDeviceKind::Speakers, _) => "󰦢",
                                (UPowerDeviceKind::Headphones, true) => "󰥰",
                                (UPowerDeviceKind::Headset, true) => "󰥰",
                                (UPowerDeviceKind::GamingInput, _) => "󱤙",
                                (UPowerDeviceKind::Keyboard, _) => "󰌌",
                                (_, true) => "󰂱",
                                (_, false) => "󰾰"
                            };
                            let prev = format!("{}", sp);
                            sp = format!("{} [{} {:.0}%]", prev, icon, dev.percentage);
                            // log_to_file(format!("{}", sp));
                        }
                        color.3 = 1.0;
                        toadd = Some((res.to_string(), RatatoskrItem::new("BT".into(), sp, color, data.warning)));
                    }
                }
            },
            _ => {
                // toadd = Some((res.to_string(), InfoUnit::new(format!("[{}]", data.resource), color)));
            }
        }

        if reset {
            self.reset();
        }
        if let Some((key, unit)) = toadd {
            self.update(key, unit);
        }
    }

    pub fn reset (&mut self) {
        self.info_units.clear();
        self.update_ratatoskr_results();
    }

    pub fn update (&mut self, id: String, unit: RatatoskrItem) {
        // eprintln!("Updating RatatoskrModule with id: {}, text: {}, color: {:?}", id, unit.text, unit.color);
        /* if id == "ratatoskr" {
            self.info_units.clear();
        } */
        if !self.sorted_keys.contains(&id) {
            self.sorted_keys.push(id.clone());
        }
        self.info_units.insert(id, unit);
        self.update_ratatoskr_results();
        self.dirty_ui = true;
    }
}

fn is_ratatoskr_query(query: &str) -> bool {
    query.to_lowercase().starts_with("rat")
}

#[cfg(test)]
mod ratatoskr_query_tests {
    use super::is_ratatoskr_query;

    #[test]
    fn recognizes_rat_prefix_case_insensitively() {
        assert!(is_ratatoskr_query("rat"));
        assert!(is_ratatoskr_query("Ratatoskr"));
        assert!(is_ratatoskr_query("RAT metrics"));
        assert!(is_ratatoskr_query("rate"));
        assert!(!is_ratatoskr_query("firefox"));
    }
}