use std::sync::Arc;

pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn init(&self);
}

pub struct PluginHost {
    plugins: Vec<Arc<dyn Plugin>>,
}

impl PluginHost {
    pub fn new() -> Self { Self { plugins: Vec::new() } }
    pub fn register(&mut self, p: Arc<dyn Plugin>) { self.plugins.push(p); }
    pub fn init_all(&self) { for p in &self.plugins { p.init(); } }
}
