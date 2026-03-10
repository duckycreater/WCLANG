use inkwell::targets::{InitializationConfig, Target, TargetMachine, RelocMode, CodeModel, FileType};
use inkwell::OptimizationLevel;
use crate::backend::llvm::emitter::LLVMEmitter;
use crate::backend::ast_nodes::TopLevelDecl;

pub struct Aot;

impl Aot {
    pub fn write_object(decls: &[TopLevelDecl], module_name: &str, out_path: &str) {
        Target::initialize_all(&InitializationConfig::default());
        let context = inkwell::context::Context::create();
        let emitter = LLVMEmitter::new(&context, module_name);
        emitter.emit_program(decls);
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let target = Target::from_triple(&triple).unwrap();
        let tm = target.create_target_machine(&triple, "", "", OptimizationLevel::Aggressive, RelocMode::Default, CodeModel::Default).unwrap();
        tm.write_to_file(&emitter.module, FileType::Object, std::path::Path::new(out_path)).unwrap();
    }
}
