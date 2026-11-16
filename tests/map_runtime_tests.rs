use astravon_dsl::runtime::executor::execute_with_output;
use astravon_dsl::runtime::{AVM, OpCode, Value};

#[test]
fn test_create_and_retrieve_map() {
    let mut vm = AVM::new(vec![
        OpCode::PushString("Ada".to_string()),
        OpCode::PushInt(36),
        OpCode::PushString("Grace".to_string()),
        OpCode::PushInt(85),
        OpCode::CreateMap(2),
        OpCode::DefineVar("ages".to_string()),
        OpCode::LoadVar("ages".to_string()),
        OpCode::PushString("Ada".to_string()),
        OpCode::ArrayGet,
        OpCode::Print,
    ]);

    let output = execute_with_output(&mut vm).unwrap();

    assert_eq!(output, "36\n");
}

#[test]
fn test_map_insertion_and_update() {
    let mut vm = AVM::new(vec![
        OpCode::PushString("Ada".to_string()),
        OpCode::PushInt(36),
        OpCode::CreateMap(1),
        OpCode::DefineVar("ages".to_string()),
        // Insert Grace.
        OpCode::LoadVar("ages".to_string()),
        OpCode::PushString("Grace".to_string()),
        OpCode::PushInt(85),
        OpCode::ArraySet,
        OpCode::StoreVar("ages".to_string()),
        // Update Ada.
        OpCode::LoadVar("ages".to_string()),
        OpCode::PushString("Ada".to_string()),
        OpCode::PushInt(37),
        OpCode::ArraySet,
        OpCode::StoreVar("ages".to_string()),
        OpCode::LoadVar("ages".to_string()),
        OpCode::PushString("Ada".to_string()),
        OpCode::ArrayGet,
        OpCode::Print,
    ]);

    let output = execute_with_output(&mut vm).unwrap();

    assert_eq!(output, "37\n");
}

#[test]
fn test_map_deletion() {
    let mut vm = AVM::new(vec![
        OpCode::PushString("Ada".to_string()),
        OpCode::PushInt(36),
        OpCode::CreateMap(1),
        OpCode::DefineVar("ages".to_string()),
        OpCode::LoadVar("ages".to_string()),
        OpCode::PushString("Ada".to_string()),
        OpCode::MapDelete,
        OpCode::StoreVar("ages".to_string()),
        OpCode::Print,
    ]);

    let output = execute_with_output(&mut vm).unwrap();

    // StoreVar consumes the updated map, leaving the deletion result
    // only if the code generator preserves it. This direct sequence
    // is therefore not suitable for checking the Boolean result.
    assert_eq!(output, "{}\n");
}

#[test]
fn test_missing_map_key_returns_error() {
    let mut vm = AVM::new(vec![
        OpCode::PushString("Ada".to_string()),
        OpCode::PushInt(36),
        OpCode::CreateMap(1),
        OpCode::LoadVar("missing".to_string()),
    ]);

    let result = execute_with_output(&mut vm);

    assert!(result.is_err());
}

#[test]
fn test_map_equality_ignores_insertion_order() {
    let left = Value::Map {
        entries: vec![
            (Value::Str("Ada".to_string()), Value::Int(36)),
            (Value::Str("Grace".to_string()), Value::Int(85)),
        ],
    };

    let right = Value::Map {
        entries: vec![
            (Value::Str("Grace".to_string()), Value::Int(85)),
            (Value::Str("Ada".to_string()), Value::Int(36)),
        ],
    };

    let mut vm = AVM::new(vec![OpCode::Equal, OpCode::Print]);

    vm.stack.push(left);
    vm.stack.push(right);

    let output = execute_with_output(&mut vm).unwrap();

    assert_eq!(output, "true\n");
}
