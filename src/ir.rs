//! Verified operands use typed, function-local IDs. Slots are append-only.
pub use crate::constant::Constant;
use crate::{
    syntax,
    types::{TypeId, Types},
};
use std::{
    marker::PhantomData,
    ops::{Index, IndexMut},
};

pub trait Id: Copy {
    fn from_number(i: u32) -> Self;
    fn index(self) -> usize;
}
macro_rules! id {
    ($name:ident) => {
        #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
        pub struct $name(pub u32);
        impl Id for $name {
            fn from_number(i: u32) -> Self {
                Self(i)
            }
            fn index(self) -> usize {
                self.0 as usize
            }
        }
    };
}
id!(BlockId);
id!(InstId);
id!(ValueId);

#[derive(Debug)]
pub struct Arena<I, T> {
    entries: Vec<Option<T>>,
    marker: PhantomData<I>,
}
impl<I, T> Default for Arena<I, T> {
    fn default() -> Self {
        Self {
            entries: vec![],
            marker: PhantomData,
        }
    }
}
impl<I: Id, T> Arena<I, T> {
    pub fn push(&mut self, item: T) -> I {
        let id = I::from_number(self.entries.len().try_into().expect("ID space exhausted"));
        self.entries.push(Some(item));
        id
    }
    pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(n, v)| Some((I::from_number(n as u32), v.as_ref()?)))
    }
    pub fn remove(&mut self, id: I) -> Option<T> {
        self.entries[id.index()].take()
    }
}
impl<I: Id, T> Index<I> for Arena<I, T> {
    type Output = T;
    fn index(&self, i: I) -> &T {
        self.entries[i.index()].as_ref().unwrap()
    }
}
impl<I: Id, T> IndexMut<I> for Arena<I, T> {
    fn index_mut(&mut self, i: I) -> &mut T {
        self.entries[i.index()].as_mut().unwrap()
    }
}

#[derive(Debug)]
pub struct Module<'a> {
    pub types: &'a Types,
    pub globals: Vec<Global<'a>>,
    pub functions: Vec<Function<'a>>,
}
#[derive(Debug)]
pub struct Global<'a> {
    pub source: &'a syntax::Global,
    pub init: Constant,
    pub align: u64,
}
#[derive(Debug)]
pub struct Function<'a> {
    pub source: &'a syntax::Function,
    pub blocks: Arena<BlockId, Block<'a>>,
    pub insts: Arena<InstId, Inst<'a>>,
    pub values: Arena<ValueId, Value>,
}
#[derive(Debug)]
pub struct Block<'a> {
    pub params: Vec<ValueId>,
    pub insts: Vec<InstId>,
    pub terminator: Option<Inst<'a>>,
    pub reachable: bool,
}
#[derive(Debug)]
pub struct Value {
    pub ty: TypeId,
    pub def: ValueDef,
}
#[derive(Debug, Clone, Copy)]
pub enum ValueDef {
    BlockParam(BlockId, u32),
    InstResult(InstId, u32),
}
#[derive(Debug)]
pub struct Arg {
    pub ty: TypeId,
    pub kind: ArgKind,
}
#[derive(Debug)]
pub enum ArgKind {
    Value(ValueId),
    Const(Constant),
}
#[derive(Debug)]
pub struct Edge {
    pub target: BlockId,
    pub args: Vec<Arg>,
}
#[derive(Debug)]
pub struct Inst<'a> {
    pub source: &'a syntax::Inst,
    pub block: BlockId,
    pub position: usize,
    pub args: Vec<Arg>,
    pub results: Vec<ValueId>,
    pub edges: Vec<Edge>,
    pub cases: Vec<u128>,
    pub align: u64,
    pub src_align: u64,
}
