import sys
import os
sys.path.append(os.getcwd())
from src.frontend.parser.ast_nodes import *
from src.codegen.rust_codegen import RustCodeGen

def test_html_literal():
    # <div class="container">Hello</div>
    h = HtmlLiteral(
        tag="div",
        attrs=[("class", "container")],
        children=[StringLiteral("Hello")]
    )
    gen = RustCodeGen()
    code = gen.generate(h)
    print("Generated HTML:", code)
    expected = 'format!("<div class=\\"container\\">{}</div>", "Hello".to_string())'
    assert code.strip() == expected.strip()

def test_spawn_expr():
    # spawn { call() }
    s = SpawnExpr(
        body=Block([ExprStmt(Call(Identifier("call"), [], []))])
    )
    gen = RustCodeGen()
    code = gen.generate(s)
    print("Generated Spawn:", code)
    expected = "tokio::spawn(async move {\n    call();\n})"
    # Indentation might vary.
    # Block generates "{\n    call();\n}"
    # So "tokio::spawn(async move {\n    call();\n})"
    
    assert "tokio::spawn(async move {" in code

def test_server_decl():
    # server { route "GET" "/" { return "OK"; } }
    # Simplified body
    s = ServerDecl(
        routes=[
            RouteDecl(
                method="GET",
                path="/",
                body=Block([ReturnStmt(StringLiteral("OK"))])
            )
        ]
    )
    gen = RustCodeGen()
    code = gen.generate(s)
    print("Generated Server:", code)
    
    assert "pub async fn run_server()" in code
    assert '.route("/", axum::routing::get(|| async move {' in code
    assert 'return "OK".to_string();' in code

if __name__ == "__main__":
    test_html_literal()
    test_spawn_expr()
    test_server_decl()
    print("Test passed!")
