use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::fs::OpenOptions;
use std::io::Write;
use cairo::Context;
use cairo::Error;
use std::path::Path;

pub fn expand_tilde(path: &str) -> PathBuf {
    match std::env::var_os("HOME") {
        Some(home) => expand_tilde_from_home(path, Path::new(&home)),
        None => PathBuf::from(path),
    }
}

fn expand_tilde_from_home(path: &str, home: &Path) -> PathBuf {
    if path == "~" {
        home.to_path_buf()
    } else if let Some(suffix) = path.strip_prefix("~/") {
        home.join(suffix)
    } else {
        PathBuf::from(path)
    }
}

#[macro_export]
macro_rules! dbg_println {
    ($($arg:tt)*) => {
        #[cfg(debug_assertions)]
        println!($($arg)*);
    };
}

#[macro_export]
macro_rules! jstr {
    ($value:expr, $key:expr, $default:expr) => {
        $value.get($key)
            .and_then(|v| v.as_str())
            .unwrap_or($default)
    };
}

/*
type Color = (f64, f64, f64, f64);
pub fn mix_color(c1: Color, c2: Color, t: f64) -> Color {
    // Clamping di t per evitare comportamenti inaspettati fuori dal range [0.0, 1.0]
    let t = t.clamp(0.0, 1.10);
    
    let (r1, g1, b1, a1) = c1;
    let (r2, g2, b2, a2) = c2;

    // Applichiamo la formula del lerp a ciascun canale
    let r = r1.powf(2.2) * (1.0 - t) + r2.powf(2.2) * t;
    let g = g1.powf(2.2) * (1.0 - t) + g2.powf(2.2) * t;
    let b = b1.powf(2.2) * (1.0 - t) + b2.powf(2.2) * t;
    let a = a1 * (1.0 - t) + a2 * t;

    (r.powf(1.0/2.2), g.powf(1.0/2.2), b.powf(1.0/2.2), a)
}
*/

pub fn select_icon<T: Clone>(min: f64, max: f64, value: f64, icons: &[T]) -> Option<T> {
    if icons.is_empty() || min >= max {
        return None;
    }

    let value = value.clamp(min, max);
    let range = (max - min) as f64;
    let norm = (value - min) as f64 / range;

    let idx: usize = ((norm * icons.len() as f64).floor() as usize).min(icons.len() - 1);

    icons.get(idx).cloned()
}



const DEFAULT_WHITE: bool = true;
pub fn get_color_gradient(value: f64) -> (f64, f64, f64, f64) {
    get_color_gradient_full(0.0, 1.0, value, false)
}
pub fn get_color_gradient_full(min: f64, max: f64, value: f64, reversed: bool) -> (f64, f64, f64, f64) {
    let clamped = value.clamp(min, max);
    let mut ratio = if (max - min).abs() < f64::EPSILON {
        0.5
    } else {
        (clamped - min) / (max - min)
    };

    if !reversed { ratio = 1.0 - ratio; }
    let sat;
    let hue;
    if DEFAULT_WHITE {
        sat = f64::max(1.0 - (ratio * ratio * ratio), 0.0);
        hue = 60.0 * ratio; // 60 -> 0
    } else {
        sat = 1.0;
        hue = 100.0 * ratio; // 100 -> 0
    }
    let (r, g, b) = hsv_to_rgb(hue, sat, 1.0);

    // format!("#{:02X}{:02X}{:02X}", r, g, b)
    ((r as f64) / 255.0, (g as f64) / 255.0, (b as f64) / 255.0, 1.0)
}

/* pub fn select_icon<T: Clone>(min: f64, max: f64, value: f64, icons: &[T]) -> Option<T> {
    if icons.is_empty() || min >= max {
        return None;
    }

    let value = value.clamp(min, max);
    let range = (max - min) as f64;
    let norm = (value - min) as f64 / range;

    let idx: usize = ((norm * icons.len() as f64).floor() as usize).min(icons.len() - 1);

    icons.get(idx).cloned()
} */

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    let r = ((r1 + m) * 255.0).round() as u8;
    let g = ((g1 + m) * 255.0).round() as u8;
    let b = ((b1 + m) * 255.0).round() as u8;

    (r, g, b)
}

pub fn log_to_file(msg: String) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("/tmp/skoll.log")
        .expect("impossibile aprire log file");
    writeln!(file, "[{}] {}", chrono::Local::now().format("%H:%M:%S%.3f"), msg).unwrap();
}

pub fn cr_color (cr: &Context, color: (f64, f64, f64, f64)) {
    cr.set_source_rgba(color.0, color.1, color.2, color.3);
}

pub fn cr_text_aligned(
    cr: &Context,
    text: String,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
) -> Result<(f64, f64), cairo::Error> {
    let extents = cr.text_extents(&text)?;
    let font_ext = cr.font_extents()?;

    // dy = 0.0 -> baseline esattamente su y
    let x1 = x - extents.width() * dx;
    let y1 = y - font_ext.height() * dy;

    cr.move_to(x1, y1);
    cr.show_text(&text)?;

    Ok((extents.width(), font_ext.height()))
}

pub fn cr_text_aligned_pango (cr: &Context, text: String, font_size: f64, x: f64, y: f64, dx: f64, dy: f64) -> Result<(f64, f64), Error> {
    let font_height = cr.font_extents()?.height();
    let layout = pangocairo::functions::create_layout(cr);

    cr.save()?;

    cr.translate(x, y);

    let mut font_desc = pango::FontDescription::new();
    font_desc.set_family("");
    font_desc.set_absolute_size(font_size * pango::SCALE as f64);
    layout.set_font_description(Some(&font_desc));
    layout.set_text(&text);
    let (_ink_rect, logical_rect) = layout.extents();
    // dbg_println!("ink_rect: {:?}   logical_rect: {:?}", ink_rect, logical_rect);
    let w = logical_rect.width() as f64 / pango::SCALE as f64;
    let h = logical_rect.height() as f64 / pango::SCALE as f64;
    // let extents = cr.text_extents(text)?;
    let local_x = -w * dx;
    let baseline = layout.baseline() as f64 / pango::SCALE as f64;
    let local_y = -(font_height * dy) - baseline;

    cr.move_to(local_x, local_y);
    pangocairo::functions::show_layout(cr, &layout);

    /*cr.move_to(local_x, local_y);
    cr.show_text(text)?;*/

    cr.restore()?;

    // Restituiamo le dimensioni del testo "dritto", coerentemente con il primo metodo
    Ok((w, h))
}

const ICON_CACHE_MAX_ENTRIES: usize = 128;
const ICON_CACHE_MAX_TARGET_SIZE: f64 = 64.0;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct IconCacheKey {
    path: PathBuf,
    width: u32,
    height: u32,
}

fn should_cache_icon_target(width: f64, height: f64) -> bool {
    width > 0.0
        && height > 0.0
        && width <= ICON_CACHE_MAX_TARGET_SIZE
        && height <= ICON_CACHE_MAX_TARGET_SIZE
}

#[derive(Default)]
struct IconCacheStore {
    surfaces: HashMap<IconCacheKey, cairo::ImageSurface>,
    order: VecDeque<IconCacheKey>,
}

impl IconCacheStore {
    fn touch(&mut self, key: &IconCacheKey) {
        self.order.retain(|candidate| candidate != key);
        self.order.push_back(key.clone());
    }

    fn insert(&mut self, key: IconCacheKey, surface: cairo::ImageSurface) {
        self.order.retain(|candidate| candidate != &key);
        self.order.push_back(key.clone());
        self.surfaces.insert(key, surface);

        while self.surfaces.len() > ICON_CACHE_MAX_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.surfaces.remove(&oldest);
        }
    }
}

thread_local! {
    static ICON_CACHE: RefCell<IconCacheStore> = RefCell::new(IconCacheStore::default());
}

fn paint_icon_surface(cr: &Context, surface: &cairo::ImageSurface, x: f64, y: f64, width: f64, height: f64) {
    cr.save().unwrap();
    cr.set_operator(cairo::Operator::Over);
    cr.rectangle(x, y, width, height);
    cr.clip();
    cr.set_source_surface(surface, x, y).unwrap();
    cr.paint().unwrap();
    cr.restore().unwrap();
}

fn render_icon_surface(path: &PathBuf, width: u32, height: u32) -> Option<cairo::ImageSurface> {
    let Ok(img) = image::open(path) else {
        return None;
    };

    let rgba = img.resize_exact(width, height, image::imageops::FilterType::Lanczos3).to_rgba8();
    let (img_w, img_h) = rgba.dimensions();
    if img_w == 0 || img_h == 0 {
        return None;
    }

    let mut premultiplied = Vec::with_capacity((img_w * img_h * 4) as usize);
    for pixel in rgba.pixels() {
        let [r, g, b, a] = pixel.0;
        let a_f = a as f64 / 255.0;
        let r = (r as f64 * a_f).round() as u8;
        let g = (g as f64 * a_f).round() as u8;
        let b = (b as f64 * a_f).round() as u8;
        premultiplied.extend_from_slice(&[b, g, r, a]);
    }

    let stride = cairo::Format::ARgb32
        .stride_for_width(img_w)
        .expect("failed to compute cairo stride for image");

    let surface = cairo::ImageSurface::create_for_data(
        premultiplied,
        cairo::Format::ARgb32,
        img_w as i32,
        img_h as i32,
        stride,
    )
    .ok()?;

    Some(surface)
}

pub fn cr_draw_image (cr: &Context, path: &PathBuf, x: f64, y: f64, width: f64, height: f64) {
    if width <= 0.0 || height <= 0.0 || !path.is_file() {
        return;
    }

    let target_w = width.round() as u32;
    let target_h = height.round() as u32;
    if target_w == 0 || target_h == 0 {
        return;
    }

    if should_cache_icon_target(width, height) {
        let key = IconCacheKey {
            path: path.clone(),
            width: target_w,
            height: target_h,
        };

        ICON_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            cache.touch(&key);
            if let Some(surface) = cache.surfaces.get(&key) {
                paint_icon_surface(cr, surface, x, y, width, height);
                return;
            }

            let Some(surface) = render_icon_surface(path, target_w, target_h) else {
                return;
            };

            cache.insert(key.clone(), surface);
            let surface = cache.surfaces.get(&key).unwrap();
            paint_icon_surface(cr, surface, x, y, width, height);
        });
        return;
    }

    let Some(surface) = render_icon_surface(path, target_w, target_h) else {
        return;
    };

    paint_icon_surface(cr, &surface, x, y, width, height);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn cr_draw_image_paints_pixels() {
        let path = std::env::temp_dir().join(format!(
            "skoll_cr_draw_image_{}_{}.png",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));

        let img = image::ImageBuffer::from_pixel(
            2,
            2,
            image::Rgba([255_u8, 0_u8, 0_u8, 128_u8]),
        );
        img.save(&path).unwrap();

        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 10, 10).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();

        cr.set_source_rgba(0.0, 1.0, 0.0, 0.5);
        cr.rectangle(0.0, 0.0, 10.0, 10.0);
        cr.fill().unwrap();

        cr.set_operator(cairo::Operator::Source);
        cr_draw_image(&cr, &path, 5.0, 5.0, 4.0, 4.0);

        drop(cr);

        let pixels = surface.data().unwrap();
        let inside_pixel = pixels.chunks_exact(4).nth(7 * 10 + 7).unwrap();
        let outside_pixel = pixels.chunks_exact(4).nth(0).unwrap();

        std::fs::remove_file(&path).unwrap();

        assert!(inside_pixel.iter().any(|&byte| byte > 0), "image should have painted at least one visible pixel in its target box");
        assert!(outside_pixel[1] > 0, "semi-transparent layer should still show the green background under the image");
    }

    #[test]
    fn tilde_expansion_handles_home_paths() {
        let home = Path::new("/home/test-user");
        assert_eq!(expand_tilde_from_home("~", home), home);
        assert_eq!(expand_tilde_from_home("~/state/file", home), home.join("state/file"));
        assert_eq!(expand_tilde_from_home("/tmp/file", home), Path::new("/tmp/file"));
        assert_eq!(expand_tilde_from_home("~other/file", home), Path::new("~other/file"));
    }

    #[test]
    fn icon_cache_keeps_only_small_draw_targets() {
        assert!(should_cache_icon_target(20.0, 20.0));
        assert!(should_cache_icon_target(48.0, 48.0));
        assert!(!should_cache_icon_target(256.0, 256.0));
    }
}