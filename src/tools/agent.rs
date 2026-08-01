use miette::{Diagnostic, SourceSpan, NamedSource};
use thiserror::Error;
use std::fmt;
use colored::*;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::secrets::Secrets;

/// Cấu hình LLM (bạn có thể tùy chỉnh Groq hoặc Grok)
#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub provider: String,      // "xai" hoặc "groq"
    pub api_key: String,
    pub model: String,         // ví dụ: "grok-4.20-reasoning" hoặc "llama-3.3-70b-versatile"
    pub temperature: f32,      // mặc định 0.1
    pub max_tokens: u32,       // mặc định 1200
    pub base_url: Option<String>, // nếu muốn override (mặc định tự động)
}

#[derive(Error, Debug, Diagnostic)]
#[error("Syntax Error: {message}")]
#[diagnostic(
    code(wclang::syntax_error),
    help("{}", suggestion.as_deref().unwrap_or("Check the syntax near the highlighted area."))
)]
pub struct WcCompilerError {
    pub message: String,
    #[source_code]
    pub src: NamedSource<String>,
    #[label("Here")]
    pub span: SourceSpan,
    pub suggestion: Option<String>,
}

#[derive(Debug)]
pub struct AgenticAssistant {
    llm_config: Option<LlmConfig>,   // None = chỉ dùng rule-based
}

#[derive(Deserialize)]
struct LlmFix {
    suggestion: String,
    fixed_code: String,
}

impl AgenticAssistant {
    /// Tạo instance không dùng LLM (backward compatible)
    pub fn new() -> Self {
        AgenticAssistant { llm_config: None }
    }

    /// Tạo instance với LLM (Grok hoặc Groq).
    ///
    /// The API key MUST be read from the environment via
    /// [`crate::tools::secrets::Secrets`]. Example:
    /// - Groq:  `Secrets::load()?; let key = Secrets::groq_api_key()?;`
    ///          `AgenticAssistant::new_with_llm("groq", &key, Secrets::groq_model().as_deref());`
    /// - xAI:   `AgenticAssistant::new_with_llm("xai", &key_from_env, Some("grok-4.20-reasoning"));`
    pub fn new_with_llm(provider: &str, api_key: &str, model: Option<&str>) -> Self {
        let provider = provider.to_lowercase();
        let model = model.unwrap_or_else(|| {
            match provider.as_str() {
                "xai" => "grok-4.20-reasoning",
                "groq" => "llama-3.3-70b-versatile",
                _ => "llama-3.3-70b-versatile",
            }
        }).to_string();

        let base_url = match provider.as_str() {
            "xai" => "https://api.x.ai/v1/chat/completions".to_string(),
            "groq" => Secrets::groq_base_url(),
            _ => Secrets::groq_base_url(),
        };

        let config = LlmConfig {
            provider,
            api_key: api_key.to_string(),
            model,
            temperature: 0.1,
            max_tokens: 1200,
            base_url: Some(base_url.to_string()),
        };

        AgenticAssistant { llm_config: Some(config) }
    }

    /// Tùy chỉnh đầy đủ (nếu bạn muốn thay đổi temperature, base_url…)
    pub fn new_with_config(config: Option<LlmConfig>) -> Self {
        AgenticAssistant { llm_config: config }
    }

    /// Hàm chính – Phân tích + fix lỗi
    pub fn analyze_and_suggest_fix(&self, code: &str, file_name: &str, error_msg: &str, line: usize, col: usize) {
        println!("{}", "\n=============================================".blue().bold());
        println!("{}", "🔧 AGENTIC AI + MULTI-LLM AUTO-FIXER v4.0 – SIÊU HOÀN CHỈNH 🔧".blue().bold());
        println!("{}", "=============================================\n".blue().bold());

        println!("{} {}", "🔍 Đang phân tích lỗi...".yellow(), error_msg.red().bold());

        let (suggestion, fixed_code, confidence) = self.diagnose(code, error_msg, line, col);

        let offset = self.line_col_to_offset(code, line, col);
        let diag = WcCompilerError {
            message: error_msg.to_string(),
            src: NamedSource::new(file_name, code.to_string()),
            span: (offset, 1).into(),
            suggestion: Some(suggestion.clone()),
        };

        println!("{:?}\n", miette::Report::new(diag));

        println!("{} {}", "📊 Độ tin cậy:".cyan().bold(), format!("{}%", confidence).green().bold());

        if !fixed_code.is_empty() {
            println!("{}", "💡 Code đã sửa tự động:".green().bold());
            println!("```wc");
            println!("{}", fixed_code.yellow());
            println!("```");
            println!("\n{}", "✅ Copy & paste ngay vào file!".green().italic());
        } else {
            println!("{}", "⚠️  Chưa có fix tự động – gợi ý tối ưu đã được hiển thị.".yellow());
        }
    }

    fn diagnose(&self, code: &str, error_msg: &str, line: usize, col: usize) -> (String, String, u8) {
        let msg_lower = error_msg.to_lowercase();

        // ==================== RULE-BASED (luôn chạy trước, siêu nhanh) ====================
        if error_msg.contains("Expect ';'") || msg_lower.contains("expected `;`") || msg_lower.contains("missing semicolon") {
            return ("Thiếu dấu chấm phẩy `;`.".to_string(), self.insert_at_position(code, line, col, ";"), 95);
        }

        if msg_lower.contains("undefined variable") || msg_lower.contains("variable not declared") {
            let var_name = self.extract_token(error_msg);
            if let Some(similar) = self.find_similar_variable(code, &var_name) {
                return (format!("Bạn có lẽ muốn dùng `{}`?", similar), code.replace(&var_name, &similar), 92);
            }
            return ("Quên khai báo? Thêm `let`.".to_string(), self.prepend_at_line(code, line, "let "), 85);
        }

        if msg_lower.contains("undefined function") || msg_lower.contains("function not found") {
            let fn_name = self.extract_token(error_msg);
            if let Some(similar) = self.find_similar_function(code, &fn_name) {
                return (format!("Gợi ý hàm: `{}`", similar), code.replace(&fn_name, &similar), 90);
            }
        }

        if error_msg.contains("Expect '}'") || msg_lower.contains("expected `}`") {
            let balance = self.analyze_brace_balance(code);
            if balance.unmatched_open > 0 {
                return (
                    format!("Thiếu {} dấu `}}`. Đã tự động thêm.", balance.unmatched_open),
                    format!("{}\n{}", code.trim_end(), "}".repeat(balance.unmatched_open)),
                    88,
                );
            }
        }

        if error_msg.contains("Expect ':'") || msg_lower.contains("expected `:`") {
            return ("Thiếu dấu hai chấm `:`. Đã thêm.".to_string(), self.insert_at_position(code, line, col, ":"), 85);
        }

        if msg_lower.contains("unterminated string") || msg_lower.contains("unclosed string") {
            return ("Chuỗi chưa đóng. Đã thêm `\"`.".to_string(), self.insert_at_line_end(code, line, "\""), 98);
        }

        if msg_lower.contains("type mismatch") || msg_lower.contains("expected type") {
            let hint = if msg_lower.contains("int") && msg_lower.contains("string") {
                "Dùng `to_int()` hoặc `to_string()` để chuyển kiểu."
            } else if msg_lower.contains("float") && msg_lower.contains("int") {
                "Dùng `to_float()` hoặc `to_int()`."
            } else {
                "Kiểm tra kiểu dữ liệu và dùng hàm chuyển đổi built-in."
            };
            return (hint.to_string(), String::new(), 80);
        }

        // ==================== GỌI LLM (Grok hoặc Groq) ====================
        // Khi user truyền --ai, LUÔN gọi LLM cho mọi lỗi chưa match rule-based
        if let Some(config) = &self.llm_config {
            println!("{}", "🤖 Đang gọi AI (Groq/Llama-3) để phân tích lỗi...".cyan());
            if let Some((sugg, fix)) = self.call_llm(code, error_msg, line, col, config) {
                return (sugg, fix, 97);
            }
            println!("{}", "⚠️  AI không phản hồi, sử dụng chế độ offline...".yellow());
        }

        // Fallback (offline)
        (
            "Lỗi chưa được rule-based xử lý. Hãy thử lại với `--ai` hoặc kiểm tra cú pháp thủ công.".to_string(),
            String::new(),
            45,
        )
    }

    fn should_call_llm(&self, msg_lower: &str) -> bool {
        msg_lower.contains("unexpected") ||
        msg_lower.contains("borrow") ||
        msg_lower.contains("move") ||
        msg_lower.contains("conflicting") ||
        msg_lower.contains("redefinition") ||
        msg_lower.len() > 70
    }

    /// Gọi LLM (hỗ trợ cả Grok xAI và Groq)
    fn call_llm(&self, code: &str, error_msg: &str, line: usize, col: usize, config: &LlmConfig) -> Option<(String, String)> {
        let snippet = self.get_code_snippet(code, line);

        let prompt = format!(
            r#"Bạn là chuyên gia sửa lỗi compiler WClang.
Code:
```wc
{}
Lỗi tại dòng {} cột {}: {}
Hãy phân tích và trả về chỉ JSON theo đúng format sau (không thêm chữ nào ngoài JSON): {{ "suggestion": "Giải thích ngắn gọn bằng tiếng Việt, rất rõ ràng và hữu ích", "fixed_code": "Toàn bộ code đã sửa hoàn chỉnh (nếu không sửa được thì để chuỗi rỗng)" }}"#,
snippet, line, col, error_msg
);

    let client = Client::new(); 
    let base_url = config.base_url.as_deref().unwrap_or_else(|| { 
        if config.provider == "xai" { 
            "https://api.x.ai/v1/chat/completions" 
        } else { 
            "https://api.groq.com/openai/v1/chat/completions" 
        } 
    });

    let request_body = serde_json::to_string(&json!({ 
            "model": config.model, 
            "messages": [{"role": "user", "content": prompt}], 
            "temperature": config.temperature, 
            "max_tokens": config.max_tokens 
        })).unwrap_or_default();

    let response = client
        .post(base_url)
        .header("Authorization", format!("Bearer {}", config.api_key))
        .header("Content-Type", "application/json")
        .body(request_body)
        .send();

    match response { 
        Ok(resp) => { 
            if !resp.status().is_success() { 
                eprintln!("{} API error: {}", "⚠️".red(), resp.status()); 
                return None; 
            } 

            let text = resp.text().ok()?; 
            let json_val: serde_json::Value = serde_json::from_str(&text).ok()?;
            
            let content = json_val["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("{}");

            if let Some(start) = content.find('{') { 
                if let Some(end) = content.rfind('}') { 
                    let json_str = &content[start..=end]; 
                    if let Ok(fix) = serde_json::from_str::<LlmFix>(json_str) { 
                        return Some((fix.suggestion, fix.fixed_code)); 
                    } 
                } 
            } 
            None 
        } 
        Err(e) => { 
            eprintln!("{} Không thể kết nối LLM: {}", "⚠️".red(), e); 
            None 
        } 
    } 
}

fn get_code_snippet(&self, code: &str, line: usize) -> String { 
    let lines: Vec<&str> = code.lines().collect(); 
    let start = line.saturating_sub(8); 
    let end = (line + 8).min(lines.len()); 
    lines[start..end].join("\n") 
}

// ====================== HELPER FUNCTIONS (không thay đổi) ====================== 
fn extract_token(&self, msg: &str) -> String { 
    for quote in &['\'', '`', '"'] { 
        if let Some(start) = msg.find(*quote) { 
            let rest = &msg[start + 1..]; 
            if let Some(end) = rest.find(*quote) { 
                return rest[..end].to_string(); 
            } 
        } 
    } 
    String::new() 
}

fn analyze_brace_balance(&self, code: &str) -> BraceBalance { 
    let mut stack: Vec<char> = Vec::new(); 
    let mut unmatched_open = 0; 
    let mut unmatched_close = 0; 
    
    for c in code.chars() { 
        match c { 
            '{' => stack.push('{'), 
            '}' => if stack.pop().is_none() { 
                unmatched_close += 1; 
            }, 
            _ => {} 
        } 
    } 
    unmatched_open = stack.len(); 
    
    BraceBalance { unmatched_open, unmatched_close } 
}

fn insert_at_position(&self, code: &str, line: usize, col: usize, insertion: &str) -> String { 
    let mut result = String::new(); 
    let mut cur_line = 1; 
    let mut cur_col = 1; 
    
    for c in code.chars() { 
        if cur_line == line && cur_col == col { 
            result.push_str(insertion); 
        } 
        result.push(c); 
        
        if c == '\n' { 
            cur_line += 1; 
            cur_col = 1; 
        } else { 
            cur_col += 1; 
        } 
    } 
    
    if cur_line < line || (cur_line == line && cur_col <= col) { 
        result.push_str(insertion); 
    } 
    result 
}

fn insert_at_line_end(&self, code: &str, line: usize, insertion: &str) -> String { 
    let lines: Vec<&str> = code.lines().collect(); 
    let mut new_lines = Vec::new(); 
    
    for (i, l) in lines.iter().enumerate() { 
        if i + 1 == line { 
            new_lines.push(format!("{}{}", l.trim_end(), insertion)); 
        } else { 
            new_lines.push(l.to_string()); 
        } 
    } 
    new_lines.join("\n") 
}

fn prepend_at_line(&self, code: &str, line: usize, prefix: &str) -> String { 
    let lines: Vec<&str> = code.lines().collect(); 
    let mut new_lines = Vec::new(); 
    
    for (i, l) in lines.iter().enumerate() { 
        if i + 1 == line { 
            let indent: String = l.chars().take_while(|c| c.is_whitespace()).collect(); 
            let content = l.trim_start(); 
            new_lines.push(format!("{}{}{}", indent, prefix, content)); 
        } else { 
            new_lines.push(l.to_string()); 
        } 
    } 
    new_lines.join("\n") 
}

fn find_similar_variable(&self, code: &str, name: &str) -> Option<String> { 
    if name.is_empty() { return None; } 
    let mut candidates = std::collections::HashSet::new(); 
    
    for line in code.lines() { 
        let trimmed = line.trim(); 
        if trimmed.starts_with("let ") || trimmed.starts_with("var ") || trimmed.starts_with("const ") { 
            let parts: Vec<&str> = trimmed.split_whitespace().collect(); 
            if parts.len() >= 2 { 
                let var_name = parts[1].trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_'); 
                candidates.insert(var_name.to_string()); 
            } 
        } 
    } 
    
    candidates.into_iter() 
        .filter(|c| c != name && levenshtein_distance(c, name) <= 2) 
        .min_by_key(|c| levenshtein_distance(c, name)) 
}

fn find_similar_function(&self, code: &str, name: &str) -> Option<String> { 
    if name.is_empty() { return None; } 
    let mut candidates = std::collections::HashSet::new(); 
    
    for line in code.lines() { 
        let trimmed = line.trim(); 
        if trimmed.starts_with("fn ") { 
            let parts: Vec<&str> = trimmed.split_whitespace().collect(); 
            if parts.len() >= 2 { 
                let fn_name = parts[1].trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_'); 
                candidates.insert(fn_name.to_string()); 
            } 
        } 
    } 
    
    for builtin in &["print", "println", "input", "len", "typeof", "to_int", "to_float", "to_string", "format", "bool", "clone"] { 
        candidates.insert(builtin.to_string()); 
    } 
    
    candidates.into_iter() 
        .filter(|c| c != name && levenshtein_distance(c, name) <= 2) 
        .min_by_key(|c| levenshtein_distance(c, name)) 
}

fn line_col_to_offset(&self, code: &str, line: usize, col: usize) -> usize { 
    let mut offset = 0; 
    let mut cur_line = 1; 
    let mut cur_col = 1; 
    
    for c in code.chars() { 
        if cur_line == line && cur_col == col { return offset; } 
        
        offset += c.len_utf8(); 
        
        if c == '\n' { 
            cur_line += 1; 
            cur_col = 1; 
        } else { 
            cur_col += 1; 
        } 
    } 
    offset 
} 
} // End of impl AgenticAssistant

struct BraceBalance {
unmatched_open: usize,
unmatched_close: usize,
}

fn levenshtein_distance(a: &str, b: &str) -> usize {
let a_len = a.len();
let b_len = b.len();

if a_len == 0 { return b_len; } 
if b_len == 0 { return a_len; }

let mut matrix = vec![vec![0usize; b_len + 1]; a_len + 1]; 

for i in 0..=a_len { matrix[i][0] = i; } 
for j in 0..=b_len { matrix[0][j] = j; }

let a_chars: Vec<char> = a.chars().collect(); 
let b_chars: Vec<char> = b.chars().collect();

for i in 1..=a_len { 
    for j in 1..=b_len { 
        let cost = if a_chars[i-1] == b_chars[j-1] { 0 } else { 1 }; 
        matrix[i][j] = std::cmp::min( 
            std::cmp::min(matrix[i-1][j] + 1, matrix[i][j-1] + 1), 
            matrix[i-1][j-1] + cost, 
        ); 
    } 
} 
matrix[a_len][b_len] 
}