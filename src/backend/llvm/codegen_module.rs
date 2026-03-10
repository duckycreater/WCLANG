use inkwell::{
    context::Context, module::Module, values::FunctionValue, types::{BasicTypeEnum, BasicMetadataTypeEnum},
};
use inkwell::types::BasicType;

use std::collections::HashMap;

use crate::backend::ast_nodes::*;
use super::types::TypeLowerer;
use super::codegen_function::CodegenFunction;
use super::runtime::RuntimeDecls;

pub struct CodegenModule<'ctx, 'm> {
    pub context: &'ctx Context,
    pub module: &'m Module<'ctx>,
    pub types: TypeLowerer<'ctx>,
    pub runtime: RuntimeDecls<'ctx, 'm>,
    pub functions: HashMap<String, FunctionValue<'ctx>>,
}

impl<'ctx, 'm> CodegenModule<'ctx, 'm> {
    pub fn new(context: &'ctx Context, module: &'m Module<'ctx>) -> Self {
        Self {
            context,
            module,
            types: TypeLowerer::new(context),
            runtime: RuntimeDecls::new(context, module),
            functions: HashMap::new(),
        }
    }

    pub fn declare_runtime(&self) {
        self.runtime.declare_all();
    }

    pub fn declare_builtins(&mut self) {
        if let Some(f) = self.module.get_function("wc_print") {
            self.functions.insert("print".to_string(), f);
        }
        if let Some(f) = self.module.get_function("wc_strdup") {
            self.functions.insert("strdup".to_string(), f);
        }
        if let Some(f) = self.module.get_function("wc_to_string") {
            self.functions.insert("to_string".to_string(), f);
        }
    }

    pub fn collect_struct_types(&mut self, decls: &[TopLevelDecl]) {
        for d in decls {
            if let TopLevelDecl::StructDecl(sd) = d {
                self.types.register_struct_decl(&sd.name);
                self.types.define_struct_fields(&sd.name, &sd.fields);
            }
        }
    }

    pub fn collect_function_signatures(&mut self, decls: &[TopLevelDecl]) {
        for d in decls {
            if let TopLevelDecl::FuncDecl(fd) = d {
                // Monomorphization Support: Do not emit generic templates directly.
                // They must be instantiated (monomorphized) by specific passes or calls.
                if !fd.type_params.is_empty() {
                    continue;
                }

                let ret_opt = match &fd.return_type { Some(t) => self.types.lower_return(t), None => None };
                let param_types_bt: Vec<BasicTypeEnum> =
                    fd.params.iter().map(|p| self.types.lower(&p.typ)).collect();
                let param_types: Vec<BasicMetadataTypeEnum> = param_types_bt.iter().map(|t| (*t).into()).collect();

                let fn_type = match ret_opt {
                    None => self.context.void_type().fn_type(&param_types, false),
                    Some(rt) => rt.fn_type(&param_types, false),
                };

                let fn_val = self.module.add_function(&fd.name, fn_type, None);

                // Attribute Handling (@inline, etc.)
                for attr in &fd.attributes {
                    if attr.name == "inline" {
                        let kind_id = inkwell::attributes::Attribute::get_named_enum_kind_id("alwaysinline");
                        let attr_val = self.context.create_enum_attribute(kind_id, 0);
                        fn_val.add_attribute(inkwell::attributes::AttributeLoc::Function, attr_val);
                    }
                }

                self.functions.insert(fd.name.clone(), fn_val);
            }
        }
    }

    pub fn emit_functions(&self, decls: &[TopLevelDecl]) {
        for d in decls {
            if let TopLevelDecl::FuncDecl(fd) = d {
                let fn_val = self.functions[&fd.name];
                let mut cg = CodegenFunction::new(self, fn_val);
                cg.emit_block(&fd.body);
            }
        }
    }
}
