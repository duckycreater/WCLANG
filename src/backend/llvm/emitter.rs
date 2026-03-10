use inkwell::context::Context;
use inkwell::module::Module;

use crate::backend::ast_nodes::*;
use super::codegen_module::CodegenModule;

pub struct LLVMEmitter<'ctx> {
    pub context: &'ctx Context,
    pub module: Module<'ctx>,
}

impl<'ctx> LLVMEmitter<'ctx> {
    pub fn new(context: &'ctx Context, name: &str) -> Self {
        Self {
            context,
            module: context.create_module(name),
        }
    }

    pub fn emit_program(&self, program: &[TopLevelDecl]) {
        let codegen = CodegenModule::new(self.context, &self.module);

        codegen.declare_runtime();
        let mut cg = codegen;
        cg.declare_builtins();
        cg.collect_struct_types(program);
        cg.collect_function_signatures(program);
        cg.emit_functions(program);
    }

    pub fn write_ir(&self, path: &str) {
        self.module.print_to_file(path).unwrap();
    }
}
