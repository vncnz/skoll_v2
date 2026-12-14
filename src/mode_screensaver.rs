use cairo::Context;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Bubble {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    radius: f64,
    hue: f64,
    target_hue: f64,
}

pub struct BubbleScreensaver {
    active: bool,
    bubbles: Vec<Bubble>,
    last_update: Instant,
    seed: u64,
}

impl BubbleScreensaver {
    pub fn new() -> Self {
        Self {
            active: false,
            bubbles: Vec::new(),
            last_update: Instant::now(),
            seed: clock_seed(),
        }
    }

    pub fn activate(&mut self) {
        self.active = true;
        self.last_update = Instant::now();
        self.seed = clock_seed();
        self.bubbles.clear();
    }

    pub fn deactivate(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn update(&mut self, width: f64, height: f64) {
        if !self.active {
            return;
        }

        if self.bubbles.is_empty() {
            self.initialize(width, height);
        }

        let now = Instant::now();
        let dt = (now - self.last_update).as_secs_f64().min(0.034);
        self.last_update = now;

        for bubble in &mut self.bubbles {
            bubble.x += bubble.vx * dt;
            bubble.y += bubble.vy * dt;

            if bubble.x - bubble.radius < 0.0 {
                bubble.x = bubble.radius;
                bubble.vx = bubble.vx.abs();
            } else if bubble.x + bubble.radius > width {
                bubble.x = width - bubble.radius;
                bubble.vx = -bubble.vx.abs();
            }

            if bubble.y - bubble.radius < 0.0 {
                bubble.y = bubble.radius;
                bubble.vy = bubble.vy.abs();
            } else if bubble.y + bubble.radius > height {
                bubble.y = height - bubble.radius;
                bubble.vy = -bubble.vy.abs();
            }
        }

        for i in 0..self.bubbles.len() {
            for j in (i + 1)..self.bubbles.len() {
                let (left, right) = self.bubbles.split_at_mut(j);
                let a = &mut left[i];
                let b = &mut right[0];

                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let distance = (dx * dx + dy * dy).sqrt();
                let minimum = a.radius + b.radius;

                if distance > 0.001 && distance < minimum {
                    let nx = dx / distance;
                    let ny = dy / distance;
                    let overlap = (minimum - distance) * 0.5;
                    a.x -= nx * overlap;
                    a.y -= ny * overlap;
                    b.x += nx * overlap;
                    b.y += ny * overlap;

                    let relative_normal = (b.vx - a.vx) * nx + (b.vy - a.vy) * ny;
                    if relative_normal < 0.0 {
                        let impulse = -relative_normal;
                        a.vx -= impulse * nx;
                        a.vy -= impulse * ny;
                        b.vx += impulse * nx;
                        b.vy += impulse * ny;
                    }

                    a.target_hue = normalize_hue(a.target_hue + 137.508);
                    b.target_hue = normalize_hue(b.target_hue + 137.508);
                }
            }
        }

        for bubble in &mut self.bubbles {
            bubble.target_hue = normalize_hue(bubble.target_hue + dt * 3.5);
            let mut delta = bubble.target_hue - bubble.hue;
            if delta > 180.0 {
                delta -= 360.0;
            } else if delta < -180.0 {
                delta += 360.0;
            }
            bubble.hue = normalize_hue(bubble.hue + delta * (1.0 - (-dt * 1.8).exp()));
        }
    }

    pub fn draw(&mut self, cr: &Context, width: f64, height: f64) {
        if !self.active {
            return;
        }

        self.update(width, height);

        cr.set_operator(cairo::Operator::Source);
        cr.set_source_rgba(0.012, 0.012, 0.018, 0.7);
        cr.paint().unwrap();
        cr.set_operator(cairo::Operator::Over);

        for bubble in &self.bubbles {
            let (r, g, b) = hsl_to_rgb(bubble.hue, 0.92, 0.60);

            let gradient = cairo::RadialGradient::new(
                bubble.x,
                bubble.y,
                bubble.radius * 0.10,
                bubble.x,
                bubble.y,
                bubble.radius,
            );
            gradient.add_color_stop_rgba(0.0, r, g, b, 0.02);
            gradient.add_color_stop_rgba(0.68, r, g, b, 0.06);
            gradient.add_color_stop_rgba(0.88, r, g, b, 0.18);
            gradient.add_color_stop_rgba(0.99, r, g, b, 0.58);
            gradient.add_color_stop_rgba(1.0, (r * 1.12).min(1.0), (g * 1.12).min(1.0), (b * 1.12).min(1.0), 0.82);

            cr.set_source(&gradient).unwrap();
            cr.arc(bubble.x, bubble.y, bubble.radius, 0.0, std::f64::consts::TAU);
            cr.fill().unwrap();

            cr.set_source_rgba(1.0, 1.0, 1.0, 0.28);
            cr.set_line_width(1.0);
            cr.arc(bubble.x, bubble.y, bubble.radius * 0.985, 0.0, std::f64::consts::TAU);
            cr.stroke().unwrap();

            let highlight = cairo::LinearGradient::new(
                bubble.x - bubble.radius * 0.62,
                bubble.y - bubble.radius * 0.62,
                bubble.x - bubble.radius * 0.12,
                bubble.y - bubble.radius * 0.12,
            );
            highlight.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.18);
            highlight.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
            cr.set_source(&highlight).unwrap();
            cr.set_line_width((bubble.radius * 0.045).clamp(0.8, 2.4));
            cr.arc(
                bubble.x,
                bubble.y,
                bubble.radius * 0.82,
                std::f64::consts::PI * 1.05,
                std::f64::consts::PI * 1.55,
            );
            cr.stroke().unwrap();
        }

        let _ = (width, height);
    }

    fn initialize(&mut self, width: f64, height: f64) {
        let count = (width * height / 140_000.0).round().clamp(5.0, 15.0) as usize;
        let scale = width.min(height);

        self.bubbles.clear();
        for i in 0..count {
            let radius = scale * (0.09 + self.random_f64() * 0.05);
            let x = radius + self.random_f64() * (width - radius * 2.0).max(1.0);
            let y = radius + self.random_f64() * (height - radius * 2.0).max(1.0);
            let angle = self.random_f64() * std::f64::consts::TAU;
            let speed = scale * (0.018 + self.random_f64() * 0.028);
            let hue = (i as f64 * 360.0 / count as f64 + self.random_f64() * 30.0) % 360.0;

            self.bubbles.push(Bubble {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                radius,
                hue,
                target_hue: hue,
            });
        }
    }

    fn random_f64(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed as f64) / (u64::MAX as f64)
    }
}

fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> (f64, f64, f64) {
    let c = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let h = hue / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r1, g1, b1) = if h < 1.0 {
        (c, x, 0.0)
    } else if h < 2.0 {
        (x, c, 0.0)
    } else if h < 3.0 {
        (0.0, c, x)
    } else if h < 4.0 {
        (0.0, x, c)
    } else if h < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = lightness - c * 0.5;
    (r1 + m, g1 + m, b1 + m)
}

#[cfg(test)]
mod tests {
    use super::{BubbleScreensaver, hsl_to_rgb};

    #[test]
    fn hsl_uses_valid_rgb_range() {
        for hue in [0.0, 60.0, 180.0, 270.0, 359.0] {
            let (r, g, b) = hsl_to_rgb(hue, 1.0, 0.5);
            assert!(r >= 0.0 && r <= 1.0);
            assert!(g >= 0.0 && g <= 1.0);
            assert!(b >= 0.0 && b <= 1.0);
        }
    }

    #[test]
    fn screensaver_activation_is_toggleable() {
        let mut saver = BubbleScreensaver::new();
        assert!(!saver.is_active());
        saver.activate();
        assert!(saver.is_active());
        saver.deactivate();
        assert!(!saver.is_active());
    }
}

fn clock_seed() -> u64 {
    let mut seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    seed
}

fn normalize_hue(hue: f64) -> f64 {
    let mut hue = hue.rem_euclid(360.0);
    if hue < 0.0 {
        hue += 360.0;
    }
    hue
}
