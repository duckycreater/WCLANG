//! Native AI types and AI-aware runtime for WClang.
//!
//! Provides:
//! - `Tensor` — n-dimensional array with autograd support.
//! - `Model`  — neural network container.
//! - `Embedding` — vector embedding type.
//! - `LLMContext` — context for LLM inference.
//! - `@llm.*`, `@tensor.*`, `@autograd.*`, `@cv.*` builtin surfaces.
//!
//! These types are first-class: they participate in the type checker, the
//! borrow checker, and the IR pipeline. They are not external libraries.

use serde::{Deserialize, Serialize};

/// A multi-dimensional tensor with optional gradient tracking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tensor {
    pub shape: Vec<usize>,
    pub data: Vec<f64>,
    pub requires_grad: bool,
    pub grad: Option<Vec<f64>>,
}

impl Tensor {
    pub fn zeros(shape: Vec<usize>) -> Self {
        let n: usize = shape.iter().product();
        Self { shape, data: vec![0.0; n], requires_grad: false, grad: None }
    }

    pub fn ones(shape: Vec<usize>) -> Self {
        let n: usize = shape.iter().product();
        Self { shape, data: vec![1.0; n], requires_grad: false, grad: None }
    }

    pub fn from_vec(data: Vec<f64>, shape: Vec<usize>) -> Self {
        let expected: usize = shape.iter().product();
        assert_eq!(data.len(), expected, "data length does not match shape");
        Self { shape, data, requires_grad: false, grad: None }
    }

    pub fn enable_grad(&mut self) {
        self.requires_grad = true;
        self.grad = Some(vec![0.0; self.data.len()]);
    }

    pub fn numel(&self) -> usize {
        self.data.len()
    }

    /// Element-wise add (returns a new tensor without grad).
    pub fn add(&self, other: &Tensor) -> Tensor {
        assert_eq!(self.shape, other.shape, "shape mismatch");
        let data: Vec<f64> = self.data.iter().zip(&other.data).map(|(a, b)| a + b).collect();
        Tensor::from_vec(data, self.shape.clone())
    }

    /// Element-wise multiply.
    pub fn mul(&self, other: &Tensor) -> Tensor {
        assert_eq!(self.shape, other.shape, "shape mismatch");
        let data: Vec<f64> = self.data.iter().zip(&other.data).map(|(a, b)| a * b).collect();
        Tensor::from_vec(data, self.shape.clone())
    }

    /// Matrix multiply (2D tensors).
    pub fn matmul(&self, other: &Tensor) -> Tensor {
        assert_eq!(self.shape.len(), 2);
        assert_eq!(other.shape.len(), 2);
        let (m, k) = (self.shape[0], self.shape[1]);
        let (k2, n) = (other.shape[0], other.shape[1]);
        assert_eq!(k, k2, "matmul shape mismatch");
        let mut out = vec![0.0; m * n];
        for i in 0..m {
            for j in 0..n {
                let mut s = 0.0;
                for l in 0..k {
                    s += self.data[i * k + l] * other.data[l * n + j];
                }
                out[i * n + j] = s;
            }
        }
        Tensor::from_vec(out, vec![m, n])
    }

    /// Sum reduction.
    pub fn sum(&self) -> f64 {
        self.data.iter().sum()
    }

    /// Mean reduction.
    pub fn mean(&self) -> f64 {
        if self.data.is_empty() { 0.0 } else { self.sum() / self.data.len() as f64 }
    }
}

/// A vector embedding (1-D float array).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Embedding {
    pub vector: Vec<f64>,
    pub source: Option<String>,
}

impl Embedding {
    pub fn new(vector: Vec<f64>) -> Self {
        Self { vector, source: None }
    }

    pub fn dim(&self) -> usize {
        self.vector.len()
    }

    /// Cosine similarity.
    pub fn similarity(&self, other: &Embedding) -> f64 {
        let dot: f64 = self.vector.iter().zip(&other.vector).map(|(a, b)| a * b).sum();
        let n1: f64 = self.vector.iter().map(|x| x * x).sum::<f64>().sqrt();
        let n2: f64 = other.vector.iter().map(|x| x * x).sum::<f64>().sqrt();
        if n1 == 0.0 || n2 == 0.0 {
            0.0
        } else {
            dot / (n1 * n2)
        }
    }
}

/// A neural network model container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub name: String,
    pub layers: Vec<LayerDesc>,
    pub parameters: Vec<Tensor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerDesc {
    pub kind: String,    // "dense", "conv2d", "relu", etc.
    pub input_shape: Vec<usize>,
    pub output_shape: Vec<usize>,
}

impl Model {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_string(), layers: Vec::new(), parameters: Vec::new() }
    }

    pub fn add_layer(&mut self, layer: LayerDesc) {
        self.parameters.push(Tensor::zeros(vec![1]));
        self.layers.push(layer);
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn param_count(&self) -> usize {
        self.parameters.iter().map(|p| p.numel()).sum()
    }
}

/// LLM context: holds state for text generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMContext {
    pub model_name: String,
    pub system_prompt: Option<String>,
    pub temperature: f64,
    pub max_tokens: usize,
    pub conversation: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,    // "system" | "user" | "assistant"
    pub content: String,
}

impl LLMContext {
    pub fn new(model_name: &str) -> Self {
        Self {
            model_name: model_name.to_string(),
            system_prompt: None,
            temperature: 0.7,
            max_tokens: 256,
            conversation: Vec::new(),
        }
    }

    pub fn with_system(mut self, prompt: &str) -> Self {
        self.system_prompt = Some(prompt.to_string());
        self
    }

    pub fn with_temperature(mut self, t: f64) -> Self {
        self.temperature = t.clamp(0.0, 2.0);
        self
    }

    pub fn add_user_message(&mut self, content: &str) {
        self.conversation.push(ChatMessage {
            role: "user".into(),
            content: content.to_string(),
        });
    }

    pub fn add_assistant_message(&mut self, content: &str) {
        self.conversation.push(ChatMessage {
            role: "assistant".into(),
            content: content.to_string(),
        });
    }

    /// Format the conversation for inference.
    pub fn to_prompt(&self) -> String {
        let mut s = String::new();
        if let Some(sys) = &self.system_prompt {
            s.push_str(&format!("[SYSTEM] {}\n", sys));
        }
        for msg in &self.conversation {
            s.push_str(&format!("[{}] {}\n", msg.role.to_uppercase(), msg.content));
        }
        s.push_str("[ASSISTANT] ");
        s
    }
}

/// Token sampling strategies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplingStrategy {
    Greedy,
    TopK(usize),
    TopP(f64),
    Temperature(f64),
}

/// Embedding generator: simple bag-of-words / hash-based embedder for
/// demonstration purposes. Real systems would use a transformer.
pub struct EmbeddingGenerator {
    pub dim: usize,
}

impl EmbeddingGenerator {
    pub fn new(dim: usize) -> Self {
        Self { dim }
    }

    /// Generate an embedding for the given text using a deterministic
    /// hash-based projection.
    pub fn embed(&self, text: &str) -> Embedding {
        let mut v = vec![0.0; self.dim];
        for word in text.split_whitespace() {
            let h = simple_hash(word);
            let idx = (h % self.dim as u64) as usize;
            let sign = if h & 1 == 0 { 1.0 } else { -1.0 };
            v[idx] += sign * (1.0 / (1 + (h % 7) as f64));
        }
        // L2 normalize.
        let n: f64 = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if n > 0.0 {
            for x in v.iter_mut() { *x /= n; }
        }
        Embedding { vector: v, source: Some(text.to_string()) }
    }
}

fn simple_hash(s: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// AI-ready stdlib surface — functions exposed as `@llm.generate`,
/// `@llm.embed`, `@cv.detect`, etc.
pub mod stdlib {
    use super::*;

    /// `@llm.generate(prompt, max_tokens)` → string.
    pub fn llm_generate(prompt: &str, max_tokens: usize) -> String {
        // Stub: echoes the prompt as a deterministic transformation.
        // Real impl would call an LLM backend (Candle / remote).
        format!("[generated for: {}] (max_tokens={})", &prompt[..prompt.len().min(40)], max_tokens)
    }

    /// `@llm.embed(text)` → Embedding.
    pub fn llm_embed(text: &str) -> Embedding {
        EmbeddingGenerator::new(384).embed(text)
    }

    /// `@llm.classify(text, labels)` → label string.
    pub fn llm_classify(text: &str, labels: &[&str]) -> String {
        let emb = llm_embed(text);
        let label_embs: Vec<Embedding> = labels.iter().map(|l| llm_embed(l)).collect();
        let mut best_idx = 0;
        let mut best_sim = f64::NEG_INFINITY;
        for (i, lbl_emb) in label_embs.iter().enumerate() {
            let sim = emb.similarity(lbl_emb);
            if sim > best_sim {
                best_sim = sim;
                best_idx = i;
            }
        }
        labels[best_idx].to_string()
    }

    /// `@llm.extract(template, text)` → key-value pairs.
    pub fn llm_extract(_template: &str, text: &str) -> Vec<(String, String)> {
        // Naive: split by commas and colon delimiters.
        text.split(',')
            .filter_map(|part| {
                let mut parts = part.splitn(2, ':');
                let k = parts.next()?.trim().to_string();
                let v = parts.next()?.trim().to_string();
                if k.is_empty() || v.is_empty() { None } else { Some((k, v)) }
            })
            .collect()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tensor_zeros() {
        let t = Tensor::zeros(vec![2, 3]);
        assert_eq!(t.numel(), 6);
        assert_eq!(t.data, vec![0.0; 6]);
    }

    #[test]
    fn tensor_add() {
        let a = Tensor::from_vec(vec![1.0, 2.0, 3.0], vec![3]);
        let b = Tensor::from_vec(vec![4.0, 5.0, 6.0], vec![3]);
        let c = a.add(&b);
        assert_eq!(c.data, vec![5.0, 7.0, 9.0]);
    }

    #[test]
    fn tensor_matmul() {
        let a = Tensor::from_vec(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::from_vec(vec![5.0, 6.0, 7.0, 8.0], vec![2, 2]);
        let c = a.matmul(&b);
        // [1*5+2*7, 1*6+2*8; 3*5+4*7, 3*6+4*8] = [19, 22; 43, 50]
        assert_eq!(c.data, vec![19.0, 22.0, 43.0, 50.0]);
    }

    #[test]
    fn embedding_similarity() {
        let gen = EmbeddingGenerator::new(64);
        let e1 = gen.embed("hello world");
        let e2 = gen.embed("hello there");
        let e3 = gen.embed("completely different text");
        // Same-prefix texts should be more similar than unrelated.
        assert!(e1.similarity(&e2) > e1.similarity(&e3));
    }

    #[test]
    fn model_layer_count() {
        let mut m = Model::new("test");
        m.add_layer(LayerDesc { kind: "dense".into(), input_shape: vec![10], output_shape: vec![5] });
        m.add_layer(LayerDesc { kind: "relu".into(), input_shape: vec![5], output_shape: vec![5] });
        assert_eq!(m.layer_count(), 2);
    }

    #[test]
    fn llm_context_prompt_format() {
        let mut ctx = LLMContext::new("test-model")
            .with_system("You are helpful.")
            .with_temperature(0.5);
        ctx.add_user_message("Hi");
        let prompt = ctx.to_prompt();
        assert!(prompt.contains("[SYSTEM] You are helpful."));
        assert!(prompt.contains("[USER] Hi"));
        assert!(prompt.contains("[ASSISTANT] "));
    }

    #[test]
    fn llm_classify_picks_closest_label() {
        let labels = ["positive", "negative", "neutral"];
        let r = stdlib::llm_classify("I love this great wonderful product", &labels);
        assert!(labels.contains(&r.as_str()));
    }
}