//! Metrics: processor and memory load from `system.metrics`, sampled by a
//! base API timer, shown as meters. The pause state is kept in `storage.kv`.
//! `power.battery` is optional and not built by the host yet.

use pandore_addon::*;

const TICK: u32 = 1;
const TICK_MS: u32 = 1_000;

#[derive(Default)]
struct Metrics {
    cpu: f64,
    memory: f64,
    paused: bool,
    battery: bool,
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
                self.paused = kv_get("paused").is_ok_and(|v| v == "true");
                self.battery = granted("power.battery");
                if timer_set(TICK, TICK_MS, true).is_err() {
                    log("timer refused");
                }
                self.sample();
            }
            Event::GrantsChanged => self.battery = granted("power.battery"),
            Event::Timer { timer: TICK } if !self.paused => self.sample(),
            Event::Widget {
                node,
                kind: Kind::Press,
                ..
            } if node == "pause" => {
                self.paused = !self.paused;
                let _ = kv_set("paused", if self.paused { "true" } else { "false" });
            }
            _ => {}
        }
    }

    fn render(&self) -> Node {
        let pause = if self.paused {
            ("play", "metrics.resume")
        } else {
            ("pause", "metrics.pause")
        };
        let mut body = vec![
            // Beside the camera housing: processor on the left, memory on the right.
            header(
                vec![gauge_icon(Gauge::Cpu, self.cpu, 18.0)],
                vec![gauge_icon(Gauge::Memory, self.memory, 18.0)],
            ),
            gauge(Gauge::Cpu, "metrics.cpu", self.cpu),
            gauge(Gauge::Memory, "metrics.memory", self.memory),
            row(vec![spacer(), button("pause", key(pause.1)).icon(pause.0)]),
        ];
        if !self.battery {
            body.push(
                text(key("metrics.battery-unavailable"))
                    .size("small")
                    .color("secondary"),
            );
        }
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

/// Filled icon and name above the meter, which stays for its accessible value.
fn gauge(g: Gauge, label: &str, load: f64) -> Node {
    column(vec![
        row(vec![
            gauge_icon(g, load, 16.0),
            text(key(label)).size("small").color("secondary"),
        ]),
        meter(load),
    ])
}

/// Green under 50 %, orange under 80 %, red above.
fn load_color(load: f64) -> &'static str {
    match load {
        l if l < 0.5 => "#34C759",
        l if l < 0.8 => "#FF9F0A",
        _ => "#FF453A",
    }
}

/// An outline icon whose body fills with the load colour: the chip from the
/// bottom, the memory stick from the left.
fn gauge_icon(g: Gauge, load: f64, size: f64) -> Node {
    let l = if load.is_finite() {
        load.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let c = load_color(l);
    let (fill, outline) = match g {
        Gauge::Cpu => {
            let h = 12.0 * l;
            (
                format!(
                    r#"<rect x="6" y="{}" width="12" height="{h}" rx="1" fill="{c}"/>"#,
                    18.0 - h
                ),
                r#"<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>"#,
            )
        }
        Gauge::Memory => (
            format!(
                r#"<rect x="2" y="7" width="{}" height="10" rx="1" fill="{c}"/>"#,
                20.0 * l
            ),
            r#"<rect x="2" y="7" width="20" height="10" rx="1.5"/><path d="M6 17v3M10 17v3M14 17v3M18 17v3"/>"#,
        ),
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{fill}<g fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{outline}</g></svg>"##
    );
    image_data(&base64(svg.as_bytes()), size)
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
