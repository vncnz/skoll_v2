use cairo::Context;
use serde::Deserialize;
use std::collections::HashMap;

use crate::config::Config;
use crate::data::{BluetoothStats, PartialMsg, UPowerDeviceKind};
use crate::jstr;
use crate::launcher_ui::LauncherModule;
use crate::utils::{
    cr_color, cr_text_aligned, cr_text_aligned_pango, get_color_gradient, select_icon,
};

struct DashboardItem {
    icon: String,
    text: String,
    color: (f64, f64, f64, f64),
    warning: f64,
}

impl DashboardItem {
    fn new(
        icon: impl Into<String>,
        text: impl Into<String>,
        color: (f64, f64, f64, f64),
        warning: f64,
    ) -> Self {
        Self {
            icon: icon.into(),
            text: text.into(),
            color,
            warning,
        }
    }

    fn as_metric_segment(&self) -> DashboardTextSegment {
        DashboardTextSegment {
            text: format!("{} {}", self.icon, self.text),
            color: self.color,
            warning: self.warning,
        }
    }
}

struct DashboardResult {
    name: String,
    icon: String,
    color: (f64, f64, f64, f64),
    segments: Vec<DashboardTextSegment>,
}

#[derive(Clone)]
struct DashboardTextSegment {
    text: String,
    color: (f64, f64, f64, f64),
    warning: f64,
}

const METRIC_KEYS: [&str; 5] = ["loadavg", "ram", "disk", "temperature", "volume"];

pub struct Dashboard {
    dirty_ui: bool,
    query: String,
    results_index: usize,
    info_units: HashMap<String, DashboardItem>,
    results: Vec<DashboardResult>,
    external_batteries: Vec<DashboardTextSegment>,
}

impl LauncherModule for Dashboard {
    fn new() -> Self {
        Self {
            dirty_ui: true,
            query: String::new(),
            results_index: 1,
            info_units: HashMap::new(),
            results: Vec::new(),
            external_batteries: Vec::new(),
        }
    }

    fn needs_redraw(&self) -> bool {
        self.dirty_ui
    }

    fn on_activate(&mut self, query: &str) {
        self.results_index = 1;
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
            self.draw_result(
                self.results_index - 1,
                cr,
                x_alignment,
                y_alignment - 24.0,
                0.7,
            );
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
        let mut changed = false;

        if resource == "ratatoskr" {
            self.info_units.clear();
            changed = true;
        }

        if resource == "bt-batteries" {
            if let Some(segments) = external_battery_segments(&data) {
                self.external_batteries = segments;
                changed = true;
            }
        } else if let Some(item) = dashboard_item(&data, hide_missing_ratatoskr) {
            self.info_units.insert(resource.to_owned(), item);
            changed = true;
        }

        if changed {
            self.update_results();
        }
    }

    fn update_results(&mut self) {
        self.results.clear();
        if !is_dashboard_query(&self.query) {
            return;
        }

        let metrics: Vec<DashboardTextSegment> = METRIC_KEYS
            .iter()
            .filter_map(|key| self.info_units.get(*key))
            .map(DashboardItem::as_metric_segment)
            .collect();
        if !metrics.is_empty() {
            self.results
                .push(DashboardResult::new("Metrics", "󰬢", metrics));
        }

        if !self.external_batteries.is_empty() {
            self.results.push(DashboardResult::new(
                "External batteries",
                "󰝎",
                self.external_batteries.clone(),
            ));
        }

        for (key, name) in [
            ("network", "Network"),
            ("battery", "Internal battery"),
            ("weather", "Weather"),
        ] {
            if let Some(item) = self.info_units.get(key) {
                self.results.push(DashboardResult::new(
                    name,
                    &item.icon,
                    vec![DashboardTextSegment {
                        text: item.text.clone(),
                        color: item.color,
                        warning: item.warning,
                    }],
                ));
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

        cr_color(cr, apply_color_div(result.color, alpha * alpha));
        let mut text_x = x + 38.0;
        let (prefix_width, _) =
            cr_text_aligned(cr, format!("{} · ", result.name), text_x, y, 0.0, 0.0)
                .unwrap_or_default();
        text_x += prefix_width + 15.0;

        for (idx, segment) in result.segments.iter().enumerate() {
            if idx > 0 {
                cr_color(cr, (0.7, 0.7, 0.7, 1.0));
                let (separator_width, _) =
                    cr_text_aligned(cr, "  ·  ".into(), text_x, y, 0.0, 0.0).unwrap_or_default();
                text_x += separator_width + 20.0;
            }
            cr_color(cr, apply_color_div(segment.color, alpha));
            if let Ok((segment_width, _)) =
                cr_text_aligned_pango(cr, segment.text.clone(), 18.0, text_x, y, 0.0, 0.0)
            {
                text_x += segment_width;
            }
        }
    }
}

impl DashboardResult {
    fn new(name: &str, icon: &str, segments: Vec<DashboardTextSegment>) -> Self {
        let color = segments
            .iter()
            .max_by(|left, right| left.warning.total_cmp(&right.warning))
            .map_or((1.0, 1.0, 1.0, 1.0), |segment| segment.color);

        Self {
            name: name.into(),
            icon: icon.into(),
            color,
            segments,
        }
    }
}

fn dashboard_item(data: &PartialMsg, hide_missing_ratatoskr: bool) -> Option<DashboardItem> {
    let resource = data.resource.as_str();
    let mut color = get_color_gradient(data.warning);
    color.3 = 1.0;

    if resource == "ratatoskr" {
        return (data.warning == 1.0 && !hide_missing_ratatoskr)
            .then(|| DashboardItem::new("󱧌", "[RATATOSKR DISCONNECTED]", color, data.warning));
    }

    let info = data.data.as_ref()?;
    let item = match resource {
        "loadavg" => DashboardItem::new(
            "󰬢",
            format!("{} {} {}", info["m1"], info["m5"], info["m15"]),
            color,
            data.warning,
        ),
        "ram" => DashboardItem::new(
            "󰍛",
            format!("{}% / {}%", info["mem_percent"], info["swap_percent"]),
            color,
            data.warning,
        ),
        "disk" => DashboardItem::new(
            "󰋊",
            format!("{}%", info["used_percent"]),
            color,
            data.warning,
        ),
        "network" => {
            if info["conn_type"] == "ethernet" {
                DashboardItem::new(
                    "󰈀",
                    format!("(ETH) {}", info["ip"].as_str().unwrap_or("unknown")),
                    color,
                    data.warning,
                )
            } else {
                DashboardItem::new(
                    info["icon"].as_str().unwrap_or("󰤨"),
                    format!(
                        "(WLAN) {}%  / {} / {}",
                        info["signal"],
                        info["ip"].as_str().unwrap_or("unknown"),
                        info["ssid"].as_str().unwrap_or("")
                    ),
                    color,
                    data.warning,
                )
            }
        }
        "temperature" => {
            let value = info["value"].as_f64().unwrap_or(0.0);
            if value <= 0.0 {
                return None;
            }
            DashboardItem::new(
                info["icon"].as_str().unwrap_or("TEMP"),
                format!("{value:.0}°C"),
                color,
                data.warning,
            )
        }
        "volume" => {
            let value = info["value"].as_f64().unwrap_or(0.0);
            let icon = if info["headphones"].as_i64().unwrap_or_default() == 1 {
                ""
            } else {
                select_icon(0.0, 100.0, value, &["", "", ""]).unwrap_or("")
            };
            let item_color = if value > 0.0 {
                color
            } else {
                (0.4, 0.4, 0.4, 1.0)
            };
            let text = if value > 0.0 {
                format!("{value:.0}%")
            } else {
                "[MUTED]".to_owned()
            };
            DashboardItem::new(icon, text, item_color, data.warning)
        }
        "battery" => {
            let (icon, mut battery_color) = match info["state"].as_str() {
                Some("Charging") => ("󱐋", get_color_gradient(data.warning)),
                Some("Discharging") => ("󰯆", get_color_gradient(data.warning.max(0.5))),
                _ => ("󱞜", get_color_gradient(data.warning)),
            };
            battery_color.3 = 1.0;
            let eta = info["eta"].as_f64().unwrap_or_default().round() as i32;
            let percentage = info["percentage"].as_f64().unwrap_or(0.0);
            let watt = info["watt"].as_f64().unwrap_or(0.0);
            let text = if eta > 0 {
                format!("{percentage:.0}% / {watt:.0}W / {}h{}m", eta / 60, eta % 60)
            } else {
                format!("{percentage:.0}% / stable")
            };
            DashboardItem::new(icon, text, battery_color, data.warning)
        }
        "weather" => DashboardItem::new(
            jstr!(info, "icon", ""),
            format!(
                "{} {:.0}{}",
                jstr!(info, "text", ""),
                info["temp"],
                jstr!(info, "temp_unit", "")
            ),
            color,
            data.warning,
        ),
        _ => return None,
    };

    Some(item)
}

fn external_battery_segments(data: &PartialMsg) -> Option<Vec<DashboardTextSegment>> {
    let batteries = BluetoothStats::deserialize(data.data.as_ref()?.clone()).ok()?;

    Some(
        batteries
            .devices
            .iter()
            .map(|device| {
                let icon = match (&device.kind, device.is_bluetooth) {
                    (UPowerDeviceKind::Mouse, true) => "󰦋",
                    (UPowerDeviceKind::Mouse, false) => "󰍽",
                    (UPowerDeviceKind::Phone, true) => "󰏳",
                    (UPowerDeviceKind::Phone, false) => "󰏲",
                    (UPowerDeviceKind::Tablet, _) => "",
                    (UPowerDeviceKind::RemoteControl, _) => "󰻅",
                    (UPowerDeviceKind::Speakers, _) => "󰦢",
                    (UPowerDeviceKind::Headphones, true) | (UPowerDeviceKind::Headset, true) => "󰥰",
                    (UPowerDeviceKind::GamingInput, _) => "󱤙",
                    (UPowerDeviceKind::Keyboard, _) => "󰌌",
                    (_, true) => "󰂱",
                    (_, false) => "󰾰",
                };
                let warning = ((100.0 - device.percentage * 1.4).clamp(0.0, 1.0)) / 100.0;

                DashboardTextSegment {
                    text: format!("{icon} {:.0}%", device.percentage),
                    color: get_color_gradient(warning),
                    warning,
                }
            })
            .collect(),
    )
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
    fn incoming_metrics_are_grouped_in_display_order() {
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
        dashboard.process_new_message(
            PartialMsg {
                resource: "loadavg".into(),
                warning: 0.1,
                icon: String::new(),
                data: Some(serde_json::json!({
                    "m1": 1.0,
                    "m5": 0.8,
                    "m15": 0.6
                })),
            },
            false,
        );

        assert_eq!(dashboard.results.len(), 1);
        assert_eq!(dashboard.results[0].name, "Metrics");
        assert_eq!(dashboard.results[0].segments[0].text, "󰬢 1.0 0.8 0.6");
        assert_eq!(dashboard.results[0].segments[1].text, "󰍛 40% / 10%");
    }

    #[test]
    fn external_battery_event_produces_one_grouped_result() {
        let mut dashboard = Dashboard::new();
        dashboard.update_query("rat");
        dashboard.process_new_message(
            PartialMsg {
                resource: "bt-batteries".into(),
                warning: 0.0,
                icon: String::new(),
                data: Some(serde_json::json!({
                    "icon": "",
                    "warn": 0.0,
                    "devices": [
                        {
                            "name": "Mouse",
                            "kind": "Mouse",
                            "percentage": 80.0,
                            "warn": 0.0,
                            "address": "00:00",
                            "is_bluetooth": true
                        },
                        {
                            "name": "Keyboard",
                            "kind": "Keyboard",
                            "percentage": 50.0,
                            "warn": 0.0,
                            "address": "00:01",
                            "is_bluetooth": true
                        }
                    ]
                })),
            },
            false,
        );

        assert_eq!(dashboard.results.len(), 1);
        assert_eq!(dashboard.results[0].name, "External batteries");
        assert_eq!(dashboard.results[0].segments.len(), 2);
        assert_eq!(dashboard.results[0].segments[0].text, "󰦋 80%");
        assert_eq!(dashboard.results[0].segments[1].text, "󰌌 50%");
    }
}
