//! LLVM 21 text emitter for x86-64 Linux.
use crate::{
    ir::*,
    syntax,
    types::{Type, TypeId, Types},
};
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write,
};
mod booleans;
mod calls;
mod ops;

fn unsupported(offset: usize, msg: &str) -> crate::Diagnostic {
    crate::Diagnostic {
        kind: crate::DiagnosticKind::Backend,
        ..crate::Diagnostic::new(offset, msg)
    }
}

pub fn emit(m: &Module) -> Result<String, crate::Diagnostic> {
    let mut e = Emitter {
        types: m.types,
        out: String::new(),
        declarations: BTreeSet::new(),
        counter: 0,
        boolean_types: HashMap::new(),
    };
    e.out.push_str("target datalayout = \"e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128\"\ntarget triple = \"x86_64-pc-linux-gnu\"\n");
    for id in m.types.iter() {
        if let Type::Named(_) = m.types[id] {
            let fields = e.record(m.types.fields(id).unwrap());
            writeln!(e.out, "{} = type {fields}", e.ty(id)).unwrap();
        }
    }
    for g in &m.globals {
        if g.align > MAX_ALIGN {
            return Err(unsupported(
                g.source.offset,
                "global alignment exceeds LLVM limit",
            ));
        }
        let kind = if g.source.constant {
            "constant"
        } else {
            "global"
        };
        let t = e.storage(g.source.ty);
        let init = e.constant(g.source.ty, &g.init);
        writeln!(
            e.out,
            "{} = {kind} {t} {init}, align {}",
            symbol(&g.source.name),
            g.align
        )
        .unwrap();
    }
    // Standalone arithmetic modules do not require libc or heap helpers.
    let mut runtime = false;
    for f in &m.functions {
        for (_, i) in f.insts.iter() {
            if i.source.op == "alloca" && i.align > MAX_ALIGN {
                return Err(unsupported(
                    i.source.offset,
                    "stack alignment exceeds LLVM limit",
                ));
            }
            if i.source.index.is_some_and(|k| k > u32::MAX as u64) {
                return Err(unsupported(
                    i.source.offset,
                    "aggregate index exceeds LLVM limit",
                ));
            }
            runtime |= matches!(
                i.source.op.as_str(),
                "alloc"
                    | "realloc"
                    | "calloc"
                    | "free"
                    | "memset"
                    | "memcpy"
                    | "memmove"
                    | "trap_if"
                    | "trap_unless"
                    | "sdiv"
                    | "udiv"
                    | "srem"
                    | "urem"
            ) || i.source.symbol.as_deref().is_some_and(|name| {
                name.starts_with("@crumb.io.") || name == "@crumb.process.exit"
            });
        }
        runtime |= f
            .blocks
            .iter()
            .any(|(_, b)| b.terminator.as_ref().unwrap().source.op == "trap");
    }
    if runtime {
        e.out.push_str(include_str!("runtime.ll"));
    }
    for f in &m.functions {
        e.function(f)
    }
    for line in e.declarations {
        writeln!(e.out, "{line}").unwrap()
    }
    Ok(e.out)
}
const MAX_ALIGN: u64 = 1 << 32;
fn symbol(name: &str) -> String {
    if name == "@main" {
        name.into()
    } else {
        format!("@crumb.user.{}", &name[1..])
    }
}
fn value(v: ValueId) -> String {
    format!("%v{}", v.0)
}
fn bytes(b: &[u8]) -> String {
    let mut s = String::from("c\"");
    for x in b {
        write!(s, "\\{x:02X}").unwrap()
    }
    s.push('"');
    s
}
struct Emitter<'a> {
    types: &'a Types,
    out: String,
    declarations: BTreeSet<String>,
    counter: u64,
    boolean_types: HashMap<TypeId, bool>,
}
impl Emitter<'_> {
    fn ty(&self, id: TypeId) -> String {
        match &self.types[id] {
            Type::Int(n) => format!("i{n}"),
            Type::Iptr => "i64".into(),
            Type::Ptr => "ptr".into(),
            Type::F32 => "float".into(),
            Type::F64 => "double".into(),
            Type::Array(n, elem) => format!("[{n} x {}]", self.storage(*elem)),
            Type::Struct(fields) => self.record(fields),
            Type::Named(_) => format!("%t{}", id.0),
        }
    }
    // Stored booleans occupy a full byte, including inside aggregates.
    fn storage(&self, t: TypeId) -> String {
        if self.types[t] == Type::Int(1) {
            "i8".into()
        } else {
            self.ty(t)
        }
    }
    fn record(&self, fields: &[TypeId]) -> String {
        format!(
            "{{ {} }}",
            fields
                .iter()
                .map(|&t| self.storage(t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
    fn returns(&self, ts: &[TypeId]) -> String {
        match ts {
            [] => "void".into(),
            [t] => self.ty(*t),
            _ => format!(
                "{{ {} }}",
                ts.iter()
                    .map(|&t| self.ty(t))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
    fn constant(&self, t: TypeId, c: &Constant) -> String {
        match c {
            Constant::Zero => "zeroinitializer".into(),
            Constant::Int(n) => n.to_string(),
            Constant::F32(bits) => format!("bitcast (i32 {bits} to float)"),
            Constant::F64(bits) => format!("bitcast (i64 {bits} to double)"),
            Constant::Address(name) => symbol(name),
            Constant::Bytes(b) => bytes(b),
            Constant::Aggregate(items) => {
                let parts = items
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let e = self.types.element(t, i as u64).unwrap();
                        format!("{} {}", self.storage(e), self.constant(e, c))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                if matches!(self.types[t], Type::Array(..)) {
                    format!("[{parts}]")
                } else {
                    format!("{{ {parts} }}")
                }
            }
        }
    }
    fn arg(&self, a: &Arg) -> String {
        match &a.kind {
            ArgKind::Const(c) => self.constant(a.ty, c),
            ArgKind::Value(id) => value(*id),
        }
    }
    fn typed(&self, a: &Arg) -> String {
        format!("{} {}", self.ty(a.ty), self.arg(a))
    }
    fn line(&mut self, s: impl AsRef<str>) {
        writeln!(self.out, "  {}", s.as_ref()).unwrap()
    }
    fn tmp(&mut self, rhs: String) -> String {
        self.counter += 1;
        let name = format!("%tmp{}", self.counter);
        self.line(format!("{name} = {rhs}"));
        name
    }
    fn declare(&mut self, result: &str, name: &str, args: &str) {
        self.declarations
            .insert(format!("declare {result} @{name}({args})"));
    }
    fn message(&mut self, i: &syntax::Inst, default: &str) -> String {
        let mut text = if let Some(l) = &i.loc {
            format!("{}:{}:{}: ", l.file, l.line, l.column).into_bytes()
        } else {
            vec![]
        };
        text.extend_from_slice(i.message.as_deref().unwrap_or(default.as_bytes()));
        text.push(b'\n');
        self.counter += 1;
        let name = format!("@.msg.{}", self.counter);
        let n = text.len();
        self.declarations.insert(format!(
            "{name} = private unnamed_addr constant [{n} x i8] {}",
            bytes(&text)
        ));
        format!("ptr {name}, i64 {n}")
    }
    fn function(&mut self, f: &Function) {
        let entry = &f.blocks[BlockId(0)];
        let params = entry
            .params
            .iter()
            .map(|&v| format!("{} {}", self.ty(f.values[v].ty), value(v)))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(
            self.out,
            "\ndefine {} {}({params}) {{",
            self.returns(&f.source.sig.returns),
            symbol(&f.source.name)
        )
        .unwrap();
        // Distinct edges from a single predecessor may carry different arguments.
        let mut incoming: HashMap<BlockId, Vec<(String, &Edge)>> = HashMap::new();
        for (b, block) in f.blocks.iter().filter(|(_, x)| x.reachable) {
            for (n, edge) in block.terminator.as_ref().unwrap().edges.iter().enumerate() {
                incoming
                    .entry(edge.target)
                    .or_default()
                    .push((format!("e{}_{n}", b.0), edge));
            }
        }
        for (b, block) in f.blocks.iter().filter(|(_, x)| x.reachable) {
            writeln!(self.out, "b{}:", b.0).unwrap();
            if b.0 != 0 {
                for (n, &v) in block.params.iter().enumerate() {
                    let list = incoming[&b]
                        .iter()
                        .map(|(label, e)| format!("[ {}, %{label} ]", self.arg(&e.args[n])))
                        .collect::<Vec<_>>()
                        .join(", ");
                    self.line(format!(
                        "{} = phi {} {list}",
                        value(v),
                        self.ty(f.values[v].ty)
                    ))
                }
            }
            for &id in &block.insts {
                self.instruction(f, &f.insts[id])
            }
            self.terminator(block.terminator.as_ref().unwrap());
        }
        self.out.push_str("}\n");
    }
    fn terminator(&mut self, i: &Inst) {
        let edge = |n: usize| format!("e{}_{n}", i.block.0);
        match i.source.op.as_str() {
            "br" => self.line(format!("br label %{}", edge(0))),
            "br_if" => self.line(format!(
                "br {}, label %{}, label %{}",
                self.typed(&i.args[0]),
                edge(0),
                edge(1)
            )),
            "switch" => {
                let t = self.ty(i.args[0].ty);
                self.line(format!(
                    "switch {}, label %{} [",
                    self.typed(&i.args[0]),
                    edge(i.cases.len())
                ));
                for (n, k) in i.cases.iter().enumerate() {
                    self.line(format!("  {t} {k}, label %{}", edge(n)))
                }
                self.line("]");
            }
            "ret" => match i.args.as_slice() {
                [] => self.line("ret void"),
                [a] => self.line(format!("ret {}", self.typed(a))),
                args => {
                    let t = self.returns(&args.iter().map(|a| a.ty).collect::<Vec<_>>());
                    let mut last = "poison".to_string();
                    for (n, a) in args.iter().enumerate() {
                        last = self.tmp(format!("insertvalue {t} {last}, {}, {n}", self.typed(a)))
                    }
                    self.line(format!("ret {t} {last}"))
                }
            },
            "trap" => {
                let msg = self.message(i.source, "");
                self.line(format!("call void @rt.check(i1 true, {msg})"));
                self.line("unreachable")
            }
            "unreachable" => self.line("unreachable"),
            _ => unreachable!(),
        }
        for (n, target) in i.edges.iter().enumerate() {
            writeln!(self.out, "{}:\n  br label %b{}", edge(n), target.target.0).unwrap()
        }
    }
}
