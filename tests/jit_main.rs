use wc_compiler::backend::ast_nodes::*;
use wc_compiler::backend::jit::Jit;

#[test]
fn jit_main_returns_constant() {
    let func = TopLevelDecl::FuncDecl(FuncDecl {
        exported: false,
        name: "main".to_string(),
        type_params: vec![],
        params: vec![],
        return_type: Some(WCType::Int),
        body: Box::new(Stmt::Block(vec![
            Stmt::Return(Some(Expr::IntLiteral(5))),
        ])),
    });
    let decls = vec![func];
    let ee = Jit::compile(&decls, "wc_test_module");
    unsafe {
        let f = Jit::get_function::<unsafe extern "C" fn() -> i64>(&ee, "main")
            .expect("main function");
        let ret = f.call();
        assert_eq!(ret, 5);
    }
}
