// src/ml/tokenizer.rs - Complete implementation
//
// Full BPE and WordPiece tokenizer implementation
// Supports GPT-2 style BPE, BERT style WordPiece, SentencePiece, and HuggingFace tokenizer loading

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Reverse;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use serde::{Deserialize, Serialize};

/// Tokenizer type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenizerType {
    BPE,
    WordPiece,
    SentencePiece,
    Unknown,
}

/// Tokenizer trait for abstraction
pub trait TokenizerTrait: Send + Sync {
    fn encode(&self, text: &str) -> Vec<usize>;
    fn decode(&self, tokens: &[usize]) -> String;
    fn vocab_size(&self) -> usize;
    fn get_token(&self, id: usize) -> Option<String>;
    fn get_id(&self, token: &str) -> Option<usize>;
}

/// Encoding result with full metadata
#[derive(Debug, Clone)]
pub struct Encoding {
    pub ids: Vec<usize>,
    pub type_ids: Vec<usize>,
    pub attention_mask: Vec<u32>,
    pub token_type_ids: Vec<usize>,
    pub special_tokens_mask: Vec<u32>,
    pub overflowing: Vec<Vec<usize>>,
}

impl Encoding {
    pub fn new(ids: Vec<usize>) -> Self {
        let len = ids.len();
        Encoding {
            ids: ids.clone(),
            type_ids: vec![0; len],
            attention_mask: vec![1; len],
            token_type_ids: vec![0; len],
            special_tokens_mask: vec![0; len],
            overflowing: vec![],
        }
    }

    pub fn with_mask(mut self, attention_mask: Vec<u32>) -> Self {
        self.attention_mask = attention_mask;
        self
    }
}

/// Tokenizer configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokenizerConfig {
    #[serde(default = "default_add_bos_token")]
    pub add_bos_token: bool,
    #[serde(default = "default_add_eos_token")]
    pub add_eos_token: bool,
    #[serde(default = "default_add_prefix_space")]
    pub add_prefix_space: bool,
    #[serde(default = "default_bos_token")]
    pub bos_token: Option<String>,
    #[serde(default = "default_eos_token")]
    pub eos_token: Option<String>,
    pub pad_token: Option<String>,
    pub unk_token: Option<String>,
    pub model_max_length: usize,
}

fn default_add_bos_token() -> bool { false }
fn default_add_eos_token() -> bool { false }
fn default_add_prefix_space() -> bool { false }
fn default_bos_token() -> Option<String> { Some("<|bos|>".to_string()) }
fn default_eos_token() -> Option<String> { Some("<|eos|>".to_string()) }

impl Default for TokenizerConfig {
    fn default() -> Self {
        TokenizerConfig {
            add_bos_token: false,
            add_eos_token: false,
            add_prefix_space: false,
            bos_token: None,
            eos_token: None,
            pad_token: Some("<pad>".to_string()),
            unk_token: Some("<unk>".to_string()),
            model_max_length: 512,
        }
    }
}

// ============================================================================
// BPE Tokenizer Implementation
// ============================================================================

/// Byte-level BPE Tokenizer (GPT-2 style)
#[derive(Debug, Clone)]
pub struct BPETokenizer {
    vocab: HashMap<String, usize>,
    inverse_vocab: HashMap<usize, String>,
    merges: Vec<(String, String)>,
    special_tokens: HashMap<String, usize>,
    byte_frequencies: HashMap<u8, usize>,
    config: TokenizerConfig,
    /// Cache for encoded words (stores subword tokens)
    cache: HashMap<String, Vec<String>>,
}

impl BPETokenizer {
    /// Create a new empty BPE tokenizer
    pub fn new() -> Self {
        BPETokenizer {
            vocab: HashMap::new(),
            inverse_vocab: HashMap::new(),
            merges: vec![],
            special_tokens: HashMap::new(),
            byte_frequencies: HashMap::new(),
            config: TokenizerConfig::default(),
            cache: HashMap::new(),
        }
    }

    /// Create from pre-trained files
    pub fn from_files(vocab_path: &Path, merges_path: &Path) -> Result<Self, String> {
        let mut tokenizer = BPETokenizer::new();
        tokenizer.load_vocab(vocab_path)?;
        tokenizer.load_merges(merges_path)?;
        Ok(tokenizer)
    }

    /// Load vocabulary from file
    pub fn load_vocab(&mut self, path: &Path) -> Result<(), String> {
        let file = File::open(path).map_err(|e| format!("Failed to open vocab file: {}", e))?;
        let reader = BufReader::new(file);
        
        for (idx, line) in reader.lines().enumerate() {
            let token = line.map_err(|e| format!("Failed to read line: {}", e))?;
            self.vocab.insert(token.clone(), idx);
            self.inverse_vocab.insert(idx, token);
        }
        Ok(())
    }

    /// Load merges from file (GPT-2 style)
    pub fn load_merges(&mut self, path: &Path) -> Result<(), String> {
        let file = File::open(path).map_err(|e| format!("Failed to open merges file: {}", e))?;
        let reader = BufReader::new(file);
        
        let mut line_idx = 0;
        for line in reader.lines() {
            let line = line.map_err(|e| format!("Failed to read line: {}", e))?;
            line_idx += 1;
            // Skip the header line (#version: ...)
            if line_idx == 1 && line.starts_with("#version:") {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                self.merges.push((parts[0].to_string(), parts[1].to_string()));
            }
        }
        Ok(())
    }

    /// Train BPE from corpus
    pub fn train(&mut self, texts: &[String], vocab_size: usize, min_freq: usize) {
        // Initialize byte-level vocabulary (256 tokens)
        self.initialize_byte_vocab();
        
        // Count byte frequencies
        for text in texts {
            for byte in text.bytes() {
                *self.byte_frequencies.entry(byte).or_insert(0) += 1;
            }
        }

        // Get initial word frequencies
        let mut word_freqs: HashMap<String, usize> = HashMap::new();
        for text in texts {
            let words = self.pre_tokenize(text);
            for word in words {
                *word_freqs.entry(word).or_insert(0) += 1;
            }
        }

        // Build vocab until we reach target size
        while self.vocab.len() < vocab_size {
            // Count all pairs
            let mut pair_freqs: HashMap<(String, String), usize> = HashMap::new();
            
            for (word, freq) in &word_freqs {
                let tokens = self.get_word_tokens(word);
                for window in tokens.windows(2) {
                    let pair = (window[0].clone(), window[1].clone());
                    *pair_freqs.entry(pair).or_insert(0) += freq;
                }
            }

            // Find most frequent pair
            let mut heap = BinaryHeap::new();
            for (pair, freq) in pair_freqs {
                if freq >= min_freq {
                    heap.push(Reverse((freq, pair.clone())));
                }
            }

            if let Some(Reverse((freq, pair))) = heap.pop() {
                // Add new token
                let new_token = format!("{}{}", pair.0, pair.1);
                let new_id = self.vocab.len();
                self.vocab.insert(new_token.clone(), new_id);
                self.inverse_vocab.insert(new_id, new_token.clone());
                self.merges.push(pair.clone());

                // Merge pairs in word frequencies
                let mut new_word_freqs: HashMap<String, usize> = HashMap::new();
                for (word, freq) in word_freqs {
                    let merged = self.merge_word(&word, &pair);
                    *new_word_freqs.entry(merged).or_insert(0) += freq;
                }
                word_freqs = new_word_freqs;
            } else {
                break;
            }
        }
    }

    fn initialize_byte_vocab(&mut self) {
        // Add byte-level tokens
        for i in 0u8..=255u8 {
            let token = format!("{}", i as char);
            self.vocab.insert(token.clone(), i as usize);
            self.inverse_vocab.insert(i as usize, token);
        }
        // Add special tokens
        self.add_special_token("<|endoftext|>", 256);
    }

    fn pre_tokenize(&self, text: &str) -> Vec<String> {
        text.split_whitespace()
            .map(|s| s.to_string())
            .collect()
    }

    fn get_word_tokens(&self, word: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        for c in word.chars() {
            let byte_val = c as u8;
            if let Some(token) = self.inverse_vocab.get(&(byte_val as usize)) {
                tokens.push(token.clone());
            } else {
                tokens.push(format!("{}", c));
            }
        }
        tokens
    }

    fn merge_word(&self, word: &str, pair: &(String, String)) -> String {
        let tokens = self.get_word_tokens(word);
        let mut result = Vec::new();
        let mut i = 0;
        
        while i < tokens.len() {
            if i < tokens.len() - 1 && &tokens[i] == &pair.0 && &tokens[i + 1] == &pair.1 {
                result.push(format!("{}{}", pair.0, pair.1));
                i += 2;
            } else {
                result.push(tokens[i].clone());
                i += 1;
            }
        }
        result.join("")
    }

    /// Encode text to token IDs
    pub fn encode(&self, text: &str) -> Vec<usize> {
        self.encode_impl(text, true)
    }

    fn encode_impl(&self, text: &str, add_special_tokens: bool) -> Vec<usize> {
        let mut result = Vec::new();
        
        if let Some(&bos_id) = self.special_tokens.get("<|bos|>") {
            if add_special_tokens && self.config.add_bos_token {
                result.push(bos_id);
            }
        }

        let words = self.pre_tokenize(text);
        for word in words {
            let mut tokens = self.bpe_encode_word(&word);
            for token in &tokens {
                if let Some(id) = self.vocab.get(token) {
                    result.push(*id);
                } else if let Some(&unk_id) = self.special_tokens.get("<unk>") {
                    result.push(unk_id);
                }
            }
        }

        if let Some(&eos_id) = self.special_tokens.get("<|eos|>") {
            if add_special_tokens && self.config.add_eos_token {
                result.push(eos_id);
            }
        }

        result
    }

    fn bpe_encode_word(&self, word: &str) -> Vec<String> {
        if let Some(cached) = self.cache.get(word) {
            return cached.clone();
        }

        let mut tokens = self.get_word_tokens(word);
        let mut changed = true;
        
        while changed {
            changed = false;
            let mut i = 0;
            let mut new_tokens = Vec::new();
            
            while i < tokens.len() {
                let mut best_pair: Option<(String, String)> = None;
                let mut best_rank = usize::MAX;
                
                if i < tokens.len() - 1 {
                    let pair = (tokens[i].clone(), tokens[i + 1].clone());
                    for (idx, merge_pair) in self.merges.iter().enumerate() {
                        if merge_pair.0 == pair.0 && merge_pair.1 == pair.1 {
                            best_rank = idx;
                            best_pair = Some(pair.clone());
                            break;
                        }
                    }
                }
                
                if let Some(pair) = best_pair {
                    new_tokens.push(format!("{}{}", pair.0, pair.1));
                    i += 2;
                    changed = true;
                } else {
                    new_tokens.push(tokens[i].clone());
                    i += 1;
                }
            }
            tokens = new_tokens;
        }

        let result = tokens;
        result
    }

    /// Decode token IDs to text
    pub fn decode(&self, tokens: &[usize]) -> String {
        let mut result = String::new();
        
        for &id in tokens {
            if let Some(token) = self.inverse_vocab.get(&id) {
                // Handle special tokens
                if token == "<|endoftext|>" {
                    break;
                }
                // Convert bytes back to string
                if token.len() == 1 {
                    let c = token.chars().next().unwrap();
                    if c as u8 <= 255 {
                        result.push(c);
                    }
                } else {
                    // Try to decode as UTF-8
                    let bytes: Vec<u8> = token.chars()
                        .map(|c| c as u8)
                        .collect();
                    if let Ok(s) = String::from_utf8(bytes) {
                        result.push_str(&s);
                    }
                }
            }
        }
        result
    }

    /// Add a special token
    pub fn add_special_token(&mut self, token: &str, id: usize) {
        self.special_tokens.insert(token.to_string(), id);
        if !self.vocab.contains_key(token) {
            self.vocab.insert(token.to_string(), id);
            self.inverse_vocab.insert(id, token.to_string());
        }
    }

    /// Encode with options (batch processing)
    pub fn encode_batch(
        &self,
        texts: Vec<String>,
        max_length: Option<usize>,
        truncation: bool,
        padding: bool,
    ) -> Vec<Encoding> {
        texts.into_iter()
            .map(|text| self.encode_plus(&text, max_length, truncation, padding))
            .collect()
    }

    /// Encode with full metadata
    pub fn encode_plus(
        &self,
        text: &str,
        max_length: Option<usize>,
        truncation: bool,
        padding: bool,
    ) -> Encoding {
        let mut ids = self.encode(text);
        let original_len = ids.len();

        // Handle truncation
        if truncation {
            if let Some(max_len) = max_length {
                if ids.len() > max_len {
                    ids.truncate(max_len);
                }
            }
        }

        let overflowing = if truncation {
            if let Some(max_len) = max_length {
                if original_len > max_len {
                    vec![ids[max_len..].to_vec()]
                } else {
                    vec![]
                }
            } else {
                vec![]
            }
        } else {
            vec![]
        };

        let ids_clone = ids.clone();
        let ids_len = ids.len();

        // Handle padding
        if padding {
            if let Some(max_len) = max_length {
                while ids.len() < max_len {
                    if let Some(&pad_id) = self.special_tokens.get("<pad>") {
                        ids.push(pad_id);
                    } else {
                        ids.push(0); // Default pad token
                    }
                }
            }
        }

        Encoding {
            ids,
            type_ids: vec![0; ids_len],
            attention_mask: vec![1; original_len.min(ids_len)],
            token_type_ids: vec![0; ids_len],
            special_tokens_mask: vec![],
            overflowing,
        }
    }

    /// Get vocabulary size
    pub fn vocab_size(&self) -> usize {
        self.vocab.len()
    }

    /// Get token by ID
    pub fn get_token(&self, id: usize) -> Option<String> {
        self.inverse_vocab.get(&id).cloned()
    }

    /// Get ID by token
    pub fn get_id(&self, token: &str) -> Option<usize> {
        self.vocab.get(token).copied()
    }

    /// Save tokenizer to directory
    pub fn save(&self, path: &Path) -> Result<(), String> {
        std::fs::create_dir_all(path).map_err(|e| format!("Failed to create dir: {}", e))?;
        
        // Save vocab
        let vocab_path = path.join("vocab.json");
        let vocab_file = File::create(&vocab_path)
            .map_err(|e| format!("Failed to create vocab file: {}", e))?;
        serde_json::to_writer(vocab_file, &self.vocab)
            .map_err(|e| format!("Failed to write vocab: {}", e))?;

        // Save merges
        let merges_path = path.join("merges.txt");
        let mut merges_file = File::create(&merges_path)
            .map_err(|e| format!("Failed to create merges file: {}", e))?;
        writeln!(merges_file, "#version: 0.2").map_err(|e| format!("Failed to write header: {}", e))?;
        for (a, b) in &self.merges {
            writeln!(merges_file, "{} {}", a, b).map_err(|e| format!("Failed to write merge: {}", e))?;
        }

        // Save config
        let config_path = path.join("tokenizer_config.json");
        let config_file = File::create(&config_path)
            .map_err(|e| format!("Failed to create config file: {}", e))?;
        serde_json::to_writer_pretty(config_file, &self.config)
            .map_err(|e| format!("Failed to write config: {}", e))?;

        Ok(())
    }
}

impl Default for BPETokenizer {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenizerTrait for BPETokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        self.encode(text)
    }

    fn decode(&self, tokens: &[usize]) -> String {
        self.decode(tokens)
    }

    fn vocab_size(&self) -> usize {
        self.vocab_size()
    }

    fn get_token(&self, id: usize) -> Option<String> {
        self.get_token(id)
    }

    fn get_id(&self, token: &str) -> Option<usize> {
        self.get_id(token)
    }
}

// ============================================================================
// WordPiece Tokenizer (BERT-style)
// ============================================================================

/// WordPiece Tokenizer for BERT-style models
#[derive(Debug, Clone)]
pub struct WordPieceTokenizer {
    vocab: HashMap<String, usize>,
    inverse_vocab: HashMap<usize, String>,
    unk_token: String,
    max_input_chars_per_word: usize,
}

impl WordPieceTokenizer {
    pub fn new() -> Self {
        WordPieceTokenizer {
            vocab: HashMap::new(),
            inverse_vocab: HashMap::new(),
            unk_token: "[UNK]".to_string(),
            max_input_chars_per_word: 100,
        }
    }

    pub fn from_vocab_file(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Failed to open vocab file: {}", e))?;
        let reader = BufReader::new(file);
        
        let mut vocab = HashMap::new();
        let mut inverse_vocab = HashMap::new();
        
        for (idx, line) in reader.lines().enumerate() {
            let token = line.map_err(|e| format!("Failed to read line: {}", e))?;
            vocab.insert(token.clone(), idx);
            inverse_vocab.insert(idx, token);
        }
        
        Ok(WordPieceTokenizer {
            vocab,
            inverse_vocab,
            unk_token: "[UNK]".to_string(),
            max_input_chars_per_word: 100,
        })
    }

    pub fn train(&mut self, texts: &[String], vocab_size: usize, min_freq: usize) {
        // Count character frequencies
        let mut char_freqs: HashMap<String, usize> = HashMap::new();
        
        for text in texts {
            for c in text.chars() {
                let char_str = c.to_string();
                *char_freqs.entry(char_str).or_insert(0) += 1;
            }
        }

        // Initialize with special tokens
        self.vocab.insert("[PAD]".to_string(), 0);
        self.vocab.insert("[UNK]".to_string(), 1);
        self.vocab.insert("[CLS]".to_string(), 2);
        self.vocab.insert("[SEP]".to_string(), 3);
        self.vocab.insert("[MASK]".to_string(), 4);
        
        for (token, &id) in &self.vocab {
            self.inverse_vocab.insert(id, token.clone());
        }

        // Count word frequencies
        let mut word_freqs: HashMap<String, usize> = HashMap::new();
        for text in texts {
            for word in text.split_whitespace() {
                *word_freqs.entry(word.to_lowercase()).or_insert(0) += 1;
            }
        }

        // Build vocabulary using greedy approach
        while self.vocab.len() < vocab_size {
            // Find best pair to add
            let mut best_pair: Option<(String, String)> = None;
            let mut best_freq = 0;
            let vocab_len = self.vocab.len();
            
            for (token, freq) in &word_freqs {
                if *freq < min_freq {
                    continue;
                }
                let sub_tokens = self.tokenize_word(token);
                for window in sub_tokens.windows(2) {
                    let pair = (window[0].clone(), window[1].clone());
                    let pair_str = format!("{}{}", pair.0, pair.1);
                    let pair_freq = char_freqs.get(&pair_str).copied().unwrap_or(0);
                    
                    if pair_freq > best_freq && self.vocab.len() < vocab_size {
                        best_freq = pair_freq;
                        best_pair = Some(pair);
                    }
                }
            }

            if let Some(pair) = best_pair {
                let new_token = format!("{}{}", pair.0, pair.1);
                if !self.vocab.contains_key(&new_token) {
                    let new_id = self.vocab.len();
                    self.vocab.insert(new_token.clone(), new_id);
                    self.inverse_vocab.insert(new_id, new_token);
                }
            } else {
                break;
            }
        }
    }

    fn tokenize_word(&self, word: &str) -> Vec<String> {
        let word_lower = word.to_lowercase();
        let max_chars = self.max_input_chars_per_word;
        if word_lower.len() > max_chars {
            return vec![self.unk_token.clone()];
        }
        
        let mut tokens = Vec::new();
        let mut start = 0;
        
        while start < word_lower.len() {
            let mut end = word_lower.len();
            let mut found = false;
            let vocab_ref = &self.vocab;
            
            while start < end {
                let substr = &word_lower[start..end];
                if start == 0 && vocab_ref.contains_key(substr) {
                    tokens.push(substr.to_string());
                    found = true;
                    break;
                } else if start > 0 {
                    let with_prefix = format!("##{}", substr);
                    if vocab_ref.contains_key(&with_prefix) {
                        tokens.push(with_prefix);
                        found = true;
                        break;
                    }
                }
                end -= 1;
            }
            
            if !found {
                if start == 0 {
                    tokens.push(self.unk_token.clone());
                } else {
                    tokens.push(format!("##{}", &word_lower[start..start + 1]));
                }
            }
            start = end;
        }
        
        tokens
    }

    pub fn encode(&self, text: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        
        // Add CLS token
        if self.vocab.contains_key("[CLS]") {
            tokens.push("[CLS]".to_string());
        }
        
        for word in text.split_whitespace() {
            let word_tokens = self.tokenize_word(word);
            tokens.extend(word_tokens);
        }
        
        // Add SEP token
        if self.vocab.contains_key("[SEP]") {
            tokens.push("[SEP]".to_string());
        }
        
        tokens
    }

    pub fn encode_ids(&self, text: &str) -> Vec<usize> {
        self.encode(text).into_iter()
            .filter_map(|t| self.vocab.get(&t).copied())
            .collect()
    }

    pub fn decode(&self, tokens: &[usize]) -> String {
        tokens.iter()
            .filter_map(|&id| self.inverse_vocab.get(&id).cloned())
            .filter(|t| !t.starts_with("##"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn vocab_size(&self) -> usize {
        self.vocab.len()
    }

    pub fn get_token(&self, id: usize) -> Option<String> {
        self.inverse_vocab.get(&id).cloned()
    }

    pub fn get_id(&self, token: &str) -> Option<usize> {
        self.vocab.get(token).copied()
    }
}

impl Default for WordPieceTokenizer {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenizerTrait for WordPieceTokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        self.encode_ids(text)
    }

    fn decode(&self, tokens: &[usize]) -> String {
        self.decode(tokens)
    }

    fn vocab_size(&self) -> usize {
        self.vocab_size()
    }

    fn get_token(&self, id: usize) -> Option<String> {
        self.get_token(id)
    }

    fn get_id(&self, token: &str) -> Option<usize> {
        self.get_id(token)
    }
}

// ============================================================================
// HuggingFace Tokenizer (Adapter)
// ============================================================================

/// Adapter for HuggingFace tokenizers
#[derive(Debug, Clone)]
pub struct HuggingFaceTokenizer {
    bpe: Option<BPETokenizer>,
    wordpiece: Option<WordPieceTokenizer>,
    tokenizer_type: TokenizerType,
    config: TokenizerConfig,
}

impl HuggingFaceTokenizer {
    pub fn new() -> Self {
        HuggingFaceTokenizer {
            bpe: None,
            wordpiece: None,
            tokenizer_type: TokenizerType::Unknown,
            config: TokenizerConfig::default(),
        }
    }

    /// Load tokenizer from directory
    pub fn from_pretrained(path: &Path) -> Result<Self, String> {
        let config_path = path.join("tokenizer_config.json");
        
        if config_path.exists() {
            let config_content = std::fs::read_to_string(&config_path)
                .map_err(|e| format!("Failed to read config: {}", e))?;
            
            let config: TokenizerConfig = serde_json::from_str(&config_content)
                .map_err(|e| format!("Failed to parse config: {}", e))?;

            // Try to detect tokenizer type
            let vocab_path = path.join("vocab.json");
            let merges_path = path.join("merges.txt");

            if vocab_path.exists() && merges_path.exists() {
                // BPE tokenizer (GPT-2 style)
                let mut bpe = BPETokenizer::from_files(&vocab_path, &merges_path)?;
                bpe.config = config.clone();
                return Ok(HuggingFaceTokenizer {
                    bpe: Some(bpe),
                    wordpiece: None,
                    tokenizer_type: TokenizerType::BPE,
                    config,
                });
            } else if vocab_path.exists() {
                // WordPiece tokenizer (BERT style)
                let wordpiece = WordPieceTokenizer::from_vocab_file(&vocab_path)?;
                return Ok(HuggingFaceTokenizer {
                    bpe: None,
                    wordpiece: Some(wordpiece),
                    tokenizer_type: TokenizerType::WordPiece,
                    config,
                });
            }
        }

        Err("Could not detect tokenizer type or files not found".to_string())
    }

    /// Save tokenizer
    pub fn save(&self, path: &Path) -> Result<(), String> {
        std::fs::create_dir_all(path).map_err(|e| format!("Failed to create dir: {}", e))?;
        
        if let Some(ref bpe) = self.bpe {
            bpe.save(path)?;
        } else if let Some(ref wp) = self.wordpiece {
            let vocab_path = path.join("vocab.txt");
            let mut file = File::create(&vocab_path)
                .map_err(|e| format!("Failed to create vocab file: {}", e))?;
            let mut vocab_items: Vec<_> = wp.inverse_vocab.iter().collect();
            vocab_items.sort_by_key(|(_, token)| *token);
            for (_, token) in vocab_items {
                writeln!(file, "{}", token)
                    .map_err(|e| format!("Failed to write: {}", e))?;
            }
        }
        
        Ok(())
    }

    pub fn encode(&self, text: &str) -> Vec<usize> {
        match self.tokenizer_type {
            TokenizerType::BPE => self.bpe.as_ref().map(|b| b.encode(text)).unwrap_or_default(),
            TokenizerType::WordPiece => self.wordpiece.as_ref().map(|w| w.encode_ids(text)).unwrap_or_default(),
            _ => vec![],
        }
    }

    pub fn decode(&self, tokens: &[usize]) -> String {
        match self.tokenizer_type {
            TokenizerType::BPE => self.bpe.as_ref().map(|b| b.decode(tokens)).unwrap_or_default(),
            TokenizerType::WordPiece => self.wordpiece.as_ref().map(|w| w.decode(tokens)).unwrap_or_default(),
            _ => String::new(),
        }
    }

    pub fn vocab_size(&self) -> usize {
        match self.tokenizer_type {
            TokenizerType::BPE => self.bpe.as_ref().map(|b| b.vocab_size()).unwrap_or(0),
            TokenizerType::WordPiece => self.wordpiece.as_ref().map(|w| w.vocab_size()).unwrap_or(0),
            _ => 0,
        }
    }

    pub fn get_token(&self, id: usize) -> Option<String> {
        match self.tokenizer_type {
            TokenizerType::BPE => self.bpe.as_ref().and_then(|b| b.get_token(id)),
            TokenizerType::WordPiece => self.wordpiece.as_ref().and_then(|w| w.get_token(id)),
            _ => None,
        }
    }

    pub fn get_id(&self, token: &str) -> Option<usize> {
        match self.tokenizer_type {
            TokenizerType::BPE => self.bpe.as_ref().and_then(|b| b.get_id(token)),
            TokenizerType::WordPiece => self.wordpiece.as_ref().and_then(|w| w.get_id(token)),
            _ => None,
        }
    }
}

impl Default for HuggingFaceTokenizer {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenizerTrait for HuggingFaceTokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        self.encode(text)
    }

    fn decode(&self, tokens: &[usize]) -> String {
        self.decode(tokens)
    }

    fn vocab_size(&self) -> usize {
        self.vocab_size()
    }

    fn get_token(&self, id: usize) -> Option<String> {
        self.get_token(id)
    }

    fn get_id(&self, token: &str) -> Option<usize> {
        self.get_id(token)
    }
}

// ============================================================================
// SentencePiece Tokenizer
// ============================================================================

/// SentencePiece Tokenizer
#[derive(Debug, Clone)]
pub struct SentencePieceTokenizer {
    vocab: HashMap<String, usize>,
    inverse_vocab: HashMap<usize, String>,
    pub unk_id: usize,
    pub pad_id: usize,
    pub bos_id: Option<usize>,
    pub eos_id: Option<usize>,
}

impl SentencePieceTokenizer {
    pub fn new() -> Self {
        SentencePieceTokenizer {
            vocab: HashMap::new(),
            inverse_vocab: HashMap::new(),
            unk_id: 0,
            pad_id: 1,
            bos_id: Some(2),
            eos_id: Some(3),
        }
    }

    pub fn load_model(&mut self, path: &Path) -> Result<(), String> {
        // Try loading as proto (binary) or text format
        let content = std::fs::read(path)
            .map_err(|e| format!("Failed to read model file: {}", e))?;
        
        // Try to parse as JSON first
        if let Ok(model) = serde_json::from_slice::<SentencePieceModel>(&content) {
            self.vocab = model.pieces.iter()
                .enumerate()
                .map(|(i, p)| (p.piece.clone(), i))
                .collect();
            self.inverse_vocab = self.vocab.iter()
                .map(|(k, v)| (*v, k.clone()))
                .collect();
            return Ok(());
        }

        // Try text format (piece\tid or piece score)
        if let Ok(content_str) = String::from_utf8(content) {
            for line in content_str.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 2 {
                    let piece = parts[0].to_string();
                    let id: usize = parts[1].parse().unwrap_or(self.vocab.len());
                    self.vocab.insert(piece.clone(), id);
                    self.inverse_vocab.insert(id, piece);
                }
            }
        }
        
        Ok(())
    }

    pub fn train(&mut self, texts: &[String], vocab_size: usize) {
        // Simple unigram training (simplified version)
        let mut char_freqs: HashMap<String, usize> = HashMap::new();
        
        for text in texts {
            for c in text.chars() {
                *char_freqs.entry(c.to_string()).or_insert(0) += 1;
            }
        }

        // Add special tokens
        self.vocab.insert("<unk>".to_string(), self.unk_id);
        self.vocab.insert("<pad>".to_string(), self.pad_id);
        if let Some(bos) = self.bos_id {
            self.vocab.insert("<s>".to_string(), bos);
        }
        if let Some(eos) = self.eos_id {
            self.vocab.insert("</s>".to_string(), eos);
        }

        // Add character n-grams
        for text in texts {
            for window_size in 1..=3 {
                for window in text.chars().collect::<Vec<_>>().windows(window_size) {
                    let piece = window.iter().collect::<String>();
                    if !self.vocab.contains_key(&piece) {
                        self.vocab.insert(piece, self.vocab.len());
                    }
                }
            }
        }

        // Rebuild inverse vocab
        self.inverse_vocab.clear();
        for (piece, &id) in &self.vocab {
            self.inverse_vocab.insert(id, piece.clone());
        }
    }

    pub fn encode(&self, text: &str) -> Vec<usize> {
        let mut tokens = Vec::new();
        
        if let Some(bos) = self.bos_id {
            tokens.push(bos);
        }
        
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        
        while i < chars.len() {
            let mut best_len = 0;
            let mut best_id = self.unk_id;
            
            for len in (1..=4.min(chars.len() - i)).rev() {
                let piece: String = chars[i..i + len].iter().collect();
                if let Some(&id) = self.vocab.get(&piece) {
                    best_len = len;
                    best_id = id;
                    break;
                }
            }
            
            tokens.push(best_id);
            i += best_len.max(1);
        }
        
        if let Some(eos) = self.eos_id {
            tokens.push(eos);
        }
        
        tokens
    }

    pub fn decode(&self, tokens: &[usize]) -> String {
        tokens.iter()
            .filter_map(|&id| {
                if id == self.unk_id {
                    None
                } else {
                    self.inverse_vocab.get(&id).cloned()
                }
            })
            .collect::<Vec<_>>()
            .join("")
    }
}

#[derive(Debug, Deserialize)]
struct SentencePieceModel {
    pieces: Vec<SentencePiece>,
}

#[derive(Debug, Deserialize)]
struct SentencePiece {
    piece: String,
    score: f32,
}

impl Default for SentencePieceTokenizer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// AutoTokenizer - Auto-detection and loading
// ============================================================================

/// AutoTokenizer for automatic detection and loading
pub struct AutoTokenizer;

impl AutoTokenizer {
    /// Load tokenizer from directory (auto-detects type)
    pub fn from_pretrained(path: &Path) -> Result<HuggingFaceTokenizer, String> {
        HuggingFaceTokenizer::from_pretrained(path)
    }

    /// Download and load from HuggingFace Hub
    pub fn from_hub(model_name: &str) -> Result<HuggingFaceTokenizer, String> {
        // This would use the HuggingFace Hub API to download
        // For now, just return an error indicating this feature needs implementation
        Err(format!(
            "Downloading from HuggingFace Hub not implemented. \
             Please download the tokenizer files manually to: {}",
            model_name
        ))
    }
}

// ============================================================================
// Module Exports
// ============================================================================
// Note: All main types are already public (pub struct/enum/trait)
// This section intentionally left minimal to avoid duplicate exports

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bpe_tokenizer_basic() {
        let mut tokenizer = BPETokenizer::new();
        tokenizer.initialize_byte_vocab();
        
        let text = "hello world";
        let encoding = tokenizer.encode(text);
        
        assert!(!encoding.is_empty());
    }

    #[test]
    fn test_bpe_train() {
        let texts = vec![
            "hello hello hello world".to_string(),
            "world world hello world".to_string(),
            "hello world foo bar".to_string(),
        ];
        
        let mut tokenizer = BPETokenizer::new();
        tokenizer.train(&texts, 300, 2);
        
        assert!(tokenizer.vocab_size() > 256); // Should have added some merges
    }

    #[test]
    fn test_wordpiece_tokenizer() {
        let tokenizer = WordPieceTokenizer::new();
        let tokens = tokenizer.encode("hello world");
        
        assert!(!tokens.is_empty());
    }

    #[test]
    fn test_encoding_struct() {
        let encoding = Encoding::new(vec![1, 2, 3, 4, 5]);
        assert_eq!(encoding.ids.len(), 5);
        assert_eq!(encoding.attention_mask.len(), 5);
    }

    #[test]
    fn test_special_tokens() {
        let mut tokenizer = BPETokenizer::new();
        tokenizer.add_special_token("<|bos|>", 1);
        tokenizer.add_special_token("<|eos|>", 2);
        
        assert_eq!(tokenizer.get_id("<|bos|>"), Some(1));
        assert_eq!(tokenizer.get_token(2), Some("<|eos|>".to_string()));
    }
}
