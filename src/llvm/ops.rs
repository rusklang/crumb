use super::*;
impl Emitter<'_> {
    pub(super) fn instruction(&mut self, f: &Function, i: &Inst) {
        let rhs = self.rhs(f, i);
        match &i.results[..] {
            [] => {
                if !rhs.is_empty() {
                    self.line(rhs)
                }
            }
            [v] => self.line(format!("{} = {rhs}", value(*v))),
            vs => {
                let tmp = self.tmp(rhs);
                let t = self.returns(&vs.iter().map(|&v| f.values[v].ty).collect::<Vec<_>>());
                for (n, &v) in vs.iter().enumerate() {
                    self.line(format!("{} = extractvalue {t} {tmp}, {n}", value(v)))
                }
            }
        }
    }
    fn store_arg(&mut self, a: &Arg) -> String {
        if self.types[a.ty] == Type::Int(1) {
            let tmp = self.tmp(format!("zext {} to i8", self.typed(a)));
            format!("i8 {tmp}")
        } else {
            self.typed(a)
        }
    }
    fn read_value(&mut self, ty: TypeId, rhs: String) -> String {
        if self.types[ty] == Type::Int(1) {
            let tmp = self.tmp(rhs);
            format!("trunc i8 {tmp} to i1")
        } else {
            rhs
        }
    }
    fn rhs(&mut self, f: &Function, i: &Inst) -> String {
        let s = i.source;
        let op = s.op.as_str();
        let args = &i.args;
        let arg = |n| self.arg(&args[n]);
        let a = if !args.is_empty() {
            arg(0)
        } else {
            String::new()
        };
        let b = if args.len() > 1 {
            arg(1)
        } else {
            String::new()
        };
        let t = s.ty.map(|ty| self.ty(ty)).unwrap_or_default();
        let align = i.align.min(MAX_ALIGN);
        match op {
            "call" | "call_indirect" => self.call(f, i),
            "funcaddr" | "globaladdr" => format!(
                "getelementptr i8, ptr {}, i64 0",
                symbol(s.symbol.as_ref().unwrap())
            ),
            "trap_if" | "trap_unless" => {
                let bad = if op == "trap_unless" {
                    self.tmp(format!("xor i1 {a}, true"))
                } else {
                    a
                };
                let msg = self.message(s, "");
                format!("call void @rt.check(i1 {bad}, {msg})")
            }
            "alloca" => {
                let ty = s.ty.unwrap();
                if self.types.layout(ty).size == 0 {
                    "inttoptr i64 0 to ptr".into()
                } else {
                    format!("alloca {}, align {align}", self.storage(ty))
                }
            }
            "alloc" | "calloc" | "realloc" => {
                let msg = self.message(s, "memory allocation failed");
                let tail = format!("i64 {}, {msg}", i.align);
                match op {
                    "alloc" => format!("call ptr @rt.alloc(i64 {a}, {tail})"),
                    "realloc" => format!("call ptr @rt.realloc(ptr {a}, i64 {b}, {tail})"),
                    _ => {
                        let fun = "llvm.umul.with.overflow.i64";
                        self.declare("{ i64, i1 }", fun, "i64, i64");
                        let pair = self.tmp(format!("call {{ i64, i1 }} @{fun}(i64 {a}, i64 {b})"));
                        let n = self.tmp(format!("extractvalue {{ i64, i1 }} {pair}, 0"));
                        let bad = self.tmp(format!("extractvalue {{ i64, i1 }} {pair}, 1"));
                        self.line(format!("call void @rt.check(i1 {bad}, {msg})"));
                        let p = self.tmp(format!("call ptr @rt.alloc(i64 {n}, {tail})"));
                        self.line(format!(
                            "call void @llvm.memset.p0.i64(ptr {p}, i8 0, i64 {n}, i1 false)"
                        ));
                        format!("getelementptr i8, ptr {p}, i64 0")
                    }
                }
            }
            "free" => format!("call void @rt.free(ptr {a})"),
            "load" => {
                let ty = s.ty.unwrap();
                if self.types.layout(ty).size == 0 {
                    return format!("freeze {t} zeroinitializer");
                }
                self.read_value(
                    ty,
                    format!("load {}, ptr {a}, align {align}", self.storage(ty)),
                )
            }
            "store" => {
                if self.types.layout(s.ty.unwrap()).size == 0 {
                    return String::new();
                }
                let ty = args[0].ty;
                let stored = self.store_arg(&args[0]);
                self.line(format!("store {stored}, ptr {b}, align {align}"));
                if matches!(
                    self.types[ty],
                    Type::Array(..) | Type::Named(_) | Type::Struct(_)
                ) {
                    self.normalize_store(ty, &b);
                }
                String::new()
            }
            "memcpy" | "memmove" => format!(
                "call void @llvm.{op}.p0.p0.i64(ptr align {align} {a}, ptr align {} {b}, {}, i1 false)",
                i.src_align.min(MAX_ALIGN),
                self.typed(&args[2])
            ),
            "memset" => format!(
                "call void @llvm.memset.p0.i64(ptr align {align} {a}, i8 {b}, {}, i1 false)",
                self.typed(&args[2])
            ),
            "ptradd" | "fieldptr" | "indexptr" => {
                let offset = match op {
                    "fieldptr" => self.types.layout(s.ty.unwrap()).offsets
                        [s.index.unwrap() as usize]
                        .to_string(),
                    "indexptr" => self.tmp(format!(
                        "mul i64 {b}, {}",
                        self.types.layout(s.ty.unwrap()).size
                    )),
                    _ => b,
                };
                format!("getelementptr i8, ptr {a}, i64 {offset}")
            }
            "ptrdiff" => {
                let x = self.tmp(format!("ptrtoint ptr {a} to i64"));
                let y = self.tmp(format!("ptrtoint ptr {b} to i64"));
                format!("sub i64 {x}, {y}")
            }
            "ptrtoint" => format!("ptrtoint ptr {a} to i64"),
            "inttoptr" => format!("inttoptr i64 {a} to ptr"),
            "make" => {
                let mut last = "poison".to_string();
                for (n, field) in args.iter().enumerate() {
                    let operand = self.store_arg(field);
                    let rhs = format!("insertvalue {t} {last}, {operand}, {n}");
                    if n + 1 == args.len() {
                        return rhs;
                    }
                    last = self.tmp(rhs)
                }
                format!("freeze {t} zeroinitializer")
            }
            "extract" => self.read_value(
                f.values[i.results[0]].ty,
                format!("extractvalue {t} {a}, {}", s.index.unwrap()),
            ),
            "insert" => format!(
                "insertvalue {t} {a}, {}, {}",
                self.store_arg(&args[1]),
                s.index.unwrap()
            ),
            "select" => format!("select i1 {a}, {t} {b}, {t} {}", arg(2)),
            "sdiv" | "srem" | "udiv" | "urem" => {
                let zero = self.tmp(format!("icmp eq {t} {b}, 0"));
                let msg = self.message(
                    s,
                    if op.ends_with("div") {
                        "integer division by zero"
                    } else {
                        "integer remainder by zero"
                    },
                );
                self.line(format!("call void @rt.check(i1 {zero}, {msg})"));
                // The target may schedule a wide division libcall ahead of
                // rt.check. Keep the divisor valid even on the failing path.
                let b = self.tmp(format!("select i1 {zero}, {t} 1, {t} {b}"));
                if op.starts_with('u') {
                    return format!("{op} {t} {a}, {b}");
                }
                // LLVM makes MIN / -1 poison. Avoid the operation for every -1,
                // including i1 where there is no positive signed divisor.
                if t == "i1" {
                    return if op == "sdiv" {
                        format!("add i1 {a}, 0")
                    } else {
                        "add i1 0, 0".into()
                    };
                }
                let minus = self.tmp(format!("icmp eq {t} {b}, -1"));
                let safe = self.tmp(format!("select i1 {minus}, {t} 1, {t} {b}"));
                let result = self.tmp(format!("{op} {t} {a}, {safe}"));
                let alt = if op == "sdiv" {
                    self.tmp(format!("sub {t} 0, {a}"))
                } else {
                    "0".into()
                };
                format!("select i1 {minus}, {t} {alt}, {t} {result}")
            }
            "neg" => format!("sub {t} 0, {a}"),
            "not" => format!("xor {t} {a}, -1"),
            "fneg" => format!("fneg {t} {a}"),
            "shl" | "ashr" | "lshr" => {
                let mask = self.types[s.ty.unwrap()].bits().unwrap() - 1;
                let shift = self.tmp(format!("and {t} {b}, {mask}"));
                format!("{op} {t} {a}, {shift}")
            }
            "bswap" if t == "i8" => format!("add i8 {a}, 0"),
            "bswap" | "bitreverse" | "popcount" | "clz" | "ctz" | "rotl" | "rotr" => {
                let base = match op {
                    "popcount" => "ctpop",
                    "clz" => "ctlz",
                    "ctz" => "cttz",
                    "rotl" => "fshl",
                    "rotr" => "fshr",
                    _ => op,
                };
                let fun = format!("llvm.{base}.{t}");
                let (sig, params) = match op {
                    "clz" | "ctz" => (format!("{t}, i1 immarg"), format!("{t} {a}, i1 false")),
                    "rotl" | "rotr" => (
                        format!("{t}, {t}, {t}"),
                        format!("{t} {a}, {t} {a}, {t} {b}"),
                    ),
                    _ => (t.clone(), format!("{t} {a}")),
                };
                self.declare(&t, &fun, &sig);
                format!("call {t} @{fun}({params})")
            }
            "eq" | "ne" | "slt" | "sle" | "sgt" | "sge" | "ult" | "ule" | "ugt" | "uge" => {
                format!("icmp {op} {t} {a}, {b}")
            }
            "feq" | "fne" | "flt" | "fle" | "fgt" | "fge" => {
                let cmp = if op == "fne" {
                    "une".to_string()
                } else {
                    format!("o{}", &op[1..])
                };
                format!("fcmp {cmp} {t} {a}, {b}")
            }
            "isnan" => format!("fcmp uno {t} {a}, {a}"),
            "fptosi" | "fptoui" => {
                let to = self.ty(s.to.unwrap());
                let suffix = if t == "float" { "f32" } else { "f64" };
                let fun = format!("llvm.{op}.sat.{to}.{suffix}");
                self.declare(&to, &fun, &t);
                format!("call {to} @{fun}({t} {a})")
            }
            _ if s.to.is_some() => {
                let to = self.ty(s.to.unwrap());
                if t == to {
                    format!("freeze {t} {a}")
                } else {
                    format!("{op} {t} {a} to {to}")
                }
            }
            _ if op.ends_with(".with.overflow") => {
                let result = format!("{{ {t}, i1 }}");
                let fun = format!("llvm.{op}.{t}");
                self.declare(&result, &fun, &format!("{t}, {t}"));
                format!("call {result} @{fun}({t} {a}, {t} {b})")
            }
            _ => format!("{op} {t} {a}, {b}"),
        }
    }
}
