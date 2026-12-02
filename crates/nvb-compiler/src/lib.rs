//! NVB bytecode definition and the AST -> bytecode compiler.
mod bytecode;
mod codegen;

pub use bytecode::*;
pub use codegen::compile;
