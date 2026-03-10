import os
from typing import Optional
from ..frontend.parser.ast_nodes import Program
from ..codegen.rust_codegen import RustCodeGen

class ProjectGenerator:
    def __init__(self, output_dir: str):
        self.output_dir = output_dir

    def generate(self, ast: Program, project_name: str = "wclang_app"):
        """Generates a complete Rust project."""
        src_dir = os.path.join(self.output_dir, "src")
        os.makedirs(src_dir, exist_ok=True)

        # 1. Generate Cargo.toml
        self._write_cargo_toml(project_name)

        # 2. Generate src/main.rs
        self._write_main_rs(ast, src_dir)

    def _write_cargo_toml(self, project_name: str):
        content = f"""[package]
name = "{project_name}"
version = "0.1.0"
edition = "2021"

[dependencies]
tokio = {{ version = "1", features = ["full"] }}
axum = "0.7"
ndarray = "0.15"
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
# Add other runtime deps if needed
"""
        with open(os.path.join(self.output_dir, "Cargo.toml"), "w") as f:
            f.write(content)

    def _write_main_rs(self, ast: Program, src_dir: str):
        gen = RustCodeGen()
        rust_code = gen.generate(ast)
        
        # Prepend module declaration
        rust_code = "mod runtime;\n" + rust_code
        
        with open(os.path.join(src_dir, "main.rs"), "w") as f:
            f.write(rust_code)

    def _copy_runtime(self, src_dir: str):
        import shutil
        runtime_src = os.path.join(os.path.dirname(os.path.dirname(__file__)), "runtime")
        runtime_dst = os.path.join(src_dir, "runtime")
        
        if os.path.exists(runtime_src):
            shutil.copytree(runtime_src, runtime_dst, dirs_exist_ok=True)
            # Remove __pycache__ if exists
            pycache = os.path.join(runtime_dst, "__pycache__")
            if os.path.exists(pycache):
                shutil.rmtree(pycache)
        else:
            print(f"Warning: Runtime source not found at {runtime_src}")

    def generate(self, ast: Program, project_name: str = "wclang_app"):
        """Generates a complete Rust project."""
        src_dir = os.path.join(self.output_dir, "src")
        os.makedirs(src_dir, exist_ok=True)

        # 1. Generate Cargo.toml
        self._write_cargo_toml(project_name)

        # 2. Copy Runtime
        self._copy_runtime(src_dir)

        # 3. Generate src/main.rs
        self._write_main_rs(ast, src_dir)


def generate_project(ast: Program, output_dir: str, project_name: str = "wclang_app"):
    gen = ProjectGenerator(output_dir)
    gen.generate(ast, project_name)
