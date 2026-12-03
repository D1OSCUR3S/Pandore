//! The C ABI as the shell uses it: JSON in and out, callbacks off the calling
//! thread, services as optional callbacks, free joins.

use std::ffi::c_void;
use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use pandore_ffi::*;
use pandore_testshell::{addon_package, temp};

#[derive(Default)]
struct Recorder {
    messages: Mutex<Vec<(String, ThreadId)>>,
    arrived: Condvar,
    clipboard: Mutex<Vec<String>>,
}

impl Recorder {
    fn wait(&self, what: &str, f: impl Fn(&serde_json::Value) -> bool) -> serde_json::Value {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut seen = 0;
        let mut guard = self.messages.lock().unwrap();
        loop {
            for (json, _) in &guard[seen..] {
                let v: serde_json::Value = serde_json::from_str(json).unwrap();
                if f(&v) {
                    return v;
                }
            }
            seen = guard.len();
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "timed out waiting for {what}: {guard:?}");
            guard = self.arrived.wait_timeout(guard, left).unwrap().0;
        }
    }

    fn count(&self) -> usize {
        self.messages.lock().unwrap().len()
    }
}

fn rec<'a>(ctx: *mut c_void) -> &'a Recorder {
    // SAFETY: every test passes a Recorder that outlives the handle.
    unsafe { &*(ctx as *const Recorder) }
}

extern "C" fn deliver(ctx: *mut c_void, json: *const u8, len: usize) {
    // SAFETY: the core passes `len` valid bytes for this call.
    let bytes = unsafe { std::slice::from_raw_parts(json, len) };
    let r = rec(ctx);
    r.messages.lock().unwrap().push((
        String::from_utf8(bytes.to_vec()).unwrap(),
        std::thread::current().id(),
    ));
    r.arrived.notify_all();
}

extern "C" fn clipboard(ctx: *mut c_void, text: *const u8, len: usize) -> bool {
    // SAFETY: as above.
    let bytes = unsafe { std::slice::from_raw_parts(text, len) };
    rec(ctx)
        .clipboard
        .lock()
        .unwrap()
        .push(String::from_utf8(bytes.to_vec()).unwrap());
    true
}

fn callbacks(r: &Recorder, with_clipboard: bool) -> PandoreCallbacks {
    PandoreCallbacks {
        ctx: r as *const Recorder as *mut c_void,
        deliver: Some(deliver),
        clipboard_write: with_clipboard.then_some(clipboard as _),
        secret_get: None,
        secret_set: None,
        secret_delete: None,
        metrics_sample: None,
        http_start: None,
        inspect_binary: None,
        fetch_start: None,
        metrics_processes: None,
    }
}

fn start(r: &Recorder, with_clipboard: bool) -> *mut PandoreHandle {
    let config = serde_json::json!({
        "data_dir": temp("ffi").join("data"),
        "bundled_dir": null,
        "user_locales": ["fr-FR", "en"],
        "os": "macos",
        "arch": "arm64",
        "provided": ["ui.text-input", "clipboard.write"],
    })
    .to_string();
    let cb = callbacks(r, with_clipboard);
    // SAFETY: valid config bytes and callbacks; `r` outlives the handle.
    let h = unsafe { pandore_start(config.as_ptr(), config.len(), &cb) };
    assert!(!h.is_null());
    h
}

fn send(h: *mut PandoreHandle, input: serde_json::Value) -> i32 {
    let s = input.to_string();
    // SAFETY: a live handle and valid bytes.
    unsafe { pandore_send(h, s.as_ptr(), s.len()) }
}

fn install_notes(r: &Recorder, h: *mut PandoreHandle) -> serde_json::Value {
    let pkg = addon_package("notes");
    let status = send(
        h,
        serde_json::json!({"Import": {"package": pkg, "source": pkg}}),
    );
    assert_eq!(status, PANDORE_OK);
    r.wait("confirmation", |v| v.get("ConfirmationRequest").is_some())["ConfirmationRequest"]
        .clone()
}

#[test]
fn messages_arrive_as_json_on_a_core_thread() {
    let r = Recorder::default();
    let h = start(&r, true);
    let first = r.wait("addon list", |v| v.get("Addons").is_some());
    assert_eq!(first["Addons"], serde_json::json!([]));
    let me = std::thread::current().id();
    assert!(r.messages.lock().unwrap().iter().all(|(_, t)| *t != me));
    // SAFETY: freed once.
    unsafe { pandore_free(h) };
}

#[test]
fn a_full_install_runs_the_addon_and_sends_its_tree() {
    let r = Recorder::default();
    let h = start(&r, true);
    let request = install_notes(&r, h);
    assert_eq!(request["badges"]["macos"]["state"], "works");
    let token = request["token"].as_u64().unwrap();
    let answer = serde_json::json!({"Answer": {
        "token": token, "decision": "Confirm",
        "native_acknowledged": false,
    }});
    assert_eq!(send(h, answer), PANDORE_OK);
    let summary = r.wait("running", |v| {
        v["Addons"]
            .as_array()
            .is_some_and(|l| l.iter().any(|a| a["state"] == "running"))
    });
    let package = summary["Addons"][0]["package"].as_str().unwrap();
    assert!(package.ends_with("notes"), "{package}");
    let tree = r.wait("tree", |v| v.get("Tree").is_some());
    assert_eq!(tree["Tree"]["id"], "org.pandore.notes");
    // Every node that sends events has an id the shell can echo back.
    let text = tree.to_string();
    assert!(text.contains("\"type\":\"button\""), "{text}");
    // SAFETY: freed once.
    unsafe { pandore_free(h) };
}

#[test]
fn a_missing_service_callback_removes_its_capability() {
    let r = Recorder::default();
    let h = start(&r, false);
    let request = install_notes(&r, h);
    // clipboard.write is optional for notes: without the service, partial.
    assert_eq!(request["badges"]["macos"]["state"], "partial");
    // SAFETY: freed once.
    unsafe { pandore_free(h) };
}

#[test]
fn bad_input_and_null_arguments_are_refused() {
    let r = Recorder::default();
    let h = start(&r, true);
    assert_eq!(send(h, serde_json::json!({"Nope": {}})), PANDORE_ERR_INPUT);
    // SAFETY: null pointers are what is being tested.
    unsafe {
        assert_eq!(
            pandore_send(std::ptr::null_mut(), std::ptr::null(), 0),
            PANDORE_ERR_NULL
        );
        assert_eq!(pandore_send(h, std::ptr::null(), 4), PANDORE_ERR_NULL);
        assert!(pandore_start(std::ptr::null(), 0, std::ptr::null()).is_null());
        pandore_free(std::ptr::null_mut());
        pandore_free(h);
    }
}

#[test]
fn no_callback_runs_after_free() {
    let r = Recorder::default();
    let h = start(&r, true);
    install_notes(&r, h);
    // SAFETY: freed once.
    unsafe { pandore_free(h) };
    let after = r.count();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(r.count(), after);
}

#[test]
fn a_start_without_deliver_fails() {
    let r = Recorder::default();
    let mut cb = callbacks(&r, true);
    cb.deliver = None;
    let config = b"{}";
    // SAFETY: valid pointers.
    assert!(unsafe { pandore_start(config.as_ptr(), config.len(), &cb) }.is_null());
}

/// Writes the JSON fixtures the Swift tests decode. Run by hand after a change
/// to the messages: `cargo test -p pandore-ffi -- --ignored write_shell_fixtures`.
#[test]
#[ignore]
fn write_shell_fixtures() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../shells/macos/Tests/PandoreShellTests/Fixtures");
    std::fs::create_dir_all(&out).unwrap();
    for name in ["notes", "metrics"] {
        let r = Recorder::default();
        let h = start(&r, true);
        let pkg = addon_package(name);
        send(
            h,
            serde_json::json!({"Import": {"package": pkg, "source": "fixture"}}),
        );
        let request = r.wait("confirmation", |v| v.get("ConfirmationRequest").is_some());
        let mut request = request;
        request["ConfirmationRequest"]["source"] = "fixture".into();
        std::fs::write(
            out.join(format!("{name}-confirmation.json")),
            request.to_string(),
        )
        .unwrap();
        // SAFETY: freed once.
        unsafe { pandore_free(h) };
    }
    // A native confirmation. The binary is a bare arm64 Mach-O header, never
    // run; this test has no inspector, so the inspection is filled in by hand
    // with what the macOS shell would report for an ad hoc signed binary.
    let r = Recorder::default();
    let h = start(&r, true);
    let header = pandore_testshell::temp("fixture-bin").join("terminal");
    let mut bytes = 0xfeed_facfu32.to_le_bytes().to_vec();
    bytes.extend(0x0100_000cu32.to_le_bytes());
    bytes.extend([0; 24]);
    std::fs::write(&header, bytes).unwrap();
    let pkg = pandore_testshell::native_package(
        "org.pandore.terminal",
        &header,
        r#"{ name = "process.pty" }, { name = "ui.text-input" }"#,
        r#"{ name = "clipboard.write" }"#,
    );
    send(
        h,
        serde_json::json!({"Import": {"package": pkg, "source": "fixture"}}),
    );
    let mut request = r.wait("confirmation", |v| v.get("ConfirmationRequest").is_some());
    request["ConfirmationRequest"]["source"] = "fixture".into();
    request["ConfirmationRequest"]["inspection"] = serde_json::json!({
        "signature": "ad-hoc", "team_id": null, "identifier": "pandore-terminal",
        "hardened_runtime": false, "app_sandbox": false, "download_quarantine": true,
        "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
        "package_sha256": "1111111111111111111111111111111111111111111111111111111111111111"
    });
    request["ConfirmationRequest"]["quarantine_notice"] =
        serde_json::json!({"key": "import.notice.may-be-blocked", "params": []});
    std::fs::write(out.join("native-confirmation.json"), request.to_string()).unwrap();
    // SAFETY: freed once.
    unsafe { pandore_free(h) };
    // A tree from a running addon (notes needs no service the test lacks).
    let r = Recorder::default();
    let h = start(&r, true);
    let token = install_notes(&r, h)["token"].as_u64().unwrap();
    send(
        h,
        serde_json::json!({"Answer": {"token": token, "decision": "Confirm",
        "native_acknowledged": false}}),
    );
    let tree = r.wait("tree", |v| v.get("Tree").is_some());
    std::fs::write(out.join("notes-tree.json"), tree.to_string()).unwrap();
    let mut list = r.wait("running", |v| {
        v["Addons"]
            .as_array()
            .is_some_and(|l| l.iter().any(|a| a["state"] == "running"))
    });
    list["Addons"][0]["package"] = "/fixture/notes".into();
    list["Addons"][0]["icon"] = "/fixture/notes/icon.svg".into();
    std::fs::write(out.join("addons.json"), list.to_string()).unwrap();
    // SAFETY: freed once.
    unsafe { pandore_free(h) };
}
