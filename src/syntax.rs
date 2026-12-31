//! Parsed module. Names remain unresolved until the entire module is available.
use crate::types::{TypeId, Types};

#[derive(Debug)]
pub struct Module {
    pub types: Types,
    pub globals: Vec<Global>,
    pub functions: Vec<Function>,
}
#[derive(Debug, Clone)]
pub enum Operand {
    Name(String),
    Literal(String),
    Bytes(Vec<u8>),
    Aggregate { array: bool, items: Vec<Operand> },
    Size(TypeId),
    Align(TypeId),
    Offset(TypeId, u64),
}
#[derive(Debug)]
pub struct Global {
    pub offset: usize,
    pub name: String,
    pub constant: bool,
    pub ty: TypeId,
    pub init: Operand,
    pub align: Option<Operand>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub args: Vec<TypeId>,
    pub returns: Vec<TypeId>,
}
#[derive(Debug)]
pub struct Function {
    pub offset: usize,
    pub name: String,
    pub sig: Signature,
    pub blocks: Vec<Block>,
}
#[derive(Debug)]
pub struct Block {
    pub offset: usize,
    pub name: String,
    pub params: Vec<(String, TypeId)>,
    pub instructions: Vec<Inst>,
}
#[derive(Debug)]
pub struct Edge {
    pub target: String,
    pub args: Vec<Operand>,
}
#[derive(Debug, Clone)]
pub struct Location {
    pub file: String,
    pub line: u32,
    pub column: u32,
}
#[derive(Debug, Default)]
pub struct Inst {
    pub offset: usize,
    pub results: Vec<String>,
    pub op: String,
    pub ty: Option<TypeId>,
    pub to: Option<TypeId>,
    pub sig: Option<Signature>,
    pub symbol: Option<String>,
    pub args: Vec<Operand>,
    pub index: Option<u64>,
    pub edges: Vec<Edge>,
    pub cases: Vec<Operand>,
    pub align: Option<Operand>,
    pub src_align: Option<Operand>,
    pub message: Option<Vec<u8>>,
    pub loc: Option<Location>,
}
impl Inst {
    pub fn terminator(&self) -> bool {
        matches!(
            self.op.as_str(),
            "br" | "br_if" | "switch" | "ret" | "trap" | "unreachable"
        )
    }
}
