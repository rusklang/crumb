use crate::{
    Result,
    dom::Dominators,
    ir::*,
    signature::Symbols,
    syntax::{self, Operand},
    types::{Type, TypeId},
};
use std::collections::{HashMap, HashSet};

use crate::Diagnostic;

pub fn verify(m: &syntax::Module) -> std::result::Result<Module<'_>, Vec<Diagnostic>> {
    let symbols = Symbols::new(m);
    let mut errors = vec![];
    let mut globals = vec![];
    let mut functions = vec![];
    for g in &m.globals {
        let init = symbols.constant(g.ty, &g.init);
        let align = symbols.alignment(g.align.as_ref(), m.types.layout(g.ty).align);
        match (init, align) {
            (Ok(init), Ok(align)) => globals.push(Global {
                source: g,
                init,
                align,
            }),
            (Err(e), _) | (_, Err(e)) => errors.push(Diagnostic::new(g.offset, e)),
        }
    }
    for f in &m.functions {
        if f.name == "@main"
            && (!f.sig.args.is_empty() || f.sig.returns != [m.types.id(&Type::Int(32))])
        {
            errors.push(Diagnostic::new(f.offset, "expected fn @main() -> i32"))
        }
        if f.blocks.is_empty() {
            errors.push(Diagnostic::new(f.offset, "missing entry"));
            continue;
        }
        let mut ctx = Checker {
            symbols: &symbols,
            labels: HashMap::new(),
            names: HashMap::new(),
            errors: &mut errors,
            fun: Function {
                source: f,
                blocks: Arena::default(),
                insts: Arena::default(),
                values: Arena::default(),
            },
        };
        ctx.check();
        functions.push(ctx.fun)
    }
    if errors.is_empty() {
        Ok(Module {
            types: &m.types,
            globals,
            functions,
        })
    } else {
        Err(errors)
    }
}

struct Checker<'a, 'b> {
    symbols: &'b Symbols<'a>,
    labels: HashMap<&'a str, BlockId>,
    names: HashMap<&'a str, Option<ValueId>>,
    errors: &'b mut Vec<Diagnostic>,
    fun: Function<'a>,
}

impl<'a> Checker<'a, '_> {
    fn define(&mut self, name: &'a str, id: Option<ValueId>, offset: usize) {
        if name != "_" && self.names.insert(name, id).is_some() {
            self.errors.push(Diagnostic::new(
                offset,
                format!("duplicate SSA name '{name}'"),
            ))
        }
    }
    fn check(&mut self) {
        let f = self.fun.source;
        // Pass 1: establish block and value identities independent of textual order.
        let mut pending = vec![];
        for b in &f.blocks {
            let block = self.fun.blocks.push(Block {
                params: vec![],
                insts: vec![],
                terminator: None,
                reachable: false,
            });
            if self.labels.insert(&b.name, block).is_some() {
                self.errors.push(Diagnostic::new(
                    b.offset,
                    format!("duplicate block '{}'", b.name),
                ))
            }
            for (n, (name, ty)) in b.params.iter().enumerate() {
                let id = self.fun.values.push(Value {
                    ty: *ty,
                    def: ValueDef::BlockParam(block, n as u32),
                });
                self.fun.blocks[block].params.push(id);
                self.define(name, Some(id), b.offset)
            }
            if !b.instructions.last().is_some_and(syntax::Inst::terminator) {
                self.errors.push(Diagnostic::new(
                    b.offset,
                    format!("missing terminator in {}", b.name),
                ))
            }
            for (position, i) in b.instructions.iter().enumerate() {
                if i.terminator() && position + 1 != b.instructions.len() {
                    self.errors
                        .push(Diagnostic::at(i, "terminator must be last"))
                }
                if i.op == "alloca" && block.0 != 0 {
                    self.errors
                        .push(Diagnostic::at(i, "alloca outside entry block"))
                }
                if i.symbol.as_deref() == Some("@crumb.process.exit")
                    && !b
                        .instructions
                        .get(position + 1)
                        .is_some_and(|next| next.op == "unreachable")
                {
                    self.errors
                        .push(Diagnostic::at(i, "exit must be followed by unreachable"))
                }
                let sig = match self.symbols.instruction(f, i) {
                    Ok(s) => s,
                    Err(e) => {
                        self.errors.push(Diagnostic::at(i, e));
                        for name in &i.results {
                            self.define(name, None, i.offset)
                        }
                        continue;
                    }
                };
                if !i.results.is_empty() && i.results.len() != sig.returns.len() {
                    self.errors
                        .push(Diagnostic::at(i, "wrong number of results"))
                }
                let mut inst = Inst {
                    source: i,
                    block,
                    position,
                    args: vec![],
                    results: vec![],
                    edges: vec![],
                    cases: vec![],
                    align: 1,
                    src_align: 1,
                };
                let default = match i.op.as_str() {
                    "alloc" | "realloc" | "calloc" => 16,
                    "load" | "store" | "alloca" => self.symbols.types.layout(i.ty.unwrap()).align,
                    _ => 1,
                };
                for (slot, operand, def) in [
                    (&mut inst.align, &i.align, default),
                    (&mut inst.src_align, &i.src_align, 1),
                ] {
                    match self.symbols.alignment(operand.as_ref(), def) {
                        Ok(a) => *slot = a,
                        Err(e) => self.errors.push(Diagnostic::at(i, e)),
                    }
                }
                let id = if i.terminator() {
                    self.fun.blocks[block].terminator = Some(inst);
                    None
                } else {
                    let id = self.fun.insts.push(inst);
                    self.fun.blocks[block].insts.push(id);
                    for (n, ty) in sig.returns.into_iter().enumerate() {
                        let value = self.fun.values.push(Value {
                            ty,
                            def: ValueDef::InstResult(id, n as u32),
                        });
                        self.fun.insts[id].results.push(value);
                        if let Some(name) = i.results.get(n) {
                            self.define(name, Some(value), i.offset)
                        }
                    }
                    Some(id)
                };
                pending.push((block, position, id, i, sig.args));
            }
        }
        let mut succ = vec![vec![]; f.blocks.len()];
        for (n, b) in f.blocks.iter().enumerate() {
            if let Some(term) = b.instructions.last() {
                for edge in &term.edges {
                    if let Some(id) = self.labels.get(edge.target.as_str()) {
                        succ[n].push(id.index())
                    }
                }
            }
        }
        let dom = Dominators::new(&succ);
        for n in 0..f.blocks.len() {
            let b = BlockId(n as u32);
            self.fun.blocks[b].reachable = dom.reachable(b);
        }
        // Pass 2: resolve every use, including the argument list of each CFG edge.
        for (block, pos, id, i, expected) in pending {
            let site = Site {
                block,
                pos,
                dom: &dom,
                source: i,
            };
            let args = self.arguments(&site, &i.args, &expected);
            let mut edges = vec![];
            for edge in &i.edges {
                let Some(&target) = self.labels.get(edge.target.as_str()) else {
                    self.errors.push(Diagnostic::at(
                        i,
                        format!("unknown block '{}'", edge.target),
                    ));
                    continue;
                };
                if target.0 == 0 {
                    self.errors.push(Diagnostic::at(i, "branch to entry block"))
                }
                let types = self.fun.blocks[target]
                    .params
                    .iter()
                    .map(|&v| self.fun.values[v].ty)
                    .collect::<Vec<_>>();
                let args = self.arguments(&site, &edge.args, &types);
                edges.push(Edge { target, args })
            }
            let inst = match id {
                Some(id) => &mut self.fun.insts[id],
                None => self.fun.blocks[block].terminator.as_mut().unwrap(),
            };
            inst.args = args;
            inst.edges = edges;
            let mut seen = HashSet::new();
            for case in &i.cases {
                let key = match self.symbols.constant(i.ty.unwrap(), case) {
                    Ok(Constant::Int(n)) => n,
                    Ok(Constant::Zero) => 0,
                    _ => {
                        self.errors.push(Diagnostic::at(i, "invalid switch case"));
                        continue;
                    }
                };
                if !seen.insert(key) {
                    self.errors.push(Diagnostic::at(i, "duplicate switch case"))
                }
                inst.cases.push(key);
            }
        }
    }
    fn arguments(&mut self, site: &Site, args: &[Operand], types: &[TypeId]) -> Vec<Arg> {
        if args.len() != types.len() {
            self.errors.push(Diagnostic::at(
                site.source,
                format!("expected {} arguments, got {}", types.len(), args.len()),
            ))
        }
        let mut result = vec![];
        for (op, &ty) in args.iter().zip(types) {
            match self.argument(site, op, ty) {
                Ok(Some(kind)) => result.push(Arg { ty, kind }),
                Ok(None) => {}
                Err(msg) => self.errors.push(Diagnostic::at(site.source, msg)),
            }
        }
        result
    }
    fn argument(&self, site: &Site, arg: &Operand, ty: TypeId) -> Result<Option<ArgKind>> {
        if let Operand::Name(name) = arg
            && name.starts_with('%')
        {
            let Some(id) = *self
                .names
                .get(name.as_str())
                .ok_or_else(|| format!("undefined SSA value '{name}'"))?
            else {
                return Ok(None);
            };
            let value = &self.fun.values[id];
            let def = match value.def {
                ValueDef::BlockParam(b, _) => b,
                ValueDef::InstResult(inst, _) => {
                    let src = &self.fun.insts[inst];
                    if src.block == site.block && src.position >= site.pos {
                        return Err(format!("'{name}' used before definition"));
                    }
                    src.block
                }
            };
            if site.dom.reachable(site.block) && !site.dom.dominates(def, site.block) {
                return Err(format!("'{name}' does not dominate use"));
            }
            if value.ty != ty {
                return Err(format!(
                    "type mismatch for '{name}': expected {:?}, got {:?}",
                    self.symbols.types[ty], self.symbols.types[value.ty]
                ));
            }
            Ok(Some(ArgKind::Value(id)))
        } else {
            self.symbols
                .constant(ty, arg)
                .map(|v| Some(ArgKind::Const(v)))
        }
    }
}
struct Site<'a> {
    block: BlockId,
    pos: usize,
    dom: &'a Dominators,
    source: &'a syntax::Inst,
}
