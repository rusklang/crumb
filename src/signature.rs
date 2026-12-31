use crate::{
    Result,
    syntax::{Function, Inst, Module, Signature},
    types::{Type, TypeId, Types},
};
use Type::*;
use std::collections::{HashMap, HashSet};

pub struct Symbols<'a> {
    pub types: &'a Types,
    pub functions: HashMap<String, Signature>,
    pub globals: HashSet<&'a str>,
}

impl Type {
    pub fn bits(&self) -> Option<u32> {
        match self {
            Int(n) => Some(*n),
            Iptr | F64 => Some(64),
            F32 => Some(32),
            _ => None,
        }
    }
    pub fn integer(&self) -> bool {
        matches!(self, Int(_) | Iptr)
    }
    pub fn float(&self) -> bool {
        matches!(self, F32 | F64)
    }
}
impl Types {
    pub fn element(&self, t: TypeId, index: u64) -> Result<TypeId> {
        match self[t] {
            Array(n, e) if index < n => Ok(e),
            _ => self
                .fields(t)
                .and_then(|f| f.get(index as usize))
                .copied()
                .ok_or("invalid aggregate index".into()),
        }
    }
}

fn sig(args: Vec<TypeId>, returns: Vec<TypeId>) -> Signature {
    Signature { args, returns }
}

impl<'a> Symbols<'a> {
    pub fn new(m: &'a Module) -> Self {
        let types = &m.types;
        let mut functions: HashMap<_, _> = m
            .functions
            .iter()
            .map(|f| (f.name.clone(), f.sig.clone()))
            .collect();
        let i32 = types.id(&Int(32));
        let ip = types.id(&Iptr);
        for op in ["read", "write", "write_error"] {
            functions.insert(
                format!("@crumb.io.{op}"),
                sig(vec![types.id(&Ptr), ip], vec![ip, i32]),
            );
        }
        functions.insert("@crumb.io.flush".into(), sig(vec![], vec![i32]));
        functions.insert("@crumb.process.exit".into(), sig(vec![i32], vec![]));
        for (suffix, ty) in [("f32", F32), ("f64", F64)] {
            let t = types.id(&ty);
            for (ops, arity, ret) in [
                (
                    "abs sqrt cbrt floor ceil trunc round roundeven exp exp2 log log2 log10 sin cos tan asin acos atan sinh cosh tanh",
                    1,
                    t,
                ),
                ("copysign pow atan2 hypot", 2, t),
                ("fma", 3, t),
                ("isinf isfinite signbit", 1, types.id(&Int(1))),
            ] {
                for op in ops.split_whitespace() {
                    functions.insert(
                        format!("@crumb.math.{op}.{suffix}"),
                        sig(vec![t; arity], vec![ret]),
                    );
                }
            }
        }
        Self {
            types,
            functions,
            globals: m.globals.iter().map(|g| g.name.as_str()).collect(),
        }
    }
    pub fn ordinary(&self, name: &str) -> bool {
        !name.starts_with("@crumb.") && self.functions.contains_key(name)
    }
    pub fn instruction(&self, f: &Function, inst: &Inst) -> Result<Signature> {
        let ts = self.types;
        let b = ts.id(&Int(1));
        let p = ts.id(&Ptr);
        let ip = ts.id(&Iptr);
        let op = inst.op.as_str();
        let symbol = inst.symbol.as_deref().unwrap_or("");
        let no = vec![];
        let (args, returns) = match op {
            "ret" => (f.sig.returns.clone(), no),
            "br" | "trap" | "unreachable" => (vec![], no),
            "br_if" | "trap_if" | "trap_unless" => (vec![b], no),
            "call" => {
                return self
                    .functions
                    .get(symbol)
                    .cloned()
                    .ok_or_else(|| format!("unknown function '{symbol}'"));
            }
            "call_indirect" => {
                let mut s = inst.sig.clone().unwrap();
                s.args.insert(0, p);
                return Ok(s);
            }
            "funcaddr" if self.ordinary(symbol) => (no, vec![p]),
            "globaladdr" if self.globals.contains(symbol) => (no, vec![p]),
            "funcaddr" | "globaladdr" => return Err(format!("invalid {op} target '{symbol}'")),
            "alloc" | "inttoptr" => (vec![ip], vec![p]),
            "ptrtoint" => (vec![p], vec![ip]),
            "calloc" => (vec![ip, ip], vec![p]),
            "realloc" | "ptradd" | "indexptr" => (vec![p, ip], vec![p]),
            "ptrdiff" => (vec![p, p], vec![ip]),
            "free" => (vec![p], no),
            "alloca" => (no, vec![p]),
            "memcpy" | "memmove" => (vec![p, p, ip], no),
            "memset" => (vec![p, ts.id(&Int(8)), ip], no),
            _ => {
                let t = inst.ty.ok_or("missing operand type")?;
                let ty = &ts[t];
                let int = ty.integer();
                let float = ty.float();
                match op {
                    "switch" if int => (vec![t], no),
                    "load" => (vec![p], vec![t]),
                    "store" => (vec![t, p], no),
                    "select" => (vec![b, t, t], vec![t]),
                    "make" => {
                        let fields = match ty {
                            Array(n, elem) if *n == inst.args.len() as u64 => {
                                vec![*elem; inst.args.len()]
                            }
                            Array(..) => return Err("wrong array element count".into()),
                            _ => ts.fields(t).ok_or("make requires aggregate")?.to_vec(),
                        };
                        (fields, vec![t])
                    }
                    "fieldptr" | "insert" | "extract" => {
                        let e = ts.element(t, inst.index.unwrap())?;
                        match op {
                            "fieldptr" if ts.fields(t).is_some() => (vec![p], vec![p]),
                            "fieldptr" => return Err("fieldptr requires struct".into()),
                            "insert" => (vec![t, e], vec![t]),
                            _ => (vec![t], vec![e]),
                        }
                    }
                    _ if inst.to.is_some() => {
                        let dst = inst.to.unwrap();
                        let d = &ts[dst];
                        let valid = match op {
                            "trunc" => int && d.integer() && ty.bits() >= d.bits(),
                            "sext" | "zext" => int && d.integer() && ty.bits() <= d.bits(),
                            "sitofp" | "uitofp" => int && d.float(),
                            "fptosi" | "fptoui" => float && d.integer(),
                            "fpext" => *ty == F32 && *d == F64,
                            "fptrunc" => *ty == F64 && *d == F32,
                            "bitcast" => ty.bits().is_some() && ty.bits() == d.bits(),
                            _ => false,
                        };
                        if !valid {
                            return Err(format!("invalid {op} from {ty:?} to {d:?}"));
                        }
                        (vec![t], vec![dst])
                    }
                    "eq" | "ne" | "ult" | "ule" | "ugt" | "uge" if int || *ty == Ptr => {
                        (vec![t, t], vec![b])
                    }
                    "slt" | "sle" | "sgt" | "sge" if int => (vec![t, t], vec![b]),
                    "feq" | "fne" | "flt" | "fle" | "fgt" | "fge" if float => (vec![t, t], vec![b]),
                    "isnan" if float => (vec![t], vec![b]),
                    "fneg" if float => (vec![t], vec![t]),
                    "fadd" | "fsub" | "fmul" | "fdiv" | "frem" if float => (vec![t, t], vec![t]),
                    "bswap" if t == b => return Err("bswap requires at least 8 bits".into()),
                    "neg" | "not" | "popcount" | "clz" | "ctz" | "bswap" | "bitreverse" if int => {
                        (vec![t], vec![t])
                    }
                    "add" | "sub" | "mul" | "sdiv" | "udiv" | "srem" | "urem" | "and" | "or"
                    | "xor" | "shl" | "lshr" | "ashr" | "rotl" | "rotr"
                        if int =>
                    {
                        (vec![t, t], vec![t])
                    }
                    _ if int && op.ends_with(".with.overflow") => (vec![t, t], vec![t, b]),
                    _ => return Err(format!("invalid type {ty:?} for {op}")),
                }
            }
        };
        Ok(sig(args, returns))
    }
}
