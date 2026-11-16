// src/bytecode/mod.rs

pub mod decoder;
pub mod encoder;
pub mod errors;

pub use decoder::decode;
pub use encoder::encode;
pub use errors::{BytecodeError, BytecodeResult};
