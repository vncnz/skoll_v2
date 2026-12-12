use cairo::Context;
use serde::Deserialize;
use std::collections::HashMap;

use crate::config::Config;
use crate::data::{BluetoothStats, PartialMsg, UPowerDeviceKind};
use crate::launcher_ui::LauncherModule;
use crate::utils::{
    cr_color, cr_text_aligned, cr_text_aligned_pango, get_color_gradient, select_icon,
};
use crate::jstr;

struct DashboardItem {
    icon: String,
    text: String,
    color: (f64, f64, f64, f64),
    warning: f64,
}

impl DashboardItem {
    fn new(icon: String, text: String, color: (f64, f64, f64, f64), warning: f64) -> Self {
        Self {
            icon,
            text,
            color,
            warning,
        }
    }
}

struct DashboardResult {
    name: String,
    icon: String,
    text: String,
    color: (f64, f64, f64, f64),
    text_segments: Vec<DashboardTextSegment>,
}

struct DashboardTextSegment {
    text: String,
    color: (f64, f64, f64, f64),
}

pub struct Dashboard {
    dirty_ui: bool,
    query: String,
    results_index: usize,
    info_units: HashMap<String, DashboardItem>,
    sorted_keys: Vec<String>,
    results: Vec<DashboardResult>,
}

impl LauncherModule for Dashboard {
    fn new() -> Self {
        Self {
            dirty_ui: true,
            query: String::new(),
            results_index: 1,
            info_units: HashMap::new(),
            sorted_keys: vec![
                "loadavg",
                "ram",
                "disk",
                "temperature",
                "volume",
                "weather",
                "display",
            ]
            .iter()
            .map(|key| key.to_string())
            .collect(),
            results: Vec::new(),
        }
    }

    fn needs_redraw(&self) -> bool {
        self.dirty_ui
    }

    fn on_activate(&mut self, query: &str) {
        self.update_query(query);
    }

    fn key_tab(&mut self) {}

    fn key_home(&mut self) {
        self.results_index = 1;
        self.dirty_ui = true;
    }

    fn key_down(&mut self) {
        if self.results_index < self.results.len().saturating_sub(1) {
            self.results_index += 1;
            self.dirty_ui = true;
        }
    }

    fn key_up(&mut self) {
        if self.results_index > 0 {
            self.results_index -= 1;
            self.dirty_ui = true;
        }
    }

    fn key_enter(&mut self) -> bool {
        false
    }

    fn update_query(&mut self, query: &str) {
        self.query = query.to_string();
        self.update_results();
        self.results_index = self.results_index.min(self.results.len().saturating_sub(1));
        self.dirty_ui = true;
    }

    fn draw(
        &mut self,
        _config: &Config,
        cr: &Context,
        _rect_width: f64,
        _rect_height: f64,
        x_alignment: f64,
        y_alignment: f64,
    ) {
        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        cr.set_font_size(18.0);
        cr_text_aligned(cr, "check".into(), x_alignment, y_alignment, 1.0, 0.0).unwrap_or_default();

        if self.results_index > 0 {
            self.draw_result(self.results_index - 1, cr, x_alignment, y_alignment - 24.0, 0.7);
        }

        self.draw_result(self.results_index, cr, x_alignment, y_alignment, 0.85);

        for idx in 1..=3 {
            if self.results_index + idx < self.results.len() {
                self.draw_result(
                    self.results_index + idx,
                    cr,
                    x_alignment,
                    y_alignment + 24.0 * idx as f64,
                    0.7,
                );
            }
        }

        self.dirty_ui = false;
    }
}

impl Dashboard {
    pub fn process_new_message(&mut self, data: PartialMsg, hide_missing_ratatoskr: bool) {
        let resource = data.resource.as_str();
        let mut to_add: Option<(String, DashboardItem)> = None;
        let mut reset = false;
        let mut color = get_color_gradient(data.warning);
        color = (color.0, color.1, color.2, 1.0);

        match resource {
            "loadavg" => {
                if let Some(info) = &data.data {
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(
                            "󰬢".into(),
                            format!("{} {} {}", info["m1"], info["m5"], info["m15"]),
                            color,
                            data.warning,
                        ),
                    ));
                }
            }
            "ram" => {
                if let Some(info) = &data.data {
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(
                            "󰍛".into(),
                            format!("{}% / {}%", info["mem_percent"], info["swap_percent"]),
                            color,
                            data.warning,
                        ),
                    ));
                }
            }
            "disk" => {
                if let Some(info) = &data.data {
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(
                            "󰋊".into(),
                            format!("{}%", info["used_percent"]),
                            color,
                            data.warning,
                        ),
                    ));
                }
            }
            "network" => {
                if let Some(info) = &data.data {
                    if info["conn_type"] == "ethernet" {
                        to_add = Some((
                            resource.to_string(),
                            DashboardItem::new(
                                "󰈀".into(),
                                format!("(ETH) {}", info["ip"].as_str().unwrap_or("unknown")),
                                color,
                                data.warning,
                            ),
                        ));
                    } else {
                        let icon = info["icon"].as_str().unwrap_or("󰤨");
                        to_add = Some((
                            resource.to_string(),
                            DashboardItem::new(
                                icon.into(),
                                format!(
                                    "{}% {} {}",
                                    info["signal"],
                                    info["ip"].as_str().unwrap_or("unknown"),
                                    info["ssid"].as_str().unwrap_or("")
                                ),
                                color,
                                data.warning,
                            ),
                        ));
                    }
                }
            }
            "temperature" => {
                if let Some(info) = &data.data {
                    let value = info["value"].as_f64().unwrap_or(0.0);
                    let icon = info["icon"].as_str().unwrap_or("TEMP");
                    if value > 0.0 {
                        to_add = Some((
                            resource.to_string(),
                            DashboardItem::new(
                                icon.into(),
                                format!("{value:.0}°C"),
                                color,
                                data.warning,
                            ),
                        ));
                    }
                }
            }
            "volume" => {
                if let Some(info) = &data.data {
                    let value = info["value"].as_f64().unwrap_or(0.0);
                    let icon: &str;
                    if info.get("headphones").unwrap().as_i64().unwrap() == 1 {
                        icon = "";
                    } else {
                        let icons: &[&str] = &["", "", ""];
                        icon = select_icon(0.0, 100.0, value, icons).unwrap();
                    }
                    let (text, item_color) = if value > 0.0 {
                        (format!("{value:.0}%"), color)
                    } else {
                        ("[MUTED]".to_owned(), (0.4, 0.4, 0.4, 1.0))
                    };
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(icon.into(), text, item_color, data.warning),
                    ));
                }
            }
            "battery" => {
                if let Some(info) = &data.data {
                    let (battery_icon, mut battery_color) = match info["state"].as_str() {
                        Some("Charging") => ("󱐋", get_color_gradient(data.warning)),
                        Some("Discharging") => {
                            ("󰯆", get_color_gradient(data.warning.max(0.5)))
                        }
                        _ => ("󱞜", get_color_gradient(data.warning)),
                    };
                    let eta = info["eta"].as_f64().unwrap_or_default().round() as i32;
                    let hours = eta / 60;
                    let minutes = eta % 60;
                    battery_color.3 = 1.0;
                    let percentage = info["percentage"].as_f64().unwrap_or(0.0);
                    let watt = info["watt"].as_f64().unwrap_or(0.0);
                    let text = if eta > 0 {
                        format!("{percentage:.0}% / {watt:.0}W / {hours}h{minutes}m")
                    } else {
                        format!("{percentage:.0}% / stable")
                    };
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(battery_icon.into(), text.into(), battery_color, data.warning),
                    ));
                }
            }
            "ratatoskr" => {
                if data.warning == 1.0 && !hide_missing_ratatoskr {
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(
                            "󱧌".into(),
                            "[RATATOSKR DISCONNECTED]".into(),
                            color,
                            data.warning,
                        ),
                    ));
                }
                reset = true;
            }
            "weather" => {
                if let Some(info) = &data.data {
                    to_add = Some((
                        resource.to_string(),
                        DashboardItem::new(
                            jstr!(info, "icon", "").into(),
                            format!(
                                "{} {:.0}{}",
                                jstr!(info, "text", ""),
                                info["temp"],
                                jstr!(info, "temp_unit", "")
                            ),
                            color,
                            data.warning,
                        ),
                    ));
                }
            }
            "bt-batteries" => {
                if let Some(blue) = &data.data {
                    if let Ok(batteries) = BluetoothStats::deserialize(blue.clone()) {
                        let mut text = String::new();
                        for device in &batteries.devices {
                            let icon = match (&device.kind, device.is_bluetooth) {
                                (UPowerDeviceKind::Mouse, true) => "󰦋",
                                (UPowerDeviceKind::Mouse, false) => "󰍽",
                                (UPowerDeviceKind::Phone, true) => "󰏳",
                                (UPowerDeviceKind::Phone, false) => "󰏲",
                                (UPowerDeviceKind::Tablet, _) => "",
                                (UPowerDeviceKind::RemoteControl, _) => "󰻅",
                                (UPowerDeviceKind::Speakers, _) => "󰦢",
                                (UPowerDeviceKind::Headphones, true)
                                | (UPowerDeviceKind::Headset, true) => "󰥰",
                                (UPowerDeviceKind::GamingInput, _) => "󱤙",
                                (UPowerDeviceKind::Keyboard, _) => "󰌌",
                                (_, true) => "󰂱",
                                (_, false) => "󰾰",
                            };
                            text.push_str(&format!(" [{icon} {:.0}%]", device.percentage));
                        }
                        to_add = Some((
                            resource.to_string(),
                            DashboardItem::new("󰝎".into(), text, color, data.warning),
                        ));
                    }
                }
            }
            _ => {}
        }

        if reset {
            self.reset();
        }
        if let Some((key, item)) = to_add {
            self.update(key, item);
        }
    }

    fn reset(&mut self) {
        self.info_units.clear();
        self.update_results();
    }

    fn update(&mut self, id: String, item: DashboardItem) {
        if !self.sorted_keys.contains(&id) {
            self.sorted_keys.push(id.clone());
        }
        self.info_units.insert(id, item);
        self.update_results();
    }

    fn update_results(&mut self) {
        self.results.clear();
        if !is_dashboard_query(&self.query) {
            return;
        }

        let mut metrics = Vec::new();
        let mut text_segments = Vec::new();
        let mut worst_warning = 0.0;
        let mut worst_color = (1.0, 1.0, 1.0, 1.0);
        for key in &self.sorted_keys {
            if matches!(key.as_str(), "network" | "bt-batteries" | "ratatoskr" | "battery" | "weather") {
                continue;
            }
            if let Some(item) = self.info_units.get(key) {
                let text = format!("{} {}", item.icon, item.text);
                metrics.push(text.clone());
                text_segments.push(DashboardTextSegment {
                    text,
                    color: item.color,
                });
                if item.warning > worst_warning {
                    worst_warning = item.warning;
                    worst_color = item.color;
                }
            }
        }

        if !metrics.is_empty() {
            self.results.push(DashboardResult {
                name: "Metrics".into(),
                icon: "󰬢".into(),
                text: metrics.join("  ·  "),
                text_segments,
                color: worst_color,
            });
        }

        for (key, name) in [
            ("network", "Network"),
            ("battery", "Internal battery"),
            ("bt-batteries", "External batteries"),
            ("weather", "Weather"),
        ] {
            if let Some(item) = self.info_units.get(key) {
                self.results.push(DashboardResult {
                    name: name.into(),
                    icon: item.icon.clone(),
                    text: item.text.clone(),
                    text_segments: Vec::new(),
                    color: item.color,
                });
            }
        }

        self.results_index = self.results_index.min(self.results.len().saturating_sub(1));
        if is_dashboard_query(&self.query) {
            self.dirty_ui = true;
        }
    }

    fn draw_result(&self, idx: usize, cr: &Context, x: f64, y: f64, alpha: f64) {
        let Some(result) = self.results.get(idx) else {
            return;
        };

        cr.set_font_size(18.0);
        cr_color(cr, apply_color_div(result.color, alpha));
        let _ = cr_text_aligned_pango(cr, result.icon.clone(), 18.0, x + 15.0, y, 0.5, 0.0);

        cr_color(cr, (1.0, 1.0, 1.0, 1.0));
        // let (query_width, _) = cr_text_aligned(cr, self.query.clone(), x + 36.0, y, 0.0, 0.0).unwrap_or_default();
        let query_width = 0.0;
        cr_color(cr, apply_color_div(result.color, alpha*alpha));
        let mut text_x = x + 36.0 + query_width + 2.0;

        if result.text_segments.is_empty() {
            let _ = cr_text_aligned_pango(
                cr,
                format!("{} · {}", result.name, result.text),
                18.0,
                text_x,
                y,
                0.0,
                0.0,
            );
        } else {
            let (prefix_width, _) = cr_text_aligned(cr, format!("{} · ", result.name), text_x, y, 0.0, 0.0)
            .unwrap_or_default();
            text_x += prefix_width + 15.0;

            cr_color(cr, (0.7, 0.7, 0.7, 1.0));
            for (idx, segment) in result.text_segments.iter().enumerate() {
                if idx > 0 {
                    let (separator_width, _) =
                        cr_text_aligned(cr, "  ·  ".into(), text_x, y, 0.0, 0.0)
                            .unwrap_or_default();
                    text_x += separator_width + 20.0;
                }
                cr_color(cr, apply_color_div(segment.color, alpha));
                if let Ok((segment_width, _)) = cr_text_aligned_pango(
                    cr,
                    segment.text.clone(),
                    18.0,
                    text_x,
                    y,
                    0.0,
                    0.0,
                ) {
                    text_x += segment_width;
                }
            }
        }
    }
}

pub(crate) fn is_dashboard_query(query: &str) -> bool {
    query.to_lowercase().starts_with("rat")
}

fn apply_color_div(color: (f64, f64, f64, f64), div: f64) -> (f64, f64, f64, f64) {
    (color.0 * div, color.1 * div, color.2 * div, color.3)
}

#[cfg(test)]
mod tests {
    use super::{Dashboard, is_dashboard_query};
    use crate::data::PartialMsg;
    use crate::launcher_ui::LauncherModule;

    #[test]
    fn recognizes_rat_prefix_case_insensitively() {
        assert!(is_dashboard_query("rat"));
        assert!(is_dashboard_query("Ratatoskr"));
        assert!(is_dashboard_query("RAT metrics"));
        assert!(is_dashboard_query("rate"));
        assert!(!is_dashboard_query("firefox"));
    }

    #[test]
    fn incoming_metric_messages_update_dashboard_results() {
        let mut dashboard = Dashboard::new();
        dashboard.update_query("rat");
        dashboard.process_new_message(
            PartialMsg {
                resource: "ram".into(),
                warning: 0.2,
                icon: String::new(),
                data: Some(serde_json::json!({
                    "mem_percent": 40,
                    "swap_percent": 10
                })),
            },
            false,
        );

        assert_eq!(dashboard.results.len(), 1);
        assert_eq!(dashboard.results[0].name, "Metrics");
        assert_eq!(dashboard.results[0].text_segments[0].text, "󰍛 40% / 10%");
    }
}
