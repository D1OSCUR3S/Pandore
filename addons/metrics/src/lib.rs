//! Metrics: processor and memory load from `system.metrics`, sampled by a
//! base API timer. Beside the camera housing: a chip (processor) and a memory
//! stick that fill with the load colour. Open: one ring gauge each.
//! `power.battery` is declared optional but not shown.

use pandore_addon::*;

const TICK: u32 = 1;
const TICK_MS: u32 = 1_000;

#[derive(Default)]
struct Metrics {
    cpu: f64,
    memory: f64,
    error: Option<&'static str>,
}

impl Metrics {
    fn sample(&mut self) {
        match metrics_read(&["cpu", "memory"]) {
            Ok(v) => {
                self.error = None;
                self.cpu = v["cpu"]["load"].as_f64().unwrap_or(0.0);
                let (used, total) = (&v["memory"]["used"], &v["memory"]["total"]);
                self.memory = match (used.as_f64(), total.as_f64()) {
                    (Some(u), Some(t)) if t > 0.0 => u / t,
                    _ => 0.0,
                };
            }
            Err(code::NOT_PROVIDED) => self.error = Some("metrics.error.unavailable"),
            Err(_) => self.error = Some("metrics.error.read"),
        }
    }
}

impl Addon for Metrics {
    fn event(&mut self, e: Event) {
        match e {
            Event::Start => {
                if timer_set(TICK, TICK_MS, true).is_err() {
                    log("timer refused");
                }
                self.sample();
            }
            Event::Timer { timer: TICK } => self.sample(),
            _ => {}
        }
    }

    fn render(&self) -> Node {
        let mut body = vec![
            // Beside the camera housing: processor on the left, memory on the right.
            header(
                vec![image_data(
                    &base64(icon_svg(Gauge::Cpu, self.cpu).as_bytes()),
                    18.0,
                )],
                vec![image_data(
                    &base64(icon_svg(Gauge::Memory, self.memory).as_bytes()),
                    18.0,
                )],
            ),
            row(vec![
                gauge(Gauge::Cpu, "metrics.cpu", self.cpu),
                spacer(),
                gauge(Gauge::Memory, "metrics.memory", self.memory),
            ]),
        ];
        if let Some(k) = self.error {
            body.push(text(key(k)).color("error"));
        }
        column(body)
    }
}

#[derive(Clone, Copy)]
enum Gauge {
    Cpu,
    Memory,
}

fn clamp(load: f64) -> f64 {
    if load.is_finite() {
        load.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Green under 50 %, orange under 80 %, red above.
fn load_color(load: f64) -> &'static str {
    match load {
        l if l < 0.5 => "#34C759",
        l if l < 0.8 => "#FF9F0A",
        _ => "#FF453A",
    }
}

/// A ring that fills with the load colour around the icon, then the name and
/// the percentage as text, so the value is readable by VoiceOver too.
fn gauge(g: Gauge, label: &str, load: f64) -> Node {
    let l = clamp(load);
    row(vec![
        image_data(&base64(ring_svg(g, l).as_bytes()), 52.0),
        column(vec![
            text(key(label)).size("small").color("secondary"),
            text(value(&format!("{}%", (l * 100.0).round())))
                .size("large")
                .bold(),
        ]),
    ])
}

/// The icon outline in white, on a 24 unit grid.
fn outline(g: Gauge) -> &'static str {
    match g {
        Gauge::Cpu => {
            r#"<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>"#
        }
        Gauge::Memory => {
            r#"<rect x="2" y="7" width="20" height="10" rx="1.5"/><path d="M7 4v3M12 4v3M17 4v3M7 17v3M12 17v3M17 17v3"/>"#
        }
    }
}

const STROKE: &str = r##"fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round""##;

/// The icon whose body fills with the load colour: the chip from the bottom,
/// the memory stick from the left.
fn icon_svg(g: Gauge, load: f64) -> String {
    let l = clamp(load);
    let c = load_color(l);
    let fill = match g {
        Gauge::Cpu => {
            let h = 12.0 * l;
            format!(
                r#"<rect x="6" y="{}" width="12" height="{h}" rx="1" fill="{c}"/>"#,
                18.0 - h
            )
        }
        Gauge::Memory => {
            format!(
                r#"<rect x="2" y="7" width="{}" height="10" rx="1" fill="{c}"/>"#,
                20.0 * l
            )
        }
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{fill}<g {STROKE}>{}</g></svg>"#,
        outline(g)
    )
}

/// A track ring, the load arc from the top going clockwise, and the icon
/// outline in the middle.
fn ring_svg(g: Gauge, l: f64) -> String {
    // r = 26: circumference 163.36.
    let full = 2.0 * std::f64::consts::PI * 26.0;
    let arc = full * l;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="26" fill="none" stroke="#fff" stroke-opacity="0.15" stroke-width="6"/><circle cx="32" cy="32" r="26" fill="none" stroke="{}" stroke-width="6" stroke-linecap="round" stroke-dasharray="{arc:.2} {full:.2}" transform="rotate(-90 32 32)"/><g transform="translate(20 20)" {STROKE}>{}</g></svg>"##,
        load_color(l),
        outline(g)
    )
}

/// Standard base64 with padding; a dependency is not worth these lines.
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc_4648() {
        for (i, o) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(super::base64(i.as_bytes()), o);
        }
    }
}

export!(Metrics);
