use std::fs;

// use rand::Rng;
use serde::{Deserialize, Deserializer};
use crate::utils::expand_tilde;

#[derive(Debug, Clone)]
pub enum RatatoskrUpdateLogic {
    OnUpdate,
    Slow,
    OnTime(f64)
}

fn default_background_color() -> (f64, f64, f64, f64) {
    (0.0, 0.0, 0.0, 0.85)
}

fn default_accent_color() -> (f64, f64, f64, f64) {
    (1.0, 0.2, 0.5, 1.0)
}

fn default_hide_missing_ratatoskr() -> bool {
    false
}

fn default_ratatoskr_update_logic() -> RatatoskrUpdateLogic {
    // RatatoskrUpdateLogic::OnTime(30.0)
    RatatoskrUpdateLogic::Slow
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_hide_missing_ratatoskr")]
    pub hide_missing_ratatoskr: bool,
    #[serde(
        default = "default_background_color",
        deserialize_with = "deserialize_color"
    )]
    pub background_color: (f64, f64, f64, f64),

    #[serde(
        default = "default_accent_color",
        deserialize_with = "deserialize_color"
    )]
    pub accent_color: (f64, f64, f64, f64),

    #[serde(
        default = "default_ratatoskr_update_logic",
        deserialize_with = "deserialize_ratatoskr_update_logic"
    )]
    pub ratatoskr_update_logic: RatatoskrUpdateLogic
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hide_missing_ratatoskr: false,
            background_color: default_background_color(),
            accent_color: default_accent_color(),
            ratatoskr_update_logic: default_ratatoskr_update_logic()
        }
    }
}

fn deserialize_color<'de, D>(
    deserializer: D,
) -> Result<(f64, f64, f64, f64), D::Error>
where
    D: Deserializer<'de>,
{
    let rgba: [f64; 4] = Deserialize::deserialize(deserializer)?;

    if rgba.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)) {
        Ok((rgba[0], rgba[1], rgba[2], rgba[3]))
    } else {
        Err(serde::de::Error::custom(
            "background_color must be a 4-tuple with each value between 0.0 and 1.0",
        ))
    }
}

fn deserialize_ratatoskr_update_logic<'de, D>(
    deserializer: D,
) -> Result<RatatoskrUpdateLogic, D::Error>
where
    D: Deserializer<'de>,
{
    let value: serde_json::Value = Deserialize::deserialize(deserializer)?;

    match value {
        serde_json::Value::String(s) if s == "on_update" => Ok(RatatoskrUpdateLogic::OnUpdate),
        serde_json::Value::String(s) if s == "slow" => Ok(RatatoskrUpdateLogic::Slow),
        serde_json::Value::Number(n) => {
            if let Some(seconds) = n.as_f64() {
                Ok(RatatoskrUpdateLogic::OnTime(seconds))
            } else {
                Err(serde::de::Error::custom(
                    "ratatoskr_update_logic must be a number for OnTime variant",
                ))
            }
        }
        _ => Err(serde::de::Error::custom(
            "ratatoskr_update_logic must be 'on_update', 'on_refresh', or a number for OnTime variant",
        )),
    }
}

impl Config {
    pub fn load_from_file(path: &str) -> Self {
        let expanded_path = expand_tilde(path);
        let data = fs::read_to_string(&expanded_path).unwrap_or_else(|err| {
            eprintln!("Cannot read configuration file '{}': {}", path, err);
            String::new()
        });

        match serde_json::from_str::<Config>(&data) {
            Ok(config) => config,
            Err(err) => {
                eprintln!("Config JSON is invalid, using default values: {}", err);
                Config::default()
            }
        }
    }
}

