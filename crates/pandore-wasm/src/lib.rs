//! WASM tier host for the Pandore core (unstable 0.x API).
//!
//! wasmi 2.0.3, plain modules, hand-written ABI (decided). One thread per
//! instance owns its wasmi store. Fuel is set before every call into the
//! addon; memory is capped with wasmi's store limits, and exceeding the cap
//! traps (Q9). Every failure ends the instance and is reported to the core.
//!
//! # ABI
//!
//! The module exports:
//! - `memory`;
//! - `pandore_alloc(len: i32) -> i32`: room for `len` bytes the host writes;
//! - `pandore_event(ptr: i32, len: i32)`: one event, JSON, see [`event_json`];
//! - `pandore_render() -> i64`: the whole tree as JSON in addon memory,
//!   returned as `ptr << 32 | len`.
//!
//! It may import from module `pandore`:
//! - `log(ptr, len)`;
//! - `granted(ptr, len) -> i32`: 1 when the named capability is declared,
//!   granted and provided, else 0;
//! - `kv_get(key_ptr, key_len, out_ptr, out_cap) -> i32`, `kv_keys(out_ptr,
//!   out_cap) -> i32`: the length of the value (written only if it fits in
//!   `out_cap`), or an error code;
//! - `kv_set(key_ptr, key_len, value_ptr, value_len) -> i32`,
//!   `kv_delete(key_ptr, key_len) -> i32`: 0, or an error code.
//!
//! Error codes: -1 not found, -2 not declared or not granted, -3 not provided,
//! -4 bad pointer or text that is not UTF-8, -5 storage error.

use std::panic::{AssertUnwindSafe, catch_unwind};

use pandore_core::bus::{AddonEvent, AddonReceiver};
use pandore_core::capabilities::CallRefused;
use pandore_core::manifest::Tier;
use pandore_core::runtime::{
    AddonContext, AddonInstance, AddonRuntime, Failure, Report, ReportSink,
};
use pandore_core::tree::Node;
use wasmi::errors::ErrorKind;
use wasmi::{
    Caller, Config, Engine, Extern, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TrapCode, TypedFunc,
};

/// Host settings for the WASM tier. Both values are host settings with no
/// decided default, so there is none here.
#[derive(Clone, Copy, Debug)]
pub struct WasmSettings {
    /// Fuel given to each call into the addon.
    pub fuel_per_call: u64,
    /// Upper bound on the addon's linear memory, in bytes.
    pub memory_limit_bytes: usize,
}

pub struct WasmRuntime {
    engine: Engine,
    settings: WasmSettings,
}

impl WasmRuntime {
    pub fn new(settings: WasmSettings) -> WasmRuntime {
        let mut config = Config::default();
        config.consume_fuel(true);
        WasmRuntime {
            engine: Engine::new(&config),
            settings,
        }
    }
}

struct Instance(Option<std::thread::JoinHandle<()>>);

impl AddonInstance for Instance {
    fn join(mut self: Box<Self>) {
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}

impl AddonRuntime for WasmRuntime {
    fn tier(&self) -> Tier {
        Tier::Wasm
    }

    fn load(
        &mut self,
        context: AddonContext,
        events: AddonReceiver,
        sink: ReportSink,
    ) -> Result<Box<dyn AddonInstance>, String> {
        let engine = self.engine.clone();
        let settings = self.settings;
        let name = format!("pandore-addon-{}", sink.addon_id());
        let thread = std::thread::Builder::new()
            .name(name)
            .spawn(move || {
                let panic_sink = sink.clone();
                let result = catch_unwind(AssertUnwindSafe(|| {
                    run(engine, settings, context, events, sink)
                }));
                if result.is_err() {
                    panic_sink.send(Report::Failed(Failure::HostPanic));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Instance(Some(thread))))
    }
}

struct HostState {
    context: AddonContext,
    sink: ReportSink,
    limits: StoreLimits,
}

struct Exports {
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    event: TypedFunc<(i32, i32), ()>,
    render: TypedFunc<(), i64>,
}

fn run(
    engine: Engine,
    settings: WasmSettings,
    context: AddonContext,
    events: AddonReceiver,
    sink: ReportSink,
) {
    let report = sink.clone();
    let (mut store, exports) = match instantiate(&engine, settings, context, sink) {
        Ok(v) => v,
        Err(failure) => return report.send(Report::Failed(failure)),
    };
    while let Some(event) = events.recv() {
        let stop = event == AddonEvent::Stop;
        if let AddonEvent::GrantsChanged(grants) = &event {
            store.data_mut().context.grants = grants.clone();
        }
        let result = deliver(&mut store, &exports, settings, &event_json(&event)).and_then(|()| {
            if stop {
                return Ok(());
            }
            let tree = render(&mut store, &exports, settings)?;
            report.send(Report::Tree(tree));
            if event == AddonEvent::Start {
                report.send(Report::Started);
            }
            Ok(())
        });
        if stop {
            return;
        }
        if let Err(failure) = result {
            return report.send(Report::Failed(failure));
        }
    }
}

/// The JSON an event reaches the addon as. `type` always comes first:
/// `{"type":"start"}`, `{"type":"stop"}`, `{"type":"grants-changed"}`,
/// `{"type":"widget","node":"inc","kind":"press"}` (plus `value` for text).
pub fn event_json(event: &AddonEvent) -> Vec<u8> {
    #[derive(serde::Serialize)]
    struct Encoded<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
        #[serde(flatten)]
        widget: Option<&'a pandore_core::bus::WidgetEvent>,
    }
    let encoded = match event {
        AddonEvent::Start => Encoded {
            kind: "start",
            widget: None,
        },
        AddonEvent::Stop => Encoded {
            kind: "stop",
            widget: None,
        },
        AddonEvent::GrantsChanged(_) => Encoded {
            kind: "grants-changed",
            widget: None,
        },
        AddonEvent::Widget(w) => Encoded {
            kind: "widget",
            widget: Some(w),
        },
    };
    serde_json::to_vec(&encoded).expect("event encodes")
}

fn instantiate(
    engine: &Engine,
    settings: WasmSettings,
    context: AddonContext,
    sink: ReportSink,
) -> Result<(Store<HostState>, Exports), Failure> {
    let Some(entry) = context.manifest.entry_module.clone() else {
        return Err(Failure::Load("no entry module".into()));
    };
    let bytes = std::fs::read(context.package.join(&entry))
        .map_err(|e| Failure::Load(format!("{entry}: {e}")))?;
    let module = Module::new(engine, &bytes).map_err(|e| Failure::Load(e.to_string()))?;
    let limits = StoreLimitsBuilder::new()
        .memory_size(settings.memory_limit_bytes)
        .memories(1)
        .instances(1)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(
        engine,
        HostState {
            context,
            sink,
            limits,
        },
    );
    store.limiter(|s| &mut s.limits);
    let mut linker = Linker::<HostState>::new(engine);
    link(&mut linker).map_err(|e| Failure::Load(e.to_string()))?;
    store
        .set_fuel(settings.fuel_per_call)
        .map_err(|e| Failure::Load(e.to_string()))?;
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| classify(&e, true))?;
    let get = |name: &str| format!("missing or wrong export {name}");
    let exports = Exports {
        memory: instance
            .get_memory(&store, "memory")
            .ok_or_else(|| Failure::Load(get("memory")))?,
        alloc: instance
            .get_typed_func(&store, "pandore_alloc")
            .map_err(|_| Failure::Load(get("pandore_alloc")))?,
        event: instance
            .get_typed_func(&store, "pandore_event")
            .map_err(|_| Failure::Load(get("pandore_event")))?,
        render: instance
            .get_typed_func(&store, "pandore_render")
            .map_err(|_| Failure::Load(get("pandore_render")))?,
    };
    Ok((store, exports))
}

fn deliver(
    store: &mut Store<HostState>,
    x: &Exports,
    s: WasmSettings,
    bytes: &[u8],
) -> Result<(), Failure> {
    let len = i32::try_from(bytes.len()).map_err(|_| Failure::Trap("event too large".into()))?;
    store
        .set_fuel(s.fuel_per_call)
        .map_err(|e| Failure::Trap(e.to_string()))?;
    let ptr = x
        .alloc
        .call(&mut *store, len)
        .map_err(|e| classify(&e, false))?;
    x.memory
        .write(&mut *store, ptr as u32 as usize, bytes)
        .map_err(|_| Failure::Trap("pandore_alloc returned a pointer outside memory".into()))?;
    store
        .set_fuel(s.fuel_per_call)
        .map_err(|e| Failure::Trap(e.to_string()))?;
    x.event
        .call(&mut *store, (ptr, len))
        .map_err(|e| classify(&e, false))
}

fn render(store: &mut Store<HostState>, x: &Exports, s: WasmSettings) -> Result<Node, Failure> {
    store
        .set_fuel(s.fuel_per_call)
        .map_err(|e| Failure::Trap(e.to_string()))?;
    let packed = x
        .render
        .call(&mut *store, ())
        .map_err(|e| classify(&e, false))? as u64;
    let (ptr, len) = ((packed >> 32) as usize, (packed & 0xffff_ffff) as usize);
    let data = x.memory.data(&*store);
    let bytes = ptr
        .checked_add(len)
        .and_then(|end| data.get(ptr..end))
        .ok_or_else(|| {
            Failure::BadTree(pandore_core::UserMessage::new("tree.error.outside-memory"))
        })?;
    serde_json::from_slice(bytes).map_err(|e| {
        eprintln!("pandore-wasm: tree does not decode: {e}");
        Failure::BadTree(pandore_core::UserMessage::new("tree.error.decode"))
    })
}

/// Maps a wasmi error to a failure kind. `loading` marks errors from
/// instantiation, which are load failures unless the start function trapped.
fn classify(e: &wasmi::Error, loading: bool) -> Failure {
    match e.as_trap_code() {
        Some(TrapCode::OutOfFuel) => Failure::OutOfFuel,
        Some(TrapCode::StackOverflow) => Failure::StackOverflow,
        Some(TrapCode::GrowthOperationLimited) => Failure::MemoryLimit,
        Some(code) => Failure::Trap(code.to_string()),
        None => match e.kind() {
            ErrorKind::Memory(_) => Failure::MemoryLimit,
            _ if loading => Failure::Load(e.to_string()),
            _ => Failure::Trap(e.to_string()),
        },
    }
}

const NOT_FOUND: i32 = -1;
const NOT_GRANTED: i32 = -2;
const NOT_PROVIDED: i32 = -3;
const BAD_INPUT: i32 = -4;
const STORAGE_ERROR: i32 = -5;
const MAX_LOG: usize = 4096;

fn memory(caller: &Caller<'_, HostState>) -> Option<Memory> {
    match caller.get_export("memory") {
        Some(Extern::Memory(m)) => Some(m),
        _ => None,
    }
}

fn read(caller: &Caller<'_, HostState>, ptr: i32, len: i32) -> Option<Vec<u8>> {
    let mem = memory(caller)?;
    let (ptr, len) = (usize::try_from(ptr).ok()?, usize::try_from(len).ok()?);
    let data = mem.data(caller);
    data.get(ptr..ptr.checked_add(len)?).map(<[u8]>::to_vec)
}

fn read_str(caller: &Caller<'_, HostState>, ptr: i32, len: i32) -> Option<String> {
    String::from_utf8(read(caller, ptr, len)?).ok()
}

/// Writes `bytes` if they fit in `cap`; returns their length either way.
fn write_out(caller: &mut Caller<'_, HostState>, ptr: i32, cap: i32, bytes: &[u8]) -> i32 {
    let Ok(len) = i32::try_from(bytes.len()) else {
        return BAD_INPUT;
    };
    if len <= cap {
        let Some(mem) = memory(caller) else {
            return BAD_INPUT;
        };
        let Ok(ptr) = usize::try_from(ptr) else {
            return BAD_INPUT;
        };
        if mem.write(&mut *caller, ptr, bytes).is_err() {
            return BAD_INPUT;
        }
    }
    len
}

fn kv_ready(caller: &Caller<'_, HostState>) -> Result<(), i32> {
    let cx = &caller.data().context;
    match cx.check("storage.kv") {
        Ok(()) if cx.kv.is_some() => Ok(()),
        Ok(()) | Err(CallRefused::NotProvided) => Err(NOT_PROVIDED),
        Err(CallRefused::NotDeclared | CallRefused::NotGranted) => Err(NOT_GRANTED),
    }
}

fn link(linker: &mut Linker<HostState>) -> Result<(), wasmi::errors::LinkerError> {
    linker.func_wrap(
        "pandore",
        "log",
        |caller: Caller<'_, HostState>, ptr: i32, len: i32| {
            let mut bytes = read(&caller, ptr, len).unwrap_or_default();
            bytes.truncate(MAX_LOG);
            caller
                .data()
                .sink
                .send(Report::Log(String::from_utf8_lossy(&bytes).into_owned()));
        },
    )?;
    linker.func_wrap(
        "pandore",
        "granted",
        |caller: Caller<'_, HostState>, ptr: i32, len: i32| -> i32 {
            read_str(&caller, ptr, len)
                .is_some_and(|name| caller.data().context.check(&name).is_ok()) as i32
        },
    )?;
    linker.func_wrap(
        "pandore",
        "kv_get",
        |mut caller: Caller<'_, HostState>, kp: i32, kl: i32, out: i32, cap: i32| -> i32 {
            if let Err(code) = kv_ready(&caller) {
                return code;
            }
            let Some(key) = read_str(&caller, kp, kl) else {
                return BAD_INPUT;
            };
            let value = caller
                .data()
                .context
                .kv
                .as_ref()
                .and_then(|kv| kv.get(&key))
                .map(str::to_owned);
            match value {
                Some(v) => write_out(&mut caller, out, cap, v.as_bytes()),
                None => NOT_FOUND,
            }
        },
    )?;
    linker.func_wrap(
        "pandore",
        "kv_set",
        |mut caller: Caller<'_, HostState>, kp: i32, kl: i32, vp: i32, vl: i32| -> i32 {
            if let Err(code) = kv_ready(&caller) {
                return code;
            }
            let (Some(key), Some(value)) = (read_str(&caller, kp, kl), read_str(&caller, vp, vl))
            else {
                return BAD_INPUT;
            };
            match caller
                .data_mut()
                .context
                .kv
                .as_mut()
                .map(|kv| kv.set(&key, &value))
            {
                Some(Ok(())) => 0,
                _ => STORAGE_ERROR,
            }
        },
    )?;
    linker.func_wrap(
        "pandore",
        "kv_delete",
        |mut caller: Caller<'_, HostState>, kp: i32, kl: i32| -> i32 {
            if let Err(code) = kv_ready(&caller) {
                return code;
            }
            let Some(key) = read_str(&caller, kp, kl) else {
                return BAD_INPUT;
            };
            match caller
                .data_mut()
                .context
                .kv
                .as_mut()
                .map(|kv| kv.delete(&key))
            {
                Some(Ok(true)) => 0,
                Some(Ok(false)) => NOT_FOUND,
                _ => STORAGE_ERROR,
            }
        },
    )?;
    linker.func_wrap(
        "pandore",
        "kv_keys",
        |mut caller: Caller<'_, HostState>, out: i32, cap: i32| -> i32 {
            if let Err(code) = kv_ready(&caller) {
                return code;
            }
            let keys = caller
                .data()
                .context
                .kv
                .as_ref()
                .map(|kv| serde_json::to_vec(&kv.keys()).unwrap_or_default());
            write_out(&mut caller, out, cap, &keys.unwrap_or_default())
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandore_core::bus::{WidgetEvent, WidgetEventKind};

    #[test]
    fn events_encode_with_type_first() {
        assert_eq!(event_json(&AddonEvent::Start), br#"{"type":"start"}"#);
        let w = WidgetEvent {
            node: "q".into(),
            kind: WidgetEventKind::Submit,
            value: Some("hi".into()),
        };
        assert_eq!(
            event_json(&AddonEvent::Widget(w)),
            br#"{"type":"widget","node":"q","kind":"submit","value":"hi"}"#
        );
    }
}
