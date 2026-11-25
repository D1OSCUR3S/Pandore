//! Test fixture: one button per host call; the tree shows `name=result`.

use pandore_addon::*;
use serde_json::json;

const COMMANDS: &[&str] = &[
    "kv",
    "clip",
    "secret-set",
    "secret-get",
    "metrics-cpu",
    "metrics-all",
    "metrics-disk",
    "http-ok",
    "http-other-host",
    "http-plain",
    "http-port",
    "http-many",
    "flood",
    "timer",
    "timer-fast",
    "timers-many",
    "battery",
];

#[derive(Default)]
struct Probe {
    lines: Vec<String>,
}

fn r<T>(x: Result<T, i32>) -> String {
    match x {
        Ok(_) => "ok".into(),
        Err(c) => c.to_string(),
    }
}

fn req(url: &str) -> serde_json::Value {
    json!({"method": "GET", "url": url})
}

impl Probe {
    fn run(&mut self, cmd: &str) -> String {
        match cmd {
            "kv" => r(kv_set("k", "v")),
            "clip" => r(clipboard_write("x")),
            "secret-set" => r(secret_set("s", "v")),
            "secret-get" => r(secret_get("s")),
            "metrics-cpu" => match metrics_read(&["cpu"]) {
                Ok(v) => v.to_string(),
                Err(c) => c.to_string(),
            },
            "metrics-all" => match metrics_read(&[]) {
                Ok(v) => v.to_string(),
                Err(c) => c.to_string(),
            },
            "metrics-disk" => r(metrics_read(&["disk"])),
            "http-ok" => r(http_request(&req("https://api.example.org/x"))),
            "http-other-host" => r(http_request(&req("https://evil.example.org/x"))),
            "http-plain" => r(http_request(&req("http://api.example.org/x"))),
            "http-port" => r(http_request(&req("https://api.example.org:8443/x"))),
            "http-many" => (0..3)
                .map(|_| r(http_request(&req("https://api.example.org/x"))))
                .collect::<Vec<_>>()
                .join(","),
            "flood" => {
                let mut n = 0;
                let first_error = loop {
                    match kv_get("k") {
                        Ok(_) | Err(code::NOT_FOUND) => n += 1,
                        Err(c) => break c,
                    }
                    if n > 10_000 {
                        break 0;
                    }
                };
                format!("{first_error} after {n}")
            }
            "timer" => r(timer_set(2, 250, false)),
            "timer-fast" => r(timer_set(3, 10, false)),
            "timers-many" => (10..15)
                .map(|i| r(timer_set(i, 10_000, false)))
                .collect::<Vec<_>>()
                .join(","),
            "battery" => granted("power.battery").to_string(),
            _ => "unknown".into(),
        }
    }
}

impl Addon for Probe {
    fn event(&mut self, e: Event) {
        let line = match e {
            Event::Widget {
                node,
                kind: Kind::Press,
                ..
            } => format!("{node}={}", self.run(&node)),
            Event::Widget {
                node,
                kind: Kind::Change,
                ..
            } if node == "clip-input" => {
                format!("clip-change={}", r(clipboard_write("x")))
            }
            Event::Timer { timer } => format!("timer {timer}"),
            Event::HttpHead {
                request, status, ..
            } => format!("head {request} {status}"),
            Event::HttpChunk { request, data } => format!("chunk {request} {data}"),
            Event::HttpEnd { request } => format!("end {request}"),
            Event::HttpError { request, reason } => format!("error {request} {reason}"),
            _ => return,
        };
        self.lines.push(line);
    }

    fn render(&self) -> Node {
        let mut body: Vec<Node> = COMMANDS
            .iter()
            .map(|c| button(c, key("probe.go")))
            .collect();
        body.push(text_input("clip-input", ""));
        body.extend(self.lines.iter().map(|l| text(value(l))));
        column(body)
    }
}

export!(Probe);
