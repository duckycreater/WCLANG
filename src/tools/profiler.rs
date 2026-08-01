//! Profiler Module for WClang
//! 
//! Provides CPU and memory profiling capabilities.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Profiling mode
#[derive(Debug, Clone, Copy)]
pub enum ProfileMode {
    /// Time-based sampling profiler
    Cpu,
    /// Memory allocation tracking
    Memory,
    /// Both CPU and memory
    All,
}

/// A single profiling sample
#[derive(Debug, Clone)]
pub struct ProfileSample {
    /// Function or region name
    pub name: String,
    /// Time in nanoseconds
    pub duration_ns: u64,
    /// Number of samples/hits
    pub count: usize,
    /// Memory allocated in bytes
    pub memory_bytes: u64,
}

/// A call stack sample
#[derive(Debug, Clone)]
pub struct CallStackSample {
    pub frames: Vec<String>,
    pub timestamp_ns: u64,
    pub thread_id: u64,
}

/// Profiler result
#[derive(Debug, Clone)]
pub struct ProfilerResult {
    /// Total wall clock time
    pub total_time: Duration,
    /// All samples collected
    pub samples: Vec<ProfileSample>,
    /// Call stack samples (if stack profiling enabled)
    pub call_stacks: Vec<CallStackSample>,
    /// Peak memory usage in bytes
    pub peak_memory_bytes: u64,
    /// Total allocations
    pub total_allocations: usize,
}

/// Function-level profile entry
#[derive(Debug, Clone)]
pub struct FunctionProfile {
    pub name: String,
    pub total_calls: usize,
    pub total_time_ns: u64,
    pub self_time_ns: u64,
    pub inclusive_time_ns: u64,
    pub memory_bytes: u64,
}

impl ProfilerResult {
    pub fn new() -> Self {
        ProfilerResult {
            total_time: Duration::from_secs(0),
            samples: Vec::new(),
            call_stacks: Vec::new(),
            peak_memory_bytes: 0,
            total_allocations: 0,
        }
    }

    pub fn flamegraph_data(&self) -> String {
        let mut output = String::new();
        for sample in &self.samples {
            let count = sample.count.max(1);
            output.push_str(&format!("{} {}\n", sample.name, count));
        }
        output
    }

    pub fn top_functions(&self, limit: usize) -> Vec<FunctionProfile> {
        let mut profiles: HashMap<String, FunctionProfile> = HashMap::new();
        for sample in &self.samples {
            profiles
                .entry(sample.name.clone())
                .or_insert_with(|| FunctionProfile {
                    name: sample.name.clone(),
                    total_calls: 0,
                    total_time_ns: 0,
                    self_time_ns: 0,
                    inclusive_time_ns: 0,
                    memory_bytes: 0,
                })
                .total_calls += sample.count;
        }
        let mut result: Vec<_> = profiles.into_values().collect();
        result.sort_by(|a, b| b.total_time_ns.cmp(&a.total_time_ns));
        result.truncate(limit);
        result
    }
}

impl Default for ProfilerResult {
    fn default() -> Self { Self::new() }
}

/// CPU Profiler
pub struct CpuProfiler {
    mode: ProfileMode,
    start_time: Option<Instant>,
    samples: Vec<ProfileSample>,
    call_stacks: Vec<CallStackSample>,
    current_stack: Vec<String>,
}

impl CpuProfiler {
    pub fn new(mode: ProfileMode) -> Self {
        CpuProfiler {
            mode,
            start_time: None,
            samples: Vec::new(),
            call_stacks: Vec::new(),
            current_stack: Vec::new(),
        }
    }

    pub fn start(&mut self) {
        self.start_time = Some(Instant::now());
    }

    pub fn stop(&self) -> Duration {
        self.start_time
            .map(|s| s.elapsed())
            .unwrap_or_default()
    }

    pub fn record_sample(&mut self, name: &str, duration_ns: u64) {
        if let Some(existing) = self.samples.iter_mut().find(|s| s.name == name) {
            existing.count += 1;
            existing.duration_ns += duration_ns;
        } else {
            self.samples.push(ProfileSample {
                name: name.to_string(),
                duration_ns,
                count: 1,
                memory_bytes: 0,
            });
        }
    }

    pub fn push_frame(&mut self, name: &str) {
        self.current_stack.push(name.to_string());
    }

    pub fn pop_frame(&mut self) {
        self.current_stack.pop();
    }

    pub fn record_call_stack(&mut self) {
        if !self.current_stack.is_empty() {
            self.call_stacks.push(CallStackSample {
                frames: self.current_stack.clone(),
                timestamp_ns: self.start_time.map(|s| s.elapsed().as_nanos() as u64).unwrap_or(0),
                thread_id: 0,
            });
        }
    }

    pub fn into_result(mut self) -> ProfilerResult {
        ProfilerResult {
            total_time: self.stop(),
            samples: self.samples,
            call_stacks: self.call_stacks,
            peak_memory_bytes: 0,
            total_allocations: 0,
        }
    }
}

/// Memory profiler entry
#[derive(Debug, Clone)]
pub struct MemoryAllocation {
    pub address: usize,
    pub size: usize,
    pub stack: Vec<String>,
    pub timestamp_ns: u64,
}

/// Memory profiler
pub struct MemoryProfiler {
    allocations: HashMap<usize, MemoryAllocation>,
    freed: Vec<usize>,
    peak_bytes: u64,
    current_bytes: u64,
    total_allocations: usize,
}

impl MemoryProfiler {
    pub fn new() -> Self {
        MemoryProfiler {
            allocations: HashMap::new(),
            freed: Vec::new(),
            peak_bytes: 0,
            current_bytes: 0,
            total_allocations: 0,
        }
    }

    pub fn record_alloc(&mut self, addr: usize, size: usize) {
        self.allocations.insert(addr, MemoryAllocation {
            address: addr,
            size,
            stack: Vec::new(),
            timestamp_ns: 0,
        });
        self.current_bytes += size as u64;
        self.total_allocations += 1;
        self.peak_bytes = self.peak_bytes.max(self.current_bytes);
    }

    pub fn record_free(&mut self, addr: usize) {
        if let Some(alloc) = self.allocations.remove(&addr) {
            self.current_bytes -= alloc.size as u64;
            self.freed.push(addr);
        }
    }

    pub fn snapshot(&self) -> (u64, usize, u64) {
        (self.peak_bytes, self.total_allocations, self.current_bytes)
    }

    pub fn leak_report(&self) -> Vec<&MemoryAllocation> {
        self.allocations.values().collect()
    }
}

impl Default for MemoryProfiler {
    fn default() -> Self { Self::new() }
}

/// Combined profiler
pub struct Profiler {
    cpu: CpuProfiler,
    memory: MemoryProfiler,
    enabled: bool,
}

impl Profiler {
    pub fn new(mode: ProfileMode) -> Self {
        Profiler {
            cpu: CpuProfiler::new(mode),
            memory: MemoryProfiler::new(),
            enabled: true,
        }
    }

    pub fn start(&mut self) {
        self.cpu.start();
    }

    pub fn stop(&self) -> ProfilerResult {
        let mut result = self.cpu.clone().into_result();
        let (peak, total_alloc, current) = self.memory.snapshot();
        result.peak_memory_bytes = peak;
        result.total_allocations = total_alloc;
        result
    }

    pub fn record_cpu(&mut self, name: &str, duration_ns: u64) {
        if self.enabled {
            self.cpu.record_sample(name, duration_ns);
        }
    }

    pub fn record_allocation(&mut self, addr: usize, size: usize) {
        if self.enabled {
            self.memory.record_alloc(addr, size);
        }
    }

    pub fn record_deallocation(&mut self, addr: usize) {
        if self.enabled {
            self.memory.record_free(addr);
        }
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl Clone for CpuProfiler {
    fn clone(&self) -> Self {
        CpuProfiler {
            mode: self.mode,
            start_time: self.start_time,
            samples: self.samples.clone(),
            call_stacks: self.call_stacks.clone(),
            current_stack: self.current_stack.clone(),
        }
    }
}

/// Profile a function automatically
#[must_use]
pub struct ProfileGuard<'a> {
    profiler: &'a mut Profiler,
    name: String,
    start: Instant,
}

impl<'a> ProfileGuard<'a> {
    pub fn new(profiler: &'a mut Profiler, name: &str) -> Self {
        let start = Instant::now();
        profiler.record_cpu(name, 0);
        ProfileGuard { profiler, name: name.to_string(), start }
    }
}

impl<'a> Drop for ProfileGuard<'a> {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed().as_nanos() as u64;
        self.profiler.record_cpu(&self.name, elapsed);
    }
}

/// Macros for profiling
#[macro_export]
macro_rules! profile {
    ($profiler:expr, $name:expr, $block:block) => {{
        let _guard = $crate::profiler::ProfileGuard::new($profiler, $name);
        $block
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_profiler() {
        let mut profiler = CpuProfiler::new(ProfileMode::Cpu);
        profiler.start();
        profiler.record_sample("test_fn", 1000);
        profiler.record_sample("test_fn", 2000);
        let result = profiler.into_result();
        
        let test_fn_sample = result.samples.iter().find(|s| s.name == "test_fn").unwrap();
        assert_eq!(test_fn_sample.count, 2);
        assert_eq!(test_fn_sample.duration_ns, 3000);
    }

    #[test]
    fn test_memory_profiler() {
        let mut profiler = MemoryProfiler::new();
        profiler.record_alloc(0x1000, 100);
        profiler.record_alloc(0x2000, 200);
        let (peak, total, current) = profiler.snapshot();
        
        assert_eq!(total, 2);
        assert_eq!(peak, 300);
        assert_eq!(current, 300);
        
        profiler.record_free(0x1000);
        let (_, _, after_free) = profiler.snapshot();
        assert_eq!(after_free, 200);
    }

    #[test]
    fn test_profiler_result() {
        let mut result = ProfilerResult::new();
        result.samples.push(ProfileSample {
            name: "func_a".to_string(),
            duration_ns: 1000,
            count: 10,
            memory_bytes: 0,
        });
        
        let top = result.top_functions(5);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].name, "func_a");
    }
}
