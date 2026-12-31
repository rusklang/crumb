//! Crumb's standalone frontend and LLVM backend.
mod constant;
mod diagnostic;
mod dom;
pub mod ir;
mod lexer;
mod llvm;
mod parser;
mod signature;
pub mod syntax;
pub mod types;
mod verify;

pub type Result<T> = std::result::Result<T, String>;
pub use diagnostic::{Diagnostic, DiagnosticKind};
pub use parser::parse;
pub use verify::verify;

/// Parse and verify a single module. No LLVM output is returned on errors.
pub fn compile_detailed(src: &str) -> std::result::Result<String, Vec<Diagnostic>> {
    let parsed = parse(src).map_err(|e| vec![e])?;
    let verified = verify(&parsed)?;
    llvm::emit(&verified).map_err(|e| vec![e])
}

/// Compile a UTF-8 Crumb module to textual LLVM IR, rendering any diagnostics.
pub fn compile(src: &str) -> Result<String> {
    compile_detailed(src).map_err(|errors| {
        errors
            .iter()
            .map(|e| e.render(src))
            .collect::<Vec<_>>()
            .join("\n")
    })
}
