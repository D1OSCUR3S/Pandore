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
        let (pause_icon, pause_label) = if self.paused {
            ("play", "metrics.resume")
        } else {
            ("pause", "metrics.pause")
        };
        let mut body = vec![
            header(
                vec![
                    image("icons/load.svg", 16.0),
                    text(key("metrics.title")).bold(),
                ],
                vec![button("pause", key(pause_label)).icon(pause_icon)],
            ),
            gauge("icons/cpu.svg", "metrics.cpu", self.cpu),
            gauge("icons/memory.svg", "metrics.memory", self.memory),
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

/// Icon and name above the meter.
fn gauge(icon: &str, label: &str, value: f64) -> Node {
    column(vec![
        row(vec![
            image(icon, 14.0),
            text(key(label)).size("small").color("secondary"),
        ]),
        meter(value),
    ])
}

export!(Metrics);
