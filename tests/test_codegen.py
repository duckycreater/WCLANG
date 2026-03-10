import sys
import os
sys.path.append(os.getcwd())
from src.frontend.parser.ast_nodes import *
from src.codegen.rust_codegen import RustCodeGen

def test_codegen_basic_func():
    # func add(a: int, b: int) -> int { return a + b; }
    f = FuncDecl(
        exported=True,
        name="add",
        params=[
            Param("a", "int"),
            Param("b", "int")
        ],
        return_type="int",
        body=Block([
            ReturnStmt(
                BinaryOp(Identifier("a"), "+", Identifier("b"))
            )
        ])
    )
    
    gen = RustCodeGen()
    code = gen.generate(f)
    print("Generated Code:\n", code)
    
    expected = 'pub fn add(a: i64, b: i64) -> i64 {\n    return (a + b);\n}\n'
    assert code.strip() == expected.strip()

def test_codegen_struct_impl():
    # struct Point { x: int, y: int }
    # impl Point { func new(x: int, y: int) -> Point { ... } }
    
    s = StructDecl(
        name="Point",
        fields=[("x", "int"), ("y", "int")]
    )
    
    i = ImplDecl(
        target_type="Point",
        trait_name=None,
        methods=[
            FuncDecl(
                exported=True,
                name="new",
                params=[Param("x", "int"), Param("y", "int")],
                return_type="Point",
                body=Block([]) # Simplified body
            )
        ]
    )
    
    gen = RustCodeGen()
    code_s = gen.generate(s)
    code_i = gen.generate(i)
    
    print("Generated Struct:\n", code_s)
    print("Generated Impl:\n", code_i)
    
    expected_s = "pub struct Point {\n    pub x: i64,\n    pub y: i64,\n}\n"
    assert code_s.strip() == expected_s.strip()
    
    expected_i = "impl Point {\n    pub fn new(x: i64, y: i64) -> Point {\n    }\n}\n"
    # Note: Indentation might vary based on how empty block is handled.
    # My setup: "{\n    \n}" for empty block logic? 
    # visit_Block: "{\n" + lines + "\n}"
    # If statements empty: return "{ }"
    # So expected_i body: "pub fn new(...) -> Point { }" without newline?
    # Let's check logic:
    # visit_FuncDecl: code += f"{self.indent()}}}\n"
    # Code inside: visit_Block.
    # visit_Block empty: return "{ }"
    # So: "pub fn new(...) -> Point { }"
    
    expected_i = "impl Point {\n    pub fn new(x: i64, y: i64) -> Point {\n    }\n}\n"
    assert code_i.strip() == expected_i.strip()

def test_codegen_tensor():
    # tensor [[1, 2], [3, 4]]
    t = TensorLiteral(
        value=ArrayLiteral(elements=[
            ArrayLiteral(elements=[IntLiteral(1), IntLiteral(2)]),
            ArrayLiteral(elements=[IntLiteral(3), IntLiteral(4)])
        ])
    )
    
    gen = RustCodeGen()
    code = gen.generate(t)
    print("Generated Tensor:", code)
    
    expected = "ndarray::array![[1, 2], [3, 4]].into_dyn()"
    assert code.strip() == expected.strip()

if __name__ == "__main__":
    test_codegen_basic_func()
    test_codegen_struct_impl()
    test_codegen_tensor()
    print("Test passed!")
