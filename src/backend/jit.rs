use inkwell::execution_engine::{JitFunction, UnsafeFunctionPointer, ExecutionEngine};
use inkwell::OptimizationLevel;
use crate::backend::llvm::emitter::LLVMEmitter;
use crate::backend::ast_nodes::TopLevelDecl;

pub struct Jit;

impl Jit {
    pub fn compile(decls: &[TopLevelDecl], module_name: &str) -> ExecutionEngine<'static> {
        let context: &'static inkwell::context::Context = Box::leak(Box::new(inkwell::context::Context::create()));
        let emitter = LLVMEmitter::new(context, module_name);
        emitter.emit_program(decls);
        let ee = emitter.module.create_jit_execution_engine(OptimizationLevel::Aggressive).unwrap();
        ee
    }

    pub fn get_function<'ctx, T: UnsafeFunctionPointer>(ee: &ExecutionEngine<'ctx>, name: &str) -> Option<JitFunction<'ctx, T>> {
        unsafe { ee.get_function::<T>(name).ok() }
    }
}
