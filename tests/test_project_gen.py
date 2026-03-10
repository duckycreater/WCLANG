import sys
import os
import tempfile
import shutil
sys.path.append(os.getcwd())

from src.frontend.parser.ast_nodes import *
from src.backend.project_gen import generate_project

def test_generate_project():
    # Simple Program: func main() { return 0; }
    ast = Program(statements=[
        FuncDecl(
            exported=True,
            name="main",
            params=[],
            return_type="int",
            body=Block([ReturnStmt(IntLiteral(0))])
        )
    ])
    
    # Create a temp directory
    output_dir = tempfile.mkdtemp(prefix="wclang_test_")
    
    try:
        generate_project(ast, output_dir, "test_app")
        
        # Check Cargo.toml exists
        cargo_path = os.path.join(output_dir, "Cargo.toml")
        assert os.path.exists(cargo_path), "Cargo.toml not created"
        
        with open(cargo_path, "r") as f:
            cargo_content = f.read()
        
        assert 'name = "test_app"' in cargo_content
        assert 'tokio' in cargo_content
        assert 'axum' in cargo_content
        assert 'ndarray' in cargo_content
        
        # Check src/main.rs exists
        main_path = os.path.join(output_dir, "src", "main.rs")
        assert os.path.exists(main_path), "main.rs not created"
        
        with open(main_path, "r") as f:
            main_content = f.read()
        
        print("Generated main.rs:\n", main_content)
        assert "pub fn main" in main_content or "fn main" in main_content
        
        print("Test passed!")
        
    finally:
        shutil.rmtree(output_dir)

if __name__ == "__main__":
    test_generate_project()
