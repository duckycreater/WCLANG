# WClang Performance Tuning Guide

> **Đối tượng:** Developer muốn tối ưu hiệu năng WClang
> **Cấp độ:** Intermediate — Advanced | **Phiên bản:** WClang v4.0

For up-to-date benchmark numbers see
[`docs/BENCHMARK.md`](BENCHMARK.md). The Sprint 1 plan tracks pipeline-level
numbers (lex, parse, VM dispatch) and converges the bytecode VM against the
tree-walking interpreter before claiming parity with external baselines
(Rust, Mojo, Julia).

---

## Mục lục

1. [Profiling Tools](#1-profiling-tools)
2. [Memory Optimization](#2-memory-optimization)
3. [CPU Optimization](#3-cpu-optimization)
4. [Hot Path Optimization](#4-hot-path-optimization)
5. [Benchmarking](#5-benchmarking)
6. [Common Pitfalls](#6-common-pitfalls)

---

## 1. Profiling Tools

### 1.1 Built-in Timing

```wclang
fn benchmark(name: string, iterations: int, f: fn()) {
    let start = time_now();
    for i in 0..iterations {
        f();
    }
    let elapsed = time_elapsed(start);
    println("=== " + name + " ===");
    println("Total: " + elapsed + "ms for " + iterations + " iterations");
    println("Average: " + (elapsed / iterations) + "ms");
}

// Usage
benchmark("Matrix multiply", 1000, || {
    let result = matrix_a @ matrix_b;
});
```

### 1.2 Built-in Profiler

```bash
wclang run --profile myprogram.wc
```

The profiler outputs:
- Function call counts
- Time spent in each function
- Memory allocations per function
- Hot paths

### 1.3 Memory Profiling

```wclang
fn profile_memory(name: string, f: fn()) {
    // Warmup
    for i in 0..10 { f(); }

    // Measure
    let iterations = 1000;
    let start_mem = get_allocated_memory();
    let start_time = time_now();

    for i in 0..iterations {
        f();
    }

    let end_mem = get_allocated_memory();
    let end_time = time_elapsed(start_time);

    println("=== " + name + " ===");
    println("Time: " + end_time + "ms");
    println("Memory: " + (end_mem - start_mem) + " bytes");
    println("Memory per call: " + ((end_mem - start_mem) / iterations) + " bytes");
}
```

---

## 2. Memory Optimization

### 2.1 Avoid Repeated String Allocations

**Bad:**

```wclang
fn inefficient_concat(items: [string]) -> string {
    let mut result = "";
    for item in items {
        result = result + item + "\n";  // Tạo string mới mỗi lần!
    }
    return result;
}
```

**Good:**

```wclang
fn efficient_concat(items: [string]) -> string {
    let results: [string] = [];
    for item in items {
        push(results, item);
    }
    return join(results, "\n") + "\n";
}
```

### 2.2 Pre-allocate Arrays

```wclang
// Pre-allocate khi biết trước kích thước
fn preallocate_demo() {
    let mut arr: [int] = [];
    arr = array_fill(1000, 0);  // Pre-allocate 1000 phần tử

    for i in 0..1000 {
        arr[i] = compute(i);
    }
}
```

### 2.3 Reuse Buffers

```wclang
class BufferPool {
    let buffers: [string];
    let mut index: int;

    init(size: int) {
        self.buffers = [];
        for i in 0..size {
            push(self.buffers, "");
        }
        self.index = 0;
    }

    fn acquire(self) -> string {
        self.index = (self.index + 1) % len(self.buffers);
        return self.buffers[self.index];
    }

    fn release(self, buf: string) {
        self.buffers[self.index] = buf;
    }
}

fn process_many(items: [string]) {
    let pool = BufferPool(10);

    for item in items {
        let buf = pool.acquire();
        let processed = process_with_buffer(item, buf);
        // reuse buf
        pool.release(processed);
    }
}
```

### 2.4 Use Slices Instead of Copies

```wclang
fn process_partial(data: [float]) {
    // Slice thay vì copy
    let chunk = array_slice(data, 0, 100);  // View, not copy

    // Hoặc dùng tensor view
    let view = tensor_slice(large_tensor, 0, 10, 0, 10);  // No copy
}
```

### 2.5 Tensor Memory Efficiency

```wclang
fn tensor_efficiency() {
    // Pre-allocate output tensor
    let output = tensor_zeros([1000, 1000]);

    // In-place operations khi có thể
    tensor_scale_inplace(&mut output, 2.0);

    // Tránh tạo tensor trung gian
    // Bad:
    let temp = tensor_reshape(a, [100, 100]);
    let result = tensor_transpose(temp);

    // Good: chain operations
    let result = tensor_reshape(tensor_transpose(a), [100, 100]);
}
```

---

## 3. CPU Optimization

### 3.1 Use Vectorized Operations

**Bad:**

```wclang
fn slow_sum(data: [float]) -> float {
    let sum = 0.0;
    for val in data {
        sum = sum + math_sqrt(val);  // Slow loop
    }
    return sum;
}
```

**Good:**

```wclang
fn fast_sum(data: [float]) -> float {
    // Vectorized: dùng tensor
    let t = tensor_from(data);
    return tensor_sum(tensor_sqrt(t));
}
```

### 3.2 Matrix Operations

**Bad: Manual triple loop**

```wclang
fn matrix_multiply_loop(a: tensor, b: tensor, n: int) -> tensor {
    let result: [float] = [];
    for i in 0..n {
        for j in 0..n {
            var sum = 0.0;
            for k in 0..n {
                sum = sum + a[i * n + k] * b[k * n + j];
            }
            push(result, sum);
        }
    }
    return result;
}
```

**Good: Native matrix multiply**

```wclang
fn matrix_multiply_fast(a: tensor, b: tensor) -> tensor {
    return a @ b;  // BLAS-optimized, uses SIMD
}
```

### 3.3 Parallel Processing

```wclang
// Parallel map cho embarrassingly parallel operations
fn parallel_process(items: [string]) -> [string] {
    return par_map(items, |item| {
        expensive_transform(item)
    });
}

// Parallel reduction
fn parallel_sum(chunks: [[float]]) -> float {
    let partial_sums = par_map(chunks, |chunk| math_sum(chunk));
    return math_sum(partial_sums);
}
```

### 3.4 Cache-Friendly Access Patterns

**Bad:** Strided access (cache misses)

```wclang
fn bad_access(data: tensor, rows: int, cols: int) {
    for j in 0..cols {           // Outer loop over columns
        for i in 0..rows {       // Inner loop over rows
            process(data[i][j]);  // Cache misses!
        }
    }
}
```

**Good:** Sequential access

```wclang
fn good_access(data: tensor, rows: int, cols: int) {
    for i in 0..rows {           // Outer loop over rows
        for j in 0..cols {       // Inner loop over columns
            process(data[i][j]);  // Sequential, cache-friendly
        }
    }
}
```

---

## 4. Hot Path Optimization

### 4.1 Inline Small Functions

```wclang
// Small hot functions nên inline
@inline
fn fast_add(a: int, b: int) -> int {
    a + b
}

// Trong hot loop
for i in 0..1000000 {
    x = fast_add(x, 1);  // Inlined — no function call overhead
}
```

### 4.2 Avoid Virtual Dispatch in Hot Paths

```wclang
// Hot path: Direct computation
fn process_numbers(numbers: [int]) -> int {
    let mut sum = 0;
    for n in numbers {
        sum = sum + n * 2;  // Direct, no virtual call
    }
    return sum;
}

// Thay vì dùng interface/closure trong hot path
// unless absolutely necessary
```

### 4.3 Reduce Branching

```wclang
// Lookup table thay vì nhiều if/else
fn classify_fast(value: int) -> string {
    let labels: [string] = ["zero", "one", "two", "three", "four", "five",
                           "six", "seven", "eight", "nine", "ten+"];

    if value < 0 || value >= len(labels) {
        return "invalid";
    }
    return labels[value];
}
```

### 4.4 Loop Unrolling

```wclang
fn sum_eight(arr: [int]) -> int {
    // Unroll by 8 để giảm branch overhead
    let mut sum1 = 0;
    let mut sum2 = 0;
    let mut sum3 = 0;
    let mut sum4 = 0;
    let mut sum5 = 0;
    let mut sum6 = 0;
    let mut sum7 = 0;
    let mut sum8 = 0;

    let len = len(arr);
    let chunks = len / 8;
    let remainder = len % 8;

    for i in 0..chunks {
        let base = i * 8;
        sum1 = sum1 + arr[base];
        sum2 = sum2 + arr[base + 1];
        sum3 = sum3 + arr[base + 2];
        sum4 = sum4 + arr[base + 3];
        sum5 = sum5 + arr[base + 4];
        sum6 = sum6 + arr[base + 5];
        sum7 = sum7 + arr[base + 6];
        sum8 = sum8 + arr[base + 7];
    }

    let total = sum1 + sum2 + sum3 + sum4 + sum5 + sum6 + sum7 + sum8;

    // Handle remainder
    for i in 0..remainder {
        total = total + arr[chunks * 8 + i];
    }

    return total;
}
```

### 4.5 Compiled Benchmarks

```wclang
test.bench("Native matrix @", || {
    let result = large_matrix_a @ large_matrix_b;
});

test.bench("Loop-based multiply", || {
    let result = manual_matrix_mult(large_matrix_a, large_matrix_b);
});
```

---

## 5. Benchmarking

### 5.1 Benchmark Framework

```wclang
class Benchmark {
    let name: string;
    let mut times: [int];
    let mut memory_deltas: [int];

    init(name: string) {
        self.name = name;
        self.times = [];
        self.memory_deltas = [];
    }

    fn measure(self, iterations: int, f: fn()) {
        // Warmup
        for i in 0..10 { f(); }

        // Measure
        for i in 0..iterations {
            let start_mem = get_allocated_memory();
            let start_time = time_now();

            f();

            let elapsed = time_elapsed(start_time);
            let mem_delta = get_allocated_memory() - start_mem;

            push(self.times, elapsed);
            push(self.memory_deltas, mem_delta);
        }
    }

    fn report(self) {
        let mean_time = math_mean(self.times);
        let std_time = math_std(self.times);
        let min_time = math_min(self.times);
        let max_time = math_max(self.times);

        let mean_mem = math_mean(self.memory_deltas);
        let total_mem = math_sum(self.memory_deltas);

        println("=== " + self.name + " ===");
        println("Time (ms):");
        println("  Mean:   " + mean_time);
        println("  Std:    " + std_time);
        println("  Min:    " + min_time);
        println("  Max:    " + max_time);
        println("Memory (bytes):");
        println("  Mean per call: " + mean_mem);
        println("  Total: " + total_mem);
    }
}
```

### 5.2 Compare Implementations

```wclang
fn compare(name: string, implementations: [fn()]) {
    let bench = Benchmark(name);
    for impl_fn in implementations {
        bench.measure(50, impl_fn);
    }
    bench.report();
}
```

---

## 6. Common Pitfalls

### 6.1 String Concatenation in Loops

```wclang
// ❌ BAD — O(n²) với string
let mut s = "";
for i in 0..1000 {
    s = s + to_string(i) + ",";
}

// ✅ GOOD — O(n)
let mut parts: [string] = [];
for i in 0..1000 {
    push(parts, to_string(i));
}
let s = join(parts, ",");
```

### 6.2 Unnecessary Copies

```wclang
// ❌ BAD — Copy mỗi iteration
let mut result = [];
for item in large_array {
    let processed = process(item);  // Copy
    push(result, processed);
}

// ✅ GOOD — In-place khi có thể
let mut result = [];
for i in 0..len(large_array) {
    push(result, process(large_array[i]));
}

// ✅ BEST — Trực tiếp
for i in 0..len(large_array) {
    large_array[i] = process(large_array[i]);
}
```

### 6.3 Not Using Built-in Optimizations

```wclang
// ❌ BAD — Custom loop
let sum = 0.0;
for x in numbers {
    sum = sum + x * x;
}

// ✅ GOOD — Built-in reduction
let squared = numbers |> map(|x| x * x);
let sum = math_sum(squared);

// ✅ BEST — Single pass
let sum = math_sum_sq(numbers);  // Nếu có sẵn
```

### 6.4 Premature Optimization

```wclang
// ❌ Đừng optimize trước khi profile
fn unclear_code() {
    return data
        |> filter(|x| x > 0)
        |> map(|x| x * 2)
        |> sort();
}

// ✅ Tốt hơn: Code rõ ràng trước, profile sau
// ✅ Chỉ optimize những gì profiler cho thấy là bottleneck
```

### 6.5 Ignoring Data Locality

```wclang
// ❌ BAD — Strided access
for j in 0..cols {
    for i in 0..rows {
        process(data[i][j]);
    }
}

// ✅ GOOD — Row-major access
for i in 0..rows {
    for j in 0..cols {
        process(data[i][j]);
    }
}
```

### 6.6 Not Batching I/O

```wclang
// ❌ BAD — Nhiều small writes
for item in data {
    file_write("temp_" + item.id + ".txt", item.content);
}

// ✅ GOOD — Batch writes
let contents = data |> map(|item| item.content);
file_write_lines("output.txt", contents);
```

### 6.7 Async in Hot Paths

```wclang
// ❌ BAD — Async overhead trong tight loop
for i in 0..1000000 {
    let result = await async_compute(data[i]);  // Mỗi iteration đợi async!
}

// ✅ GOOD — Batch async
let results = await data |> map(|item| async_compute(item));
```

---

## Optimization Checklist

Before deploying:

- [ ] Profile completed and bottlenecks identified
- [ ] String operations use efficient methods (join thay vì concatenation)
- [ ] Array operations use built-in functions
- [ ] Matrix operations use tensor primitives (`@`)
- [ ] Hot paths use `@inline` / in-place operations
- [ ] Memory allocations are minimized (reuse buffers)
- [ ] Cache-friendly access patterns (row-major)
- [ ] Parallel operations used where applicable
- [ ] No unnecessary copies
- [ ] Benchmarks show expected performance
- [ ] Async/await only where truly needed

---

## See Also

- [Language Tutorial](LANGUAGE_TUTORIAL.md) — WClang basics
- [Standard Library Reference](STDLIB_REFERENCE.md) — Available built-in functions
- [Compiler Internals](COMPILER_INTERNALS.md) — How optimizations are applied
