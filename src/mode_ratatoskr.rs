use cairo::Context;
use colored::Colorize;
use std::collections::HashMap;
use serde::Deserialize;

use crate::config::Config;
use crate::data::{BluetoothStats, PartialMsg, UPowerDeviceKind};
use crate::jstr;
use crate::launcher_ui::{LauncherModule};
use crate::utils::{cr_color, cr_text_aligned, cr_text_aligned_pango, get_color_gradient, select_icon};

pub struct Ratatoskr {
    dirty_ui: bool,
    query: String,
    info_units: HashMap<String, RatatoskrItem>,
    sorted_keys: Vec<String>
}

pub struct RatatoskrItem {
    icon: String,
    text: String,
    color: (f64, f64, f64, f64)
}
impl RatatoskrItem {
    pub fn new (icon: String, text: String, color: (f64, f64, f64, f64)) -> RatatoskrItem {
        return RatatoskrItem { icon, text, color }
    }
}

// static MAX_HISTORY_LEN: usize = 10;
// static LABELS: [&str; 13] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "l", "m", "n", "o"];

impl LauncherModule for Ratatoskr {
    fn new () -> Ratatoskr {
        let info_units = HashMap::new();
        let sorted_keys = vec!["loadavg", "ram", "disk", "temperature", "volume", "weather", "display"].iter().map(|s| s.to_string()).collect();
        Ratatoskr {
            query: String::new(),
            dirty_ui: true,
            info_units,
            sorted_keys
        }
    }
    fn on_activate (&mut self, query: &str) {
        self.update_query(query);
    }
    fn needs_redraw (&self) -> bool {
        self.dirty_ui
    }

    fn key_tab (&mut self) {
        // TODO: Handle key tab event for calculator
    }

    fn key_home (&mut self) {
        // TODO: Handle key home event for calculator
    }

    fn key_down (&mut self) {
        // TODO: Handle key down event for calculator
    }

    fn key_up (&mut self) {
        // TODO: Handle key up event for calculator
    }

    fn key_enter (&mut self) -> bool {
        /* if let Ok(r) = self.result {
            if self.history.len() > MAX_HISTORY_LEN {
                self.history.truncate(MAX_HISTORY_LEN);
            }
            let next_label = self
                .history
                .first()
                .map(|(_, _, label)| label.as_str())
                .and_then(|label| LABELS.iter().position(|candidate| *candidate == label))
                .map(|pos| LABELS.iter().nth((pos + 1) % LABELS.len()).copied().unwrap())
                .unwrap_or(LABELS.get(0).unwrap());

            self.history.insert(0, (self.query.clone(), r, next_label.to_string()));
            self.query = String::new();
            self.result = Err(Error::EOF);
            self.dirty_ui = true;
        } */
        false
    }

    fn update_query (&mut self, query: &str) {
        let q =
            if query.len() > 1 && query.to_string().chars().nth(1) == Some(' ') { &query.to_string()[2..] }
            else if query.len() > 0 { &query.to_string()[1..] }
            else { query };
        eprint!("{} {}", "Query:".yellow(), query);
        /* let mut map: BTreeMap<String, f64> = BTreeMap::new();

        let len = self.history.len();
        for i in 0..len {
            if let Some((_q, v, c)) = self.history.get(i) {
                eprint!("{} {c} {}", "Looking for char:".yellow(), query.contains(c));
                if query.contains(c) {
                    eprint!("{} {c} = {v}", "Inserting char:".yellow());
                    map.insert(c.into(), *v);
                }
            }

        }
        self.result = fasteval::ez_eval(query, &mut map); */
        self.query = q.to_string();
        self.dirty_ui = true;
    }

    fn draw (&mut self, _config: &Config, cr: &Context, _rect_width: f64, _rect_height: f64, x_alignment: f64, y_alignment: f64) {

        self.dirty_ui = false;

        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        cr.set_font_size(18.0);
        cr_text_aligned(cr, "metrics".into(), x_alignment, y_alignment, 1.0, 0.5);

        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        let (_xt,_yt) = cr_text_aligned(cr, self.query.clone(), x_alignment + 36.0, y_alignment, 0.0, 0.5);

        /* if !self.query.is_empty() {
            let text: String = if let Ok(res) = self.result { format!(" = {res}").to_string() } else { " ?".to_string() };
            cr.set_source_rgba(0.7, 0.7, 0.7, 1.0);
            let (_xt,_yt) = cr_text_aligned(cr, text, x_alignment + 36.0 + xt + 10.0, y_alignment, 0.0, 0.5);
        } */

        let mut i = 0;
        for key in &self.sorted_keys {
            if let Some(unit) = self.info_units.get(key) {
                cr_color(&cr, unit.color);
                let (_lx, _) = cr_text_aligned_pango(cr, (&unit.icon).into(), 18.0, x_alignment + 15.0, y_alignment + ((i+1) as f64)*24.0, 0.5, 0.5).unwrap();
                let (_lx, _) = cr_text_aligned_pango(cr, (&unit.text).into(), 18.0, x_alignment + 36.0, y_alignment + ((i+1) as f64)*24.0, 0.0, 0.5).unwrap();
                // let (lx, _) = cr_text_aligned(cr, (&unit.text).into(), xx, rect_height - 10.0, 0.0, 1.0);
                // xx += lx + 24.0;
                i += 1;
            }
        }

        /* let len = self.history.len();
        for i in 0..len {

            let (query, result, letter) = self.history.get(i).unwrap();
            cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
            let (xt,_yt) = cr_text_aligned(cr, query.clone(), x_alignment + 36.0, y_alignment + ((i+1) as f64)*24.0, 0.0, 0.5);

            let text: String = format!(" = {result}").to_string();
            cr.set_source_rgba(0.7, 0.7, 0.7, 1.0);
            let (_xt,_yt) = cr_text_aligned(cr, text, x_alignment + 36.0 + xt + 10.0, y_alignment + ((i+1) as f64)*24.0, 0.0, 0.5);

            let idx = len - i - 1;
            // if let Ok(c) = std::str::from_utf8(&[(idx as u8 + 97)]) {
            let text: String = format!("{letter}").to_string();
            cr_color(&cr, config.accent_color);
            let (_xt,_yt) = cr_text_aligned(cr, text, x_alignment + 30.0, y_alignment + ((i+1) as f64)*24.0, 1.0, 0.5);
            // }
        } */
    }
}

impl Ratatoskr {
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
                    toadd = Some((res.to_string(), RatatoskrItem::new("󰬢".into(), format!("{} {} {}", info["m1"], info["m5"], info["m15"]), color)));
                }
            },
            "ram" => {
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new("󰍛".into(), format!("{}% / {}%", info["mem_percent"], info["swap_percent"]), color)));
                }
            },
            "disk" => {
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new("󰋊".into(), format!("{}%", info["used_percent"]), color)));
                }
            },
            "network" => {
                if let Some(info) = &data.data {
                    if info["conn_type"] == "ethernet" {
                        toadd = Some((res.to_string(), RatatoskrItem::new("󰈀".into(), format!("(ETH) {}", info["ip"].as_str().unwrap()), color)));
                    } else {
                        let icon = info["icon"].as_str().unwrap_or("󰤨");
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), format!("{}% {} {}", info["signal"], info["ip"].as_str().unwrap(), info["ssid"].as_str().unwrap()), color)));
                    }
                }
            },
            "temperature" => {
                if let Some(info) = &data.data {
                    let v = info["value"].as_f64().unwrap_or(0.0);
                    let icon = info["icon"].as_str().unwrap_or("TEMP");
                    if v > 0.0 {
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), format!("{v:.0}°C"), color)));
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
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), format!("{:.0}%", v), color)));
                    } else {
                        toadd = Some((res.to_string(), RatatoskrItem::new(icon.into(), "[MUTED]".to_owned(),  (0.4, 0.4, 0.4, 1.0))));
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
                    toadd = Some((res.to_string(), RatatoskrItem::new(bat_symb.into(), text, color)));
                }
            },
            "ratatoskr" => {
                if data.warning == 1.0 && !hide_missing_ratatoskr {
                    toadd = Some((res.to_string(), RatatoskrItem::new("R".into(), format!("[RATATOSKR DISCONNECTED]"), color)));
                }
                reset = true;
            },
            // "display" => {},
            // "pipewire" => {},
            "weather" => {
                // {"icon": "", "text": "Fog", "temp": 8, "temp_real": 9, "temp_unit": "°C", "day": "0", "icon_name": "fog.svg", "sunrise": "07:15", "sunset": "16:48", "sunrise_mins": 435, "sunset_mins": 1008, "daylight": 34385.75, "locality": "Desenzano Del Garda", "humidity": 99}
                if let Some(info) = &data.data {
                    toadd = Some((res.to_string(), RatatoskrItem::new(jstr!(info, "icon", "").into(), format!("{} {:.0}{}", jstr!(info, "text", ""), info["temp"], jstr!(info, "temp_unit", "")), color)));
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
                        toadd = Some((res.to_string(), RatatoskrItem::new("BT".into(), sp, color)));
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
        self.dirty_ui = true;
    }
}