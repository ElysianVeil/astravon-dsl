use crate::ast::nodes::{Expression, Program, SpannedExpression, SpannedStatement, Statement};

use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::targets::{InitializationConfig, Target};
use inkwell::values::BasicValueEnum;

pub struct LLVMBackend<'ctx> {
    context: &'ctx Context,
    module: Module<'ctx>,
    builder: Builder<'ctx>,
}

impl<'ctx> LLVMBackend<'ctx> {
    pub fn new(name: &str, context: &'ctx Context) -> Self {
        let module = context.create_module(name);
        let builder = context.create_builder();

        Self {
            context,
            module,
            builder,
        }
    }

    pub fn compile_program(&mut self, program: &Program) -> Result<(), String> {
        let i32_type = self.context.i32_type();
        let function_type = i32_type.fn_type(&[], false);

        let main_function = self.module.add_function("main", function_type, None);

        let entry_block = self.context.append_basic_block(main_function, "entry");

        self.builder.position_at_end(entry_block);

        for statement in &program.statements {
            self.compile_statement(statement)?;
        }

        self.builder
            .build_return(Some(&i32_type.const_int(0, false)))
            .map_err(|error| format!("Failed to build return instruction: {:?}", error))?;

        Ok(())
    }

    fn compile_statement(&mut self, statement: &SpannedStatement) -> Result<(), String> {
        match &statement.node {
            Statement::Print(expression) => {
                let string_type = self.context.i8_type().ptr_type(0.into());

                let puts_function = self.module.get_function("puts").unwrap_or_else(|| {
                    let puts_type = self
                        .context
                        .i32_type()
                        .fn_type(&[string_type.into()], false);

                    self.module.add_function("puts", puts_type, None)
                });

                let value = self.compile_expression(expression)?;

                self.builder
                    .build_call(puts_function, &[value.into()], "call_puts")
                    .map_err(|error| format!("Failed to build puts call: {:?}", error))?;

                Ok(())
            }

            Statement::Let { .. } | Statement::Assignment { .. } => {
                Err("LLVM variable compilation is not implemented yet".to_string())
            }

            Statement::If { .. } => {
                Err("LLVM conditional compilation is not implemented yet".to_string())
            }

            Statement::While { .. } => {
                Err("LLVM while loop compilation is not implemented yet".to_string())
            }

            Statement::For { .. } => {
                Err("LLVM for loop compilation is not implemented yet".to_string())
            }

            Statement::Break => {
                Err("LLVM break statement compilation is not implemented yet".to_string())
            }

            Statement::Continue => {
                Err("LLVM continue statement compilation is not implemented yet".to_string())
            }

            Statement::IndexAssignment { .. } => {
                Err("LLVM index assignment compilation is not implemented yet".to_string())
            }

            Statement::Function { name, .. } => Err(format!(
                "LLVM function compilation is not implemented yet: {}",
                name
            )),

            Statement::Struct { name, .. } => Err(format!(
                "LLVM struct compilation is not implemented yet: {}",
                name
            )),

            Statement::Enum { name, .. } => Err(format!(
                "LLVM enum compilation is not implemented yet: {}",
                name
            )),

            Statement::FieldAssignment { .. } => {
                Err("LLVM field assignment compilation is not implemented yet".to_string())
            }

            Statement::Return(_) => {
                Err("LLVM return compilation is not implemented yet".to_string())
            }

            Statement::Expression(_) => {
                Err("LLVM expression-statement compilation is not implemented yet".to_string())
            }
        }
    }

    fn compile_expression(
        &mut self,
        expression: &SpannedExpression,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Convert the current primitive expression into printable text.
        let text = match &expression.node {
            Expression::StringLiteral(value) => value.clone(),

            Expression::InterpolatedString(_) => {
                return Err(
                    "LLVM string interpolation compilation is not implemented yet".to_string(),
                );
            }

            Expression::IntegerLiteral(value) => value.to_string(),
            Expression::FloatLiteral(value) => value.to_string(),
            Expression::BooleanLiteral(value) => value.to_string(),
            Expression::CharacterLiteral(value) => value.to_string(),
            Expression::NullLiteral => "null".to_string(),

            Expression::Identifier(name) => {
                return Err(format!(
                    "LLVM variable loading is not implemented: {}",
                    name
                ));
            }

            Expression::Binary { .. } => {
                return Err("LLVM binary expression compilation is not implemented".to_string());
            }

            Expression::Print { .. } => {
                return Err("LLVM print expression compilation is not implemented".to_string());
            }

            Expression::Set { .. } => {
                return Err("LLVM set expression compilation is not implemented".to_string());
            }

            Expression::Unary { .. } => {
                return Err("LLVM unary expression compilation is not implemented".to_string());
            }

            Expression::Array { .. } => {
                return Err("LLVM array expression compilation is not implemented".to_string());
            }

            Expression::Index { .. } => {
                return Err("LLVM array indexing compilation is not implemented".to_string());
            }

            Expression::Match { .. } => {
                return Err("LLVM match expression compilation is not implemented".to_string());
            }

            Expression::Tuple { .. } => {
                return Err("LLVM tuple expression compilation is not implemented".to_string());
            }

            Expression::TupleIndex { .. } => {
                return Err("LLVM tuple indexing compilation is not implemented".to_string());
            }

            Expression::StructLiteral { .. } => {
                return Err("LLVM struct literal compilation is not implemented".to_string());
            }

            Expression::FieldAccess { .. } => {
                return Err("LLVM field access compilation is not implemented".to_string());
            }

            Expression::Map { .. } => {
                return Err("LLVM map expression compilation is not implemented".to_string());
            }

            Expression::Call { name, .. } => {
                return Err(format!(
                    "LLVM function-call compilation is not implemented yet: {}",
                    name
                ));
            }
        };

        use std::sync::atomic::{AtomicUsize, Ordering};

        static COUNTER: AtomicUsize = AtomicUsize::new(0);

        let name = format!("str_{}", COUNTER.fetch_add(1, Ordering::Relaxed));

        let global_string = self
            .builder
            .build_global_string_ptr(&text, &name)
            .map_err(|error| format!("Failed to create global string: {:?}", error))?;

        Ok(global_string.as_pointer_value().into())
    }

    pub fn ir_string(&self) -> String {
        self.module.print_to_string().to_string()
    }

    pub fn write_ir_to_file(&self, path: &str) -> Result<(), String> {
        self.module
            .print_to_file(path)
            .map_err(|error| format!("Failed to write LLVM IR to {}: {:?}", path, error))
    }
}

pub fn initialize_llvm() {
    Target::initialize_native(&InitializationConfig::default())
        .expect("Failed to initialize native LLVM target");
}

/// Generate LLVM Intermediate Representation from an AstravonDSL AST.
pub fn generate_ir(ast: &Program) -> Result<String, String> {
    let context = Context::create();

    let mut backend = LLVMBackend::new("astravon_module", &context);

    backend.compile_program(ast)?;

    Ok(backend.ir_string())
}
