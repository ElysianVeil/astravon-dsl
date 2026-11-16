// src/bytecode/encoder.rs

use crate::runtime::OpCode;

use super::errors::{BytecodeError, BytecodeResult};

const MAGIC: &[u8; 3] = b"AVM";
const VERSION: u8 = 12;

/// Encode AVM instructions into versioned bytecode.
pub fn encode(opcodes: &[OpCode]) -> BytecodeResult<Vec<u8>> {
    let mut bytes = Vec::new();

    // Bytecode header.
    bytes.extend_from_slice(MAGIC);
    bytes.push(VERSION);

    for (instruction_index, opcode) in opcodes.iter().enumerate() {
        match opcode {
            OpCode::Nop => bytes.push(0x00),

            OpCode::PushInt(value) => {
                bytes.push(0x01);
                bytes.extend_from_slice(&value.to_le_bytes());
            }

            OpCode::PushFloat(value) => {
                bytes.push(0x02);
                bytes.extend_from_slice(&value.to_le_bytes());
            }

            OpCode::PushBool(value) => {
                bytes.push(0x03);
                bytes.push(u8::from(*value));
            }

            OpCode::PushChar(value) => {
                bytes.push(0x04);
                bytes.extend_from_slice(&(*value as u32).to_le_bytes());
            }

            OpCode::PushNull => bytes.push(0x05),

            OpCode::PushString(value) => {
                bytes.push(0x06);
                write_string(&mut bytes, value, instruction_index)?;
            }

            OpCode::Print => bytes.push(0x07),
            OpCode::Add => bytes.push(0x08),

            OpCode::LoadVar(name) => {
                bytes.push(0x09);
                write_string(&mut bytes, name, instruction_index)?;
            }

            OpCode::StoreVar(name) => {
                bytes.push(0x0A);
                write_string(&mut bytes, name, instruction_index)?;
            }

            OpCode::Subtract => bytes.push(0x0B),
            OpCode::Multiply => bytes.push(0x0C),
            OpCode::Divide => bytes.push(0x0D),
            OpCode::Modulo => bytes.push(0x0E),

            OpCode::Equal => bytes.push(0x0F),
            OpCode::NotEqual => bytes.push(0x10),
            OpCode::LessThan => bytes.push(0x11),
            OpCode::GreaterThan => bytes.push(0x12),
            OpCode::LessThanOrEqual => bytes.push(0x13),
            OpCode::GreaterThanOrEqual => bytes.push(0x14),

            OpCode::And => bytes.push(0x15),
            OpCode::Or => bytes.push(0x16),

            OpCode::Negate => bytes.push(0x17),
            OpCode::Not => bytes.push(0x18),

            OpCode::BuildString(count) => {
                bytes.push(0x19);
                write_count(
                    &mut bytes,
                    *count,
                    "String segment count",
                    instruction_index,
                )?;
            }

            // Unconditional control flow.
            OpCode::Jump(target) => {
                bytes.push(0x1A);
                write_usize(&mut bytes, *target, "Jump target", instruction_index)?;
            }

            // Function calls.
            OpCode::Call {
                target,
                argument_count,
            } => {
                bytes.push(0x1B);

                write_usize(&mut bytes, *target, "Call target", instruction_index)?;
                write_usize(
                    &mut bytes,
                    *argument_count,
                    "Function argument count",
                    instruction_index,
                )?;
            }

            OpCode::Return => bytes.push(0x1C),
            OpCode::Pop => bytes.push(0x1D),

            // Variable declarations.
            OpCode::DefineVar(name) => {
                bytes.push(0x1E);
                write_string(&mut bytes, name, instruction_index)?;
            }

            // Conditional control flow.
            OpCode::JumpIfFalse(target) => {
                bytes.push(0x1F);
                write_usize(
                    &mut bytes,
                    *target,
                    "Conditional jump target",
                    instruction_index,
                )?;
            }

            OpCode::EnterScope => bytes.push(0x20),
            OpCode::ExitScope => bytes.push(0x21),

            // Arrays.
            OpCode::CreateArray(count) => {
                bytes.push(0x22);
                write_count(&mut bytes, *count, "Array element count", instruction_index)?;
            }

            OpCode::ArrayLength => bytes.push(0x23),
            OpCode::ArrayGet => bytes.push(0x24),
            OpCode::ArraySet => bytes.push(0x25),
            OpCode::ArrayPush => bytes.push(0x26),
            OpCode::ArrayPop => bytes.push(0x27),
            OpCode::ArrayContains => bytes.push(0x28),

            // Tuples.
            OpCode::CreateTuple(count) => {
                bytes.push(0x29);
                write_count(&mut bytes, *count, "Tuple element count", instruction_index)?;
            }

            OpCode::TupleGet(index) => {
                bytes.push(0x2A);
                write_usize(&mut bytes, *index, "Tuple index", instruction_index)?;
            }

            // Structs / records.
            OpCode::CreateStruct { name, fields } => {
                bytes.push(0x2B);

                write_string(&mut bytes, name, instruction_index)?;

                write_count(
                    &mut bytes,
                    fields.len(),
                    "Struct field count",
                    instruction_index,
                )?;

                for field in fields {
                    write_string(&mut bytes, field, instruction_index)?;
                }
            }

            OpCode::GetField(field) => {
                bytes.push(0x2C);
                write_string(&mut bytes, field, instruction_index)?;
            }

            OpCode::SetField(field) => {
                bytes.push(0x2D);
                write_string(&mut bytes, field, instruction_index)?;
            }

            OpCode::CreateMap(count) => {
                bytes.push(0x2E);
                write_count(&mut bytes, *count, "Map entry count", instruction_index)?;
            }

            OpCode::MapDelete => bytes.push(0x2F),

            // Enums.
            OpCode::CreateEnum {
                enum_name,
                variant,
                payload_count,
            } => {
                bytes.push(0x36);

                write_string(&mut bytes, enum_name, instruction_index)?;
                write_string(&mut bytes, variant, instruction_index)?;

                write_usize(
                    &mut bytes,
                    *payload_count,
                    "Enum payload count",
                    instruction_index,
                )?;
            }

            OpCode::EnumIsVariant { enum_name, variant } => {
                bytes.push(0x37);

                write_string(&mut bytes, enum_name, instruction_index)?;
                write_string(&mut bytes, variant, instruction_index)?;
            }

            OpCode::EnumGetPayload(index) => {
                bytes.push(0x38);
                write_usize(&mut bytes, *index, "Enum payload index", instruction_index)?;
            }

            // Sets.
            OpCode::CreateSet(count) => {
                bytes.push(0x30);
                write_count(&mut bytes, *count, "Set element count", instruction_index)?;
            }

            OpCode::SetInsert => bytes.push(0x31),
            OpCode::SetRemove => bytes.push(0x32),
            OpCode::SetUnion => bytes.push(0x33),
            OpCode::SetIntersection => bytes.push(0x34),
            OpCode::SetDifference => bytes.push(0x35),
        }
    }

    Ok(bytes)
}

/// Encode a usize operand as a u32.
fn write_usize(
    bytes: &mut Vec<u8>,
    value: usize,
    description: &str,
    instruction_index: usize,
) -> BytecodeResult<()> {
    let value = u32::try_from(value).map_err(|_| BytecodeError::ValueTooLarge {
        instruction_index,
        description: description.to_string(),
    })?;

    bytes.extend_from_slice(&value.to_le_bytes());

    Ok(())
}

/// Encode a collection count as a u32.
fn write_count(
    bytes: &mut Vec<u8>,
    count: usize,
    description: &str,
    instruction_index: usize,
) -> BytecodeResult<()> {
    write_usize(bytes, count, description, instruction_index)
}

/// Encode a UTF-8 string with a u32 length prefix.
fn write_string(bytes: &mut Vec<u8>, value: &str, instruction_index: usize) -> BytecodeResult<()> {
    let string_bytes = value.as_bytes();

    let length = u32::try_from(string_bytes.len()).map_err(|_| BytecodeError::ValueTooLarge {
        instruction_index,
        description: "String length".to_string(),
    })?;

    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(string_bytes);

    Ok(())
}
