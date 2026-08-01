// src/backend/builtins.rs
//! Built-in function implementations for the WClang interpreter.
//! Includes core functions (print, len, typeof), math, type conversion,
//! and collection operations.

use crate::backend::values::{RuntimeVal, ExecError};
use crate::frontend::ast::Expr;

/// Trait for expression evaluation — builtins need to evaluate their arguments.
pub trait ExprEvaluator {
    fn evaluate_expr(&mut self, expr: &Expr) -> Result<RuntimeVal, ExecError>;
    fn env_get(&self, name: &str) -> Option<RuntimeVal>;
    fn env_assign(&mut self, name: &str, value: RuntimeVal) -> Result<(), String>;
}

/// Try to call a built-in function. Returns Ok(Some(val)) if it was a builtin,
/// Ok(None) if the name is not a builtin.
pub fn call_builtin<E: ExprEvaluator>(
    eval: &mut E,
    name: &str,
    args: &[Expr],
) -> Result<Option<RuntimeVal>, ExecError> {
    match name {
        "print" | "println" => {
            let mut parts = Vec::new();
            for arg in args {
                parts.push(format!("{}", eval.evaluate_expr(arg)?));
            }
            println!("{}", parts.join(" "));
            Ok(Some(RuntimeVal::Null))
        }
        "format" => {
            let mut parts = Vec::new();
            for arg in args {
                parts.push(format!("{}", eval.evaluate_expr(arg)?));
            }
            Ok(Some(RuntimeVal::String(parts.join(""))))
        }
        "input" => {
            if !args.is_empty() {
                let prompt = eval.evaluate_expr(&args[0])?;
                use std::io::Write;
                print!("{}", prompt);
                std::io::stdout().flush().unwrap();
            }
            let mut user_input = String::new();
            std::io::stdin().read_line(&mut user_input).unwrap();
            Ok(Some(RuntimeVal::String(user_input.trim_end().to_string())))
        }
        "ask_ai" => {
            if args.len() != 1 { return Err(ExecError::Error("ask_ai expects 1 argument (prompt)".to_string())); }
            let prompt = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[0])? { s } else { return Err(ExecError::Error("Prompt must be string".to_string())); };

            println!("Ask AI (Groq)...");
            let api_key = match crate::tools::secrets::Secrets::groq_api_key() {
                Ok(k) => k,
                Err(e) => {
                    let msg = match e {
                        crate::tools::secrets::SecretError::Missing(k) => format!(
                            "Missing env var `{}`. Set it in `.env` or as an environment variable.",
                            k
                        ),
                        other => other.to_string(),
                    };
                    return Err(ExecError::Error(msg));
                }
            };
            let model = crate::tools::secrets::Secrets::groq_model();
            let base_url = crate::tools::secrets::Secrets::groq_base_url();
            let client = reqwest::blocking::Client::new();

            let mut map = serde_json::Map::new();
            map.insert("model".to_string(), serde_json::Value::String(model));

            let mut message = serde_json::Map::new();
            message.insert("role".to_string(), serde_json::Value::String("user".to_string()));
            message.insert("content".to_string(), serde_json::Value::String(prompt));

            let messages = vec![serde_json::Value::Object(message)];
            map.insert("messages".to_string(), serde_json::Value::Array(messages));

            let body = serde_json::to_string(&map)
                .map_err(|e| ExecError::Error(format!("JSON serialization error: {}", e)))?;

            let res = client.post(&base_url)
                .header("Authorization", format!("Bearer {}", api_key))
                .header("Content-Type", "application/json")
                .body(body)
                .send();
                
            match res {
                Ok(response) => {
                    let body = response.text().map_err(|e| ExecError::Error(format!("HTTP error: {}", e)))?;
                    let json: serde_json::Value = serde_json::from_str(&body)
                        .map_err(|e| ExecError::Error(format!("JSON parse error: {}", e)))?;
                    if let Some(content) = json["choices"][0]["message"]["content"].as_str() {
                        return Ok(Some(RuntimeVal::String(content.to_string())));
                    } else {
                        return Ok(Some(RuntimeVal::String(format!("Lỗi cấu trúc phản hồi: {:?}", json))));
                    }
                }
                Err(e) => {
                    Ok(Some(RuntimeVal::String(format!("AI Error: {}", e))))
                }
            }
        }
        "to_int" => {
            if args.len() != 1 { return Err(ExecError::Error("to_int expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            match val {
                RuntimeVal::String(s) => match s.trim().parse::<i64>() {
                    Ok(i) => Ok(Some(RuntimeVal::Int(i))),
                    Err(_) => Err(ExecError::Error(format!("Cannot parse '{}' to int", s))),
                },
                RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Int(i))),
                RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Int(f as i64))),
                RuntimeVal::Bool(b) => Ok(Some(RuntimeVal::Int(if b { 1 } else { 0 }))),
                _ => Err(ExecError::Error("Unsupported type for to_int".to_string())),
            }
        }
        "to_float" => {
            if args.len() != 1 { return Err(ExecError::Error("to_float expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            match val {
                RuntimeVal::String(s) => match s.trim().parse::<f64>() {
                    Ok(f) => Ok(Some(RuntimeVal::Float(f))),
                    Err(_) => Err(ExecError::Error(format!("Cannot parse '{}' to float", s))),
                },
                RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Float(i as f64))),
                RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Float(f))),
                _ => Err(ExecError::Error("Unsupported type for to_float".to_string())),
            }
        }
        "to_string" => {
            if args.len() != 1 { return Err(ExecError::Error("to_string expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            Ok(Some(RuntimeVal::String(format!("{}", val))))
        }
        "len" => {
            if args.len() != 1 { return Err(ExecError::Error("len expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            match val {
                RuntimeVal::String(s) => Ok(Some(RuntimeVal::Int(s.len() as i64))),
                RuntimeVal::Array(a) => Ok(Some(RuntimeVal::Int(a.len() as i64))),
                RuntimeVal::Map(m) => Ok(Some(RuntimeVal::Int(m.len() as i64))),
                RuntimeVal::Tensor(t) => Ok(Some(RuntimeVal::Int(t.shape[0] as i64))),
                _ => Err(ExecError::Error("len() not supported for this type".to_string())),
            }
        }
        "typeof" => {
            if args.len() != 1 { return Err(ExecError::Error("typeof expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            Ok(Some(RuntimeVal::String(val.type_name().to_string())))
        }
        "abs" => {
            if args.len() != 1 { return Err(ExecError::Error("abs expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            match val {
                RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Int(i.abs()))),
                RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Float(f.abs()))),
                _ => Err(ExecError::Error("abs() requires a number".to_string())),
            }
        }
        "min" => {
            if args.len() != 2 { return Err(ExecError::Error("min expects 2 arguments".to_string())); }
            let a = eval.evaluate_expr(&args[0])?;
            let b = eval.evaluate_expr(&args[1])?;
            match (&a, &b) {
                (RuntimeVal::Int(x), RuntimeVal::Int(y)) => Ok(Some(RuntimeVal::Int(*x.min(y)))),
                _ => {
                    let af = a.to_float().unwrap_or(0.0);
                    let bf = b.to_float().unwrap_or(0.0);
                    Ok(Some(RuntimeVal::Float(af.min(bf))))
                }
            }
        }
        "max" => {
            if args.len() != 2 { return Err(ExecError::Error("max expects 2 arguments".to_string())); }
            let a = eval.evaluate_expr(&args[0])?;
            let b = eval.evaluate_expr(&args[1])?;
            match (&a, &b) {
                (RuntimeVal::Int(x), RuntimeVal::Int(y)) => Ok(Some(RuntimeVal::Int(*x.max(y)))),
                _ => {
                    let af = a.to_float().unwrap_or(0.0);
                    let bf = b.to_float().unwrap_or(0.0);
                    Ok(Some(RuntimeVal::Float(af.max(bf))))
                }
            }
        }
        "sqrt" => {
            if args.len() != 1 { return Err(ExecError::Error("sqrt expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let f = val.to_float().ok_or_else(|| ExecError::Error("sqrt requires number".to_string()))?;
            Ok(Some(RuntimeVal::Float(f.sqrt())))
        }
        "math_sum" => {
            if args.len() != 1 { return Err(ExecError::Error("math_sum expects 1 argument (array)".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(arr) = val {
                let sum: f64 = arr.iter().map(|v| v.to_float().unwrap_or(0.0)).sum();
                Ok(Some(RuntimeVal::Float(sum)))
            } else {
                Err(ExecError::Error("math_sum expects an array".to_string()))
            }
        }
        "math_mean" => {
            if args.len() != 1 { return Err(ExecError::Error("math_mean expects 1 argument (array)".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(arr) = val {
                if arr.is_empty() { return Ok(Some(RuntimeVal::Float(0.0))); }
                let sum: f64 = arr.iter().map(|v| v.to_float().unwrap_or(0.0)).sum();
                Ok(Some(RuntimeVal::Float(sum / arr.len() as f64)))
            } else {
                Err(ExecError::Error("math_mean expects an array".to_string()))
            }
        }
        "math_min" => {
            if args.len() != 1 { return Err(ExecError::Error("math_min expects 1 argument (array)".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(arr) = val {
                let min = arr.iter().map(|v| v.to_float().unwrap_or(f64::MAX)).fold(f64::MAX, f64::min);
                Ok(Some(RuntimeVal::Float(min)))
            } else {
                Err(ExecError::Error("math_min expects an array".to_string()))
            }
        }
        "math_max" => {
            if args.len() != 1 { return Err(ExecError::Error("math_max expects 1 argument (array)".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(arr) = val {
                let max = arr.iter().map(|v| v.to_float().unwrap_or(f64::MIN)).fold(f64::MIN, f64::max);
                Ok(Some(RuntimeVal::Float(max)))
            } else {
                Err(ExecError::Error("math_max expects an array".to_string()))
            }
        }
        "math_std" => {
            if args.len() != 1 { return Err(ExecError::Error("math_std expects 1 argument (array)".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(arr) = val {
                if arr.is_empty() { return Ok(Some(RuntimeVal::Float(0.0))); }
                let n = arr.len() as f64;
                let mean: f64 = arr.iter().map(|v| v.to_float().unwrap_or(0.0)).sum::<f64>() / n;
                let variance: f64 = arr.iter().map(|v| {
                    let x = v.to_float().unwrap_or(0.0) - mean;
                    x * x
                }).sum::<f64>() / n;
                Ok(Some(RuntimeVal::Float(variance.sqrt())))
            } else {
                Err(ExecError::Error("math_std expects an array".to_string()))
            }
        }
        "math_sqrt" => {
            if args.len() != 1 { return Err(ExecError::Error("math_sqrt expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let f = val.to_float().ok_or_else(|| ExecError::Error("math_sqrt requires number".to_string()))?;
            Ok(Some(RuntimeVal::Float(f.sqrt())))
        }
        "math_pow" => {
            if args.len() != 2 { return Err(ExecError::Error("math_pow expects 2 arguments".to_string())); }
            let base = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            let exp = eval.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(base.powf(exp))))
        }
        "math_abs" => {
            if args.len() != 1 { return Err(ExecError::Error("math_abs expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            match val {
                RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Int(i.abs()))),
                RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Float(f.abs()))),
                _ => Err(ExecError::Error("math_abs requires a number".to_string())),
            }
        }
        "math_log" => {
            if args.len() != 1 { return Err(ExecError::Error("math_log expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(1.0);
            Ok(Some(RuntimeVal::Float(val.ln())))
        }
        "math_sin" => {
            if args.len() != 1 { return Err(ExecError::Error("math_sin expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(val.sin())))
        }
        "math_cos" => {
            if args.len() != 1 { return Err(ExecError::Error("math_cos expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(val.cos())))
        }
        "math_tan" => {
            if args.len() != 1 { return Err(ExecError::Error("math_tan expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(val.tan())))
        }
        "math_pi" => {
            Ok(Some(RuntimeVal::Float(std::f64::consts::PI)))
        }
        "math_e" => {
            Ok(Some(RuntimeVal::Float(std::f64::consts::E)))
        }
        "math_random" => {
            use rand::Rng;
            let mut rng = rand::thread_rng();
            Ok(Some(RuntimeVal::Float(rng.gen::<f64>())))
        }
        "math_linspace" => {
            if args.len() != 3 { return Err(ExecError::Error("math_linspace expects 3 arguments (start, end, n)".to_string())); }
            let start = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            let end = eval.evaluate_expr(&args[1])?.to_float().unwrap_or(1.0);
            let n = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i as usize } else { 10 };
            let step = if n > 1 { (end - start) / (n - 1) as f64 } else { 0.0 };
            let arr: Vec<RuntimeVal> = (0..n).map(|i| RuntimeVal::Float(start + step * i as f64)).collect();
            Ok(Some(RuntimeVal::Array(arr)))
        }
        "push" => {
            if args.len() != 2 { return Err(ExecError::Error("push expects 2 arguments".to_string())); }
            if let Expr::Identifier(arr_name) = &args[0] {
                let val = eval.evaluate_expr(&args[1])?;
                if let Some(RuntimeVal::Array(mut arr)) = eval.env_get(arr_name) {
                    arr.push(val);
                    eval.env_assign(arr_name, RuntimeVal::Array(arr)).map_err(|e| ExecError::Error(e))?;
                    return Ok(Some(RuntimeVal::Null));
                }
            }
            Err(ExecError::Error("push: first argument must be an array variable".to_string()))
        }
        "pop" => {
            if args.len() != 1 { return Err(ExecError::Error("pop expects 1 argument".to_string())); }
            if let Expr::Identifier(arr_name) = &args[0] {
                if let Some(RuntimeVal::Array(mut arr)) = eval.env_get(arr_name) {
                    let popped = arr.pop().unwrap_or(RuntimeVal::Null);
                    eval.env_assign(arr_name, RuntimeVal::Array(arr)).map_err(|e| ExecError::Error(e))?;
                    return Ok(Some(popped));
                }
            }
            Err(ExecError::Error("pop: argument must be an array variable".to_string()))
        }
        "range" => {
            if args.is_empty() || args.len() > 3 { return Err(ExecError::Error("range expects 1-3 arguments".to_string())); }
            let (start, end, step) = if args.len() == 1 {
                let e = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                (0i64, e, 1i64)
            } else if args.len() == 2 {
                let s = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                let e = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                (s, e, 1i64)
            } else {
                let s = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                let e = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                let st = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                (s, e, st)
            };
            let mut arr = Vec::new();
            let mut i = start;
            if step > 0 { while i < end { arr.push(RuntimeVal::Int(i)); i += step; } }
            else if step < 0 { while i > end { arr.push(RuntimeVal::Int(i)); i += step; } }
            Ok(Some(RuntimeVal::Array(arr)))
        }
        "contains" => {
            if args.len() != 2 { return Err(ExecError::Error("contains expects 2 arguments".to_string())); }
            let collection = eval.evaluate_expr(&args[0])?;
            let needle = eval.evaluate_expr(&args[1])?;
            match collection {
                RuntimeVal::Array(arr) => {
                    let needle_str = format!("{}", needle);
                    let found = arr.iter().any(|item| format!("{}", item) == needle_str);
                    Ok(Some(RuntimeVal::Bool(found)))
                }
                RuntimeVal::String(s) => {
                    if let RuntimeVal::String(sub) = needle {
                        Ok(Some(RuntimeVal::Bool(s.contains(&sub))))
                    } else {
                        Ok(Some(RuntimeVal::Bool(false)))
                    }
                }
                _ => Ok(Some(RuntimeVal::Bool(false))),
            }
        }
        "assert" => {
            if args.is_empty() { return Err(ExecError::Error("assert expects at least 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if !val.is_truthy() {
                let msg = if args.len() > 1 {
                    format!("{}", eval.evaluate_expr(&args[1])?)
                } else {
                    "Assertion failed".to_string()
                };
                return Err(ExecError::Error(msg));
            }
            Ok(Some(RuntimeVal::Null))
        }
        "string_repeat" => {
            if args.len() != 2 { return Err(ExecError::Error("string_repeat expects 2 arguments".to_string())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let n = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 1 };
            Ok(Some(RuntimeVal::String(s.repeat(n))))
        }
        "string_replace" => {
            if args.len() != 3 { return Err(ExecError::Error("string_replace expects 3 arguments".to_string())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let from = format!("{}", eval.evaluate_expr(&args[1])?);
            let to = format!("{}", eval.evaluate_expr(&args[2])?);
            Ok(Some(RuntimeVal::String(s.replace(&from, &to))))
        }
        "string_starts_with" => {
            if args.len() != 2 { return Err(ExecError::Error("string_starts_with expects 2 arguments".to_string())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let prefix = format!("{}", eval.evaluate_expr(&args[1])?);
            Ok(Some(RuntimeVal::Bool(s.starts_with(&prefix))))
        }
        "string_ends_with" => {
            if args.len() != 2 { return Err(ExecError::Error("string_ends_with expects 2 arguments".to_string())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let suffix = format!("{}", eval.evaluate_expr(&args[1])?);
            Ok(Some(RuntimeVal::Bool(s.ends_with(&suffix))))
        }
        "array_reverse" => {
            if args.len() != 1 { return Err(ExecError::Error("array_reverse expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(mut arr) = val {
                arr.reverse();
                Ok(Some(RuntimeVal::Array(arr)))
            } else {
                Err(ExecError::Error("array_reverse expects an array".to_string()))
            }
        }
        "array_map" => {
            if args.len() != 2 { return Err(ExecError::Error("array_map expects 2 arguments".to_string())); }
            // Not a full implementation — requires function calling context
            Ok(None)
        }
        // ── DataFrame / Telemetry Operations ───────────────────────────
        "df_head" => {
            if args.len() != 2 { return Err(ExecError::Error("df_head expects 2 args".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            let n = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 5 };
            if let RuntimeVal::Array(arr) = data {
                Ok(Some(RuntimeVal::Array(arr.into_iter().take(n).collect())))
            } else { Err(ExecError::Error("df_head expects an array".to_string())) }
        }
        "df_filter" => {
            // df_filter(data, "col", ">", val)
            if args.len() != 4 { return Err(ExecError::Error("df_filter expects 4 args".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            let col = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[1])? { s } else { return Err(ExecError::Error("col must be string".to_string())); };
            let op = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[2])? { s } else { return Err(ExecError::Error("op must be string".to_string())); };
            let val = eval.evaluate_expr(&args[3])?;
            if let RuntimeVal::Array(arr) = data {
                let mut res = Vec::new();
                for row in arr {
                    if let RuntimeVal::Map(m) = &row {
                        if let Some(rval) = m.get(&col) {
                            let matches = match op.as_str() {
                                "==" => rval.to_string() == val.to_string(),
                                ">" => rval.to_float().unwrap_or(0.0) > val.to_float().unwrap_or(0.0),
                                "<" => rval.to_float().unwrap_or(0.0) < val.to_float().unwrap_or(0.0),
                                ">=" => rval.to_float().unwrap_or(0.0) >= val.to_float().unwrap_or(0.0),
                                "<=" => rval.to_float().unwrap_or(0.0) <= val.to_float().unwrap_or(0.0),
                                _ => false,
                            };
                            if matches { res.push(row.clone()); }
                        }
                    }
                }
                Ok(Some(RuntimeVal::Array(res)))
            } else { Err(ExecError::Error("df_filter expects array".to_string())) }
        }
        "df_select" => {
            if args.len() != 2 { return Err(ExecError::Error("df_select expects 2 args".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            let mut cols = Vec::new();
            if let RuntimeVal::Array(carr) = eval.evaluate_expr(&args[1])? {
                for c in carr { if let RuntimeVal::String(s) = c { cols.push(s); } }
            }
            if let RuntimeVal::Array(arr) = data {
                let mut res = Vec::new();
                for row in arr {
                    if let RuntimeVal::Map(m) = &row {
                        let mut new_map = std::collections::HashMap::new();
                        for col in &cols {
                            if let Some(v) = m.get(col) { new_map.insert(col.clone(), v.clone()); }
                        }
                        res.push(RuntimeVal::Map(new_map));
                    }
                }
                Ok(Some(RuntimeVal::Array(res)))
            } else { Err(ExecError::Error("df_select expects array".to_string())) }
        }
        "df_sort" => {
            if args.len() != 3 { return Err(ExecError::Error("df_sort expects 3 args".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            let col = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[1])? { s } else { return Err(ExecError::Error("col must be string".to_string())); };
            let asc = if let RuntimeVal::Bool(b) = eval.evaluate_expr(&args[2])? { b } else { true };
            if let RuntimeVal::Array(mut arr) = data {
                arr.sort_by(|a, b| {
                    let av = if let RuntimeVal::Map(ma) = a { ma.get(&col).and_then(|v| v.to_float()).unwrap_or(0.0) } else { 0.0 };
                    let bv = if let RuntimeVal::Map(mb) = b { mb.get(&col).and_then(|v| v.to_float()).unwrap_or(0.0) } else { 0.0 };
                    if asc { av.partial_cmp(&bv).unwrap_or(std::cmp::Ordering::Equal) } else { bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal) }
                });
                Ok(Some(RuntimeVal::Array(arr)))
            } else { Err(ExecError::Error("df_sort expects array".to_string())) }
        }
        "df_group" => {
            if args.len() != 2 { return Err(ExecError::Error("df_group expects 2 args".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            let col = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[1])? { s } else { return Err(ExecError::Error("col must be string".to_string())); };
            if let RuntimeVal::Array(arr) = data {
                let mut groups: std::collections::HashMap<String, Vec<RuntimeVal>> = std::collections::HashMap::new();
                for row in arr {
                    if let RuntimeVal::Map(m) = &row {
                        let key = m.get(&col).map(|v| v.to_string()).unwrap_or_else(|| "null".to_string());
                        groups.entry(key).or_insert_with(Vec::new).push(row.clone());
                    }
                }
                let mut res_map = std::collections::HashMap::new();
                for (k, v) in groups { res_map.insert(k, RuntimeVal::Array(v)); }
                Ok(Some(RuntimeVal::Map(res_map)))
            } else { Err(ExecError::Error("df_group expects array".to_string())) }
        }
        "df_describe" => {
            if args.len() != 1 { return Err(ExecError::Error("df_describe expects 1 arg".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Array(arr) = data {
                let mut res = std::collections::HashMap::new();
                res.insert("count".to_string(), RuntimeVal::Int(arr.len() as i64));
                Ok(Some(RuntimeVal::Map(res))) // simplified describe
            } else { Err(ExecError::Error("df_describe expects array".to_string())) }
        }
        "csv_write" => {
            if args.len() != 2 { return Err(ExecError::Error("csv_write expects 2 args".to_string())); }
            let data = eval.evaluate_expr(&args[0])?;
            let path = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[1])? { s } else { return Err(ExecError::Error("path must be string".to_string())); };
            if let RuntimeVal::Array(arr) = data {
                let mut csv_str = String::new();
                if let Some(RuntimeVal::Map(first)) = arr.first() {
                    let headers: Vec<String> = first.keys().cloned().collect();
                    csv_str.push_str(&headers.join(","));
                    csv_str.push('\n');
                    for row in &arr {
                        if let RuntimeVal::Map(m) = row {
                            let mut row_vals = Vec::new();
                            for h in &headers {
                                row_vals.push(m.get(h).map(|v| v.to_string()).unwrap_or_else(|| "".to_string()));
                            }
                            csv_str.push_str(&row_vals.join(","));
                            csv_str.push('\n');
                        }
                    }
                    std::fs::write(&path, csv_str).map_err(|e| ExecError::Error(format!("csv_write error: {}", e)))?;
                }
                Ok(Some(RuntimeVal::Null))
            } else { Err(ExecError::Error("csv_write expects array".to_string())) }
        }
        "csv_read" => {
            if args.len() != 1 { return Err(ExecError::Error("csv_read expects 1 arg".to_string())); }
            let path = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[0])? { s } else { return Err(ExecError::Error("path must be string".to_string())); };
            let content = std::fs::read_to_string(&path).map_err(|e| ExecError::Error(format!("csv_read error: {}", e)))?;
            let mut lines = content.lines();
            let mut headers = Vec::new();
            if let Some(header_line) = lines.next() {
                headers = header_line.split(',').map(|s| s.to_string()).collect();
            }
            let mut rows = Vec::new();
            for line in lines {
                if line.trim().is_empty() { continue; }
                let vals: Vec<&str> = line.split(',').collect();
                let mut map = std::collections::HashMap::new();
                for (i, h) in headers.iter().enumerate() {
                    let v_str = vals.get(i).unwrap_or(&"");
                    let val = if let Ok(f) = v_str.parse::<f64>() { RuntimeVal::Float(f) } else { RuntimeVal::String(v_str.to_string()) };
                    map.insert(h.clone(), val);
                }
                rows.push(RuntimeVal::Map(map));
            }
            Ok(Some(RuntimeVal::Array(rows)))
        }
        // ── Computer Vision Built-ins ──────────────────────────────────
        #[cfg(feature = "camera")]
        "webcam_read" => {
            // webcam_read(camera_index) -> Tensor (grayscale HxW)
            if args.len() != 1 { return Err(ExecError::Error("webcam_read expects 1 argument (camera_index)".to_string())); }
            let _cam_idx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as u32 } else { 0u32 };

            use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
            use nokhwa::Camera;

            let index = CameraIndex::Index(_cam_idx);
            let requested = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(
                RequestedFormatType::AbsoluteHighestFrameRate,
            );

            let mut camera = Camera::new(index, requested)
                .map_err(|e| ExecError::Error(format!("Camera init failed: {}", e)))?;
            camera.open_stream()
                .map_err(|e| ExecError::Error(format!("Camera stream failed: {}", e)))?;

            let frame = camera.frame()
                .map_err(|e| ExecError::Error(format!("Frame capture failed: {}", e)))?;

            let decoded = frame.decode_image::<nokhwa::pixel_format::RgbFormat>()
                .map_err(|e| ExecError::Error(format!("Frame decode failed: {}", e)))?;

            // Convert to grayscale tensor
            let (w, h) = (decoded.width() as usize, decoded.height() as usize);
            let mut gray_data: Vec<f64> = Vec::with_capacity(h * w);
            for y in 0..h {
                for x in 0..w {
                    let px = decoded.get_pixel(x as u32, y as u32);
                    // ITU-R BT.601 luma
                    gray_data.push(0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64);
                }
            }

            let tensor = crate::runtime::tensor::Tensor::new(gray_data, vec![h, w]);
            println!("📷 Captured frame: {}x{} (grayscale)", w, h);
            Ok(Some(RuntimeVal::Tensor(tensor)))
        }
        "img_write" => {
            // img_write(tensor, "path.png")
            if args.len() != 2 { return Err(ExecError::Error("img_write expects 2 arguments (tensor, path)".to_string())); }
            let tensor_val = eval.evaluate_expr(&args[0])?;
            let path = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[1])? { s } else {
                return Err(ExecError::Error("img_write: path must be a string".to_string()));
            };

            let tensor = match &tensor_val {
                RuntimeVal::Tensor(t) => t.clone(),
                _ => return Err(ExecError::Error("img_write: first argument must be a tensor".to_string())),
            };

            if tensor.shape.len() != 2 {
                return Err(ExecError::Error("img_write: only 2D tensors supported".to_string()));
            }

            let (h, w) = (tensor.shape[0], tensor.shape[1]);
            let mut imgbuf = image::GrayImage::new(w as u32, h as u32);

            for y in 0..h {
                for x in 0..w {
                    let val = tensor.data[y * w + x].max(0.0).min(255.0) as u8;
                    imgbuf.put_pixel(x as u32, y as u32, image::Luma([val]));
                }
            }

            imgbuf.save(&path)
                .map_err(|e| ExecError::Error(format!("img_write failed: {}", e)))?;

            println!("💾 Image saved: {} ({}x{})", path, w, h);
            Ok(Some(RuntimeVal::Null))
        }
        "conv2d" => {
            // conv2d(data_tensor, kernel_tensor) -> Tensor
            if args.len() != 2 { return Err(ExecError::Error("conv2d expects 2 arguments (data, kernel)".to_string())); }
            let data_val = eval.evaluate_expr(&args[0])?;
            let kern_val = eval.evaluate_expr(&args[1])?;

            let data_tensor = match &data_val {
                RuntimeVal::Tensor(t) => t.clone(),
                RuntimeVal::Array(_) => {
                    // Try to convert nested array to tensor inline
                    let rows = if let RuntimeVal::Array(r) = &data_val { r } else { unreachable!() };
                    let h = rows.len();
                    let mut data = Vec::new();
                    let mut w = 0;
                    for (i, row) in rows.iter().enumerate() {
                        if let RuntimeVal::Array(cols) = row {
                            if i == 0 { w = cols.len(); }
                            for col in cols { data.push(col.to_float().unwrap_or(0.0)); }
                        }
                    }
                    crate::runtime::tensor::Tensor::new(data, vec![h, w])
                }
                _ => return Err(ExecError::Error("conv2d: data must be a tensor or 2D array".to_string())),
            };

            let kern_tensor = match &kern_val {
                RuntimeVal::Tensor(t) => t.clone(),
                RuntimeVal::Array(_) => {
                    let rows = if let RuntimeVal::Array(r) = &kern_val { r } else { unreachable!() };
                    let h = rows.len();
                    let mut data = Vec::new();
                    let mut w = 0;
                    for (i, row) in rows.iter().enumerate() {
                        if let RuntimeVal::Array(cols) = row {
                            if i == 0 { w = cols.len(); }
                            for col in cols { data.push(col.to_float().unwrap_or(0.0)); }
                        }
                    }
                    crate::runtime::tensor::Tensor::new(data, vec![h, w])
                }
                _ => return Err(ExecError::Error("conv2d: kernel must be a tensor or 2D array".to_string())),
            };

            let result = data_tensor.conv2d(&kern_tensor, None, None);
            println!("🔄 Conv2D: {:?} ⊛ {:?} → {:?}", data_tensor.shape, kern_tensor.shape, result.shape);
            Ok(Some(RuntimeVal::Tensor(result)))
        }
        "tensor_zeros" => {
            if args.len() != 2 { return Err(ExecError::Error("tensor_zeros expects 2 arguments (rows, cols)".to_string())); }
            let rows = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as usize } else { 1 };
            let cols = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 1 };
            Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::zeros(vec![rows, cols]))))
        }
        "tensor_ones" => {
            if args.len() != 2 { return Err(ExecError::Error("tensor_ones expects 2 arguments (rows, cols)".to_string())); }
            let rows = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as usize } else { 1 };
            let cols = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 1 };
            Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::ones(vec![rows, cols]))))
        }
        "tensor_shape" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_shape expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            if let RuntimeVal::Tensor(t) = val {
                let shape: Vec<RuntimeVal> = t.shape.iter().map(|s| RuntimeVal::Int(*s as i64)).collect();
                Ok(Some(RuntimeVal::Array(shape)))
            } else {
                Err(ExecError::Error("tensor_shape: argument must be a tensor".to_string()))
            }
        }
        "img_read" => {
            // img_read("path.png") -> Tensor (grayscale HxW)
            if args.len() != 1 { return Err(ExecError::Error("img_read expects 1 argument (path)".to_string())); }
            let path = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[0])? { s } else {
                return Err(ExecError::Error("img_read: path must be a string".to_string()));
            };
            let img = image::open(&path)
                .map_err(|e| ExecError::Error(format!("img_read failed: {}", e)))?;
            let gray = img.to_luma8();
            let (w, h) = (gray.width() as usize, gray.height() as usize);
            let data: Vec<f64> = gray.pixels().map(|p| p[0] as f64).collect();
            let tensor = crate::runtime::tensor::Tensor::new(data, vec![h, w]);
            println!("📂 Image loaded: {} ({}x{} grayscale)", path, w, h);
            Ok(Some(RuntimeVal::Tensor(tensor)))
        }
        "img_grayscale" => {
            // img_grayscale(tensor) -> Tensor (already grayscale, pass-through)
            if args.len() != 1 { return Err(ExecError::Error("img_grayscale expects 1 argument".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            match val {
                RuntimeVal::Tensor(t) => Ok(Some(RuntimeVal::Tensor(t))),
                _ => Err(ExecError::Error("img_grayscale: argument must be a tensor".to_string())),
            }
        }
        "img_threshold" => {
            // img_threshold(tensor, threshold_value) -> Tensor
            if args.len() != 2 { return Err(ExecError::Error("img_threshold expects 2 arguments".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let thresh = eval.evaluate_expr(&args[1])?.to_float().unwrap_or(128.0);
            if let RuntimeVal::Tensor(t) = val {
                let data: Vec<f64> = t.data.iter().map(|v| if *v > thresh { 255.0 } else { 0.0 }).collect();
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(data, t.shape.clone()))))
            } else {
                Err(ExecError::Error("img_threshold: first argument must be a tensor".to_string()))
            }
        }
        "img_blur" => {
            // img_blur(tensor, kernel_size) -> Tensor (box blur)
            if args.len() != 2 { return Err(ExecError::Error("img_blur expects 2 arguments".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let k = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 3 };
            if let RuntimeVal::Tensor(t) = val {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_blur: only 2D tensors".to_string())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let half = (k / 2) as i64;
                let mut out = vec![0.0f64; h * w];
                let area = (k * k) as f64;
                for y in 0..h {
                    for x in 0..w {
                        let mut sum = 0.0;
                        for ky in -(half)..=(half) {
                            for kx in -(half)..=(half) {
                                let ny = (y as i64 + ky).max(0).min((h - 1) as i64) as usize;
                                let nx = (x as i64 + kx).max(0).min((w - 1) as i64) as usize;
                                sum += t.data[ny * w + nx];
                            }
                        }
                        out[y * w + x] = sum / area;
                    }
                }
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else {
                Err(ExecError::Error("img_blur: first argument must be a tensor".to_string()))
            }
        }
        "img_resize" => {
            // img_resize(tensor, new_w, new_h) -> Tensor (nearest neighbor)
            if args.len() != 3 { return Err(ExecError::Error("img_resize expects 3 arguments".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let nw = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 1 };
            let nh = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i as usize } else { 1 };
            if let RuntimeVal::Tensor(t) = val {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_resize: only 2D tensors".to_string())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; nh * nw];
                for y in 0..nh {
                    for x in 0..nw {
                        let sy = (y * h / nh).min(h - 1);
                        let sx = (x * w / nw).min(w - 1);
                        out[y * nw + x] = t.data[sy * w + sx];
                    }
                }
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![nh, nw]))))
            } else {
                Err(ExecError::Error("img_resize: first argument must be a tensor".to_string()))
            }
        }
        "img_flip" => {
            // img_flip(tensor, direction) -> Tensor  ("v" = vertical, "h" = horizontal)
            if args.len() != 2 { return Err(ExecError::Error("img_flip expects 2 arguments".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let dir = if let RuntimeVal::String(s) = eval.evaluate_expr(&args[1])? { s } else { "v".to_string() };
            if let RuntimeVal::Tensor(t) = val {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_flip: only 2D tensors".to_string())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 0..h {
                    for x in 0..w {
                        let (sy, sx) = if dir == "v" { (h - 1 - y, x) } else { (y, w - 1 - x) };
                        out[y * w + x] = t.data[sy * w + sx];
                    }
                }
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else {
                Err(ExecError::Error("img_flip: first argument must be a tensor".to_string()))
            }
        }
        "img_crop" => {
            // img_crop(tensor, x, y, crop_w, crop_h) -> Tensor
            if args.len() != 5 { return Err(ExecError::Error("img_crop expects 5 arguments".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let cx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            let cy = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i as usize } else { 0 };
            let cw = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[3])? { i as usize } else { 1 };
            let ch = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[4])? { i as usize } else { 1 };
            if let RuntimeVal::Tensor(t) = val {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_crop: only 2D tensors".to_string())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = Vec::new();
                for y in cy..(cy + ch).min(h) {
                    for x in cx..(cx + cw).min(w) {
                        out.push(t.data[y * w + x]);
                    }
                }
                let actual_ch = (cy + ch).min(h) - cy;
                let actual_cw = (cx + cw).min(w) - cx;
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![actual_ch, actual_cw]))))
            } else {
                Err(ExecError::Error("img_crop: first argument must be a tensor".to_string()))
            }
        }
        "img_draw_rect" => {
            // img_draw_rect(tensor, x, y, w, h, color_array) -> Tensor
            if args.len() < 5 { return Err(ExecError::Error("img_draw_rect expects 5-6 arguments".to_string())); }
            let val = eval.evaluate_expr(&args[0])?;
            let rx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            let ry = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i as usize } else { 0 };
            let rw = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[3])? { i as usize } else { 1 };
            let rh = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[4])? { i as usize } else { 1 };
            if let RuntimeVal::Tensor(t) = val {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_draw_rect: only 2D tensors".to_string())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut data = t.data.clone();
                // Draw rectangle border (white = 255.0)
                for x in rx..(rx + rw).min(w) {
                    if ry < h { data[ry * w + x] = 255.0; }
                    if ry + rh - 1 < h { data[(ry + rh - 1) * w + x] = 255.0; }
                }
                for y in ry..(ry + rh).min(h) {
                    if rx < w { data[y * w + rx] = 255.0; }
                    if rx + rw - 1 < w { data[y * w + rx + rw - 1] = 255.0; }
                }
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(data, vec![h, w]))))
            } else {
                Err(ExecError::Error("img_draw_rect: first argument must be a tensor".to_string()))
            }
        }
        // ── File I/O Built-ins ──────────────────────────────────────
        "fs_read" => {
            if args.len() != 1 { return Err(ExecError::Error("fs_read expects 1 argument (path)".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let content = std::fs::read_to_string(&p).map_err(|e| ExecError::Error(format!("fs_read: {}", e)))?;
            Ok(Some(RuntimeVal::String(content)))
        }
        "fs_write" => {
            if args.len() != 2 { return Err(ExecError::Error("fs_write expects 2 arguments (path, content)".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let c = format!("{}", eval.evaluate_expr(&args[1])?);
            std::fs::write(&p, &c).map_err(|e| ExecError::Error(format!("fs_write: {}", e)))?;
            Ok(Some(RuntimeVal::Null))
        }
        "fs_append" => {
            if args.len() != 2 { return Err(ExecError::Error("fs_append expects 2 args".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let c = format!("{}", eval.evaluate_expr(&args[1])?);
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().append(true).create(true).open(&p).map_err(|e| ExecError::Error(format!("fs_append: {}", e)))?;
            f.write_all(c.as_bytes()).map_err(|e| ExecError::Error(format!("fs_append: {}", e)))?;
            Ok(Some(RuntimeVal::Null))
        }
        "fs_exists" => {
            if args.len() != 1 { return Err(ExecError::Error("fs_exists expects 1 argument".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            Ok(Some(RuntimeVal::Bool(std::path::Path::new(&p).exists())))
        }
        "fs_mkdir" => {
            if args.len() != 1 { return Err(ExecError::Error("fs_mkdir expects 1 argument".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            std::fs::create_dir_all(&p).map_err(|e| ExecError::Error(format!("fs_mkdir: {}", e)))?;
            Ok(Some(RuntimeVal::Null))
        }
        "fs_remove" => {
            if args.len() != 1 { return Err(ExecError::Error("fs_remove expects 1 argument".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            if std::path::Path::new(&p).is_dir() {
                std::fs::remove_dir_all(&p).map_err(|e| ExecError::Error(format!("fs_remove: {}", e)))?;
            } else {
                std::fs::remove_file(&p).map_err(|e| ExecError::Error(format!("fs_remove: {}", e)))?;
            }
            Ok(Some(RuntimeVal::Null))
        }
        "fs_list_dir" => {
            if args.len() != 1 { return Err(ExecError::Error("fs_list_dir expects 1 argument".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let entries: Vec<RuntimeVal> = std::fs::read_dir(&p)
                .map_err(|e| ExecError::Error(format!("fs_list_dir: {}", e)))?
                .filter_map(|e| e.ok().map(|e| RuntimeVal::String(e.file_name().to_string_lossy().into())))
                .collect();
            Ok(Some(RuntimeVal::Array(entries)))
        }
        "fs_is_dir" => {
            if args.len() != 1 { return Err(ExecError::Error("fs_is_dir expects 1 argument".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            Ok(Some(RuntimeVal::Bool(std::path::Path::new(&p).is_dir())))
        }
        "fs_copy" => {
            if args.len() != 2 { return Err(ExecError::Error("fs_copy expects 2 arguments".into())); }
            let src = format!("{}", eval.evaluate_expr(&args[0])?);
            let dst = format!("{}", eval.evaluate_expr(&args[1])?);
            std::fs::copy(&src, &dst).map_err(|e| ExecError::Error(format!("fs_copy: {}", e)))?;
            Ok(Some(RuntimeVal::Null))
        }

        // ── HTTP Client Built-ins ─────────────────────────────────────
        "http_get" => {
            if args.len() != 1 { return Err(ExecError::Error("http_get expects 1 argument (url)".into())); }
            let url = format!("{}", eval.evaluate_expr(&args[0])?);
            let resp = reqwest::blocking::get(&url).map_err(|e| ExecError::Error(format!("http_get: {}", e)))?;
            let body = resp.text().map_err(|e| ExecError::Error(format!("http_get: {}", e)))?;
            Ok(Some(RuntimeVal::String(body)))
        }
        "http_post" => {
            if args.len() < 2 { return Err(ExecError::Error("http_post expects 2 arguments (url, body)".into())); }
            let url = format!("{}", eval.evaluate_expr(&args[0])?);
            let body = format!("{}", eval.evaluate_expr(&args[1])?);
            let client = reqwest::blocking::Client::new();
            let resp = client.post(&url).header("Content-Type", "application/json").body(body).send()
                .map_err(|e| ExecError::Error(format!("http_post: {}", e)))?;
            let text = resp.text().map_err(|e| ExecError::Error(format!("http_post: {}", e)))?;
            Ok(Some(RuntimeVal::String(text)))
        }
        "http_put" => {
            if args.len() < 2 { return Err(ExecError::Error("http_put expects 2 arguments".into())); }
            let url = format!("{}", eval.evaluate_expr(&args[0])?);
            let body = format!("{}", eval.evaluate_expr(&args[1])?);
            let client = reqwest::blocking::Client::new();
            let resp = client.put(&url).header("Content-Type", "application/json").body(body).send()
                .map_err(|e| ExecError::Error(format!("http_put: {}", e)))?;
            Ok(Some(RuntimeVal::String(resp.text().unwrap_or_default())))
        }
        "http_delete" => {
            if args.len() != 1 { return Err(ExecError::Error("http_delete expects 1 argument".into())); }
            let url = format!("{}", eval.evaluate_expr(&args[0])?);
            let client = reqwest::blocking::Client::new();
            let resp = client.delete(&url).send().map_err(|e| ExecError::Error(format!("http_delete: {}", e)))?;
            Ok(Some(RuntimeVal::String(resp.text().unwrap_or_default())))
        }

        // ── JSON Built-ins ────────────────────────────────────────────
        "json_parse" => {
            if args.len() != 1 { return Err(ExecError::Error("json_parse expects 1 argument".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let val: serde_json::Value = serde_json::from_str(&s).map_err(|e| ExecError::Error(format!("json_parse: {}", e)))?;
            Ok(Some(json_to_runtime(&val)))
        }
        "json_stringify" => {
            if args.len() != 1 { return Err(ExecError::Error("json_stringify expects 1 argument".into())); }
            let val = eval.evaluate_expr(&args[0])?;
            Ok(Some(RuntimeVal::String(runtime_to_json_string(&val))))
        }
        "json_pretty" => {
            if args.len() != 1 { return Err(ExecError::Error("json_pretty expects 1 argument".into())); }
            let val = eval.evaluate_expr(&args[0])?;
            let jv = runtime_to_json(&val);
            let pretty = serde_json::to_string_pretty(&jv).unwrap_or_default();
            Ok(Some(RuntimeVal::String(pretty)))
        }

        // ── CSV Built-ins ─────────────────────────────────────────────
        "csv_read" => {
            if args.len() != 1 { return Err(ExecError::Error("csv_read expects 1 argument (path)".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let mut rdr = csv::Reader::from_path(&p).map_err(|e| ExecError::Error(format!("csv_read: {}", e)))?;
            let mut rows = Vec::new();
            for result in rdr.records() {
                let record = result.map_err(|e| ExecError::Error(format!("csv_read: {}", e)))?;
                let row: Vec<RuntimeVal> = record.iter().map(|f| RuntimeVal::String(f.to_string())).collect();
                rows.push(RuntimeVal::Array(row));
            }
            Ok(Some(RuntimeVal::Array(rows)))
        }
        "csv_write" => {
            if args.len() != 2 { return Err(ExecError::Error("csv_write expects 2 arguments (path, data)".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let data = eval.evaluate_expr(&args[1])?;
            if let RuntimeVal::Array(rows) = data {
                let mut wtr = csv::Writer::from_path(&p).map_err(|e| ExecError::Error(format!("csv_write: {}", e)))?;
                for row in &rows {
                    if let RuntimeVal::Array(cols) = row {
                        let record: Vec<String> = cols.iter().map(|c| format!("{}", c)).collect();
                        wtr.write_record(&record).map_err(|e| ExecError::Error(format!("csv_write: {}", e)))?;
                    }
                }
                wtr.flush().map_err(|e| ExecError::Error(format!("csv_write: {}", e)))?;
            }
            Ok(Some(RuntimeVal::Null))
        }
        "csv_headers" => {
            if args.len() != 1 { return Err(ExecError::Error("csv_headers expects 1 argument".into())); }
            let p = format!("{}", eval.evaluate_expr(&args[0])?);
            let mut rdr = csv::Reader::from_path(&p).map_err(|e| ExecError::Error(format!("csv_headers: {}", e)))?;
            let headers: Vec<RuntimeVal> = rdr.headers().map_err(|e| ExecError::Error(format!("csv_headers: {}", e)))?.iter().map(|h| RuntimeVal::String(h.to_string())).collect();
            Ok(Some(RuntimeVal::Array(headers)))
        }

        // ── String Built-ins (expanded) ───────────────────────────────
        "split" => {
            if args.len() != 2 { return Err(ExecError::Error("split expects 2 arguments".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let delim = format!("{}", eval.evaluate_expr(&args[1])?);
            let parts: Vec<RuntimeVal> = s.split(&delim).map(|p| RuntimeVal::String(p.to_string())).collect();
            Ok(Some(RuntimeVal::Array(parts)))
        }
        "join" => {
            if args.len() != 2 { return Err(ExecError::Error("join expects 2 arguments (array, separator)".into())); }
            let arr = eval.evaluate_expr(&args[0])?;
            let sep = format!("{}", eval.evaluate_expr(&args[1])?);
            if let RuntimeVal::Array(items) = arr {
                let joined: String = items.iter().map(|i| format!("{}", i)).collect::<Vec<_>>().join(&sep);
                Ok(Some(RuntimeVal::String(joined)))
            } else { Err(ExecError::Error("join: first arg must be array".into())) }
        }
        "substring" => {
            if args.len() < 2 { return Err(ExecError::Error("substring expects 2-3 arguments".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let start = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            let end = if args.len() > 2 { if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i as usize } else { s.len() } } else { s.len() };
            let sub: String = s.chars().skip(start).take(end.saturating_sub(start)).collect();
            Ok(Some(RuntimeVal::String(sub)))
        }
        "index_of" => {
            if args.len() != 2 { return Err(ExecError::Error("index_of expects 2 arguments".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let needle = format!("{}", eval.evaluate_expr(&args[1])?);
            Ok(Some(RuntimeVal::Int(s.find(&needle).map(|i| i as i64).unwrap_or(-1))))
        }
        "char_at" => {
            if args.len() != 2 { return Err(ExecError::Error("char_at expects 2 arguments".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let idx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            Ok(Some(s.chars().nth(idx).map(|c| RuntimeVal::String(c.to_string())).unwrap_or(RuntimeVal::Null)))
        }
        "to_upper" => {
            if args.len() != 1 { return Err(ExecError::Error("to_upper expects 1 argument".into())); }
            Ok(Some(RuntimeVal::String(format!("{}", eval.evaluate_expr(&args[0])?).to_uppercase())))
        }
        "to_lower" => {
            if args.len() != 1 { return Err(ExecError::Error("to_lower expects 1 argument".into())); }
            Ok(Some(RuntimeVal::String(format!("{}", eval.evaluate_expr(&args[0])?).to_lowercase())))
        }
        "trim" => {
            if args.len() != 1 { return Err(ExecError::Error("trim expects 1 argument".into())); }
            Ok(Some(RuntimeVal::String(format!("{}", eval.evaluate_expr(&args[0])?).trim().to_string())))
        }
        "string_pad_start" => {
            if args.len() != 3 { return Err(ExecError::Error("string_pad_start expects 3 args (str, len, pad_char)".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let target_len = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            let pad = format!("{}", eval.evaluate_expr(&args[2])?);
            let pad_char = pad.chars().next().unwrap_or(' ');
            let padded = if s.len() < target_len { format!("{}{}", std::iter::repeat(pad_char).take(target_len - s.len()).collect::<String>(), s) } else { s };
            Ok(Some(RuntimeVal::String(padded)))
        }
        "string_pad_end" => {
            if args.len() != 3 { return Err(ExecError::Error("string_pad_end expects 3 args".into())); }
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let target_len = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            let pad = format!("{}", eval.evaluate_expr(&args[2])?);
            let pad_char = pad.chars().next().unwrap_or(' ');
            let padded = if s.len() < target_len { format!("{}{}", s, std::iter::repeat(pad_char).take(target_len - s.len()).collect::<String>()) } else { s };
            Ok(Some(RuntimeVal::String(padded)))
        }

        // ── Array Built-ins (expanded) ────────────────────────────────
        "array_sort" => {
            if args.len() != 1 { return Err(ExecError::Error("array_sort expects 1 argument".into())); }
            if let RuntimeVal::Array(mut arr) = eval.evaluate_expr(&args[0])? {
                arr.sort_by(|a, b| { let af = a.to_float().unwrap_or(0.0); let bf = b.to_float().unwrap_or(0.0); af.partial_cmp(&bf).unwrap_or(std::cmp::Ordering::Equal) });
                Ok(Some(RuntimeVal::Array(arr)))
            } else { Err(ExecError::Error("array_sort: expects array".into())) }
        }
        "array_flat" => {
            if args.len() != 1 { return Err(ExecError::Error("array_flat expects 1 argument".into())); }
            if let RuntimeVal::Array(arr) = eval.evaluate_expr(&args[0])? {
                let mut flat = Vec::new();
                for item in arr { if let RuntimeVal::Array(inner) = item { flat.extend(inner); } else { flat.push(item); } }
                Ok(Some(RuntimeVal::Array(flat)))
            } else { Err(ExecError::Error("array_flat: expects array".into())) }
        }
        "array_slice" => {
            if args.len() < 2 { return Err(ExecError::Error("array_slice expects 2-3 args".into())); }
            if let RuntimeVal::Array(arr) = eval.evaluate_expr(&args[0])? {
                let start = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
                let end = if args.len() > 2 { if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[2])? { i as usize } else { arr.len() } } else { arr.len() };
                Ok(Some(RuntimeVal::Array(arr[start.min(arr.len())..end.min(arr.len())].to_vec())))
            } else { Err(ExecError::Error("array_slice: expects array".into())) }
        }
        "array_zip" => {
            if args.len() != 2 { return Err(ExecError::Error("array_zip expects 2 arguments".into())); }
            let a = eval.evaluate_expr(&args[0])?;
            let b = eval.evaluate_expr(&args[1])?;
            if let (RuntimeVal::Array(aa), RuntimeVal::Array(bb)) = (a, b) {
                let zipped: Vec<RuntimeVal> = aa.into_iter().zip(bb.into_iter()).map(|(x, y)| RuntimeVal::Array(vec![x, y])).collect();
                Ok(Some(RuntimeVal::Array(zipped)))
            } else { Err(ExecError::Error("array_zip: expects two arrays".into())) }
        }
        "array_find" => {
            if args.len() != 2 { return Err(ExecError::Error("array_find expects 2 arguments (array, value)".into())); }
            if let RuntimeVal::Array(arr) = eval.evaluate_expr(&args[0])? {
                let needle = eval.evaluate_expr(&args[1])?;
                let ns = format!("{}", needle);
                let idx = arr.iter().position(|x| format!("{}", x) == ns);
                Ok(Some(RuntimeVal::Int(idx.map(|i| i as i64).unwrap_or(-1))))
            } else { Err(ExecError::Error("array_find: expects array".into())) }
        }
        "array_unique" => {
            if args.len() != 1 { return Err(ExecError::Error("array_unique expects 1 argument".into())); }
            if let RuntimeVal::Array(arr) = eval.evaluate_expr(&args[0])? {
                let mut seen = Vec::new();
                let mut unique = Vec::new();
                for item in arr { let s = format!("{}", item); if !seen.contains(&s) { seen.push(s); unique.push(item); } }
                Ok(Some(RuntimeVal::Array(unique)))
            } else { Err(ExecError::Error("array_unique: expects array".into())) }
        }
        "array_fill" => {
            if args.len() != 2 { return Err(ExecError::Error("array_fill expects 2 args (value, count)".into())); }
            let val = eval.evaluate_expr(&args[0])?;
            let n = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 0 };
            Ok(Some(RuntimeVal::Array(vec![val; n])))
        }
        "array_concat" => {
            if args.len() != 2 { return Err(ExecError::Error("array_concat expects 2 arguments".into())); }
            let mut a = if let RuntimeVal::Array(a) = eval.evaluate_expr(&args[0])? { a } else { return Err(ExecError::Error("expects array".into())); };
            let b = if let RuntimeVal::Array(b) = eval.evaluate_expr(&args[1])? { b } else { return Err(ExecError::Error("expects array".into())); };
            a.extend(b);
            Ok(Some(RuntimeVal::Array(a)))
        }

        // ── Map Built-ins ─────────────────────────────────────────────
        "map_get" => {
            if args.len() != 2 { return Err(ExecError::Error("map_get expects 2 args (map, key)".into())); }
            let m = eval.evaluate_expr(&args[0])?;
            let k = format!("{}", eval.evaluate_expr(&args[1])?);
            if let RuntimeVal::Map(map) = m { Ok(Some(map.get(&k).cloned().unwrap_or(RuntimeVal::Null))) }
            else { Err(ExecError::Error("map_get: expects map".into())) }
        }
        "map_set" => {
            if args.len() != 3 { return Err(ExecError::Error("map_set expects 3 args".into())); }
            let m = eval.evaluate_expr(&args[0])?;
            let k = format!("{}", eval.evaluate_expr(&args[1])?);
            let v = eval.evaluate_expr(&args[2])?;
            if let RuntimeVal::Map(mut map) = m { map.insert(k, v); Ok(Some(RuntimeVal::Map(map))) }
            else { Err(ExecError::Error("map_set: expects map".into())) }
        }
        "map_has" => {
            if args.len() != 2 { return Err(ExecError::Error("map_has expects 2 args".into())); }
            let m = eval.evaluate_expr(&args[0])?;
            let k = format!("{}", eval.evaluate_expr(&args[1])?);
            if let RuntimeVal::Map(map) = m { Ok(Some(RuntimeVal::Bool(map.contains_key(&k)))) }
            else { Err(ExecError::Error("map_has: expects map".into())) }
        }
        "map_remove" => {
            if args.len() != 2 { return Err(ExecError::Error("map_remove expects 2 args".into())); }
            let m = eval.evaluate_expr(&args[0])?;
            let k = format!("{}", eval.evaluate_expr(&args[1])?);
            if let RuntimeVal::Map(mut map) = m { map.remove(&k); Ok(Some(RuntimeVal::Map(map))) }
            else { Err(ExecError::Error("map_remove: expects map".into())) }
        }
        "map_merge" => {
            if args.len() != 2 { return Err(ExecError::Error("map_merge expects 2 args".into())); }
            let a = eval.evaluate_expr(&args[0])?;
            let b = eval.evaluate_expr(&args[1])?;
            if let (RuntimeVal::Map(mut ma), RuntimeVal::Map(mb)) = (a, b) { ma.extend(mb); Ok(Some(RuntimeVal::Map(ma))) }
            else { Err(ExecError::Error("map_merge: expects two maps".into())) }
        }

        // ── Webcam Extended Built-ins ─────────────────────────────────
        #[cfg(feature = "camera")]
        "webcam_open" => {
            if args.len() > 1 { return Err(ExecError::Error("webcam_open expects 0-1 args".into())); }
            let idx = if !args.is_empty() { if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as u32 } else { 0 } } else { 0 };
            println!("📷 Webcam {} opened (use webcam_read to capture)", idx);
            Ok(Some(RuntimeVal::Int(idx as i64)))
        }
        #[cfg(feature = "camera")]
        "webcam_capture_rgb" => {
            if args.len() != 1 { return Err(ExecError::Error("webcam_capture_rgb expects 1 arg (cam_index)".into())); }
            let cam_idx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as u32 } else { 0 };
            use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
            use nokhwa::Camera;
            let index = CameraIndex::Index(cam_idx);
            let requested = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
            let mut camera = Camera::new(index, requested).map_err(|e| ExecError::Error(format!("Camera init: {}", e)))?;
            camera.open_stream().map_err(|e| ExecError::Error(format!("Camera stream: {}", e)))?;
            let frame = camera.frame().map_err(|e| ExecError::Error(format!("Frame capture: {}", e)))?;
            let decoded = frame.decode_image::<nokhwa::pixel_format::RgbFormat>().map_err(|e| ExecError::Error(format!("Decode: {}", e)))?;
            let (w, h) = (decoded.width() as usize, decoded.height() as usize);
            let rgb_data: Vec<f64> = decoded.as_raw().iter().map(|b| *b as f64).collect();
            let tensor = crate::runtime::tensor::Tensor::new(rgb_data, vec![h, w, 3]);
            println!("📷 RGB frame: {}x{}x3", w, h);
            Ok(Some(RuntimeVal::Tensor(tensor)))
        }
        #[cfg(feature = "camera")]
        "webcam_list" => {
            println!("📷 Webcam enumeration (platform-dependent)");
            Ok(Some(RuntimeVal::Array(vec![RuntimeVal::String("camera_0".to_string())])))
        }

        // ── Time/Date Built-ins ───────────────────────────────────────
        "time_now" => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            Ok(Some(RuntimeVal::Int(now.as_secs() as i64)))
        }
        "time_millis" => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            Ok(Some(RuntimeVal::Int(now.as_millis() as i64)))
        }
        "sleep" => {
            if args.len() != 1 { return Err(ExecError::Error("sleep expects 1 argument (ms)".into())); }
            let ms = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as u64 } else { 0 };
            std::thread::sleep(std::time::Duration::from_millis(ms));
            Ok(Some(RuntimeVal::Null))
        }
        "time_elapsed" => {
            let start = std::time::Instant::now();
            if !args.is_empty() { eval.evaluate_expr(&args[0])?; }
            let elapsed = start.elapsed().as_millis() as i64;
            Ok(Some(RuntimeVal::Int(elapsed)))
        }

        // ── System Built-ins ──────────────────────────────────────────
        "env_get" => {
            if args.len() != 1 { return Err(ExecError::Error("env_get expects 1 argument".into())); }
            let key = format!("{}", eval.evaluate_expr(&args[0])?);
            Ok(Some(std::env::var(&key).map(RuntimeVal::String).unwrap_or(RuntimeVal::Null)))
        }
        "sys_exit" => {
            let code = if !args.is_empty() { if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as i32 } else { 0 } } else { 0 };
            std::process::exit(code);
        }
        "sys_args" => {
            let a: Vec<RuntimeVal> = std::env::args().map(RuntimeVal::String).collect();
            Ok(Some(RuntimeVal::Array(a)))
        }
        "sys_exec" => {
            if args.len() != 1 { return Err(ExecError::Error("sys_exec expects 1 argument".into())); }
            let cmd = format!("{}", eval.evaluate_expr(&args[0])?);
            let output = std::process::Command::new(if cfg!(windows) { "cmd" } else { "sh" })
                .args(if cfg!(windows) { vec!["/C", &cmd] } else { vec!["-c", &cmd] })
                .output().map_err(|e| ExecError::Error(format!("sys_exec: {}", e)))?;
            Ok(Some(RuntimeVal::String(String::from_utf8_lossy(&output.stdout).to_string())))
        }
        "sys_platform" => {
            Ok(Some(RuntimeVal::String(std::env::consts::OS.to_string())))
        }

        // ── Extra Math Built-ins ──────────────────────────────────────
        "math_ceil" => {
            if args.len() != 1 { return Err(ExecError::Error("math_ceil expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Int(v.ceil() as i64)))
        }
        "math_floor" => {
            if args.len() != 1 { return Err(ExecError::Error("math_floor expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Int(v.floor() as i64)))
        }
        "math_round" => {
            if args.len() != 1 { return Err(ExecError::Error("math_round expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Int(v.round() as i64)))
        }
        "math_log10" => {
            if args.len() != 1 { return Err(ExecError::Error("math_log10 expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(1.0);
            Ok(Some(RuntimeVal::Float(v.log10())))
        }
        "math_log2" => {
            if args.len() != 1 { return Err(ExecError::Error("math_log2 expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(1.0);
            Ok(Some(RuntimeVal::Float(v.log2())))
        }
        "math_exp" => {
            if args.len() != 1 { return Err(ExecError::Error("math_exp expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(v.exp())))
        }
        "math_asin" => {
            if args.len() != 1 { return Err(ExecError::Error("math_asin expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(v.asin())))
        }
        "math_acos" => {
            if args.len() != 1 { return Err(ExecError::Error("math_acos expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(v.acos())))
        }
        "math_atan" => {
            if args.len() != 1 { return Err(ExecError::Error("math_atan expects 1 arg".into())); }
            let v = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(v.atan())))
        }
        "math_atan2" => {
            if args.len() != 2 { return Err(ExecError::Error("math_atan2 expects 2 args".into())); }
            let y = eval.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
            let x = eval.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
            Ok(Some(RuntimeVal::Float(y.atan2(x))))
        }
        "math_random_int" => {
            if args.len() != 2 { return Err(ExecError::Error("math_random_int expects 2 args (min, max)".into())); }
            let lo = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i } else { 0 };
            let hi = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i } else { 100 };
            use rand::Rng;
            Ok(Some(RuntimeVal::Int(rand::thread_rng().gen_range(lo..=hi))))
        }

        // ── Extra CV Built-ins ────────────────────────────────────────
        "img_edge_detect" => {
            if args.len() != 1 { return Err(ExecError::Error("img_edge_detect expects 1 arg (tensor)".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_edge_detect: only 2D".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 1..h-1 { for x in 1..w-1 {
                    let gx = -t.data[(y-1)*w+x-1] + t.data[(y-1)*w+x+1] - 2.0*t.data[y*w+x-1] + 2.0*t.data[y*w+x+1] - t.data[(y+1)*w+x-1] + t.data[(y+1)*w+x+1];
                    let gy = -t.data[(y-1)*w+x-1] - 2.0*t.data[(y-1)*w+x] - t.data[(y-1)*w+x+1] + t.data[(y+1)*w+x-1] + 2.0*t.data[(y+1)*w+x] + t.data[(y+1)*w+x+1];
                    out[y*w+x] = (gx*gx + gy*gy).sqrt().min(255.0);
                }}
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_rotate90" => {
            if args.len() != 1 { return Err(ExecError::Error("img_rotate90 expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_rotate90: 2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 0..h { for x in 0..w { out[x * h + (h - 1 - y)] = t.data[y * w + x]; } }
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![w, h]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_invert" => {
            if args.len() != 1 { return Err(ExecError::Error("img_invert expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                let data: Vec<f64> = t.data.iter().map(|v| 255.0 - v).collect();
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(data, t.shape.clone()))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_brightness" => {
            if args.len() != 2 { return Err(ExecError::Error("img_brightness expects 2 args (tensor, delta)".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                let delta = eval.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
                let data: Vec<f64> = t.data.iter().map(|v| (v + delta).max(0.0).min(255.0)).collect();
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(data, t.shape.clone()))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_contrast" => {
            if args.len() != 2 { return Err(ExecError::Error("img_contrast expects 2 args (tensor, factor)".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                let factor = eval.evaluate_expr(&args[1])?.to_float().unwrap_or(1.0);
                let data: Vec<f64> = t.data.iter().map(|v| ((v - 128.0) * factor + 128.0).max(0.0).min(255.0)).collect();
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(data, t.shape.clone()))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_histogram" => {
            if args.len() != 1 { return Err(ExecError::Error("img_histogram expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                let mut hist = vec![0i64; 256];
                for v in &t.data { hist[(v.max(0.0).min(255.0)) as usize] += 1; }
                Ok(Some(RuntimeVal::Array(hist.into_iter().map(RuntimeVal::Int).collect())))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_write_rgb" => {
            if args.len() != 2 { return Err(ExecError::Error("img_write_rgb expects 2 args (tensor, path)".into())); }
            let t = if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? { t } else { return Err(ExecError::Error("expects tensor".into())); };
            let path = format!("{}", eval.evaluate_expr(&args[1])?);
            if t.shape.len() != 3 || t.shape[2] != 3 { return Err(ExecError::Error("img_write_rgb: expects HxWx3 tensor".into())); }
            let (h, w) = (t.shape[0], t.shape[1]);
            let mut imgbuf = image::RgbImage::new(w as u32, h as u32);
            for y in 0..h { for x in 0..w {
                let idx = (y * w + x) * 3;
                let r = t.data[idx].max(0.0).min(255.0) as u8;
                let g = t.data[idx+1].max(0.0).min(255.0) as u8;
                let b = t.data[idx+2].max(0.0).min(255.0) as u8;
                imgbuf.put_pixel(x as u32, y as u32, image::Rgb([r, g, b]));
            }}
            imgbuf.save(&path).map_err(|e| ExecError::Error(format!("img_write_rgb: {}", e)))?;
            println!("💾 RGB image saved: {} ({}x{})", path, w, h);
            Ok(Some(RuntimeVal::Null))
        }

        // ── Misc Utility ──────────────────────────────────────────────
        "clone" => {
            if args.len() != 1 { return Err(ExecError::Error("clone expects 1 argument".into())); }
            Ok(Some(eval.evaluate_expr(&args[0])?))
        }
        "hash" => {
            if args.len() != 1 { return Err(ExecError::Error("hash expects 1 argument".into())); }
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let s = format!("{}", eval.evaluate_expr(&args[0])?);
            let mut hasher = DefaultHasher::new();
            s.hash(&mut hasher);
            Ok(Some(RuntimeVal::Int(hasher.finish() as i64)))
        }
        "bool" => {
            if args.len() != 1 { return Err(ExecError::Error("bool expects 1 argument".into())); }
            Ok(Some(RuntimeVal::Bool(eval.evaluate_expr(&args[0])?.is_truthy())))
        }
        // ── Webcam Stream (MJPEG) ──────────────────────────────────
        #[cfg(feature = "camera")]
        "webcam_stream" => {
            // webcam_stream(camera_index, port) — starts MJPEG streaming server
            if args.len() < 2 { return Err(ExecError::Error("webcam_stream expects 2 arguments (camera_index, port)".into())); }
            let cam_idx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as u32 } else { 0 };
            let port = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as u16 } else { 8888 };

            use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
            use nokhwa::Camera;
            use std::io::Write;
            use std::net::TcpListener;

            println!("📷 Starting MJPEG stream on http://127.0.0.1:{}", port);
            let index = CameraIndex::Index(cam_idx);
            let requested = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
            let mut camera = Camera::new(index, requested).map_err(|e| ExecError::Error(format!("Camera init: {}", e)))?;
            camera.open_stream().map_err(|e| ExecError::Error(format!("Camera stream: {}", e)))?;

            let listener = TcpListener::bind(format!("0.0.0.0:{}", port))
                .map_err(|e| ExecError::Error(format!("Bind port {}: {}", port, e)))?;

            for stream_res in listener.incoming() {
                if let Ok(mut stream) = stream_res {
                    // Start of a new client connection
                    let header = "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=--frame\r\nConnection: keep-alive\r\n\r\n";
                    if stream.write_all(header.as_bytes()).is_err() { continue; }
                    let _ = stream.flush();

                    loop {
                        let frame = match camera.frame() {
                            Ok(f) => f,
                            Err(_) => continue,
                        };
                        let decoded = match frame.decode_image::<nokhwa::pixel_format::RgbFormat>() {
                            Ok(d) => d,
                            Err(_) => continue,
                        };

                        // Encode frame as JPEG
                        let mut jpeg_buf = Vec::new();
                        {
                            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, 60);
                            let _ = encoder.encode(
                                decoded.as_raw(),
                                decoded.width(), decoded.height(),
                                image::ColorType::Rgb8.into(),
                            );
                        }

                        let frame_header = format!(
                            "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                            jpeg_buf.len()
                        );
                        
                        if stream.write_all(frame_header.as_bytes()).is_err() { break; } // Client disconnected
                        if stream.write_all(&jpeg_buf).is_err() { break; }
                        if stream.write_all(b"\r\n").is_err() { break; }
                        let _ = stream.flush();
                    }
                }
            }
            Ok(Some(RuntimeVal::Null))
        }
        #[cfg(feature = "camera")]
        "webcam_save" => {
            // webcam_save(camera_index, path) — capture one frame and save as image
            if args.len() != 2 { return Err(ExecError::Error("webcam_save expects 2 args (cam, path)".into())); }
            let cam_idx = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as u32 } else { 0 };
            let path = format!("{}", eval.evaluate_expr(&args[1])?);

            use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
            use nokhwa::Camera;

            let index = CameraIndex::Index(cam_idx);
            let requested = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
            let mut camera = Camera::new(index, requested).map_err(|e| ExecError::Error(format!("Camera init: {}", e)))?;
            camera.open_stream().map_err(|e| ExecError::Error(format!("Camera stream: {}", e)))?;
            let frame = camera.frame().map_err(|e| ExecError::Error(format!("Capture: {}", e)))?;
            let decoded = frame.decode_image::<nokhwa::pixel_format::RgbFormat>().map_err(|e| ExecError::Error(format!("Decode: {}", e)))?;
            decoded.save(&path).map_err(|e| ExecError::Error(format!("Save: {}", e)))?;
            println!("📷 Saved webcam frame → {}", path);
            Ok(Some(RuntimeVal::Null))
        }

        // ── HTTP Server Built-in ──────────────────────────────────────
        "start_server" | "server_start" => {
            if args.len() != 1 { return Err(ExecError::Error("start_server expects 1 argument (port)".into())); }
            let port = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as i32 } else { 8080 };
            println!("🚀 WClang server starting on http://127.0.0.1:{}", port);
            crate::runtime::http::wc_server_start(port);
            Ok(Some(RuntimeVal::Null))
        }

        // ── Misc Missing Built-ins ────────────────────────────────────
        "timestamp" => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            Ok(Some(RuntimeVal::String(format!("{}", now.as_secs()))))
        }
        "drop" => {
            // drop(value) — explicitly drop a value (no-op in tree-walking interpreter, semantic marker)
            if args.len() != 1 { return Err(ExecError::Error("drop expects 1 argument".into())); }
            let _ = eval.evaluate_expr(&args[0])?;
            Ok(Some(RuntimeVal::Null))
        }
        "move" => {
            // move(value) — semantic move (returns the value, original becomes invalid logically)
            if args.len() != 1 { return Err(ExecError::Error("move expects 1 argument".into())); }
            let val = eval.evaluate_expr(&args[0])?;
            Ok(Some(val))
        }
        "update_ui" => {
            // update_ui() — placeholder for reactive UI updates
            println!("🔄 UI updated");
            Ok(Some(RuntimeVal::Null))
        }
        "exit" => {
            let code = if !args.is_empty() { if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as i32 } else { 0 } } else { 0 };
            std::process::exit(code);
        }

        // ── Tensor Utilities ──────────────────────────────────────────
        "tensor_to_array" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_to_array expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                Ok(Some(RuntimeVal::Array(t.data.iter().map(|v| RuntimeVal::Float(*v)).collect())))
            } else { Err(ExecError::Error("tensor_to_array: expects tensor".into())) }
        }
        "tensor_flatten" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_flatten expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                let flat = crate::runtime::tensor::Tensor::new(t.data.clone(), vec![t.data.len()]);
                Ok(Some(RuntimeVal::Tensor(flat)))
            } else { Err(ExecError::Error("tensor_flatten: expects tensor".into())) }
        }
        "tensor_transpose" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_transpose expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("tensor_transpose: 2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 0..h { for x in 0..w { out[x * h + y] = t.data[y * w + x]; } }
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![w, h]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "tensor_sum" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_sum expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                Ok(Some(RuntimeVal::Float(t.data.iter().sum())))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "tensor_mean" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_mean expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                let s: f64 = t.data.iter().sum();
                Ok(Some(RuntimeVal::Float(s / t.data.len() as f64)))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "tensor_max" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_max expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                Ok(Some(RuntimeVal::Float(t.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "tensor_min" => {
            if args.len() != 1 { return Err(ExecError::Error("tensor_min expects 1 argument".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                Ok(Some(RuntimeVal::Float(t.data.iter().cloned().fold(f64::INFINITY, f64::min))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "tensor_rand" => {
            if args.len() != 2 { return Err(ExecError::Error("tensor_rand expects 2 arguments (rows, cols)".into())); }
            let rows = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[0])? { i as usize } else { 1 };
            let cols = if let RuntimeVal::Int(i) = eval.evaluate_expr(&args[1])? { i as usize } else { 1 };
            use rand::Rng;
            let mut rng = rand::thread_rng();
            let data: Vec<f64> = (0..rows*cols).map(|_| rng.gen::<f64>()).collect();
            Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(data, vec![rows, cols]))))
        }

        // ── Extra CV Built-ins (from 24/03 baseline) ─────────────────
        "img_sobel" => {
            // Sobel edge detection
            if args.len() != 1 { return Err(ExecError::Error("img_sobel expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("img_sobel: 2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 1..h-1 { for x in 1..w-1 {
                    let gx = -t.data[(y-1)*w+x-1] + t.data[(y-1)*w+x+1] - 2.0*t.data[y*w+x-1] + 2.0*t.data[y*w+x+1] - t.data[(y+1)*w+x-1] + t.data[(y+1)*w+x+1];
                    let gy = t.data[(y-1)*w+x-1] + 2.0*t.data[(y-1)*w+x] + t.data[(y-1)*w+x+1] - t.data[(y+1)*w+x-1] - 2.0*t.data[(y+1)*w+x] - t.data[(y+1)*w+x+1];
                    out[y*w+x] = (gx*gx + gy*gy).sqrt().min(255.0);
                }}
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_gaussian_blur" => {
            // Gaussian blur (3x3 approximation)
            if args.len() < 1 { return Err(ExecError::Error("img_gaussian_blur expects 1-2 args".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let kernel = [1.0/16.0, 2.0/16.0, 1.0/16.0, 2.0/16.0, 4.0/16.0, 2.0/16.0, 1.0/16.0, 2.0/16.0, 1.0/16.0];
                let mut out = vec![0.0f64; h * w];
                for y in 1..h-1 { for x in 1..w-1 {
                    let mut sum = 0.0;
                    for ky in 0..3 { for kx in 0..3 {
                        sum += t.data[(y+ky-1)*w+(x+kx-1)] * kernel[ky*3+kx];
                    }}
                    out[y*w+x] = sum;
                }}
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_median_blur" => {
            // Median filter (3x3)
            if args.len() != 1 { return Err(ExecError::Error("img_median_blur expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 1..h-1 { for x in 1..w-1 {
                    let mut window = Vec::with_capacity(9);
                    for ky in 0..3 { for kx in 0..3 { window.push(t.data[(y+ky-1)*w+(x+kx-1)]); } }
                    window.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    out[y*w+x] = window[4]; // median
                }}
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_dilate" => {
            // Morphological dilation (3x3)
            if args.len() != 1 { return Err(ExecError::Error("img_dilate expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 1..h-1 { for x in 1..w-1 {
                    let mut max_val = 0.0f64;
                    for ky in 0..3 { for kx in 0..3 { max_val = max_val.max(t.data[(y+ky-1)*w+(x+kx-1)]); } }
                    out[y*w+x] = max_val;
                }}
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_erode" => {
            // Morphological erosion (3x3)
            if args.len() != 1 { return Err(ExecError::Error("img_erode expects 1 arg".into())); }
            if let RuntimeVal::Tensor(t) = eval.evaluate_expr(&args[0])? {
                if t.shape.len() != 2 { return Err(ExecError::Error("2D only".into())); }
                let (h, w) = (t.shape[0], t.shape[1]);
                let mut out = vec![0.0f64; h * w];
                for y in 1..h-1 { for x in 1..w-1 {
                    let mut min_val = 255.0f64;
                    for ky in 0..3 { for kx in 0..3 { min_val = min_val.min(t.data[(y+ky-1)*w+(x+kx-1)]); } }
                    out[y*w+x] = min_val;
                }}
                Ok(Some(RuntimeVal::Tensor(crate::runtime::tensor::Tensor::new(out, vec![h, w]))))
            } else { Err(ExecError::Error("expects tensor".into())) }
        }
        "img_read_rgb" => {
            // img_read_rgb("path") -> Tensor HxWx3
            if args.len() != 1 { return Err(ExecError::Error("img_read_rgb expects 1 argument".into())); }
            let path = format!("{}", eval.evaluate_expr(&args[0])?);
            let img = image::open(&path).map_err(|e| ExecError::Error(format!("img_read_rgb: {}", e)))?;
            let rgb = img.to_rgb8();
            let (w, h) = (rgb.width() as usize, rgb.height() as usize);
            let data: Vec<f64> = rgb.as_raw().iter().map(|b| *b as f64).collect();
            let tensor = crate::runtime::tensor::Tensor::new(data, vec![h, w, 3]);
            println!("📂 RGB image loaded: {} ({}x{}x3)", path, w, h);
            Ok(Some(RuntimeVal::Tensor(tensor)))
        }

        // ── Data Science extras ───────────────────────────────────────
        "map_new" | "new_map" => {
            Ok(Some(RuntimeVal::Map(std::collections::HashMap::new())))
        }
        "array_new" | "new_array" => {
            Ok(Some(RuntimeVal::Array(Vec::new())))
        }
        "string_format" => {
            // string_format(template, ...args) — simple {0} {1} replacement
            if args.is_empty() { return Err(ExecError::Error("string_format expects at least 1 arg".into())); }
            let mut template = format!("{}", eval.evaluate_expr(&args[0])?);
            for (i, arg) in args[1..].iter().enumerate() {
                let val = format!("{}", eval.evaluate_expr(arg)?);
                template = template.replace(&format!("{{{}}}", i), &val);
            }
            Ok(Some(RuntimeVal::String(template)))
        }
        _ => Ok(None),
    }
}

// ── JSON conversion helpers ──────────────────────────────────────────
fn json_to_runtime(val: &serde_json::Value) -> RuntimeVal {
    match val {
        serde_json::Value::Null => RuntimeVal::Null,
        serde_json::Value::Bool(b) => RuntimeVal::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() { RuntimeVal::Int(i) }
            else { RuntimeVal::Float(n.as_f64().unwrap_or(0.0)) }
        }
        serde_json::Value::String(s) => RuntimeVal::String(s.clone()),
        serde_json::Value::Array(a) => RuntimeVal::Array(a.iter().map(json_to_runtime).collect()),
        serde_json::Value::Object(o) => {
            let mut map = std::collections::HashMap::new();
            for (k, v) in o { map.insert(k.clone(), json_to_runtime(v)); }
            RuntimeVal::Map(map)
        }
    }
}

fn runtime_to_json(val: &RuntimeVal) -> serde_json::Value {
    match val {
        RuntimeVal::Null => serde_json::Value::Null,
        RuntimeVal::Bool(b) => serde_json::Value::Bool(*b),
        RuntimeVal::Int(i) => serde_json::json!(*i),
        RuntimeVal::Float(f) => serde_json::json!(*f),
        RuntimeVal::String(s) => serde_json::Value::String(s.clone()),
        RuntimeVal::Array(a) => serde_json::Value::Array(a.iter().map(runtime_to_json).collect()),
        RuntimeVal::Map(m) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in m { obj.insert(k.clone(), runtime_to_json(v)); }
            serde_json::Value::Object(obj)
        }
        _ => serde_json::Value::String(format!("{}", val)),
    }
}

fn runtime_to_json_string(val: &RuntimeVal) -> String {
    serde_json::to_string(&runtime_to_json(val)).unwrap_or_default()
}

/// Call a method on an object value.
pub fn call_member_method(
    obj_val: &RuntimeVal,
    method: &str,
    _args: &[RuntimeVal],
) -> Option<RuntimeVal> {
    match (obj_val, method) {
        // ── Array methods ──
        (RuntimeVal::Array(arr), "len" | "length") => Some(RuntimeVal::Int(arr.len() as i64)),
        (RuntimeVal::Array(arr), "is_empty") => Some(RuntimeVal::Bool(arr.is_empty())),
        (RuntimeVal::Array(arr), "first") => Some(arr.first().cloned().unwrap_or(RuntimeVal::Null)),
        (RuntimeVal::Array(arr), "last") => Some(arr.last().cloned().unwrap_or(RuntimeVal::Null)),
        (RuntimeVal::Array(arr), "reverse" | "reversed") => { let mut r = arr.clone(); r.reverse(); Some(RuntimeVal::Array(r)) }
        (RuntimeVal::Array(arr), "sort" | "sorted") => {
            let mut s = arr.clone();
            s.sort_by(|a, b| a.to_float().unwrap_or(0.0).partial_cmp(&b.to_float().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
            Some(RuntimeVal::Array(s))
        }
        (RuntimeVal::Array(arr), "contains" | "includes") => {
            if let Some(needle) = _args.first() {
                let ns = format!("{}", needle);
                Some(RuntimeVal::Bool(arr.iter().any(|x| format!("{}", x) == ns)))
            } else { Some(RuntimeVal::Bool(false)) }
        }
        (RuntimeVal::Array(arr), "join") => {
            let sep = _args.first().map(|a| format!("{}", a)).unwrap_or_else(|| ",".to_string());
            Some(RuntimeVal::String(arr.iter().map(|i| format!("{}", i)).collect::<Vec<_>>().join(&sep)))
        }
        (RuntimeVal::Array(arr), "flat" | "flatten") => {
            let mut flat = Vec::new();
            for item in arr { if let RuntimeVal::Array(inner) = item { flat.extend(inner.clone()); } else { flat.push(item.clone()); } }
            Some(RuntimeVal::Array(flat))
        }
        (RuntimeVal::Array(arr), "unique") => {
            let mut seen = Vec::new(); let mut unique = Vec::new();
            for item in arr { let s = format!("{}", item); if !seen.contains(&s) { seen.push(s); unique.push(item.clone()); } }
            Some(RuntimeVal::Array(unique))
        }
        // ── String methods ──
        (RuntimeVal::String(s), "len" | "length") => Some(RuntimeVal::Int(s.len() as i64)),
        (RuntimeVal::String(s), "to_upper" | "toUpperCase") => Some(RuntimeVal::String(s.to_uppercase())),
        (RuntimeVal::String(s), "to_lower" | "toLowerCase") => Some(RuntimeVal::String(s.to_lowercase())),
        (RuntimeVal::String(s), "trim") => Some(RuntimeVal::String(s.trim().to_string())),
        (RuntimeVal::String(s), "trim_start") => Some(RuntimeVal::String(s.trim_start().to_string())),
        (RuntimeVal::String(s), "trim_end") => Some(RuntimeVal::String(s.trim_end().to_string())),
        (RuntimeVal::String(s), "chars" | "to_chars") => {
            Some(RuntimeVal::Array(s.chars().map(|c| RuntimeVal::String(c.to_string())).collect()))
        }
        (RuntimeVal::String(s), "is_empty") => Some(RuntimeVal::Bool(s.is_empty())),
        (RuntimeVal::String(s), "reverse" | "reversed") => Some(RuntimeVal::String(s.chars().rev().collect())),
        (RuntimeVal::String(s), "split") => {
            let delim = _args.first().map(|a| format!("{}", a)).unwrap_or_else(|| " ".to_string());
            Some(RuntimeVal::Array(s.split(&delim).map(|p| RuntimeVal::String(p.to_string())).collect()))
        }
        (RuntimeVal::String(s), "contains" | "includes") => {
            if let Some(RuntimeVal::String(sub)) = _args.first() { Some(RuntimeVal::Bool(s.contains(sub.as_str()))) }
            else { Some(RuntimeVal::Bool(false)) }
        }
        (RuntimeVal::String(s), "starts_with") => {
            if let Some(RuntimeVal::String(p)) = _args.first() { Some(RuntimeVal::Bool(s.starts_with(p.as_str()))) }
            else { Some(RuntimeVal::Bool(false)) }
        }
        (RuntimeVal::String(s), "ends_with") => {
            if let Some(RuntimeVal::String(p)) = _args.first() { Some(RuntimeVal::Bool(s.ends_with(p.as_str()))) }
            else { Some(RuntimeVal::Bool(false)) }
        }
        (RuntimeVal::String(s), "replace") => {
            if _args.len() >= 2 { let from = format!("{}", _args[0]); let to = format!("{}", _args[1]); Some(RuntimeVal::String(s.replace(&from, &to))) }
            else { Some(RuntimeVal::String(s.clone())) }
        }
        (RuntimeVal::String(s), "repeat") => {
            if let Some(RuntimeVal::Int(n)) = _args.first() { Some(RuntimeVal::String(s.repeat(*n as usize))) }
            else { Some(RuntimeVal::String(s.clone())) }
        }
        (RuntimeVal::String(s), "index_of" | "indexOf") => {
            if let Some(RuntimeVal::String(sub)) = _args.first() { Some(RuntimeVal::Int(s.find(sub.as_str()).map(|i| i as i64).unwrap_or(-1))) }
            else { Some(RuntimeVal::Int(-1)) }
        }
        (RuntimeVal::String(s), "substring" | "substr") => {
            let start = _args.first().and_then(|a| if let RuntimeVal::Int(i) = a { Some(*i as usize) } else { None }).unwrap_or(0);
            let end = _args.get(1).and_then(|a| if let RuntimeVal::Int(i) = a { Some(*i as usize) } else { None }).unwrap_or(s.len());
            Some(RuntimeVal::String(s.chars().skip(start).take(end.saturating_sub(start)).collect()))
        }
        // ── Map methods ──
        (RuntimeVal::Map(m), "len" | "length" | "size") => Some(RuntimeVal::Int(m.len() as i64)),
        (RuntimeVal::Map(m), "keys") => Some(RuntimeVal::Array(m.keys().map(|k| RuntimeVal::String(k.clone())).collect())),
        (RuntimeVal::Map(m), "values") => Some(RuntimeVal::Array(m.values().cloned().collect())),
        (RuntimeVal::Map(m), "entries") => {
            Some(RuntimeVal::Array(m.iter().map(|(k, v)| RuntimeVal::Array(vec![RuntimeVal::String(k.clone()), v.clone()])).collect()))
        }
        (RuntimeVal::Map(m), "has_key" | "contains_key") => {
            if let Some(RuntimeVal::String(k)) = _args.first() { Some(RuntimeVal::Bool(m.contains_key(k))) }
            else { Some(RuntimeVal::Bool(false)) }
        }
        (RuntimeVal::Map(m), "is_empty") => Some(RuntimeVal::Bool(m.is_empty())),
        // ── Tensor methods ──
        (RuntimeVal::Tensor(t), "shape") => Some(RuntimeVal::Array(t.shape.iter().map(|s| RuntimeVal::Int(*s as i64)).collect())),
        (RuntimeVal::Tensor(t), "size" | "len") => Some(RuntimeVal::Int(t.data.len() as i64)),
        _ => None,
    }
}
