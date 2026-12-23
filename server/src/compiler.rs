use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

const MAX_SOURCE_BYTES: usize = 128 * 1024;

const FORBIDDEN_PATTERNS: [&str; 12] = [
    "include!",
    "include_str!",
    "include_bytes!",
    "env!",
    "option_env!",
    "asm!",
    "global_asm!",
    "#[path",
    "link_section",
    "std::fs",
    "std::net",
    "std::process",
];

pub struct CloudRustCompiler {
    work_dir: PathBuf,
    lock: Mutex<()>,
}

impl CloudRustCompiler {
    pub fn new(work_dir: PathBuf) -> Result<Self, String> {
        let src_dir = work_dir.join("src");
        fs::create_dir_all(&src_dir).map_err(|e| format!("初始化云编译目录失败: {e}"))?;

        let cargo_toml = r#"[package]
name = "arena_user_bot"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[profile.release]
opt-level = "s"
lto = false
codegen-units = 1
panic = "abort"
strip = true
"#;
        fs::write(work_dir.join("Cargo.toml"), cargo_toml)
            .map_err(|e| format!("写入云编译配置失败: {e}"))?;

        Ok(Self {
            work_dir,
            lock: Mutex::new(()),
        })
    }

    pub fn compile_rust_source(&self, source: &str) -> Result<Vec<u8>, String> {
        if source.trim().is_empty() {
            return Err("Rust 源码为空".to_string());
        }
        if source.len() > MAX_SOURCE_BYTES {
            return Err(format!(
                "源码体积超限（最大 {} KB）",
                MAX_SOURCE_BYTES / 1024
            ));
        }

        for pattern in FORBIDDEN_PATTERNS {
            if source.contains(pattern) {
                return Err(format!(
                    "云编译安全策略拦截：不允许在策略源码中使用 `{pattern}`"
                ));
            }
        }

        let _guard = self.lock.lock().unwrap();
        let src_path = self.work_dir.join("src").join("lib.rs");
        fs::write(&src_path, source).map_err(|e| format!("写入临时源码失败: {e}"))?;

        let output = Command::new("cargo")
            .args([
                "build",
                "--target",
                "wasm32-unknown-unknown",
                "--release",
                "--offline",
                "-j",
                "1",
            ])
            .current_dir(&self.work_dir)
            .output()
            .map_err(|e| format!("调用云端 Rust 编译器失败: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let trimmed: String = stderr.chars().take(2400).collect();
            return Err(format!("编译失败:\n{trimmed}"));
        }

        let wasm_path = self
            .work_dir
            .join("target")
            .join("wasm32-unknown-unknown")
            .join("release")
            .join("arena_user_bot.wasm");
        fs::read(&wasm_path).map_err(|e| format!("读取编译产物失败: {e}"))
    }
}
