use astravon_dsl::ast::nodes::{Expression, MatchPattern, Statement};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;

#[test]
fn test_parse_enum_declaration() {
    let source = r#"
        enum Status {
            Pending,
            Active,
            Completed,
            Failed
        }
    "#;

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    assert_eq!(program.statements.len(), 1);

    match &program.statements[0].node {
        Statement::Enum { name, variants, .. } => {
            assert_eq!(name, "Status");

            assert_eq!(
                variants
                    .iter()
                    .map(|variant| variant.node.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["Pending", "Active", "Completed", "Failed"]
            );
        }

        other => panic!("Expected enum declaration, found {:?}", other),
    }
}

#[test]
fn test_parse_enum_variant_in_match() {
    let source = r#"
        enum Status {
            Pending,
            Active
        }

        let status = Status.Active;

        let message = match status {
            Status.Pending => "Waiting",
            Status.Active => "Running",
            _ => "Unknown"
        };
    "#;

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    assert_eq!(program.statements.len(), 3);

    match &program.statements[2].node {
        Statement::Let { initializer, .. } => match &initializer.node {
            Expression::Match { arms, .. } => {
                assert!(matches!(
                    &arms[0].node.pattern.node,
                    MatchPattern::EnumVariant {
                        enum_name,
                        variant,
                        ..
                    } if enum_name.as_deref() == Some("Status")
                        && variant == "Pending"
                ));

                assert!(matches!(
                    &arms[1].node.pattern.node,
                    MatchPattern::EnumVariant {
                        enum_name,
                        variant,
                        ..
                    } if enum_name.as_deref() == Some("Status")
                        && variant == "Active"
                ));

                assert!(matches!(&arms[2].node.pattern.node, MatchPattern::Wildcard));
            }

            other => panic!("Expected match expression, found {:?}", other),
        },

        other => panic!("Expected let statement, found {:?}", other),
    }
}
