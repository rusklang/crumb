use crate::{
    Result,
    lexer::{self, Token},
    syntax::*,
    types::{Type, TypeId, Types},
};
use std::collections::{HashMap, HashSet};

pub fn parse(source: &str) -> std::result::Result<Module, crate::Diagnostic> {
    let mut parser = Parser {
        tokens: lexer::lex(source)?,
        pos: 0,
        types: Types::default(),
        depth: 0,
        type_offsets: HashMap::new(),
    };
    let mut module = parser
        .module()
        .map_err(|msg| crate::Diagnostic::syntax(parser.offset(), msg))?;
    module
        .types
        .finish()
        .map_err(|(ty, msg)| crate::Diagnostic::new(parser.type_offsets[&ty], msg))?;
    Ok(module)
}

struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    pos: usize,
    types: Types,
    depth: usize,
    type_offsets: HashMap<TypeId, usize>,
}

impl<'a> Parser<'a> {
    fn offset(&self) -> usize {
        self.tokens[self.pos].offset
    }
    fn peek(&self) -> &'a str {
        self.tokens[self.pos].text
    }
    fn look(&self, n: usize) -> &'a str {
        self.tokens.get(self.pos + n).map_or("", |t| t.text)
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == s {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn want(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(format!("expected '{s}', got '{}'", self.peek()))
        }
    }
    fn take(&mut self) -> Result<&'a str> {
        let s = self.peek();
        if s.is_empty() {
            return Err("unexpected end of input".into());
        }
        self.pos += 1;
        Ok(s)
    }
    fn name(&mut self, prefix: char) -> Result<String> {
        if !self.peek().starts_with(prefix) {
            return Err(format!("expected {prefix} identifier"));
        }
        Ok(self.take()?.into())
    }
    fn number(&mut self) -> Result<u64> {
        let s = self.peek();
        let (digits, radix) = s.strip_prefix("0x").map_or((s, 10), |d| (d, 16));
        let n = u64::from_str_radix(digits, radix)
            .map_err(|_| format!("expected unsigned integer, got '{s}'"))?;
        self.pos += 1;
        Ok(n)
    }
    fn string(&mut self) -> Result<Vec<u8>> {
        let b = lexer::bytes(self.peek())?;
        self.pos += 1;
        Ok(b)
    }
    fn list<T>(
        &mut self,
        end: &str,
        mut parse: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut items = vec![];
        if !self.eat(end) {
            loop {
                items.push(parse(self)?);
                if self.eat(end) {
                    break;
                }
                self.want(",")?;
            }
        }
        Ok(items)
    }
    fn ty(&mut self) -> Result<TypeId> {
        if self.depth >= 128 {
            return Err("type nesting too deep".into());
        }
        self.depth += 1;
        let offset = self.offset();
        let ty = match self.take()? {
            "[" => {
                let n = self.number()?;
                self.want("x")?;
                let t = self.ty()?;
                self.want("]")?;
                Type::Array(n, t)
            }
            "{" => Type::Struct(self.list("}", Self::ty)?),
            s if s.starts_with('$') => Type::Named(s.into()),
            s => Types::builtin(s).ok_or_else(|| format!("unknown type '{s}'"))?,
        };
        self.depth -= 1;
        let id = self.types.intern(ty)?;
        self.type_offsets.entry(id).or_insert(offset);
        Ok(id)
    }
    fn operand(&mut self) -> Result<Operand> {
        if self.depth >= 128 {
            return Err("constant nesting too deep".into());
        }
        self.depth += 1;
        let s = self.peek();
        let v = match s {
            "[" | "{" => {
                self.take()?;
                let array = s == "[";
                Operand::Aggregate {
                    array,
                    items: self.list(if array { "]" } else { "}" }, Self::operand)?,
                }
            }
            "sizeof" | "alignof" | "offsetof" => {
                self.take()?;
                self.want("(")?;
                let ty = self.ty()?;
                let v = match s {
                    "sizeof" => Operand::Size(ty),
                    "alignof" => Operand::Align(ty),
                    _ => {
                        self.want(",")?;
                        Operand::Offset(ty, self.number()?)
                    }
                };
                self.want(")")?;
                v
            }
            _ if s.starts_with('"') => Operand::Bytes(self.string()?),
            _ if s.starts_with(['%', '@']) => Operand::Name(self.take()?.into()),
            _ if self.starts_operand() => Operand::Literal(self.take()?.into()),
            _ => return Err(format!("expected operand, got '{s}'")),
        };
        self.depth -= 1;
        Ok(v)
    }
    fn starts_operand(&self) -> bool {
        let s = self.peek();
        matches!(
            s,
            "zero"
                | "null"
                | "little_endian"
                | "pointer_width"
                | "alignof"
                | "sizeof"
                | "offsetof"
                | "["
                | "{"
        ) || s.starts_with(['%', '@', '"', '-'])
            || s.starts_with(|c: char| c.is_ascii_digit())
    }
    fn params(&mut self) -> Result<Vec<(String, TypeId)>> {
        self.want("(")?;
        self.list(")", |p| {
            let name = p.name('%')?;
            p.want(":")?;
            Ok((name, p.ty()?))
        })
    }
    fn returns(&mut self) -> Result<Vec<TypeId>> {
        if !self.eat("->") {
            return Ok(vec![]);
        }
        if !self.eat("(") {
            return Ok(vec![self.ty()?]);
        }
        let types = self.list(")", Self::ty)?;
        if types.len() < 2 {
            return Err("parenthesized returns require multiple types".into());
        }
        Ok(types)
    }
    fn module(&mut self) -> Result<Module> {
        let mut globals = vec![];
        let mut functions = vec![];
        let mut symbols = HashSet::new();
        while !self.peek().is_empty() {
            let offset = self.offset();
            if self.peek().starts_with('$') {
                let ty = self.ty()?;
                self.want("=")?;
                self.want("type")?;
                self.want("{")?;
                let fields = self.list("}", Self::ty)?;
                if self.types.definitions.insert(ty, fields).is_some() {
                    return Err("duplicate type".into());
                }
                continue;
            }
            let kind = self.take()?;
            let name = self.name('@')?;
            if name.starts_with("@crumb.") || !symbols.insert(name.clone()) {
                return Err(format!("reserved or duplicate name '{name}'"));
            }
            match kind {
                "global" | "const" => {
                    self.want(":")?;
                    let ty = self.ty()?;
                    let init = if self.eat("=") {
                        self.operand()?
                    } else {
                        Operand::Literal("zero".into())
                    };
                    let align = self.alignment("align")?;
                    globals.push(Global {
                        offset,
                        name,
                        constant: kind == "const",
                        ty,
                        init,
                        align,
                    });
                }
                "fn" => functions.push(self.function(offset, name)?),
                _ => return Err(format!("unknown definition '{kind}'")),
            }
        }
        Ok(Module {
            types: std::mem::take(&mut self.types),
            globals,
            functions,
        })
    }
    fn function(&mut self, offset: usize, name: String) -> Result<Function> {
        let params = self.params()?;
        let sig = Signature {
            args: params.iter().map(|p| p.1).collect(),
            returns: self.returns()?,
        };
        let mut entry = Some(params);
        let mut blocks = vec![];
        self.want("{")?;
        while !self.eat("}") {
            let offset = self.offset();
            let name = self.name('^')?;
            let params = if let Some(params) = entry.take() {
                params
            } else if self.peek() == "(" {
                let params = self.params()?;
                if params.is_empty() {
                    return Err("omit empty block parameters".into());
                }
                params
            } else {
                vec![]
            };
            self.want(":")?;
            let mut instructions = vec![];
            while !self.peek().starts_with('^') && self.peek() != "}" {
                instructions.push(self.inst(sig.returns.len())?);
            }
            blocks.push(Block {
                offset,
                name,
                params,
                instructions,
            });
        }
        if blocks.is_empty() {
            return Err("function has no entry block".into());
        }
        Ok(Function {
            offset,
            name,
            sig,
            blocks,
        })
    }
    fn edge(&mut self) -> Result<Edge> {
        let target = self.name('^')?;
        let args = if self.eat("(") {
            let args = self.list(")", Self::operand)?;
            if args.is_empty() {
                return Err("omit empty branch arguments".into());
            }
            args
        } else {
            vec![]
        };
        Ok(Edge { target, args })
    }
    fn option(&mut self, name: &str) -> bool {
        if self.peek() == "," && self.look(1) == name {
            self.pos += 2;
            true
        } else {
            false
        }
    }
    fn alignment(&mut self, name: &str) -> Result<Option<Operand>> {
        if self.option(name) {
            Ok(Some(self.operand()?))
        } else {
            Ok(None)
        }
    }
    fn location_number(&mut self) -> Result<u32> {
        self.want(",")?;
        let n = self.number()?;
        if n == 0 || n > u32::MAX as u64 {
            return Err("source position out of range".into());
        }
        Ok(n as u32)
    }
    fn operands(&mut self, n: usize) -> Result<Vec<Operand>> {
        (0..n)
            .map(|i| {
                if i > 0 {
                    self.want(",")?
                }
                self.operand()
            })
            .collect()
    }
    // An empty make may be followed immediately by a new SSA assignment.
    fn assignment(&self) -> bool {
        let mut i = 0;
        while self.look(i).starts_with('%') || self.look(i) == "_" {
            match self.look(i + 1) {
                "=" => return true,
                "," => i += 2,
                _ => break,
            }
        }
        false
    }
    fn inst(&mut self, returns: usize) -> Result<Inst> {
        let mut ins = Inst {
            offset: self.offset(),
            ..Inst::default()
        };
        if self.peek().starts_with('%') || self.peek() == "_" {
            loop {
                ins.results.push(if self.eat("_") {
                    "_".into()
                } else {
                    self.name('%')?
                });
                if !self.eat(",") {
                    break;
                }
            }
            self.want("=")?;
        }
        let op = self.take()?;
        ins.op = op.into();
        match op {
            "unreachable" => {}
            "ret" => ins.args = self.operands(returns)?,
            "br" => ins.edges.push(self.edge()?),
            "br_if" => {
                ins.args = self.operands(1)?;
                for _ in 0..2 {
                    self.want(",")?;
                    ins.edges.push(self.edge()?)
                }
            }
            "switch" => {
                ins.ty = Some(self.ty()?);
                ins.args = self.operands(1)?;
                self.want("{")?;
                while !self.eat("default") {
                    ins.cases.push(self.operand()?);
                    self.want(":")?;
                    ins.edges.push(self.edge()?);
                    self.want(",")?;
                }
                self.want(":")?;
                ins.edges.push(self.edge()?);
                self.eat(",");
                self.want("}")?;
            }
            "trap" | "trap_if" | "trap_unless" => {
                if op != "trap" {
                    ins.args = self.operands(1)?;
                    self.want(",")?
                }
                ins.message = Some(self.string()?);
            }
            "call" | "call_indirect" => {
                if op == "call" {
                    ins.symbol = Some(self.name('@')?)
                } else {
                    self.want("(")?;
                    ins.sig = Some(Signature {
                        args: self.list(")", Self::ty)?,
                        returns: self.returns()?,
                    });
                    ins.args.push(self.operand()?);
                }
                self.want("(")?;
                ins.args.extend(self.list(")", Self::operand)?);
            }
            "globaladdr" | "funcaddr" => ins.symbol = Some(self.name('@')?),
            "alloc" | "free" | "ptrtoint" | "inttoptr" => ins.args = self.operands(1)?,
            "calloc" | "realloc" | "ptradd" | "ptrdiff" => ins.args = self.operands(2)?,
            "memcpy" | "memmove" | "memset" => ins.args = self.operands(3)?,
            "alloca" => ins.ty = Some(self.ty()?),
            "load" | "indexptr" | "fieldptr" | "insert" | "extract" => {
                ins.ty = Some(self.ty()?);
                if !matches!(op, "insert" | "extract") {
                    self.want(",")?
                }
                ins.args = self.operands(if op == "indexptr" { 2 } else { 1 })?;
                if matches!(op, "fieldptr" | "extract" | "insert") {
                    self.want(",")?;
                    ins.index = Some(self.number()?);
                    if op == "insert" {
                        self.want(",")?;
                        ins.args.push(self.operand()?)
                    }
                }
            }
            "make" => {
                ins.ty = Some(self.ty()?);
                if self.starts_operand() && !self.assignment() {
                    ins.args.push(self.operand()?);
                    while self.peek() == "," && self.look(1) != "loc" {
                        self.want(",")?;
                        ins.args.push(self.operand()?);
                    }
                }
            }
            "trunc" | "zext" | "sext" | "sitofp" | "uitofp" | "fptosi" | "fptoui" | "fpext"
            | "fptrunc" | "bitcast" => {
                ins.ty = Some(self.ty()?);
                ins.args = self.operands(1)?;
                self.want("to")?;
                ins.to = Some(self.ty()?);
            }
            _ => {
                let count = match op {
                    "select" => 3,
                    "not" | "neg" | "popcount" | "clz" | "ctz" | "bswap" | "bitreverse"
                    | "fneg" | "isnan" => 1,
                    "store" | "add" | "sub" | "mul" | "sdiv" | "udiv" | "srem" | "urem" | "and"
                    | "or" | "xor" | "shl" | "lshr" | "ashr" | "rotl" | "rotr" | "eq" | "ne"
                    | "slt" | "sle" | "sgt" | "sge" | "ult" | "ule" | "ugt" | "uge"
                    | "sadd.with.overflow" | "ssub.with.overflow" | "smul.with.overflow"
                    | "uadd.with.overflow" | "usub.with.overflow" | "umul.with.overflow"
                    | "fadd" | "fsub" | "fmul" | "fdiv" | "frem" | "feq" | "fne" | "flt"
                    | "fle" | "fgt" | "fge" => 2,
                    _ => {
                        self.pos -= 1;
                        return Err(format!("unknown instruction '{op}'"));
                    }
                };
                ins.ty = Some(self.ty()?);
                ins.args = self.operands(count)?;
            }
        }
        match op {
            "memcpy" | "memmove" => {
                ins.align = self.alignment("dst_align")?;
                ins.src_align = self.alignment("src_align")?
            }
            "alloc" | "calloc" | "realloc" | "alloca" | "load" | "store" | "memset" => {
                ins.align = self.alignment("align")?
            }
            _ => {}
        }
        if matches!(op, "alloc" | "calloc" | "realloc") && self.option("on_fail") {
            ins.message = Some(self.string()?)
        }
        if self.option("loc") {
            ins.loc = Some(Location {
                file: String::from_utf8(self.string()?).map_err(|_| "invalid source filename")?,
                line: self.location_number()?,
                column: self.location_number()?,
            });
        }
        Ok(ins)
    }
}
