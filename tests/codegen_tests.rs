use astravon_dsl::ast::nodes::{
    Expression, Program, SourceLocation, SourceSpan, Spanned, Statement,
};
use astravon_dsl::codegen::llvm_backend;

#[test]
fn test_llvm_ir_generation() {
    let expression_span = SourceSpan::new(SourceLocation::new(1, 7), SourceLocation::new(1, 24));

    let statement_span = SourceSpan::new(SourceLocation::new(1, 1), SourceLocation::new(1, 25));

    let ast = Program {
        module: None,
        imports: Vec::new(),
        statements: vec![Spanned::new(
            Statement::Print(Spanned::new(
                Expression::StringLiteral("Hello Astravon!".to_string()),
                expression_span,
            )),
            statement_span,
        )],
    };

    let ir = llvm_backend::generate_ir(&ast).unwrap();

    assert!(ir.contains("define i32 @main"));
    assert!(ir.contains("Hello Astravon!"));
    assert!(ir.contains("puts"));
}
