//! One addon instance on wasmi, with the hand-written spike ABI.

use serde::Serialize;
use wasmi::{Caller, Config, Engine, Extern, Instance, Linker, Memory, Module, Store, TypedFunc};

use crate::manifest::Validated;
use crate::strings::Strings;
use crate::tree::{self, AddonNode, ShellNode};

/// Fuel given to each call into the addon. Spike value: large enough for the
/// counter, small enough that a runaway loop stops in well under a second.
pub const FUEL_PER_CALL: u64 = 10_000_000;

/// Base API data (no capability): log lines from the addon.
#[derive(Default)]
pub struct HostState {
    pub logs: Vec<String>,
}

pub struct Addon {
    store: Store<HostState>,
    instance: Instance,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    event: TypedFunc<(i32, i32), ()>,
    render: TypedFunc<(), i64>,
    strings: Strings,
}

/// Failure of a call into the addon, as a host string key.
#[derive(Debug, PartialEq)]
pub enum AddonError {
    OutOfFuel,
    Trap(String),
    Bad(&'static str),
}

impl AddonError {
    pub fn key(&self) -> &'static str {
        match self {
            AddonError::OutOfFuel => "addon.error.too-slow",
            AddonError::Trap(_) => "addon.error.crashed",
            AddonError::Bad(k) => k,
        }
    }
}

impl From<wasmi::Error> for AddonError {
    fn from(e: wasmi::Error) -> Self {
        match e.as_trap_code() {
            Some(wasmi::TrapCode::OutOfFuel) => AddonError::OutOfFuel,
            _ => AddonError::Trap(e.to_string()),
        }
    }
}

#[derive(Serialize)]
struct Event<'a> {
    node: &'a str,
    kind: &'a str,
}

impl Addon {
    pub fn load(v: Validated) -> Result<Self, AddonError> {
        let bytes = std::fs::read(&v.module_path).map_err(|_| AddonError::Bad("addon.error.load"))?;
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, &bytes).map_err(|_| AddonError::Bad("addon.error.load"))?;
        let mut store = Store::new(&engine, HostState::default());
        store.set_fuel(FUEL_PER_CALL)?;

        // Only the base API is linked. A capability would be another import
        // module, linked only when granted; importing anything else fails here.
        let mut linker = <Linker<HostState>>::new(&engine);
        linker
            .func_wrap("pandore", "log", |mut caller: Caller<'_, HostState>, ptr: i32, len: i32| {
                let Some(Extern::Memory(mem)) = caller.get_export("memory") else { return };
                let mut buf = vec![0u8; len.clamp(0, 4096) as usize];
                if mem.read(&caller, ptr as usize, &mut buf).is_ok() {
                    let line = String::from_utf8_lossy(&buf).into_owned();
                    caller.data_mut().logs.push(line);
                }
            })
            .map_err(|_| AddonError::Bad("addon.error.load"))?;
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|_| AddonError::Bad("addon.error.missing-import"))?;

        let memory = instance
            .get_memory(&store, "memory")
            .ok_or(AddonError::Bad("addon.error.abi"))?;
        let abi = |e: wasmi::Error| {
            let _ = e;
            AddonError::Bad("addon.error.abi")
        };
        let alloc = instance.get_typed_func(&store, "pandore_alloc").map_err(abi)?;
        let event = instance.get_typed_func(&store, "pandore_event").map_err(abi)?;
        let render = instance.get_typed_func(&store, "pandore_render").map_err(abi)?;
        Ok(Addon { store, instance, memory, alloc, event, render, strings: v.strings })
    }

    pub fn render(&mut self) -> Result<ShellNode, AddonError> {
        self.store.set_fuel(FUEL_PER_CALL)?;
        let packed = self.render.call(&mut self.store, ())?;
        let (ptr, len) = ((packed >> 32) as u32 as usize, packed as u32 as usize);
        let mut buf = vec![0u8; len];
        self.memory
            .read(&self.store, ptr, &mut buf)
            .map_err(|_| AddonError::Bad("addon.error.abi"))?;
        let node: AddonNode = serde_json::from_slice(&buf).map_err(|_| AddonError::Bad("addon.error.bad-tree"))?;
        tree::resolve(node, &self.strings).map_err(AddonError::Bad)
    }

    pub fn send_event(&mut self, node: &str, kind: &str) -> Result<(), AddonError> {
        let bytes = serde_json::to_vec(&Event { node, kind }).map_err(|_| AddonError::Bad("addon.error.abi"))?;
        self.store.set_fuel(FUEL_PER_CALL)?;
        let len = i32::try_from(bytes.len()).map_err(|_| AddonError::Bad("addon.error.abi"))?;
        let ptr = self.alloc.call(&mut self.store, len)?;
        self.memory
            .write(&mut self.store, ptr as u32 as usize, &bytes)
            .map_err(|_| AddonError::Bad("addon.error.abi"))?;
        self.event.call(&mut self.store, (ptr, len))?;
        Ok(())
    }

    /// Calls an export with no parameters and no results. Used by tests to
    /// reach `pandore_spin`.
    pub fn call_unit(&mut self, name: &str) -> Result<(), AddonError> {
        let f: TypedFunc<(), ()> = self
            .instance
            .get_typed_func(&self.store, name)
            .map_err(|_| AddonError::Bad("addon.error.abi"))?;
        self.store.set_fuel(FUEL_PER_CALL)?;
        Ok(f.call(&mut self.store, ())?)
    }

    pub fn logs(&self) -> &[String] {
        &self.store.data().logs
    }
}
