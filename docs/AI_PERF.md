# WClang AI Performance

This document tracks measured numbers for WClang's tensor, autograd, ONNX,
LLM and CV pipelines against externally audited baselines.

> Numbers below are **placeholders** until CI publishes the first
> reproducible benchmark report. Treat every line as "to be measured",
> not "we beat X".

## Tensor ops (target)

| Op | WClang (CPU) | WClang (auto par) | Rust + ndarray | Python + NumPy | Mojo |
|------|--------------|-------------------|-----------------|------------------|------|
| matmul 256×256   | TBD | TBD | TBD | TBD | TBD |
| matmul 1024×1024 | TBD | TBD | TBD | TBD | TBD |
| elementwise add 1M | TBD | TBD | TBD | TBD | TBD |
| softmax 4096     | TBD | TBD | TBD | TBD | TBD |
| layer-norm 1024  | TBD | TBD | TBD | TBD | TBD |

## Autograd

| Op                | WClang (forward) | WClang (backward) | PyTorch (CPU) | JAX (CPU) |
|-------------------|-------------------|--------------------|---------------|-----------|
| matmul 256×256    | TBD               | TBD                | TBD           | TBD       |
| matmul 1024×1024  | TBD               | TBD                | TBD           | TBD       |
| 5-layer MLP (MNIST, CPU) | TBD | TBD | TBD | TBD |

## ONNX round-trip

| Model            | Importer | Exporter | Bytes round-trip |
|------------------|----------|----------|-------------------|
| simplified meta  | OK       | OK       | OK (WClang ONNX dialect) |
| MobileNet v3     | TBD      | TBD      | TBD               |
| BERT-tiny        | TBD      | TBD      | TBD               |

## LLM

| Model              | WClang (forward) | llama.cpp (CPU) | Ollama (CPU) |
|--------------------|------------------|------------------|----------------|
| Llama-3.2-1B       | TBD              | TBD              | TBD            |
| Phi-3-mini        | TBD              | TBD              | TBD            |

## CV

| Pipeline                 | WClang (CPU) | OpenCV (CPU) |
|--------------------------|--------------|----------------|
| MJPEG 1080p write (60fps) | TBD          | TBD            |
| YOLOv8-nano detect       | TBD          | TBD            |
| face detect              | TBD          | TBD            |

## Reproducing

```bash
cargo bench --all-features
cargo run --bin wclang -- bench path/to/sample.wc
cargo run --bin wclang -- profile path/to/sample.wc
```

Sprint 2's deliverables (tensor rayon path, autograd, ONNX simplified
round-trip) are tracked at [`docs/BENCHMARK.md`](BENCHMARK.md); this file
documents the *external* comparison target.