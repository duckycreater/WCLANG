use wc_compiler::{backend::jit::Jit, backend::aot::Aot};
use wc_compiler::ide::plugin::{PluginHost, Plugin};
use std::sync::Arc;

struct Dummy;

impl Plugin for Dummy {
    fn name(&self) -> &str { "dummy" }
    fn init(&self) {}
}

#[test]
fn plugin_host_registers() {
    let mut host = PluginHost::new();
    host.register(Arc::new(Dummy));
    host.init_all();
}
