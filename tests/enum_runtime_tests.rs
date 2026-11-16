use astravon_dsl::runtime::{AVM, OpCode, Value, executor};

#[test]
fn test_enum_creation_and_display() {
    let mut vm = AVM::new(vec![
        OpCode::CreateEnum {
            enum_name: "Direction".to_string(),
            variant: "North".to_string(),
            payload_count: 0,
        },
        OpCode::Print,
    ]);

    let output = executor::execute_with_output(&mut vm).unwrap();

    assert_eq!(output, "Direction.North\n");
}

#[test]
fn test_enum_equality() {
    let mut vm = AVM::new(vec![
        OpCode::CreateEnum {
            enum_name: "Direction".to_string(),
            variant: "North".to_string(),
            payload_count: 0,
        },
        OpCode::CreateEnum {
            enum_name: "Direction".to_string(),
            variant: "North".to_string(),
            payload_count: 0,
        },
        OpCode::Equal,
    ]);

    executor::execute_with_output(&mut vm).unwrap();

    assert_eq!(vm.stack, vec![Value::Bool(true)]);
}

#[test]
fn test_enum_variants_are_distinct() {
    let mut vm = AVM::new(vec![
        OpCode::CreateEnum {
            enum_name: "Direction".to_string(),
            variant: "North".to_string(),
            payload_count: 0,
        },
        OpCode::CreateEnum {
            enum_name: "Direction".to_string(),
            variant: "South".to_string(),
            payload_count: 0,
        },
        OpCode::Equal,
    ]);

    executor::execute_with_output(&mut vm).unwrap();

    assert_eq!(vm.stack, vec![Value::Bool(false)]);
}

#[test]
fn test_different_enum_types_are_distinct() {
    let mut vm = AVM::new(vec![
        OpCode::CreateEnum {
            enum_name: "Direction".to_string(),
            variant: "North".to_string(),
            payload_count: 0,
        },
        OpCode::CreateEnum {
            enum_name: "Season".to_string(),
            variant: "North".to_string(),
            payload_count: 0,
        },
        OpCode::Equal,
    ]);

    executor::execute_with_output(&mut vm).unwrap();

    assert_eq!(vm.stack, vec![Value::Bool(false)]);
}
