// src/bytecode/decoder.rs

use crate::runtime::OpCode;

use super::errors::{BytecodeError, BytecodeResult};

const MAGIC: &[u8; 3] = b"AVM";
const VERSION: u8 = 12;

/// Decode versioned AVM bytecode into instructions.
pub fn decode(bytes: &[u8]) -> BytecodeResult<Vec<OpCode>> {
    if bytes.len() < 4 {
        return Err(BytecodeError::BytecodeTooShort {
            actual_length: bytes.len(),
        });
    }

    if &bytes[0..3] != MAGIC {
        return Err(BytecodeError::InvalidMagic);
    }

    if bytes[3] != VERSION {
        return Err(BytecodeError::UnsupportedVersion {
            found: bytes[3],
            expected: VERSION,
        });
    }

    let mut instructions = Vec::new();
    let mut position = 4;

    while position < bytes.len() {
        let opcode_offset = position;
        let opcode = read_u8(bytes, &mut position)?;

        let instruction = match opcode {
            0x00 => OpCode::Nop,

            0x01 => OpCode::PushInt(read_i64(bytes, &mut position)?),

            0x02 => OpCode::PushFloat(read_f64(bytes, &mut position)?),

            0x03 => {
                let operand_offset = position;
                let value = read_u8(bytes, &mut position)?;

                match value {
                    0 => OpCode::PushBool(false),
                    1 => OpCode::PushBool(true),
                    _ => {
                        return Err(BytecodeError::InvalidBoolean {
                            offset: operand_offset,
                            value,
                        });
                    }
                }
            }

            0x04 => {
                let operand_offset = position;
                let value = read_u32(bytes, &mut position)?;

                let character =
                    char::from_u32(value).ok_or(BytecodeError::InvalidUnicodeScalar {
                        offset: operand_offset,
                        value,
                    })?;

                OpCode::PushChar(character)
            }

            0x05 => OpCode::PushNull,

            0x06 => OpCode::PushString(read_string(bytes, &mut position)?),

            0x07 => OpCode::Print,
            0x08 => OpCode::Add,

            0x09 => OpCode::LoadVar(read_string(bytes, &mut position)?),
            0x0A => OpCode::StoreVar(read_string(bytes, &mut position)?),

            0x0B => OpCode::Subtract,
            0x0C => OpCode::Multiply,
            0x0D => OpCode::Divide,
            0x0E => OpCode::Modulo,

            0x0F => OpCode::Equal,
            0x10 => OpCode::NotEqual,
            0x11 => OpCode::LessThan,
            0x12 => OpCode::GreaterThan,
            0x13 => OpCode::LessThanOrEqual,
            0x14 => OpCode::GreaterThanOrEqual,

            0x15 => OpCode::And,
            0x16 => OpCode::Or,

            0x17 => OpCode::Negate,
            0x18 => OpCode::Not,

            0x19 => {
                let count = read_u32(bytes, &mut position)? as usize;
                OpCode::BuildString(count)
            }

            // Unconditional control flow.
            0x1A => {
                let target = read_u32(bytes, &mut position)? as usize;
                OpCode::Jump(target)
            }

            // Function calls.
            0x1B => {
                let target = read_u32(bytes, &mut position)? as usize;
                let argument_count = read_u32(bytes, &mut position)? as usize;

                OpCode::Call {
                    target,
                    argument_count,
                }
            }

            0x1C => OpCode::Return,
            0x1D => OpCode::Pop,

            // Variable declarations.
            0x1E => OpCode::DefineVar(read_string(bytes, &mut position)?),

            // Conditional control flow.
            0x1F => {
                let target = read_u32(bytes, &mut position)? as usize;
                OpCode::JumpIfFalse(target)
            }

            0x20 => OpCode::EnterScope,
            0x21 => OpCode::ExitScope,

            // Arrays.
            0x22 => {
                let count = read_u32(bytes, &mut position)? as usize;
                OpCode::CreateArray(count)
            }

            0x23 => OpCode::ArrayLength,
            0x24 => OpCode::ArrayGet,
            0x25 => OpCode::ArraySet,
            0x26 => OpCode::ArrayPush,
            0x27 => OpCode::ArrayPop,
            0x28 => OpCode::ArrayContains,

            // Tuples.
            0x29 => {
                let count = read_u32(bytes, &mut position)? as usize;
                OpCode::CreateTuple(count)
            }

            0x2A => {
                let index = read_u32(bytes, &mut position)? as usize;
                OpCode::TupleGet(index)
            }

            // Structs / records.
            0x2B => {
                let name = read_string(bytes, &mut position)?;
                let field_count = read_u32(bytes, &mut position)? as usize;

                let mut fields = Vec::with_capacity(field_count);

                for _ in 0..field_count {
                    fields.push(read_string(bytes, &mut position)?);
                }

                OpCode::CreateStruct { name, fields }
            }

            0x2C => {
                let field_name = read_string(bytes, &mut position)?;
                OpCode::GetField(field_name)
            }

            0x2D => {
                let field_name = read_string(bytes, &mut position)?;
                OpCode::SetField(field_name)
            }

            // Maps.
            0x2E => {
                let count = read_u32(bytes, &mut position)? as usize;
                OpCode::CreateMap(count)
            }

            0x2F => OpCode::MapDelete,

            // Sets.
            0x30 => {
                let count = read_u32(bytes, &mut position)? as usize;
                OpCode::CreateSet(count)
            }

            0x31 => OpCode::SetInsert,
            0x32 => OpCode::SetRemove,
            0x33 => OpCode::SetUnion,
            0x34 => OpCode::SetIntersection,
            0x35 => OpCode::SetDifference,

            // Enums.
            0x36 => {
                let enum_name = read_string(bytes, &mut position)?;
                let variant = read_string(bytes, &mut position)?;
                let payload_count = read_u32(bytes, &mut position)? as usize;

                OpCode::CreateEnum {
                    enum_name,
                    variant,
                    payload_count,
                }
            }

            0x37 => {
                let enum_name = read_string(bytes, &mut position)?;
                let variant = read_string(bytes, &mut position)?;

                OpCode::EnumIsVariant { enum_name, variant }
            }

            0x38 => {
                let index = read_u32(bytes, &mut position)? as usize;
                OpCode::EnumGetPayload(index)
            }

            unknown => {
                return Err(BytecodeError::UnknownOpcode {
                    offset: opcode_offset,
                    opcode: unknown,
                });
            }
        };

        instructions.push(instruction);
    }

    Ok(instructions)
}

// -------------------------------------------------------------
// Binary reading helpers
// -------------------------------------------------------------

fn read_u8(bytes: &[u8], position: &mut usize) -> BytecodeResult<u8> {
    let offset = *position;

    let value = *bytes.get(offset).ok_or(BytecodeError::UnexpectedEnd {
        offset,
        expected: "u8",
    })?;

    *position += 1;

    Ok(value)
}

fn read_u32(bytes: &[u8], position: &mut usize) -> BytecodeResult<u32> {
    let offset = *position;
    let data = read_bytes(bytes, position, 4)?;

    let array: [u8; 4] = data.try_into().map_err(|_| BytecodeError::InvalidOperand {
        offset,
        operand: "u32",
    })?;

    Ok(u32::from_le_bytes(array))
}

fn read_i64(bytes: &[u8], position: &mut usize) -> BytecodeResult<i64> {
    let offset = *position;
    let data = read_bytes(bytes, position, 8)?;

    let array: [u8; 8] = data.try_into().map_err(|_| BytecodeError::InvalidOperand {
        offset,
        operand: "i64",
    })?;

    Ok(i64::from_le_bytes(array))
}

fn read_f64(bytes: &[u8], position: &mut usize) -> BytecodeResult<f64> {
    let offset = *position;
    let data = read_bytes(bytes, position, 8)?;

    let array: [u8; 8] = data.try_into().map_err(|_| BytecodeError::InvalidOperand {
        offset,
        operand: "f64",
    })?;

    Ok(f64::from_le_bytes(array))
}

fn read_bytes<'a>(
    bytes: &'a [u8],
    position: &mut usize,
    length: usize,
) -> BytecodeResult<&'a [u8]> {
    let offset = *position;

    let end = position
        .checked_add(length)
        .ok_or(BytecodeError::PositionOverflow { offset })?;

    let data = bytes.get(offset..end).ok_or(BytecodeError::UnexpectedEnd {
        offset,
        expected: "operand bytes",
    })?;

    *position = end;

    Ok(data)
}

fn read_string(bytes: &[u8], position: &mut usize) -> BytecodeResult<String> {
    let length = read_u32(bytes, position)? as usize;
    let string_offset = *position;
    let data = read_bytes(bytes, position, length)?;

    String::from_utf8(data.to_vec()).map_err(|_| BytecodeError::InvalidUtf8 {
        offset: string_offset,
    })
}
