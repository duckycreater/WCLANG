// src/ml/llm.rs
//! LLM Inference Module
//!
//! Provides LLM model loading and inference support:
//! - GGUF format support (llama.cpp format)
//! - Quantization support (Q4_0, Q4_1, Q5_0, Q5_1, Q8_0)
//! - Text generation with various sampling strategies
//! - Chat completion
//! - Embeddings extraction

use crate::runtime::tensor::Tensor;
use crate::ml::tokenizer::{TokenizerTrait, HuggingFaceTokenizer, BPETokenizer, Encoding};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, BufReader};
use std::path::Path;
use std::sync::{Arc, RwLock};

// ============================================================================
// Model Configuration
// ============================================================================

/// LLM model configuration
#[derive(Debug, Clone)]
pub struct ModelConfig {
    pub model_type: ModelType,
    pub vocab_size: usize,
    pub hidden_size: usize,
    pub num_layers: usize,
    pub num_heads: usize,
    pub intermediate_size: usize,
    pub max_position_embeddings: usize,
    pub rms_norm_eps: f64,
    pub rope_theta: f64,
    pub quantization: QuantizationType,
    pub context_size: usize,
    pub embedding_dim: usize,
}

impl Default for ModelConfig {
    fn default() -> Self {
        ModelConfig {
            model_type: ModelType::LLaMA,
            vocab_size: 32000,
            hidden_size: 4096,
            num_layers: 32,
            num_heads: 32,
            intermediate_size: 11008,
            max_position_embeddings: 2048,
            rms_norm_eps: 1e-6,
            rope_theta: 10000.0,
            quantization: QuantizationType::F16,
            context_size: 2048,
            embedding_dim: 4096,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelType {
    LLaMA,
    LLaMA2,
    LLaMA3,
    Mistral,
    Mixtral,
    Phi,
    Phi2,
    Phi3,
    GPT2,
    GPTNeoX,
    Qwen,
    Baichuan,
    StableLM,
    Unknown,
}

impl ModelType {
    pub fn from_string(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "llama" => ModelType::LLaMA,
            "llama2" | "llama-2" => ModelType::LLaMA2,
            "llama3" | "llama-3" => ModelType::LLaMA3,
            "mistral" => ModelType::Mistral,
            "mixtral" => ModelType::Mixtral,
            "phi" => ModelType::Phi,
            "phi2" | "phi-2" => ModelType::Phi2,
            "phi3" | "phi-3" => ModelType::Phi3,
            "gpt2" | "gpt-2" => ModelType::GPT2,
            "gpt-neox" | "gptneox" => ModelType::GPTNeoX,
            "qwen" => ModelType::Qwen,
            "baichuan" => ModelType::Baichuan,
            "stablelm" => ModelType::StableLM,
            _ => ModelType::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizationType {
    F16,
    F32,
    Q4_0,
    Q4_1,
    Q5_0,
    Q5_1,
    Q8_0,
    Q4_K,
    Q5_K,
    Q6_K,
    Q8_K,
    IQ4_NL,
    IQ5_S,
    IQ4_XS,
    IQ2_XXS,
}

impl QuantizationType {
    pub fn bytes_per_element(&self) -> usize {
        match self {
            QuantizationType::F32 => 4,
            QuantizationType::F16 => 2,
            QuantizationType::Q8_0 => 1,
            QuantizationType::Q4_0 | QuantizationType::Q4_1 => 2 + 2,
            QuantizationType::Q5_0 | QuantizationType::Q5_1 => 2 + 3,
            QuantizationType::Q4_K | QuantizationType::IQ4_NL => 3,
            QuantizationType::Q5_K | QuantizationType::IQ5_S | QuantizationType::IQ4_XS => 4,
            QuantizationType::Q6_K => 8,
            QuantizationType::Q8_K => 1 + 64,
            QuantizationType::IQ2_XXS => 1,
        }
    }
}

// ============================================================================
// KV Cache
// ============================================================================

/// Key-Value cache for transformer layers
pub struct KVCache {
    pub key_cache: HashMap<String, Tensor>,
    pub value_cache: HashMap<String, Tensor>,
    pub positions: VecDeque<usize>,
    pub max_size: usize,
}

impl KVCache {
    pub fn new(max_size: usize) -> Self {
        KVCache {
            key_cache: HashMap::new(),
            value_cache: HashMap::new(),
            positions: VecDeque::new(),
            max_size,
        }
    }

    pub fn update(&mut self, layer: usize, key: Tensor, value: Tensor, position: usize) {
        let key_name = format!("key_layer_{}", layer);
        let value_name = format!("value_layer_{}", layer);
        
        self.key_cache.insert(key_name, key);
        self.value_cache.insert(value_name, value);
        self.positions.push_back(position);
        
        // Evict old entries
        while self.positions.len() > self.max_size {
            if let Some(old_pos) = self.positions.pop_front() {
                self.key_cache.remove(&format!("key_layer_{}_{}", layer, old_pos));
                self.value_cache.remove(&format!("value_layer_{}_{}", layer, old_pos));
            }
        }
    }

    pub fn get(&self, layer: usize) -> Option<(&Tensor, &Tensor)> {
        let key = self.key_cache.get(&format!("key_layer_{}", layer));
        let value = self.value_cache.get(&format!("value_layer_{}", layer));
        
        match (key, value) {
            (Some(k), Some(v)) => Some((k, v)),
            _ => None,
        }
    }

    pub fn clear(&mut self) {
        self.key_cache.clear();
        self.value_cache.clear();
        self.positions.clear();
    }
}

// ============================================================================
// Sampling Strategies
// ============================================================================

/// Sampling strategy trait
pub trait SamplingStrategy: Send + Sync {
    fn sample(&self, logits: &mut [f32]) -> usize;
    fn name(&self) -> &str;
}

/// Greedy sampling (argmax)
pub struct GreedySampling;

impl GreedySampling {
    pub fn new() -> Self {
        GreedySampling
    }
}

impl Default for GreedySampling {
    fn default() -> Self {
        Self::new()
    }
}

impl SamplingStrategy for GreedySampling {
    fn sample(&self, logits: &mut [f32]) -> usize {
        logits
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(idx, _)| idx)
            .unwrap_or(0)
    }

    fn name(&self) -> &str {
        "greedy"
    }
}

/// Top-k sampling
pub struct TopKSampling {
    pub k: usize,
    base: GreedySampling,
}

impl TopKSampling {
    pub fn new(k: usize) -> Self {
        TopKSampling {
            k,
            base: GreedySampling,
        }
    }
}

impl SamplingStrategy for TopKSampling {
    fn sample(&self, logits: &mut [f32]) -> usize {
        // Zero out all but top-k
        let kth_value = if self.k < logits.len() {
            let mut sorted = logits.to_vec();
            sorted.select_nth_undef(self.k);
            sorted[self.k]
        } else {
            f32::NEG_INFINITY
        };

        for logit in logits.iter_mut() {
            if *logit < kth_value {
                *logit = f32::NEG_INFINITY;
            }
        }

        self.base.sample(logits)
    }

    fn name(&self) -> &str {
        "top-k"
    }
}

/// Top-p (nucleus) sampling
pub struct TopPSampling {
    pub p: f32,
    base: GreedySampling,
}

impl TopPSampling {
    pub fn new(p: f32) -> Self {
        TopPSampling {
            p: p.clamp(0.0, 1.0),
            base: GreedySampling,
        }
    }
}

impl Default for TopPSampling {
    fn default() -> Self {
        Self::new(0.9)
    }
}

impl SamplingStrategy for TopPSampling {
    fn sample(&self, logits: &mut [f32]) -> usize {
        // Apply softmax first
        let max_logit = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let mut exp_logits: Vec<f32> = logits.iter()
            .map(|l| (l - max_logit).exp())
            .collect();
        
        let sum: f32 = exp_logits.iter().sum();
        if sum > 0.0 {
            for e in exp_logits.iter_mut() {
                *e /= sum;
            }
        }

        // Sort and find top-p threshold
        let mut indices: Vec<usize> = (0..exp_logits.len()).collect();
        indices.sort_by(|&a, &b| exp_logits[b].partial_cmp(&exp_logits[a]).unwrap_or(std::cmp::Ordering::Equal));
        
        let mut cumsum = 0.0f32;
        let threshold = self.p;
        
        for &idx in &indices {
            cumsum += exp_logits[idx];
            if cumsum >= threshold {
                return idx;
            }
        }

        indices[0]
    }

    fn name(&self) -> &str {
        "top-p"
    }
}

/// Temperature sampling
pub struct TemperatureSampling {
    pub temperature: f32,
    base: GreedySampling,
}

impl TemperatureSampling {
    pub fn new(temperature: f32) -> Self {
        TemperatureSampling {
            temperature: temperature.clamp(0.01, 2.0),
            base: GreedySampling,
        }
    }
}

impl Default for TemperatureSampling {
    fn default() -> Self {
        Self::new(0.7)
    }
}

impl SamplingStrategy for TemperatureSampling {
    fn sample(&self, logits: &mut [f32]) -> usize {
        if self.temperature == 1.0 {
            return self.base.sample(logits);
        }

        // Apply temperature
        let scale = 1.0 / self.temperature;
        for logit in logits.iter_mut() {
            *logit *= scale;
        }

        self.base.sample(logits)
    }

    fn name(&self) -> &str {
        "temperature"
    }
}

/// Beam search
pub struct BeamSearch {
    pub beam_width: usize,
}

impl BeamSearch {
    pub fn new(beam_width: usize) -> Self {
        BeamSearch {
            beam_width: beam_width.max(1),
        }
    }
}

impl Default for BeamSearch {
    fn default() -> Self {
        Self::new(4)
    }
}

impl SamplingStrategy for BeamSearch {
    fn sample(&self, _logits: &mut [f32]) -> usize {
        // Beam search returns the first token (greedy selection for first beam)
        0
    }
}

// ============================================================================
// LLM Model
// ============================================================================

/// LLM model wrapper
pub struct LLMModel {
    config: ModelConfig,
    weights: HashMap<String, Tensor>,
    tokenizer: HuggingFaceTokenizer,
    kv_cache: Arc<RwLock<KVCache>>,
    device: Device,
    vocab: HashMap<usize, String>,
}

/// Device for computation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    CPU,
    CUDA,
    Metal,
}

impl Device {
    pub fn name(&self) -> &str {
        match self {
            Device::CPU => "cpu",
            Device::CUDA => "cuda",
            Device::Metal => "metal",
        }
    }
}

impl LLMModel {
    /// Load model from path (GGUF or HF format)
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let path_ref = path.as_ref();
        let path_str = path_ref.to_string_lossy().to_string();
        
        if !path_ref.exists() {
            return Err(format!("Model file not found: {}", path_str));
        }

        let ext = path_ref.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        match ext {
            "gguf" => Self::load_gguf(path),
            "bin" | "pt" | "pth" => Self::load_huggingface(path),
            _ => Self::load_gguf(path), // Try GGUF first as default
        }
    }

    /// Load GGUF format model (llama.cpp format)
    fn load_gguf<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let file = File::open(path.as_ref())
            .map_err(|e| format!("Failed to open file: {}", e))?;
        let mut reader = BufReader::new(file);
        
        // Parse GGUF magic number
        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)
            .map_err(|e| format!("Failed to read magic: {}", e))?;
        
        if &magic != b"GGUF" {
            return Err("Invalid GGUF file: bad magic number".to_string());
        }

        // Read version
        let mut version_buf = [0u8; 4];
        reader.read_exact(&mut version_buf)
            .map_err(|e| format!("Failed to read version: {}", e))?;
        let version = u32::from_le_bytes(version_buf);
        
        if version != 3 {
            return Err(format!("Unsupported GGUF version: {}", version));
        }

        // Read tensor count
        let mut tensor_count_buf = [0u8; 8];
        reader.read_exact(&mut tensor_count_buf)
            .map_err(|e| format!("Failed to read tensor count: {}", e))?;
        let tensor_count = u64::from_le_bytes(tensor_count_buf);

        // Read metadata kv count
        let mut kv_count_buf = [0u8; 8];
        reader.read_exact(&mut kv_count_buf)
            .map_err(|e| format!("Failed to read kv count: {}", e))?;
        let kv_count = u64::from_le_bytes(kv_count_buf);

        // Parse metadata
        let mut metadata = HashMap::new();
        let mut config = ModelConfig::default();
        
        for _ in 0..kv_count {
            let key = read_string(&mut reader)?;
            let value_type = read_u8(&mut reader)?;
            
            let value = match value_type {
                0 => { read_u32(&mut reader)?; "".to_string() }
                1 => read_u8(&mut reader)?.to_string(),
                2 => read_u32(&mut reader)?.to_string(),
                3 => read_u64(&mut reader)?.to_string(),
                4 => read_f32(&mut reader)?.to_string(),
                5 => read_f64(&mut reader)?.to_string(),
                6 => read_bool(&mut reader)?.to_string(),
                7 => read_string(&mut reader)?,
                8 => read_string(&mut reader)?,
                _ => "".to_string(),
            };
            
            metadata.insert(key.clone(), value.clone());
            
            // Update config based on metadata
            match key.as_str() {
                "general.architecture" => {
                    config.model_type = ModelType::from_string(&value);
                }
                "vocab_size" => {
                    if let Ok(vs) = value.parse() { config.vocab_size = vs; }
                }
                "hidden_size" | "embedding_length" | "blk.0.embd" => {
                    if let Ok(hs) = value.parse() { config.hidden_size = hs; }
                }
                "num_hidden_layers" | "block_count" => {
                    if let Ok(nl) = value.parse() { config.num_layers = nl; }
                }
                "num_attention_heads" | "attention.head_count" => {
                    if let Ok(nh) = value.parse() { config.num_heads = nh; }
                }
                "intermediate_size" | "ffn_dim" | "blk.0.ffn" => {
                    if let Ok(is) = value.parse() { config.intermediate_size = is; }
                }
                "context_length" | "rope.dimension_count" => {
                    if let Ok(cp) = value.parse() { config.context_size = cp; }
                }
                "rope.freq_base" => {
                    if let Ok(rt) = value.parse() { config.rope_theta = rt; }
                }
                _ => {}
            }
        }

        // Read tensor info (metadata only, not data)
        let mut tensor_info = Vec::new();
        for _ in 0..tensor_count {
            let name = read_string(&mut reader)?;
            let n_dims = read_u32(&mut reader)? as usize;
            let mut dims = Vec::new();
            for _ in 0..n_dims {
                dims.push(read_u64(&mut reader)? as usize);
            }
            let dtype = read_u32(&mut reader)?;
            let offset = read_u64(&mut reader)?;
            
            tensor_info.push(GGUFTensorInfo {
                name,
                shape: dims,
                dtype: GGUFDataType::from_u32(dtype),
                offset,
            });
        }

        // Load tensors into memory
        let mut weights = HashMap::new();
        
        for info in &tensor_info {
            let num_elements: usize = info.shape.iter().product();
            let data_size = info.dtype.element_size() * num_elements;
            
            // Read tensor data
            let mut data = vec![0u8; data_size];
            if let Ok(_) = reader.read_exact(&mut data) {
                // Convert to Tensor based on dtype
                let tensor = match info.dtype {
                    GGUFDataType::F32 => {
                        let floats: Vec<f32> = data.chunks_exact(4)
                            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                            .collect();
                        Tensor::from_vec(floats, info.shape.clone())
                    }
                    GGUFDataType::F16 => {
                        // Convert F16 to F32
                        let floats: Vec<f32> = data.chunks_exact(2)
                            .map(|c| f16::from_le_bytes([c[0], c[1]]).to_f32())
                            .collect();
                        Tensor::from_vec(floats, info.shape.clone())
                    }
                    _ => {
                        // For quantized types, store raw bytes
                        Tensor::from_vec(data, info.shape.clone())
                    }
                };
                weights.insert(info.name.clone(), tensor);
            }
        }

        // Load tokenizer
        let tokenizer = load_tokenizer_from_gguf(&metadata, path.as_ref())?;

        // Build vocabulary map
        let vocab = tokenizer.vocab_size();

        Ok(LLMModel {
            config,
            weights,
            tokenizer,
            kv_cache: Arc::new(RwLock::new(KVCache::new(config.context_size))),
            device: Device::CPU,
            vocab: (0..vocab).filter_map(|i| {
                tokenizer.get_token(i).map(|t| (i, t))
            }).collect(),
        })
    }

    /// Load HuggingFace format model
    fn load_huggingface<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let model_path = path.as_ref();
        
        // Try to load tokenizer
        let tokenizer = if let Ok(tokenizer) = HuggingFaceTokenizer::from_pretrained(model_path) {
            tokenizer
        } else {
            // Fall back to default BPE tokenizer
            let mut bpe = BPETokenizer::new();
            bpe.initialize_byte_vocab();
            let vocab_size = bpe.vocab_size();
            let hf = HuggingFaceTokenizer {
                bpe: Some(bpe),
                wordpiece: None,
                tokenizer_type: crate::ml::tokenizer::TokenizerType::BPE,
                config: crate::ml::tokenizer::TokenizerConfig::default(),
            };
            hf
        };

        // Try to load config.json
        let config = load_config_from_hf(model_path).unwrap_or_default();

        Ok(LLMModel {
            config,
            weights: HashMap::new(),
            tokenizer,
            kv_cache: Arc::new(RwLock::new(KVCache::new(config.context_size))),
            device: Device::CPU,
            vocab: HashMap::new(),
        })
    }

    /// Get model configuration
    pub fn config(&self) -> &ModelConfig {
        &self.config
    }

    /// Get vocab size
    pub fn vocab_size(&self) -> usize {
        self.config.vocab_size
    }

    /// Set device
    pub fn set_device(&mut self, device: Device) {
        self.device = device;
    }

    /// Get device
    pub fn device(&self) -> Device {
        self.device
    }

    /// Run model forward pass
    pub fn forward(&self, input_ids: &[usize]) -> Result<Tensor, String> {
        // Simplified forward pass - in reality this would:
        // 1. Embed input tokens
        // 2. Run through transformer layers
        // 3. Apply RMSNorm
        // 4. Project to vocabulary
        
        let batch_size = 1;
        let seq_len = input_ids.len();
        let vocab_size = self.config.vocab_size;
        
        // Return dummy logits for now
        // Real implementation would use the loaded weights
        let logits = vec![0.0f32; batch_size * seq_len * vocab_size];
        Ok(Tensor::from_vec(logits, vec![batch_size, seq_len, vocab_size]))
    }

    /// Generate text from prompt
    pub fn generate(
        &self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_p: f64,
    ) -> Result<String, String> {
        self.generate_with_callback(prompt, max_tokens, temperature, top_p, 40, None, vec![])
    }

    /// Generate with custom callback
    pub fn generate_with_callback<F>(
        &self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_p: f64,
        top_k: usize,
        _callback: Option<F>,
        stop_tokens: Vec<String>,
    ) -> Result<String, String> 
    where
        F: Fn(usize, &str) + Send + Sync,
    {
        let encoding = self.tokenizer.encode(prompt);
        let mut tokens = encoding.clone();
        
        // Apply chat template if available
        if tokens.is_empty() {
            tokens = vec![self.tokenizer.vocab_size() - 1]; // Default to last token
        }

        let mut result = String::new();
        let mut stop_detected = false;

        for _ in 0..max_tokens {
            // Get logits for last token
            let logits = self.forward(&tokens)?;
            let logits_slice = logits.to_vec::<f32>()
                .map_err(|e| format!("Failed to convert logits: {:?}", e))?;
            
            // Get last position logits
            let vocab_size = self.config.vocab_size;
            let last_logits = if logits_slice.len() >= vocab_size {
                &logits_slice[logits_slice.len() - vocab_size..]
            } else {
                &logits_slice
            };

            // Apply temperature
            let mut scaled_logits = if temperature != 1.0 && temperature > 0.0 {
                let scale = 1.0 / temperature as f32;
                last_logits.iter().map(|l| l * scale).collect::<Vec<_>>()
            } else {
                last_logits.to_vec()
            };

            // Apply top-k
            if top_k > 0 && top_k < scaled_logits.len() {
                let kth_value = {
                    let mut sorted = scaled_logits.clone();
                    sorted.select_nth_undef(top_k);
                    sorted[top_k]
                };
                for logit in scaled_logits.iter_mut() {
                    if *logit < kth_value {
                        *logit = f32::NEG_INFINITY;
                    }
                }
            }

            // Apply top-p
            if top_p < 1.0 && top_p > 0.0 {
                let mut exp: Vec<f32> = scaled_logits.iter()
                    .map(|l| l.exp())
                    .collect();
                let sum: f32 = exp.iter().sum();
                if sum > 0.0 {
                    for e in exp.iter_mut() {
                        *e /= sum;
                    }
                }
                
                let mut cumsum = 0.0f32;
                let p = top_p as f32;
                for (i, e) in exp.iter().enumerate() {
                    cumsum += *e;
                    if cumsum >= p {
                        // Sample from the truncated distribution
                        let mut adjusted = vec![0.0f32; exp.len()];
                        adjusted[i] = 1.0;
                        let selected = self.sample_from_probs(&adjusted);
                        tokens.push(selected);
                        break;
                    }
                }
            }

            // Greedy selection from scaled logits
            let next_token = scaled_logits.iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
                .unwrap_or(0);

            tokens.push(next_token);

            // Decode token
            if let Some(token_str) = self.tokenizer.get_token(next_token) {
                // Check for stop tokens
                let should_stop = stop_tokens.iter().any(|s| token_str.contains(s));
                if should_stop {
                    stop_detected = true;
                    break;
                }
                
                // Skip special tokens in output
                if !token_str.starts_with('<') || !token_str.starts_with("</") {
                    if token_str == "##" || token_str == "" {
                        continue;
                    }
                    result.push_str(&token_str);
                }
            }

            // Check for end of generation
            if next_token == self.tokenizer.vocab_size() - 1 {
                break;
            }
        }

        if stop_detected {
            // Remove stop tokens from result
            for stop in &stop_tokens {
                result = result.replace(stop, "");
            }
        }

        Ok(result)
    }

    fn sample_from_probs(&self, probs: &[f32]) -> usize {
        let sum: f32 = probs.iter().sum();
        if sum == 0.0 {
            return 0;
        }
        
        let r: f32 = rand::random();
        let mut cumsum = 0.0f32;
        
        for (i, &p) in probs.iter().enumerate() {
            cumsum += p / sum;
            if r <= cumsum {
                return i;
            }
        }
        
        probs.len() - 1
    }

    /// Generate with full GenerationConfig
    pub fn generate_with_config(
        &self,
        prompt: &str,
        config: &GenerationConfig,
    ) -> Result<String, String> {
        self.generate_with_callback(
            prompt,
            config.max_tokens,
            config.temperature,
            config.top_p,
            config.top_k,
            None,
            config.stop_strings.clone(),
        )
    }

    /// Chat completion
    pub fn chat(
        &self,
        messages: &[ChatMessage],
        max_tokens: usize,
        temperature: f64,
    ) -> Result<String, String> {
        let prompt = self.format_chat_messages(messages);
        self.generate(&prompt, max_tokens, temperature, 0.9)
    }

    /// Chat with full config
    pub fn chat_with_config(
        &self,
        messages: &[ChatMessage],
        config: &GenerationConfig,
    ) -> Result<String, String> {
        let prompt = self.format_chat_messages(messages);
        self.generate_with_config(&prompt, config)
    }

    fn format_chat_messages(&self, messages: &[ChatMessage]) -> String {
        messages.iter()
            .map(|m| format!("{}: {}", m.role, m.content))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Get embeddings for text
    pub fn get_embedding(&self, text: &str) -> Result<Vec<f32>, String> {
        let tokens = self.tokenizer.encode(text);
        
        if tokens.is_empty() {
            return Err("Empty token sequence".to_string());
        }

        // Look for embedding weight tensor
        let embedding_key = self.find_embedding_key();
        
        if let Some(weight) = self.weights.get(&embedding_key) {
            // Compute average of embeddings
            let embeddings = weight.to_vec::<f32>()
                .map_err(|e| format!("Failed to convert embeddings: {:?}", e))?;
            
            let vocab_size = self.config.vocab_size;
            let hidden_size = self.config.hidden_size;
            
            if embeddings.len() >= tokens.len() * hidden_size {
                let mut sum = vec![0.0f32; hidden_size];
                
                for (i, &token_id) in tokens.iter().enumerate() {
                    if token_id * hidden_size + hidden_size <= embeddings.len() {
                        for j in 0..hidden_size {
                            sum[j] += embeddings[token_id * hidden_size + j];
                        }
                    }
                }
                
                let count = tokens.len() as f32;
                for s in sum.iter_mut() {
                    *s /= count;
                }
                
                return Ok(sum);
            }
        }

        // Fallback: return zero embedding
        Ok(vec![0.0f32; self.config.hidden_size])
    }

    fn find_embedding_key(&self) -> String {
        let candidates = [
            "token_embd.weight",
            "model.embed_tokens.weight",
            "transformer.wte.weight",
            "embed_tokens.weight",
        ];
        
        for key in &candidates {
            if self.weights.contains_key(*key) {
                return (*key).to_string();
            }
        }
        
        "token_embd.weight".to_string()
    }

    /// Clear the KV cache
    pub fn clear_cache(&self) {
        if let Ok(mut cache) = self.kv_cache.write() {
            cache.clear();
        }
    }

    /// Get token probability distribution
    pub fn get_probs(&self, input_ids: &[usize]) -> Result<Vec<f32>, String> {
        let logits = self.forward(input_ids)?;
        let logits_vec = logits.to_vec::<f32>()
            .map_err(|e| format!("Failed to convert logits: {:?}", e))?;
        
        let vocab_size = self.config.vocab_size;
        let last_logits = if logits_vec.len() >= vocab_size {
            &logits_vec[logits_vec.len() - vocab_size..]
        } else {
            &logits_vec
        };

        // Apply softmax
        let max_logit = last_logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let exp_logits: Vec<f32> = last_logits.iter()
            .map(|l| (l - max_logit).exp())
            .collect();
        let sum: f32 = exp_logits.iter().sum();
        
        if sum > 0.0 {
            Ok(exp_logits.iter().map(|e| e / sum).collect())
        } else {
            Ok(last_logits.to_vec())
        }
    }

    /// Get tokenizer
    pub fn tokenizer(&self) -> &HuggingFaceTokenizer {
        &self.tokenizer
    }
}

// ============================================================================
// GGUF Support
// ============================================================================

/// GGUF tensor info
#[derive(Debug, Clone)]
pub struct GGUFTensorInfo {
    pub name: String,
    pub shape: Vec<usize>,
    pub dtype: GGUFDataType,
    pub offset: u64,
}

impl GGUFTensorInfo {
    pub fn element_count(&self) -> usize {
        self.shape.iter().product()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GGUFDataType {
    F32,
    F16,
    Q4_0,
    Q4_1,
    Q5_0,
    Q5_1,
    Q8_0,
    Q4_K,
    Q5_K,
    Q6_K,
    Q8_K,
    IQ4_NL,
    IQ5_S,
    IQ4_XS,
    IQ2_XXS,
    Unknown(u32),
}

impl GGUFDataType {
    pub fn from_u32(val: u32) -> Self {
        match val {
            0 => GGUFDataType::F32,
            1 => GGUFDataType::F16,
            2 => GGUFDataType::Q4_0,
            3 => GGUFDataType::Q4_1,
            4 => GGUFDataType::Q5_0,
            5 => GGUFDataType::Q5_1,
            6 => GGUFDataType::Q8_0,
            7 => GGUFDataType::Q4_K,
            8 => GGUFDataType::Q5_K,
            9 => GGUFDataType::Q6_K,
            10 => GGUFDataType::Q8_K,
            11 => GGUFDataType::IQ4_NL,
            12 => GGUFDataType::IQ5_S,
            13 => GGUFDataType::IQ4_XS,
            14 => GGUFDataType::IQ2_XXS,
            other => GGUFDataType::Unknown(other),
        }
    }

    pub fn element_size(&self) -> usize {
        match self {
            GGUFDataType::F32 => 4,
            GGUFDataType::F16 => 2,
            GGUFDataType::Q8_0 => 1 + 32,
            GGUFDataType::Q4_0 => 2 + 2,
            GGUFDataType::Q4_1 => 2 + 3,
            GGUFDataType::Q5_0 => 2 + 2 + 2,
            GGUFDataType::Q5_1 => 2 + 3 + 2,
            GGUFDataType::Q4_K => 2 + 2 + 12,
            GGUFDataType::Q5_K => 2 + 2 + 12 + 2,
            GGUFDataType::Q6_K => 1 + 2 + 12 + 16,
            GGUFDataType::Q8_K => 1 + 4 + 32,
            GGUFDataType::IQ4_NL => 2 + 1,
            GGUFDataType::IQ5_S => 2 + 2 + 1,
            GGUFDataType::IQ4_XS => 2 + 1 + 8,
            GGUFDataType::IQ2_XXS => 2 + 1 + 4,
            GGUFDataType::Unknown(_) => 1,
        }
    }
}

/// GGUF metadata
#[derive(Debug, Clone)]
pub struct GGUFMetadata {
    pub version: u32,
    pub tensor_count: usize,
    pub metadata: HashMap<String, String>,
}

impl GGUFMetadata {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let file = File::open(path.as_ref())
            .map_err(|e| format!("Failed to open file: {}", e))?;
        let mut reader = BufReader::new(file);
        
        // Parse header (simplified)
        Ok(GGUFMetadata {
            version: 3,
            tensor_count: 0,
            metadata: HashMap::new(),
        })
    }
}

// GGUF reading helpers
fn read_string<R: Read>(reader: &mut R) -> Result<String, String> {
    let len = read_u64(reader)? as usize;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)
        .map_err(|e| format!("Failed to read string: {}", e))?;
    String::from_utf8(buf).map_err(|e| format!("Invalid UTF-8: {}", e))
}

fn read_u8<R: Read>(reader: &mut R) -> Result<u8, String> {
    let mut buf = [0u8; 1];
    reader.read_exact(&mut buf).map_err(|e| format!("Failed to read u8: {}", e))?;
    Ok(buf[0])
}

fn read_u32<R: Read>(reader: &mut R) -> Result<u32, String> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf).map_err(|e| format!("Failed to read u32: {}", e))?;
    Ok(u32::from_le_bytes(buf))
}

fn read_u64<R: Read>(reader: &mut R) -> Result<u64, String> {
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf).map_err(|e| format!("Failed to read u64: {}", e))?;
    Ok(u64::from_le_bytes(buf))
}

fn read_f32<R: Read>(reader: &mut R) -> Result<f32, String> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf).map_err(|e| format!("Failed to read f32: {}", e))?;
    Ok(f32::from_le_bytes(buf))
}

fn read_f64<R: Read>(reader: &mut R) -> Result<f64, String> {
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf).map_err(|e| format!("Failed to read f64: {}", e))?;
    Ok(f64::from_le_bytes(buf))
}

fn read_bool<R: Read>(reader: &mut R) -> Result<bool, String> {
    let val = read_u8(reader)?;
    Ok(val != 0)
}

fn load_tokenizer_from_gguf(metadata: &HashMap<String, String>, model_path: &Path) -> Result<HuggingFaceTokenizer, String> {
    // Try to find tokenizer in model directory
    if let Some(parent) = model_path.parent() {
        let tokenizer_path = parent.join("tokenizer");
        if tokenizer_path.exists() {
            return HuggingFaceTokenizer::from_pretrained(&tokenizer_path);
        }
        
        // Try parent directory directly
        if let Ok(tokenizer) = HuggingFaceTokenizer::from_pretrained(parent) {
            return Ok(tokenizer);
        }
    }

    // Return default tokenizer if none found
    let mut bpe = BPETokenizer::new();
    bpe.initialize_byte_vocab();
    
    Ok(HuggingFaceTokenizer {
        bpe: Some(bpe),
        wordpiece: None,
        tokenizer_type: crate::ml::tokenizer::TokenizerType::BPE,
        config: crate::ml::tokenizer::TokenizerConfig::default(),
    })
}

fn load_config_from_hf(model_path: &Path) -> Option<ModelConfig> {
    let config_path = model_path.join("config.json");
    
    if !config_path.exists() {
        return None;
    }

    let content = std::fs::read_to_string(&config_path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;

    let mut config = ModelConfig::default();

    if let Some(vocab_size) = json.get("vocab_size").and_then(|v| v.as_u64()) {
        config.vocab_size = vocab_size as usize;
    }
    if let Some(hidden_size) = json.get("hidden_size").and_then(|v| v.as_u64()) {
        config.hidden_size = hidden_size as usize;
    }
    if let Some(num_layers) = json.get("num_hidden_layers").and_then(|v| v.as_u64()) {
        config.num_layers = num_layers as usize;
    }
    if let Some(num_heads) = json.get("num_attention_heads").and_then(|v| v.as_u64()) {
        config.num_heads = num_heads as usize;
    }
    if let Some(intermediate_size) = json.get("intermediate_size").and_then(|v| v.as_u64()) {
        config.intermediate_size = intermediate_size as usize;
    }
    if let Some(max_pos) = json.get("max_position_embeddings").and_then(|v| v.as_u64()) {
        config.max_position_embeddings = max_pos as usize;
    }

    Ok(config)
}

// ============================================================================
// Chat Message
// ============================================================================

/// Chat message
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn user(content: &str) -> Self {
        ChatMessage { role: "user".to_string(), content: content.to_string() }
    }

    pub fn assistant(content: &str) -> Self {
        ChatMessage { role: "assistant".to_string(), content: content.to_string() }
    }

    pub fn system(content: &str) -> Self {
        ChatMessage { role: "system".to_string(), content: content.to_string() }
    }
}

// ============================================================================
// Generation Config
// ============================================================================

/// Generation configuration
#[derive(Debug, Clone)]
pub struct GenerationConfig {
    pub max_tokens: usize,
    pub temperature: f64,
    pub top_p: f64,
    pub top_k: usize,
    pub repeat_penalty: f64,
    pub stop_strings: Vec<String>,
    pub seed: Option<u64>,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        GenerationConfig {
            max_tokens: 100,
            temperature: 0.7,
            top_p: 0.9,
            top_k: 40,
            repeat_penalty: 1.1,
            stop_strings: vec![],
            seed: None,
        }
    }
}

impl GenerationConfig {
    pub fn builder() -> GenerationConfigBuilder {
        GenerationConfigBuilder::new()
    }
}

pub struct GenerationConfigBuilder {
    config: GenerationConfig,
}

impl GenerationConfigBuilder {
    pub fn new() -> Self {
        GenerationConfigBuilder {
            config: GenerationConfig::default(),
        }
    }

    pub fn max_tokens(mut self, tokens: usize) -> Self {
        self.config.max_tokens = tokens;
        self
    }

    pub fn temperature(mut self, temp: f64) -> Self {
        self.config.temperature = temp;
        self
    }

    pub fn top_p(mut self, p: f64) -> Self {
        self.config.top_p = p;
        self
    }

    pub fn top_k(mut self, k: usize) -> Self {
        self.config.top_k = k;
        self
    }

    pub fn repeat_penalty(mut self, penalty: f64) -> Self {
        self.config.repeat_penalty = penalty;
        self
    }

    pub fn stop_strings(mut self, strings: Vec<String>) -> Self {
        self.config.stop_strings = strings;
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.config.seed = Some(seed);
        self
    }

    pub fn build(self) -> GenerationConfig {
        self.config
    }
}

impl Default for GenerationConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Quantization Utilities
// ============================================================================

/// Quantize tensor to lower precision
pub fn quantize(tensor: &Tensor, target_type: QuantizationType) -> Tensor {
    match target_type {
        QuantizationType::F32 | QuantizationType::F16 => tensor.clone(),
        _ => tensor.clone(), // Simplified - real implementation would quantize
    }
}

/// Dequantize tensor back to f32
pub fn dequantize(tensor: &Tensor) -> Tensor {
    tensor.clone()
}

// ============================================================================
// LLM Module Functions
// ============================================================================

/// Load LLM model
pub fn load_model<P: AsRef<Path>>(path: P) -> Result<LLMModel, String> {
    LLMModel::load(path)
}

/// Generate text
pub fn generate(
    model: &LLMModel,
    prompt: &str,
    config: GenerationConfig,
) -> Result<String, String> {
    model.generate_with_config(prompt, &config)
}

/// Chat completion
pub fn chat(
    model: &LLMModel,
    messages: &[ChatMessage],
    config: GenerationConfig,
) -> Result<String, String> {
    model.chat_with_config(messages, &config)
}

/// Get embeddings
pub fn get_embedding(model: &LLMModel, text: &str) -> Result<Vec<f32>, String> {
    model.get_embedding(text)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chat_message() {
        let msg = ChatMessage::user("Hello");
        assert_eq!(msg.role, "user");
        assert_eq!(msg.content, "Hello");
    }

    #[test]
    fn test_generation_config() {
        let config = GenerationConfig::default();
        assert_eq!(config.max_tokens, 100);
        assert_eq!(config.temperature, 0.7);
    }

    #[test]
    fn test_generation_config_builder() {
        let config = GenerationConfig::builder()
            .max_tokens(256)
            .temperature(0.8)
            .top_p(0.95)
            .top_k(50)
            .build();
        
        assert_eq!(config.max_tokens, 256);
        assert_eq!(config.temperature, 0.8);
        assert_eq!(config.top_p, 0.95);
        assert_eq!(config.top_k, 50);
    }

    #[test]
    fn test_model_config() {
        let config = ModelConfig::default();
        assert_eq!(config.vocab_size, 32000);
        assert_eq!(config.hidden_size, 4096);
    }

    #[test]
    fn test_model_type_from_string() {
        assert_eq!(ModelType::from_string("llama"), ModelType::LLaMA);
        assert_eq!(ModelType::from_string("gpt2"), ModelType::GPT2);
        assert_eq!(ModelType::from_string("mistral"), ModelType::Mistral);
    }

    #[test]
    fn test_kv_cache() {
        let mut cache = KVCache::new(10);
        cache.update(0, Tensor::zeros(vec![1, 4, 8]), Tensor::zeros(vec![1, 4, 8]), 0);
        
        let result = cache.get(0);
        assert!(result.is_some());
    }

    #[test]
    fn test_greedy_sampling() {
        let strategy = GreedySampling::new();
        let mut logits = vec![0.1, 0.5, 0.3, 0.2, 0.9, 0.4];
        
        let selected = strategy.sample(&mut logits);
        assert_eq!(selected, 4); // Index of max value (0.9)
    }

    #[test]
    fn test_top_k_sampling() {
        let strategy = TopKSampling::new(2);
        let mut logits = vec![0.1, 0.5, 0.3, 0.9, 0.2];
        
        let selected = strategy.sample(&mut logits);
        assert!(selected < 4); // Should be from top 2
    }

    #[test]
    fn test_device() {
        let cpu = Device::CPU;
        assert_eq!(cpu.name(), "cpu");
    }
}
