use inkwell::{context::Context, module::Module, builder::Builder, values::BasicValueEnum};

pub struct RuntimeDecls<'ctx, 'm> {
    context: &'ctx Context,
    module: &'m Module<'ctx>,
}

impl<'ctx, 'm> RuntimeDecls<'ctx, 'm> {
    pub fn new(context: &'ctx Context, module: &'m Module<'ctx>) -> Self {
        Self { context, module }
    }

    pub fn declare_all(&self) {
        let i8ptr = self.context.i8_type().ptr_type(0.into());
        let i64t = self.context.i64_type();
        let f64t = self.context.f64_type();
        let boolt = self.context.bool_type();

        // declare wc_print
        let ft = self.context.void_type().fn_type(&[i8ptr.into()], false);
        self.module.add_function("wc_print", ft, None);

        // declare wc_strdup
        let ft2 = i8ptr.fn_type(&[i8ptr.into()], false);
        self.module.add_function("wc_strdup", ft2, None);

        // Arrays
        let f_an = i8ptr.fn_type(&[i64t.into()], false);
        self.module.add_function("wc_array_new", f_an, None);
        let f_ai = i8ptr.fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_array_index", f_ai, None);
        let f_ap = self.context.void_type().fn_type(&[i8ptr.into(), i8ptr.into()], false);
        self.module.add_function("wc_array_push", f_ap, None);

        // Maps
        let f_mn = i8ptr.fn_type(&[], false);
        self.module.add_function("wc_map_new", f_mn, None);
        let f_mp = self.context.void_type().fn_type(&[i8ptr.into(), i8ptr.into(), i8ptr.into()], false);
        self.module.add_function("wc_map_put", f_mp, None);
        let f_mg = i8ptr.fn_type(&[i8ptr.into(), i8ptr.into()], false);
        self.module.add_function("wc_map_get", f_mg, None);

        // Exceptions
        let f_tb = self.context.void_type().fn_type(&[], false);
        self.module.add_function("wc_try_begin", f_tb, None);
        let f_te = self.context.void_type().fn_type(&[], false);
        self.module.add_function("wc_try_end", f_te, None);
        let f_th = self.context.void_type().fn_type(&[i8ptr.into()], false);
        self.module.add_function("wc_throw", f_th, None);

        // Try state
        let f_ths = self.context.bool_type().fn_type(&[], false);
        self.module.add_function("wc_try_has_err", f_ths, None);
        let f_tge = i8ptr.fn_type(&[], false);
        self.module.add_function("wc_try_get_err", f_tge, None);

        // Typed arrays (i64)
        let f_i64_an = i8ptr.fn_type(&[i64t.into()], false);
        self.module.add_function("wc_i64_array_new", f_i64_an, None);
        let f_i64_ap = self.context.void_type().fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_i64_array_push", f_i64_ap, None);
        let f_i64_ai = i64t.fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_i64_array_index", f_i64_ai, None);

        // String indexing
        let f_si = self.context.i8_type().fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_string_index", f_si, None);

        // Float arrays
        let f_f64_an = i8ptr.fn_type(&[i64t.into()], false);
        self.module.add_function("wc_f64_array_new", f_f64_an, None);
        let f_f64_ap = self.context.void_type().fn_type(&[i8ptr.into(), f64t.into()], false);
        self.module.add_function("wc_f64_array_push", f_f64_ap, None);
        let f_f64_ai = f64t.fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_f64_array_index", f_f64_ai, None);

        // Bool arrays
        let f_b_an = i8ptr.fn_type(&[i64t.into()], false);
        self.module.add_function("wc_bool_array_new", f_b_an, None);
        let f_b_ap = self.context.void_type().fn_type(&[i8ptr.into(), boolt.into()], false);
        self.module.add_function("wc_bool_array_push", f_b_ap, None);
        let f_b_ai = boolt.fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_bool_array_index", f_b_ai, None);

        // String arrays
        let f_s_an = i8ptr.fn_type(&[i64t.into()], false);
        self.module.add_function("wc_string_array_new", f_s_an, None);
        let f_s_ap = self.context.void_type().fn_type(&[i8ptr.into(), i8ptr.into()], false);
        self.module.add_function("wc_string_array_push", f_s_ap, None);
        let f_s_ai = i8ptr.fn_type(&[i8ptr.into(), i64t.into()], false);
        self.module.add_function("wc_string_array_index", f_s_ai, None);

        // Conversions
        let f_tostr = i8ptr.fn_type(&[i8ptr.into()], false);
        self.module.add_function("wc_to_string", f_tostr, None);

        let f_i64_to_str = i8ptr.fn_type(&[i64t.into()], false);
        self.module.add_function("wc_i64_to_string", f_i64_to_str, None);
        let f_f64_to_str = i8ptr.fn_type(&[f64t.into()], false);
        self.module.add_function("wc_f64_to_string", f_f64_to_str, None);
        let f_bool_to_str = i8ptr.fn_type(&[boolt.into()], false);
        self.module.add_function("wc_bool_to_string", f_bool_to_str, None);
    }

    pub fn string_const(
        &self,
        builder: &Builder<'ctx>,
        text: &str,
    ) -> BasicValueEnum<'ctx> {
        let gv = self.module.add_global(
            self.context.i8_type().array_type((text.len() + 1) as u32),
            None,
            "str",
        );
        gv.set_initializer(&self.context.i8_type().const_array(
            &text.bytes().map(|b| self.context.i8_type().const_int(b as u64, false)).collect::<Vec<_>>()
        ));

        let ptr = builder.build_pointer_cast(
            gv.as_pointer_value(),
            self.context.i8_type().ptr_type(0.into()),
            "strptr",
        );

        ptr.into()
    }
}
