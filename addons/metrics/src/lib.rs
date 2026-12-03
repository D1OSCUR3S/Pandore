//! Metrics: processor and memory load from `system.metrics`, sampled by a
//! base API timer. Page: a gauge card per load, each the icon and the
//! percentage above a line that shakes harder as the load rises, and a
//! chevron. A click on a card shows it alone with the processes using the
//! most of it below, with their icons; a second click shows both again.
//! While a gauge is open, a pin left of its name keeps the panel open, to
//! watch the processes while using another app. Wings: a ring gauge for each load at or above the `alert` setting.
//! Settings: the refresh interval and that threshold.

use pandore_addon::*;

const TICK: u32 = 1;
/// Processes listed under the selected gauge.
const TOP: usize = 5;

struct Process {
    name: String,
    /// Share of the whole processor, 0 to 1.
    cpu: f64,
    /// Bytes.
    memory: u64,
    /// Base64 PNG from the shell.
    icon: Option<String>,
}

struct Metrics {
    cpu: f64,
    memory: f64,
    error: Option<&'static str>,
    /// The gauge the user clicked, shown first with its top processes.
    selected: Option<Gauge>,
    processes: Vec<Process>,
    processes_error: Option<&'static str>,
    /// The panel stays open while a gauge is open and this is set.
    keep_open: bool,
    interval_s: u32,
    /// Load from which a wing shows, 0 to 1.
    alert: f64,
}

impl Default for Metrics {
    /// The manifest defaults, until the `settings` event arrives.
    fn default() -> Self {
        Metrics {
            cpu: 0.0,
            memory: 0.0,
            error: None,
            selected: None,
            processes: Vec::new(),
            processes_error: None,
            keep_open: false,
            interval_s: 2,
            alert: 0.8,
        }
    }
}

impl Metrics {
    fn restart_timer(&self) {
        if timer_set(TICK, self.interval_s * 1_000, true).is_err() {
            log("timer refused");
        }
    }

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
        // Apart, so that a shell without process data still shows the loads.
        self.processes.clear();
        self.processes_error = None;
        if self.selected.is_none() {
            return;
        }
        match metrics_read(&["processes"]) {
            Ok(v) => {
                self.processes = v["processes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| Process {
                        name: p["name"].as_str().unwrap_or("?").to_string(),
                        cpu: p["cpu"].as_f64().unwrap_or(0.0),
                        memory: p["memory"].as_u64().unwrap_or(0),
                        icon: p["icon"].as_str().map(str::to_string),
                    })
                    .collect()
            }
            Err(_) => self.processes_error = Some("metrics.processes.unavailable"),
        }
    }

    /// The selected gauge's top processes, largest first.
    fn top(&self, g: Gauge) -> Vec<Node> {
        if let Some(k) = self.processes_error {
            return vec![text(key(k)).size("small").color("secondary")];
        }
        let mut list: Vec<&Process> = self.processes.iter().collect();
        match g {
            Gauge::Cpu => list.sort_by(|a, b| b.cpu.total_cmp(&a.cpu)),
            Gauge::Memory => list.sort_by_key(|p| std::cmp::Reverse(p.memory)),
        }
        list.iter()
            .take(TOP)
            .map(|p| {
                let amount = match g {
                    Gauge::Cpu => percent(p.cpu),
                    Gauge::Memory => bytes(p.memory),
                };
                let mut line = Vec::with_capacity(4);
                if let Some(icon) = &p.icon {
                    line.push(image_data(icon, 16.0));
                }
                line.extend([
                    text(value(&p.name)).size("small").marquee(),
                    spacer(),
                    text(value(&amount)).size("small").color("secondary"),
                ]);
                row(line)
            })
            .collect()
    }
}

impl Addon for Metrics {
    fn event(&mut self, e: Event) {
        match e {
            Event::Start => {
                self.restart_timer();
                self.sample();
            }
            Event::Settings { values } => {
                self.alert = values["alert"].as_f64().unwrap_or(80.0) / 100.0;
                let interval = values["interval"].as_f64().unwrap_or(2.0) as u32;
                if interval != self.interval_s {
                    self.interval_s = interval;
                    self.restart_timer();
                }
            }
            Event::Timer { timer: TICK } => self.sample(),
            Event::Widget {
                node,
                kind: Kind::Press,
                ..
            } => {
                let g = match node.as_str() {
                    "show-cpu" => Gauge::Cpu,
                    "show-memory" => Gauge::Memory,
                    "keep-open" => {
                        self.keep_open = !self.keep_open;
                        return;
                    }
                    _ => return,
                };
                self.selected = (self.selected != Some(g)).then_some(g);
                // Closing the gauge lets the panel close again.
                self.keep_open &= self.selected.is_some();
                self.sample();
            }
            _ => {}
        }
    }

    fn render(&self) -> Node {
        let mut body = Vec::new();
        for (g, id, load) in [
            (Gauge::Cpu, "cpu", self.cpu),
            (Gauge::Memory, "memory", self.memory),
        ] {
            if clamp(load) >= self.alert {
                body.push(wing(id, vec![ring(g, load, 20.0)]));
            }
        }
        // An open gauge shows alone, its processes under it.
        for (g, id, label, load) in [
            (Gauge::Cpu, "show-cpu", "metrics.cpu", self.cpu),
            (Gauge::Memory, "show-memory", "metrics.memory", self.memory),
        ] {
            if self.selected.is_some_and(|s| s != g) {
                continue;
            }
            let open = self.selected == Some(g);
            let pin = open.then_some(self.keep_open);
            let card = pressable(id, gauge(g, label, load, pin));
            body.push(if open { card.selected() } else { card });
            if open {
                body.extend(self.top(g));
                if self.keep_open {
                    body.push(keep_open());
                }
            }
        }
        if let Some(k) = self.error {
            body.push(text(key(k)).color("error"));
        }
        column(body)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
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

/// `0.034` as `3.4%`, `0.27` as `27%`.
fn percent(share: f64) -> String {
    let p = clamp(share) * 100.0;
    if p < 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

/// Bytes in MB under a GB, in GB with one decimal above (1024 based, like
/// Activity Monitor).
fn bytes(b: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = b as f64 / MB;
    if mb < 1024.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{:.1} GB", mb / 1024.0)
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

/// The icon and the percentage, the name on the right for VoiceOver and
/// sighted users alike, a chevron that says the card opens, then the
/// shaking line. `pin`, set only while open, is whether the panel is kept
/// open: its button shows left of the name.
fn gauge(g: Gauge, label: &str, load: f64, pin: Option<bool>) -> Node {
    let l = clamp(load);
    let icon = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g {STROKE}>{}</g></svg>"#,
        outline(g)
    );
    let mut head = vec![
        image_data(&base64(icon.as_bytes()), 22.0),
        text(value(&format!("{}%", (l * 100.0).round())))
            .size("large")
            .bold(),
        spacer(),
    ];
    if let Some(kept) = pin {
        let (icon, label) = if kept {
            ("unpin", "metrics.keep-open.off")
        } else {
            ("pin", "metrics.keep-open.on")
        };
        head.push(button("keep-open", key(label)).icon(icon));
    }
    head.extend([
        text(key(label)).size("small").color("secondary"),
        symbol(if pin.is_some() { "collapse" } else { "expand" }),
    ]);
    column(vec![row(head), wave(l)])
}

fn ring(g: Gauge, load: f64, size: f64) -> Node {
    image_data(&base64(ring_svg(g, clamp(load)).as_bytes()), size)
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
    fn amounts_read_like_activity_monitor() {
        assert_eq!(super::percent(0.034), "3.4%");
        assert_eq!(super::percent(0.27), "27%");
        assert_eq!(super::percent(f64::NAN), "0.0%");
        assert_eq!(super::bytes(300 * 1024 * 1024), "300 MB");
        assert_eq!(super::bytes(1536 * 1024 * 1024), "1.5 GB");
    }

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
