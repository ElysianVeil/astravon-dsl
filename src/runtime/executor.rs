// src/runtime/executor.rs

use std::collections::{HashMap, HashSet};

use crate::runtime::{AVM, OpCode, RuntimeError, RuntimeErrorKind, RuntimeResult, Value};

/// A single active function invocation.
struct CallFrame {
    return_ip: usize,
    stack_base: usize,

    // The first scope contains function parameters and top-level
    // function variables. Additional scopes represent nested blocks.
    scopes: Vec<HashMap<String, Value>>,
}

const MAX_CALL_DEPTH: usize = 1024;
const DEFAULT_MAX_INSTRUCTIONS: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum SetElementKey {
    String(String),
    Int(i64),
    Bool(bool),
    Char(char),
}

fn runtime_error(kind: RuntimeErrorKind, ip: usize, message: impl Into<String>) -> RuntimeError {
    RuntimeError::at(kind, ip, message)
}

fn set_element_key(value: &Value, ip: usize) -> RuntimeResult<SetElementKey> {
    match value {
        Value::Str(value) => Ok(SetElementKey::String(value.clone())),
        Value::Int(value) => Ok(SetElementKey::Int(*value)),
        Value::Bool(value) => Ok(SetElementKey::Bool(*value)),
        Value::Char(value) => Ok(SetElementKey::Char(*value)),

        other => Err(runtime_error(
            RuntimeErrorKind::InvalidCollectionOperation,
            ip,
            format!("Unsupported set element type: {:?}", other),
        )),
    }
}

/// Execute AVM instructions using the default instruction limit.
pub fn execute_with_output(vm: &mut AVM) -> RuntimeResult<String> {
    execute_with_output_and_limit(vm, DEFAULT_MAX_INSTRUCTIONS)
}

/// Execute AVM instructions with a configurable instruction limit.
///
/// The limit counts every executed AVM instruction, including
/// instructions executed repeatedly inside loops and functions.
pub fn execute_with_output_and_limit(vm: &mut AVM, max_instructions: u64) -> RuntimeResult<String> {
    let mut executed_instructions: u64 = 0;
    let mut ip = 0;
    let mut output = String::new();
    let mut call_stack: Vec<CallFrame> = Vec::new();

    while ip < vm.instructions.len() {
        if executed_instructions >= max_instructions {
            return Err(runtime_error(
                RuntimeErrorKind::InstructionLimitExceeded,
                ip,
                format!("Maximum instruction limit ({}) exceeded", max_instructions),
            ));
        }

        executed_instructions += 1;

        let opcode = vm.instructions[ip].opcode.clone();

        // Default behaviour: advance to the next instruction.
        // Jump, Call and Return can override this.
        let mut next_ip = ip + 1;

        match opcode {
            OpCode::Nop => {}

            OpCode::CreateEnum {
                enum_name,
                variant,
                payload_count,
            } => {
                if enum_name.is_empty() || variant.is_empty() {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidEnumValue,
                        ip,
                        format!("Invalid enum value: '{}.{}'", enum_name, variant),
                    ));
                }

                if vm.stack.len() < payload_count {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on CreateEnum: expected {} payload values, found {}",
                            payload_count,
                            vm.stack.len()
                        ),
                    ));
                }

                let mut payload = Vec::with_capacity(payload_count);

                for _ in 0..payload_count {
                    payload.push(pop_value(&mut vm.stack, "CreateEnum", ip)?);
                }

                payload.reverse();

                vm.stack.push(Value::Enum {
                    enum_name,
                    variant,
                    payload,
                });
            }

            // -------------------------------------------------
            // Values
            // -------------------------------------------------
            OpCode::PushInt(value) => vm.stack.push(Value::Int(value)),
            OpCode::PushFloat(value) => vm.stack.push(Value::Float(value)),
            OpCode::PushBool(value) => vm.stack.push(Value::Bool(value)),
            OpCode::PushChar(value) => vm.stack.push(Value::Char(value)),
            OpCode::PushString(value) => vm.stack.push(Value::Str(value)),
            OpCode::PushNull => vm.stack.push(Value::Null),

            OpCode::BuildString(count) => {
                if vm.stack.len() < count {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on BuildString: expected {} values, found {}",
                            count,
                            vm.stack.len()
                        ),
                    ));
                }

                let mut segments = Vec::with_capacity(count);

                for _ in 0..count {
                    segments.push(pop_value(&mut vm.stack, "BuildString", ip)?);
                }

                segments.reverse();

                let mut result = String::new();

                for segment in &segments {
                    result.push_str(&format_value(segment));
                }

                vm.stack.push(Value::Str(result));
            }

            OpCode::CreateArray(count) => {
                if vm.stack.len() < count {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on CreateArray: expected {} values, found {}",
                            count,
                            vm.stack.len()
                        ),
                    ));
                }

                let mut elements = Vec::with_capacity(count);

                for _ in 0..count {
                    elements.push(pop_value(&mut vm.stack, "CreateArray", ip)?);
                }

                elements.reverse();

                if let Some(first) = elements.first() {
                    for element in elements.iter().skip(1) {
                        if !same_value_type(first, element) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "Heterogeneous array elements: {:?} and {:?}",
                                    first, element
                                ),
                            ));
                        }
                    }
                }

                vm.stack.push(Value::Array(elements));
            }

            OpCode::EnumIsVariant { enum_name, variant } => {
                let value = pop_value(&mut vm.stack, "EnumIsVariant", ip)?;

                let matches = match value {
                    Value::Enum {
                        enum_name: actual_enum,
                        variant: actual_variant,
                        ..
                    } => actual_enum == enum_name && actual_variant == variant,

                    _ => false,
                };

                vm.stack.push(Value::Bool(matches));
            }

            OpCode::EnumGetPayload(index) => {
                let value = pop_value(&mut vm.stack, "EnumGetPayload", ip)?;

                match value {
                    Value::Enum {
                        enum_name,
                        variant,
                        payload,
                    } => {
                        let extracted = payload.get(index).cloned().ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::IndexOutOfBounds,
                                ip,
                                format!(
                                    "Enum payload index out of bounds: {}.{} has {} payload values, requested index {}",
                                    enum_name,
                                    variant,
                                    payload.len(),
                                    index
                                ),
                            )
                        })?;

                        vm.stack.push(extracted);
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("EnumGetPayload requires an enum value, found {:?}", other),
                        ));
                    }
                }
            }

            // -------------------------------------------------
            // Maps, sets, tuples and structs
            // -------------------------------------------------
            OpCode::CreateMap(count) => {
                let required = count.checked_mul(2).ok_or_else(|| {
                    runtime_error(
                        RuntimeErrorKind::InvalidRuntimeState,
                        ip,
                        "CreateMap entry count overflow",
                    )
                })?;

                if vm.stack.len() < required {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on CreateMap: expected {} values, found {}",
                            required,
                            vm.stack.len()
                        ),
                    ));
                }

                let mut pairs = Vec::with_capacity(count);

                for _ in 0..count {
                    let value = pop_value(&mut vm.stack, "CreateMap", ip)?;
                    let key = pop_value(&mut vm.stack, "CreateMap", ip)?;
                    pairs.push((key, value));
                }

                pairs.reverse();

                let mut entries: Vec<(Value, Value)> = Vec::with_capacity(count);

                for (key, value) in pairs {
                    if !is_valid_map_key(&key) {
                        return Err(runtime_error(
                            RuntimeErrorKind::InvalidMapKey,
                            ip,
                            format!("Unsupported map key type: {:?}", key),
                        ));
                    }

                    if let Some((first_key, first_value)) = entries.first() {
                        if !same_value_type(first_key, &key) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "Inconsistent map key types: {:?} and {:?}",
                                    first_key, key
                                ),
                            ));
                        }

                        if !same_value_type(first_value, &value) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "Inconsistent map value types: {:?} and {:?}",
                                    first_value, value
                                ),
                            ));
                        }
                    }

                    if let Some(index) = map_key_position(&entries, &key, ip)? {
                        entries[index].1 = value;
                    } else {
                        entries.push((key, value));
                    }
                }

                vm.stack.push(Value::Map { entries });
            }

            OpCode::CreateSet(count) => {
                if vm.stack.len() < count {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on CreateSet: expected {} values, found {}",
                            count,
                            vm.stack.len()
                        ),
                    ));
                }

                let mut elements = Vec::with_capacity(count);

                for _ in 0..count {
                    elements.push(pop_value(&mut vm.stack, "CreateSet", ip)?);
                }

                elements.reverse();

                let mut unique_elements = Vec::with_capacity(count);

                for element in elements {
                    if !is_valid_set_element(&element) {
                        return Err(runtime_error(
                            RuntimeErrorKind::InvalidCollectionOperation,
                            ip,
                            format!("Unsupported set element type: {:?}", element),
                        ));
                    }

                    if let Some(first) = unique_elements.first() {
                        if !same_value_type(first, &element) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "Inconsistent set element types: {:?} and {:?}",
                                    first, element
                                ),
                            ));
                        }
                    }

                    let mut exists = false;

                    for existing in &unique_elements {
                        if values_equal(existing, &element, ip)? {
                            exists = true;
                            break;
                        }
                    }

                    if !exists {
                        unique_elements.push(element);
                    }
                }

                vm.stack.push(Value::Set {
                    elements: unique_elements,
                });
            }

            OpCode::CreateTuple(count) => {
                if vm.stack.len() < count {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on CreateTuple: expected {} values, found {}",
                            count,
                            vm.stack.len()
                        ),
                    ));
                }

                let mut elements = Vec::with_capacity(count);

                for _ in 0..count {
                    elements.push(pop_value(&mut vm.stack, "CreateTuple", ip)?);
                }

                elements.reverse();
                vm.stack.push(Value::Tuple(elements));
            }

            OpCode::CreateStruct { name, fields } => {
                if vm.stack.len() < fields.len() {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Stack underflow on CreateStruct: expected {} values, found {}",
                            fields.len(),
                            vm.stack.len()
                        ),
                    ));
                }

                let mut values = Vec::with_capacity(fields.len());

                for _ in 0..fields.len() {
                    values.push(pop_value(&mut vm.stack, "CreateStruct", ip)?);
                }

                values.reverse();

                let mut record_fields = Vec::with_capacity(fields.len());

                for (field_name, value) in fields.into_iter().zip(values) {
                    if record_fields
                        .iter()
                        .any(|(existing, _)| existing == &field_name)
                    {
                        return Err(runtime_error(
                            RuntimeErrorKind::DuplicateStructField,
                            ip,
                            format!("Duplicate field '{}' in struct '{}'", field_name, name),
                        ));
                    }

                    record_fields.push((field_name, value));
                }

                vm.stack.push(Value::Struct {
                    name,
                    fields: record_fields,
                });
            }

            OpCode::GetField(field_name) => {
                let record = pop_value(&mut vm.stack, "GetField", ip)?;

                match record {
                    Value::Struct { name, fields } => {
                        let value = fields
                            .iter()
                            .find(|(field, _)| field == &field_name)
                            .map(|(_, value)| value.clone())
                            .ok_or_else(|| {
                                runtime_error(
                                    RuntimeErrorKind::MissingStructField,
                                    ip,
                                    format!("Struct '{}' has no field '{}'", name, field_name),
                                )
                            })?;

                        vm.stack.push(value);
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("GetField requires a struct, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::SetField(field_name) => {
                // Stack order: struct, new field value.
                let value = pop_value(&mut vm.stack, "SetField", ip)?;
                let record = pop_value(&mut vm.stack, "SetField", ip)?;

                match record {
                    Value::Struct { name, mut fields } => {
                        let (_, existing_value) = fields
                            .iter_mut()
                            .find(|(field, _)| field == &field_name)
                            .ok_or_else(|| {
                                runtime_error(
                                    RuntimeErrorKind::MissingStructField,
                                    ip,
                                    format!("Struct '{}' has no field '{}'", name, field_name),
                                )
                            })?;

                        *existing_value = value;

                        vm.stack.push(Value::Struct { name, fields });
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("SetField requires a struct, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::ArrayLength => {
                let value = pop_value(&mut vm.stack, "ArrayLength", ip)?;

                let length = match value {
                    Value::Array(elements) | Value::Set { elements } => {
                        i64::try_from(elements.len()).map_err(|_| {
                            runtime_error(
                                RuntimeErrorKind::InvalidRuntimeState,
                                ip,
                                "Collection length exceeds supported integer range",
                            )
                        })?
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("ArrayLength requires an array or set, found {:?}", other),
                        ));
                    }
                };

                vm.stack.push(Value::Int(length));
            }

            OpCode::ArrayGet => {
                // Stack order: collection, index/key.
                let index_value = pop_value(&mut vm.stack, "ArrayGet", ip)?;
                let collection = pop_value(&mut vm.stack, "ArrayGet", ip)?;

                match collection {
                    Value::Array(elements) => {
                        let index = match index_value {
                            Value::Int(index) if index >= 0 => {
                                usize::try_from(index).map_err(|_| {
                                    runtime_error(
                                        RuntimeErrorKind::InvalidIndex,
                                        ip,
                                        "Array index is too large",
                                    )
                                })?
                            }

                            Value::Int(index) => {
                                return Err(runtime_error(
                                    RuntimeErrorKind::InvalidIndex,
                                    ip,
                                    format!("Array index cannot be negative: {}", index),
                                ));
                            }

                            other => {
                                return Err(runtime_error(
                                    RuntimeErrorKind::InvalidIndex,
                                    ip,
                                    format!("Array index must be an integer, found {:?}", other),
                                ));
                            }
                        };

                        let element = elements.get(index).cloned().ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::IndexOutOfBounds,
                                ip,
                                format!(
                                    "Array index out of bounds: index {}, length {}",
                                    index,
                                    elements.len()
                                ),
                            )
                        })?;

                        vm.stack.push(element);
                    }

                    Value::Map { entries } => {
                        if !is_valid_map_key(&index_value) {
                            return Err(runtime_error(
                                RuntimeErrorKind::InvalidMapKey,
                                ip,
                                format!("Unsupported map key type: {:?}", index_value),
                            ));
                        }

                        if let Some((first_key, _)) = entries.first() {
                            if !same_value_type(first_key, &index_value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "Map key type mismatch: expected {:?}, found {:?}",
                                        first_key, index_value
                                    ),
                                ));
                            }
                        }

                        let index =
                            map_key_position(&entries, &index_value, ip)?.ok_or_else(|| {
                                runtime_error(
                                    RuntimeErrorKind::MissingMapKey,
                                    ip,
                                    format!("Map key not found: {:?}", index_value),
                                )
                            })?;

                        vm.stack.push(entries[index].1.clone());
                    }

                    Value::Set { elements } => {
                        let index = match index_value {
                            Value::Int(index) if index >= 0 => {
                                usize::try_from(index).map_err(|_| {
                                    runtime_error(
                                        RuntimeErrorKind::InvalidIndex,
                                        ip,
                                        "Set index is too large",
                                    )
                                })?
                            }

                            Value::Int(index) => {
                                return Err(runtime_error(
                                    RuntimeErrorKind::InvalidIndex,
                                    ip,
                                    format!("Set index cannot be negative: {}", index),
                                ));
                            }

                            other => {
                                return Err(runtime_error(
                                    RuntimeErrorKind::InvalidIndex,
                                    ip,
                                    format!("Set index must be an integer, found {:?}", other),
                                ));
                            }
                        };

                        let element = elements.get(index).cloned().ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::IndexOutOfBounds,
                                ip,
                                format!(
                                    "Set index out of bounds: index {}, length {}",
                                    index,
                                    elements.len()
                                ),
                            )
                        })?;

                        vm.stack.push(element);
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("ArrayGet requires an array, map or set, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::TupleGet(index) => {
                let tuple = pop_value(&mut vm.stack, "TupleGet", ip)?;

                match tuple {
                    Value::Tuple(elements) => {
                        let element = elements.get(index).cloned().ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::IndexOutOfBounds,
                                ip,
                                format!(
                                    "Tuple index out of bounds: index {}, length {}",
                                    index,
                                    elements.len()
                                ),
                            )
                        })?;

                        vm.stack.push(element);
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("TupleGet requires a tuple, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::ArraySet => {
                // Stack order: collection, index/key, value.
                let value = pop_value(&mut vm.stack, "ArraySet", ip)?;
                let index_value = pop_value(&mut vm.stack, "ArraySet", ip)?;
                let collection = pop_value(&mut vm.stack, "ArraySet", ip)?;

                match collection {
                    Value::Array(mut elements) => {
                        let index = match index_value {
                            Value::Int(index) if index >= 0 => {
                                usize::try_from(index).map_err(|_| {
                                    runtime_error(
                                        RuntimeErrorKind::InvalidIndex,
                                        ip,
                                        "Array index is too large",
                                    )
                                })?
                            }

                            Value::Int(index) => {
                                return Err(runtime_error(
                                    RuntimeErrorKind::InvalidIndex,
                                    ip,
                                    format!("Array index cannot be negative: {}", index),
                                ));
                            }

                            other => {
                                return Err(runtime_error(
                                    RuntimeErrorKind::InvalidIndex,
                                    ip,
                                    format!("Array index must be an integer, found {:?}", other),
                                ));
                            }
                        };

                        let length = elements.len();

                        let element = elements.get_mut(index).ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::IndexOutOfBounds,
                                ip,
                                format!(
                                    "Array index out of bounds: index {}, length {}",
                                    index, length
                                ),
                            )
                        })?;

                        if !same_value_type(element, &value) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "ArraySet type mismatch: expected {:?}, found {:?}",
                                    element, value
                                ),
                            ));
                        }

                        *element = value;
                        vm.stack.push(Value::Array(elements));
                    }

                    Value::Map { mut entries } => {
                        if !is_valid_map_key(&index_value) {
                            return Err(runtime_error(
                                RuntimeErrorKind::InvalidMapKey,
                                ip,
                                format!("Unsupported map key type: {:?}", index_value),
                            ));
                        }

                        if let Some((first_key, first_value)) = entries.first() {
                            if !same_value_type(first_key, &index_value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "Map key type mismatch: expected {:?}, found {:?}",
                                        first_key, index_value
                                    ),
                                ));
                            }

                            if !same_value_type(first_value, &value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "Map value type mismatch: expected {:?}, found {:?}",
                                        first_value, value
                                    ),
                                ));
                            }
                        }

                        if let Some(index) = map_key_position(&entries, &index_value, ip)? {
                            entries[index].1 = value;
                        } else {
                            entries.push((index_value, value));
                        }

                        vm.stack.push(Value::Map { entries });
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("ArraySet requires an array or map, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::MapDelete => {
                // Stack order: map, key.
                let key = pop_value(&mut vm.stack, "MapDelete", ip)?;
                let map = pop_value(&mut vm.stack, "MapDelete", ip)?;

                if !is_valid_map_key(&key) {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidMapKey,
                        ip,
                        format!("Unsupported map key type: {:?}", key),
                    ));
                }

                match map {
                    Value::Map { mut entries } => {
                        if let Some((first_key, _)) = entries.first() {
                            if !same_value_type(first_key, &key) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "Map key type mismatch: expected {:?}, found {:?}",
                                        first_key, key
                                    ),
                                ));
                            }
                        }

                        let removed = if let Some(index) = map_key_position(&entries, &key, ip)? {
                            entries.remove(index);
                            true
                        } else {
                            false
                        };

                        vm.stack.push(Value::Map { entries });
                        vm.stack.push(Value::Bool(removed));
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("MapDelete requires a map, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::ArrayPush => {
                let value = pop_value(&mut vm.stack, "ArrayPush", ip)?;
                let array = pop_value(&mut vm.stack, "ArrayPush", ip)?;

                match array {
                    Value::Array(mut elements) => {
                        if let Some(first) = elements.first() {
                            if !same_value_type(first, &value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "ArrayPush type mismatch: expected {:?}, found {:?}",
                                        first, value
                                    ),
                                ));
                            }
                        }

                        elements.push(value);
                        vm.stack.push(Value::Array(elements));
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("ArrayPush requires an array, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::ArrayPop => {
                let array = pop_value(&mut vm.stack, "ArrayPop", ip)?;

                match array {
                    Value::Array(mut elements) => {
                        let value = elements.pop().ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::InvalidCollectionOperation,
                                ip,
                                "Cannot pop from an empty array",
                            )
                        })?;

                        vm.stack.push(Value::Array(elements));
                        vm.stack.push(value);
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("ArrayPop requires an array, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::ArrayContains => {
                // Stack order: collection, value.
                let value = pop_value(&mut vm.stack, "ArrayContains", ip)?;
                let collection = pop_value(&mut vm.stack, "ArrayContains", ip)?;

                match collection {
                    Value::Array(elements) => {
                        let mut found = false;

                        for element in &elements {
                            if values_equal(element, &value, ip)? {
                                found = true;
                                break;
                            }
                        }

                        vm.stack.push(Value::Bool(found));
                    }

                    Value::Set { elements } => {
                        if !is_valid_set_element(&value) {
                            return Err(runtime_error(
                                RuntimeErrorKind::InvalidCollectionOperation,
                                ip,
                                format!("Unsupported set membership value: {:?}", value),
                            ));
                        }

                        if let Some(first) = elements.first() {
                            if !same_value_type(first, &value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "Set membership type mismatch: expected {:?}, found {:?}",
                                        first, value
                                    ),
                                ));
                            }
                        }

                        let mut found = false;

                        for element in &elements {
                            if values_equal(element, &value, ip)? {
                                found = true;
                                break;
                            }
                        }

                        vm.stack.push(Value::Bool(found));
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("ArrayContains requires an array or set, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::SetInsert => {
                // Stack order: set, value.
                let value = pop_value(&mut vm.stack, "SetInsert", ip)?;
                let set = pop_value(&mut vm.stack, "SetInsert", ip)?;

                if !is_valid_set_element(&value) {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidCollectionOperation,
                        ip,
                        format!("Unsupported set insertion value: {:?}", value),
                    ));
                }

                match set {
                    Value::Set { mut elements } => {
                        if let Some(first) = elements.first() {
                            if !same_value_type(first, &value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "SetInsert type mismatch: expected {:?}, found {:?}",
                                        first, value
                                    ),
                                ));
                            }
                        }

                        let key = set_element_key(&value, ip)?;
                        let mut keys = HashSet::with_capacity(elements.len());

                        for element in &elements {
                            keys.insert(set_element_key(element, ip)?);
                        }

                        if keys.insert(key) {
                            elements.push(value);
                        }

                        vm.stack.push(Value::Set { elements });
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("SetInsert requires a set, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::SetRemove => {
                // Stack order: set, value.
                let value = pop_value(&mut vm.stack, "SetRemove", ip)?;
                let set = pop_value(&mut vm.stack, "SetRemove", ip)?;

                if !is_valid_set_element(&value) {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidCollectionOperation,
                        ip,
                        format!("Unsupported set removal value: {:?}", value),
                    ));
                }

                match set {
                    Value::Set { mut elements } => {
                        if let Some(first) = elements.first() {
                            if !same_value_type(first, &value) {
                                return Err(runtime_error(
                                    RuntimeErrorKind::TypeMismatch,
                                    ip,
                                    format!(
                                        "SetRemove type mismatch: expected {:?}, found {:?}",
                                        first, value
                                    ),
                                ));
                            }
                        }

                        let target = set_element_key(&value, ip)?;
                        let mut index = None;

                        for (position, element) in elements.iter().enumerate() {
                            if set_element_key(element, ip)? == target {
                                index = Some(position);
                                break;
                            }
                        }

                        let removed = if let Some(index) = index {
                            elements.remove(index);
                            true
                        } else {
                            false
                        };

                        vm.stack.push(Value::Set { elements });
                        vm.stack.push(Value::Bool(removed));
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("SetRemove requires a set, found {:?}", other),
                        ));
                    }
                }
            }

            OpCode::SetUnion => {
                let (left, right) = pop_binary_operands(&mut vm.stack, "SetUnion", ip)?;

                let (left, right) = match (left, right) {
                    (Value::Set { elements: left }, Value::Set { elements: right }) => {
                        (left, right)
                    }

                    (left, right) => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!(
                                "SetUnion requires two sets, found {:?} and {:?}",
                                left, right
                            ),
                        ));
                    }
                };

                let mut result = left;

                let mut keys: HashSet<SetElementKey> = result
                    .iter()
                    .map(|element| set_element_key(element, ip))
                    .collect::<RuntimeResult<_>>()?;

                for element in right {
                    if let Some(first) = result.first() {
                        if !same_value_type(first, &element) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "SetUnion element type mismatch: {:?} and {:?}",
                                    first, element
                                ),
                            ));
                        }
                    }

                    if keys.insert(set_element_key(&element, ip)?) {
                        result.push(element);
                    }
                }

                vm.stack.push(Value::Set { elements: result });
            }

            OpCode::SetIntersection => {
                let (left, right) = pop_binary_operands(&mut vm.stack, "SetIntersection", ip)?;

                let (left, right) = match (left, right) {
                    (Value::Set { elements: left }, Value::Set { elements: right }) => {
                        (left, right)
                    }

                    (left, right) => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!(
                                "SetIntersection requires two sets, found {:?} and {:?}",
                                left, right
                            ),
                        ));
                    }
                };

                let right_keys: HashSet<SetElementKey> = right
                    .iter()
                    .map(|element| set_element_key(element, ip))
                    .collect::<RuntimeResult<_>>()?;

                let mut result = Vec::new();

                for element in left {
                    if let Some(first) = right.first() {
                        if !same_value_type(first, &element) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "SetIntersection element type mismatch: {:?} and {:?}",
                                    first, element
                                ),
                            ));
                        }
                    }

                    if right_keys.contains(&set_element_key(&element, ip)?) {
                        result.push(element);
                    }
                }

                vm.stack.push(Value::Set { elements: result });
            }

            OpCode::SetDifference => {
                let (left, right) = pop_binary_operands(&mut vm.stack, "SetDifference", ip)?;

                let (left, right) = match (left, right) {
                    (Value::Set { elements: left }, Value::Set { elements: right }) => {
                        (left, right)
                    }

                    (left, right) => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!(
                                "SetDifference requires two sets, found {:?} and {:?}",
                                left, right
                            ),
                        ));
                    }
                };

                let right_keys: HashSet<SetElementKey> = right
                    .iter()
                    .map(|element| set_element_key(element, ip))
                    .collect::<RuntimeResult<_>>()?;

                let mut result = Vec::new();

                for element in left {
                    if let Some(first) = right.first() {
                        if !same_value_type(first, &element) {
                            return Err(runtime_error(
                                RuntimeErrorKind::TypeMismatch,
                                ip,
                                format!(
                                    "SetDifference element type mismatch: {:?} and {:?}",
                                    first, element
                                ),
                            ));
                        }
                    }

                    if !right_keys.contains(&set_element_key(&element, ip)?) {
                        result.push(element);
                    }
                }

                vm.stack.push(Value::Set { elements: result });
            }

            // -------------------------------------------------
            // Variables
            // -------------------------------------------------
            OpCode::DefineVar(name) => {
                let value = pop_value(&mut vm.stack, "DefineVar", ip)?;

                if let Some(frame) = call_stack.last_mut() {
                    let current_scope = frame.scopes.last_mut().ok_or_else(|| {
                        runtime_error(
                            RuntimeErrorKind::ScopeError,
                            ip,
                            "Function has no active scope",
                        )
                    })?;

                    if current_scope.contains_key(&name) {
                        return Err(runtime_error(
                            RuntimeErrorKind::DuplicateVariable,
                            ip,
                            format!("Duplicate local variable '{}'", name),
                        ));
                    }

                    current_scope.insert(name, value);
                } else if let Some(current_scope) = vm.scopes.last_mut() {
                    if current_scope.contains_key(&name) {
                        return Err(runtime_error(
                            RuntimeErrorKind::DuplicateVariable,
                            ip,
                            format!("Duplicate scoped variable '{}'", name),
                        ));
                    }

                    current_scope.insert(name, value);
                } else {
                    if vm.variables.contains_key(&name) {
                        return Err(runtime_error(
                            RuntimeErrorKind::DuplicateVariable,
                            ip,
                            format!("Duplicate global variable '{}'", name),
                        ));
                    }

                    vm.variables.insert(name, value);
                }
            }

            OpCode::StoreVar(name) => {
                let value = pop_value(&mut vm.stack, "StoreVar", ip)?;
                let mut stored = false;

                if let Some(frame) = call_stack.last_mut() {
                    for scope in frame.scopes.iter_mut().rev() {
                        if let Some(existing) = scope.get_mut(&name) {
                            *existing = value.clone();
                            stored = true;
                            break;
                        }
                    }

                    if !stored {
                        if let Some(existing) = vm.variables.get_mut(&name) {
                            *existing = value.clone();
                            stored = true;
                        }
                    }

                    if !stored {
                        let current_scope = frame.scopes.last_mut().ok_or_else(|| {
                            runtime_error(
                                RuntimeErrorKind::ScopeError,
                                ip,
                                "Function has no active scope",
                            )
                        })?;

                        current_scope.insert(name, value);
                    }
                } else {
                    for scope in vm.scopes.iter_mut().rev() {
                        if let Some(existing) = scope.get_mut(&name) {
                            *existing = value.clone();
                            stored = true;
                            break;
                        }
                    }

                    if !stored {
                        if let Some(existing) = vm.variables.get_mut(&name) {
                            *existing = value.clone();
                            stored = true;
                        }
                    }

                    if !stored {
                        if let Some(current_scope) = vm.scopes.last_mut() {
                            current_scope.insert(name, value);
                        } else {
                            vm.variables.insert(name, value);
                        }
                    }
                }
            }

            OpCode::LoadVar(name) => {
                let value = if let Some(frame) = call_stack.last() {
                    frame
                        .scopes
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(&name).cloned())
                } else {
                    vm.scopes
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(&name).cloned())
                }
                .or_else(|| vm.variables.get(&name).cloned())
                .ok_or_else(|| {
                    runtime_error(
                        RuntimeErrorKind::UndefinedVariable,
                        ip,
                        format!("Undefined variable '{}'", name),
                    )
                })?;

                vm.stack.push(value);
            }

            // -------------------------------------------------
            // Control flow
            // -------------------------------------------------
            OpCode::EnterScope => {
                if let Some(frame) = call_stack.last_mut() {
                    frame.scopes.push(HashMap::new());
                } else {
                    vm.scopes.push(HashMap::new());
                }
            }

            OpCode::ExitScope => {
                if let Some(frame) = call_stack.last_mut() {
                    if frame.scopes.len() <= 1 {
                        return Err(runtime_error(
                            RuntimeErrorKind::ScopeError,
                            ip,
                            "Cannot exit the base function scope",
                        ));
                    }

                    frame.scopes.pop();
                } else {
                    vm.scopes.pop().ok_or_else(|| {
                        runtime_error(
                            RuntimeErrorKind::ScopeError,
                            ip,
                            "No active global scope to exit",
                        )
                    })?;
                }
            }

            OpCode::Jump(target) => {
                if target > vm.instructions.len() {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidJumpTarget,
                        ip,
                        format!("Invalid jump target {}", target),
                    ));
                }

                next_ip = target;
            }

            OpCode::JumpIfFalse(target) => {
                if target > vm.instructions.len() {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidJumpTarget,
                        ip,
                        format!("Invalid jump target {}", target),
                    ));
                }

                let condition = pop_value(&mut vm.stack, "JumpIfFalse", ip)?;

                match condition {
                    Value::Bool(false) => next_ip = target,
                    Value::Bool(true) => {}

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!(
                                "JumpIfFalse requires a Boolean condition, found {:?}",
                                other
                            ),
                        ));
                    }
                }
            }

            // -------------------------------------------------
            // Function calls
            // -------------------------------------------------
            OpCode::Call {
                target,
                argument_count,
            } => {
                if target >= vm.instructions.len() {
                    return Err(runtime_error(
                        RuntimeErrorKind::InvalidCallTarget,
                        ip,
                        format!("Invalid function entry point {}", target),
                    ));
                }

                if vm.stack.len() < argument_count {
                    return Err(runtime_error(
                        RuntimeErrorKind::StackUnderflow,
                        ip,
                        format!(
                            "Call requires {} arguments, but the stack contains {} values",
                            argument_count,
                            vm.stack.len()
                        ),
                    ));
                }

                if call_stack.len() >= MAX_CALL_DEPTH {
                    return Err(runtime_error(
                        RuntimeErrorKind::CallDepthExceeded,
                        ip,
                        format!("Maximum function call depth ({}) exceeded", MAX_CALL_DEPTH),
                    ));
                }

                let stack_base = vm.stack.len() - argument_count;

                call_stack.push(CallFrame {
                    return_ip: ip + 1,
                    stack_base,
                    scopes: vec![HashMap::new()],
                });

                next_ip = target;
            }

            OpCode::Return => {
                let frame = call_stack.pop().ok_or_else(|| {
                    runtime_error(
                        RuntimeErrorKind::ReturnOutsideFunction,
                        ip,
                        "Return outside a function",
                    )
                })?;

                if vm.stack.len() <= frame.stack_base {
                    return Err(runtime_error(
                        RuntimeErrorKind::MissingReturnValue,
                        ip,
                        "Function returned without a result",
                    ));
                }

                let return_value = pop_value(&mut vm.stack, "Return", ip)?;

                vm.stack.truncate(frame.stack_base);
                vm.stack.push(return_value);

                next_ip = frame.return_ip;
            }

            OpCode::Pop => {
                pop_value(&mut vm.stack, "Pop", ip)?;
            }

            // -------------------------------------------------
            // Arithmetic
            // -------------------------------------------------
            OpCode::Add => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Add", ip)?;
                vm.stack.push(arithmetic(a, b, Arithmetic::Add, ip)?);
            }

            OpCode::Subtract => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Subtract", ip)?;
                vm.stack.push(arithmetic(a, b, Arithmetic::Subtract, ip)?);
            }

            OpCode::Multiply => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Multiply", ip)?;
                vm.stack.push(arithmetic(a, b, Arithmetic::Multiply, ip)?);
            }

            OpCode::Divide => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Divide", ip)?;
                vm.stack.push(arithmetic(a, b, Arithmetic::Divide, ip)?);
            }

            OpCode::Modulo => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Modulo", ip)?;
                vm.stack.push(arithmetic(a, b, Arithmetic::Modulo, ip)?);
            }

            // -------------------------------------------------
            // Comparisons
            // -------------------------------------------------
            OpCode::Equal => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Equal", ip)?;
                vm.stack.push(Value::Bool(values_equal(&a, &b, ip)?));
            }

            OpCode::NotEqual => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "NotEqual", ip)?;
                vm.stack.push(Value::Bool(!values_equal(&a, &b, ip)?));
            }

            OpCode::LessThan => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "LessThan", ip)?;
                vm.stack
                    .push(Value::Bool(compare_values(&a, &b, Comparison::Less, ip)?));
            }

            OpCode::GreaterThan => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "GreaterThan", ip)?;
                vm.stack.push(Value::Bool(compare_values(
                    &a,
                    &b,
                    Comparison::Greater,
                    ip,
                )?));
            }

            OpCode::LessThanOrEqual => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "LessThanOrEqual", ip)?;
                vm.stack.push(Value::Bool(compare_values(
                    &a,
                    &b,
                    Comparison::LessOrEqual,
                    ip,
                )?));
            }

            OpCode::GreaterThanOrEqual => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "GreaterThanOrEqual", ip)?;
                vm.stack.push(Value::Bool(compare_values(
                    &a,
                    &b,
                    Comparison::GreaterOrEqual,
                    ip,
                )?));
            }

            // -------------------------------------------------
            // Logical operations
            // -------------------------------------------------
            OpCode::And => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "And", ip)?;

                match (a, b) {
                    (Value::Bool(a), Value::Bool(b)) => {
                        vm.stack.push(Value::Bool(a && b));
                    }

                    (a, b) => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("Type error on And: {:?}, {:?}", a, b),
                        ));
                    }
                }
            }

            OpCode::Or => {
                let (a, b) = pop_binary_operands(&mut vm.stack, "Or", ip)?;

                match (a, b) {
                    (Value::Bool(a), Value::Bool(b)) => {
                        vm.stack.push(Value::Bool(a || b));
                    }

                    (a, b) => {
                        return Err(runtime_error(
                            RuntimeErrorKind::TypeMismatch,
                            ip,
                            format!("Type error on Or: {:?}, {:?}", a, b),
                        ));
                    }
                }
            }

            // -------------------------------------------------
            // Unary operations
            // -------------------------------------------------
            OpCode::Negate => {
                let value = pop_value(&mut vm.stack, "Negate", ip)?;

                let result = match value {
                    Value::Int(value) => Value::Int(value.checked_neg().ok_or_else(|| {
                        runtime_error(
                            RuntimeErrorKind::ArithmeticOverflow,
                            ip,
                            "Integer overflow on Negate",
                        )
                    })?),

                    Value::Float(value) => {
                        let result = -value;

                        if !result.is_finite() {
                            return Err(runtime_error(
                                RuntimeErrorKind::NonFiniteFloat,
                                ip,
                                "Negate produced a non-finite floating-point value",
                            ));
                        }

                        Value::Float(result)
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::InvalidOperand,
                            ip,
                            format!("Invalid operand for Negate: {:?}", other),
                        ));
                    }
                };

                vm.stack.push(result);
            }

            OpCode::Not => {
                let value = pop_value(&mut vm.stack, "Not", ip)?;

                match value {
                    Value::Bool(value) => {
                        vm.stack.push(Value::Bool(!value));
                    }

                    other => {
                        return Err(runtime_error(
                            RuntimeErrorKind::InvalidOperand,
                            ip,
                            format!("Invalid operand for Not: {:?}", other),
                        ));
                    }
                }
            }

            // -------------------------------------------------
            // Output
            // -------------------------------------------------
            OpCode::Print => {
                let value = pop_value(&mut vm.stack, "Print", ip)?;

                output.push_str(&format_value(&value));
                output.push('\n');
            }
        }

        ip = next_ip;
    }

    if !call_stack.is_empty() {
        return Err(RuntimeError::new(
            RuntimeErrorKind::InvalidControlFlow,
            None,
            "Execution ended with unfinished function calls",
        ));
    }

    Ok(output)
}

/// Preserve the original console-oriented execute interface.
pub fn execute(vm: &mut AVM, _bytecode: Vec<u8>) -> RuntimeResult<()> {
    let output = execute_with_output(vm)?;
    print!("{}", output);
    Ok(())
}

// -------------------------------------------------------------
// Stack helpers
// -------------------------------------------------------------

fn pop_value(stack: &mut Vec<Value>, operation: &str, ip: usize) -> RuntimeResult<Value> {
    stack.pop().ok_or_else(|| {
        runtime_error(
            RuntimeErrorKind::StackUnderflow,
            ip,
            format!("Stack underflow on {}", operation),
        )
    })
}

fn pop_binary_operands(
    stack: &mut Vec<Value>,
    operation: &str,
    ip: usize,
) -> RuntimeResult<(Value, Value)> {
    if stack.len() < 2 {
        return Err(runtime_error(
            RuntimeErrorKind::StackUnderflow,
            ip,
            format!("Stack underflow on {}", operation),
        ));
    }

    // The length check above guarantees both pops succeed.
    let right = stack.pop().expect("stack length checked");
    let left = stack.pop().expect("stack length checked");

    Ok((left, right))
}

// -------------------------------------------------------------
// Arithmetic
// -------------------------------------------------------------

#[derive(Clone, Copy)]
enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
}

fn arithmetic(a: Value, b: Value, operation: Arithmetic, ip: usize) -> RuntimeResult<Value> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => {
            let result = match operation {
                Arithmetic::Add => a.checked_add(b),
                Arithmetic::Subtract => a.checked_sub(b),
                Arithmetic::Multiply => a.checked_mul(b),

                Arithmetic::Divide => {
                    if b == 0 {
                        return Err(runtime_error(
                            RuntimeErrorKind::DivisionByZero,
                            ip,
                            "Division by zero",
                        ));
                    }

                    a.checked_div(b)
                }

                Arithmetic::Modulo => {
                    if b == 0 {
                        return Err(runtime_error(
                            RuntimeErrorKind::ModuloByZero,
                            ip,
                            "Modulo by zero",
                        ));
                    }

                    a.checked_rem(b)
                }
            };

            result.map(Value::Int).ok_or_else(|| {
                runtime_error(
                    RuntimeErrorKind::ArithmeticOverflow,
                    ip,
                    "Integer arithmetic overflow",
                )
            })
        }

        (Value::Float(a), Value::Float(b)) => {
            let result = match operation {
                Arithmetic::Add => a + b,
                Arithmetic::Subtract => a - b,
                Arithmetic::Multiply => a * b,

                Arithmetic::Divide => {
                    if b == 0.0 {
                        return Err(runtime_error(
                            RuntimeErrorKind::DivisionByZero,
                            ip,
                            "Division by zero",
                        ));
                    }

                    a / b
                }

                Arithmetic::Modulo => {
                    if b == 0.0 {
                        return Err(runtime_error(
                            RuntimeErrorKind::ModuloByZero,
                            ip,
                            "Modulo by zero",
                        ));
                    }

                    a % b
                }
            };

            if !result.is_finite() {
                return Err(runtime_error(
                    RuntimeErrorKind::NonFiniteFloat,
                    ip,
                    "Non-finite floating-point result",
                ));
            }

            Ok(Value::Float(result))
        }

        (Value::Int(a), Value::Float(b)) => {
            arithmetic(Value::Float(a as f64), Value::Float(b), operation, ip)
        }

        (Value::Float(a), Value::Int(b)) => {
            arithmetic(Value::Float(a), Value::Float(b as f64), operation, ip)
        }

        (a, b) => Err(runtime_error(
            RuntimeErrorKind::InvalidOperand,
            ip,
            format!("Invalid arithmetic operands: {:?}, {:?}", a, b),
        )),
    }
}

// -------------------------------------------------------------
// Comparisons
// -------------------------------------------------------------

#[derive(Clone, Copy)]
enum Comparison {
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
}

fn compare_values(a: &Value, b: &Value, operation: Comparison, ip: usize) -> RuntimeResult<bool> {
    let ordering = match (a, b) {
        (Value::Int(a), Value::Int(b)) => a.cmp(b),

        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b).ok_or_else(|| {
            runtime_error(
                RuntimeErrorKind::InvalidOperand,
                ip,
                "Cannot order non-finite floating-point values",
            )
        })?,

        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b).ok_or_else(|| {
            runtime_error(
                RuntimeErrorKind::InvalidOperand,
                ip,
                "Cannot order non-finite floating-point values",
            )
        })?,

        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)).ok_or_else(|| {
            runtime_error(
                RuntimeErrorKind::InvalidOperand,
                ip,
                "Cannot order non-finite floating-point values",
            )
        })?,

        _ => {
            return Err(runtime_error(
                RuntimeErrorKind::InvalidOperand,
                ip,
                format!("Invalid comparison operands: {:?}, {:?}", a, b),
            ));
        }
    };

    Ok(match operation {
        Comparison::Less => ordering.is_lt(),
        Comparison::Greater => ordering.is_gt(),
        Comparison::LessOrEqual => ordering.is_le(),
        Comparison::GreaterOrEqual => ordering.is_ge(),
    })
}

/// Set elements must be immutable primitive values with stable equality.
fn is_valid_set_element(value: &Value) -> bool {
    matches!(
        value,
        Value::Str(_) | Value::Int(_) | Value::Bool(_) | Value::Char(_)
    )
}

/// Map keys must be immutable, hashable primitive values.
fn is_valid_map_key(value: &Value) -> bool {
    matches!(
        value,
        Value::Str(_) | Value::Int(_) | Value::Bool(_) | Value::Char(_)
    )
}

/// Find a map key using the language's value equality rules.
fn map_key_position(
    entries: &[(Value, Value)],
    key: &Value,
    ip: usize,
) -> RuntimeResult<Option<usize>> {
    for (index, (existing_key, _)) in entries.iter().enumerate() {
        if values_equal(existing_key, key, ip)? {
            return Ok(Some(index));
        }
    }

    Ok(None)
}

fn values_equal(a: &Value, b: &Value, ip: usize) -> RuntimeResult<bool> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Ok(a == b),
        (Value::Float(a), Value::Float(b)) => Ok(a == b),
        (Value::Int(a), Value::Float(b)) => Ok((*a as f64) == *b),
        (Value::Float(a), Value::Int(b)) => Ok(*a == (*b as f64)),
        (Value::Bool(a), Value::Bool(b)) => Ok(a == b),
        (Value::Char(a), Value::Char(b)) => Ok(a == b),
        (Value::Str(a), Value::Str(b)) => Ok(a == b),
        (Value::Null, Value::Null) => Ok(true),

        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }

            for (left, right) in a.iter().zip(b.iter()) {
                if !values_equal(left, right, ip)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }

        (Value::Tuple(a), Value::Tuple(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }

            for (left, right) in a.iter().zip(b.iter()) {
                if !values_equal(left, right, ip)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }

        (
            Value::Struct {
                name: left_name,
                fields: left_fields,
            },
            Value::Struct {
                name: right_name,
                fields: right_fields,
            },
        ) => {
            if left_name != right_name || left_fields.len() != right_fields.len() {
                return Ok(false);
            }

            for (field_name, left_value) in left_fields {
                let Some((_, right_value)) = right_fields
                    .iter()
                    .find(|(right_name, _)| right_name.as_str() == field_name.as_str())
                else {
                    return Ok(false);
                };

                if !values_equal(left_value, right_value, ip)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }

        (Value::Map { entries: a }, Value::Map { entries: b }) => {
            if a.len() != b.len() {
                return Ok(false);
            }

            for (left_key, left_value) in a {
                let Some(index) = map_key_position(b, left_key, ip)? else {
                    return Ok(false);
                };

                let right_value = &b[index].1;

                if !values_equal(left_value, right_value, ip)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }

        (Value::Set { elements: a }, Value::Set { elements: b }) => {
            if a.len() != b.len() {
                return Ok(false);
            }

            for left in a {
                let mut found = false;

                for right in b {
                    if values_equal(left, right, ip)? {
                        found = true;
                        break;
                    }
                }

                if !found {
                    return Ok(false);
                }
            }

            Ok(true)
        }

        (
            Value::Enum {
                enum_name: left_enum,
                variant: left_variant,
                payload: left_payload,
            },
            Value::Enum {
                enum_name: right_enum,
                variant: right_variant,
                payload: right_payload,
            },
        ) => {
            if left_enum != right_enum
                || left_variant != right_variant
                || left_payload.len() != right_payload.len()
            {
                return Ok(false);
            }

            for (left, right) in left_payload.iter().zip(right_payload.iter()) {
                if !values_equal(left, right, ip)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }

        _ => Err(runtime_error(
            RuntimeErrorKind::IncompatibleValues,
            ip,
            format!("Cannot compare incompatible values: {:?} and {:?}", a, b),
        )),
    }
}

/// Determine whether two runtime values have the same type.
///
/// Arrays are considered to have the same type when their element
/// types match, regardless of their lengths.
fn same_value_type(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(_), Value::Int(_)) => true,
        (Value::Float(_), Value::Float(_)) => true,
        (Value::Bool(_), Value::Bool(_)) => true,
        (Value::Char(_), Value::Char(_)) => true,
        (Value::Str(_), Value::Str(_)) => true,
        (Value::Null, Value::Null) => true,

        (Value::Array(a), Value::Array(b)) => {
            match (a.first(), b.first()) {
                (Some(a_first), Some(b_first)) => same_value_type(a_first, b_first),

                (None, None) => true,

                // An empty array has no runtime element type to compare.
                _ => false,
            }
        }

        (Value::Tuple(a), Value::Tuple(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(left, right)| same_value_type(left, right))
        }

        (Value::Struct { name: left, .. }, Value::Struct { name: right, .. }) => left == right,

        (Value::Map { entries: a }, Value::Map { entries: b }) => match (a.first(), b.first()) {
            (Some((a_key, a_value)), Some((b_key, b_value))) => {
                same_value_type(a_key, b_key) && same_value_type(a_value, b_value)
            }

            (None, None) => true,

            _ => false,
        },

        (Value::Set { elements: a }, Value::Set { elements: b }) => match (a.first(), b.first()) {
            (Some(a_first), Some(b_first)) => same_value_type(a_first, b_first),
            (None, None) => true,
            _ => false,
        },

        (
            Value::Enum {
                enum_name: left, ..
            },
            Value::Enum {
                enum_name: right, ..
            },
        ) => left == right,

        _ => false,
    }
}

// -------------------------------------------------------------
// Value formatting
// -------------------------------------------------------------

fn format_value(value: &Value) -> String {
    match value {
        Value::Int(value) => value.to_string(),

        Value::Float(value) => value.to_string(),

        Value::Bool(value) => value.to_string(),

        Value::Char(value) => value.to_string(),

        Value::Str(value) => value.clone(),

        Value::Array(elements) => {
            let formatted: Vec<String> = elements.iter().map(format_value).collect();

            format!("[{}]", formatted.join(", "))
        }

        Value::Tuple(elements) => {
            let formatted: Vec<String> = elements.iter().map(format_value).collect();

            format!("({})", formatted.join(", "))
        }

        Value::Struct { name, fields } => {
            let formatted: Vec<String> = fields
                .iter()
                .map(|(field, value)| format!("{}: {}", field, format_value(value)))
                .collect();

            format!("{} {{ {} }}", name, formatted.join(", "))
        }

        Value::Map { entries } => {
            let formatted: Vec<String> = entries
                .iter()
                .map(|(key, value)| {
                    let formatted_key = match key {
                        Value::Str(key) => format!("{:?}", key),
                        other => format_value(other),
                    };

                    format!("{}: {}", formatted_key, format_value(value))
                })
                .collect();

            format!("{{{}}}", formatted.join(", "))
        }

        Value::Set { elements } => {
            let formatted: Vec<String> = elements.iter().map(format_value).collect();

            format!("{{{}}}", formatted.join(", "))
        }

        Value::Enum {
            enum_name,
            variant,
            payload,
        } => {
            if payload.is_empty() {
                format!("{}.{}", enum_name, variant)
            } else {
                let formatted: Vec<String> = payload.iter().map(format_value).collect();

                format!("{}.{}({})", enum_name, variant, formatted.join(", "))
            }
        }

        Value::Null => "null".to_string(),
    }
}
