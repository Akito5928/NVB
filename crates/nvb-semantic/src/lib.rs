//! NVB semantic analysis: name resolution, type checking, null safety.
//!
//! The checker annotates the AST in place: every `Expr` gets its `ty`, calls/members are
//! rewritten into resolved forms (`FuncCall`, `BuiltinCall`, `Index`, ...), and implicit
//! numeric widening is made explicit with `Convert` nodes.
mod builtins;
mod checker;

pub use builtins::{KNOWN_EXCEPTIONS, UNIMPLEMENTED_NAMESPACES};
pub use checker::check;
