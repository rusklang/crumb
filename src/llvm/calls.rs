use super::*;
impl Emitter<'_> {
    pub(super) fn call(&mut self, f: &Function, i: &Inst) -> String {
        let result = self.returns(
            &i.results
                .iter()
                .map(|&v| f.values[v].ty)
                .collect::<Vec<_>>(),
        );
        let mut args = &i.args[..];
        let name = if let Some(name) = i.source.symbol.as_deref() {
            if name.starts_with("@crumb.") {
                return self.builtin(name, args, &result);
            }
            symbol(name)
        } else {
            let first = self.arg(&args[0]);
            args = &args[1..];
            first
        };
        let params = args
            .iter()
            .map(|a| self.typed(a))
            .collect::<Vec<_>>()
            .join(", ");
        format!("call {result} {name}({params})")
    }
    fn builtin(&mut self, name: &str, args: &[Arg], result: &str) -> String {
        match name {
            "@crumb.process.exit" => format!("call void @exit({})", self.typed(&args[0])),
            "@crumb.io.flush" => {
                let code = self.tmp("call i32 @fflush(ptr null)".into());
                let fail = self.tmp(format!("icmp ne i32 {code}, 0"));
                format!("zext i1 {fail} to i32")
            }
            "@crumb.io.read" | "@crumb.io.write" | "@crumb.io.write_error" => {
                let stream = match name {
                    "@crumb.io.read" => "stdin",
                    "@crumb.io.write" => "stdout",
                    _ => "stderr",
                };
                let file = self.tmp(format!("load ptr, ptr @{stream}"));
                format!(
                    "call {result} @rt.io(ptr {file}, {}, {}, i1 {})",
                    self.typed(&args[0]),
                    self.typed(&args[1]),
                    stream == "stdin"
                )
            }
            _ => {
                let (op, suffix) = name
                    .strip_prefix("@crumb.math.")
                    .unwrap()
                    .split_once('.')
                    .unwrap();
                let t = self.ty(args[0].ty);
                let a = self.typed(&args[0]);
                if op == "signbit" {
                    let int = if suffix == "f32" { "i32" } else { "i64" };
                    let bits = self.tmp(format!("bitcast {a} to {int}"));
                    return format!("icmp slt {int} {bits}, 0");
                }
                if matches!(op, "isinf" | "isfinite") {
                    let func = format!("llvm.is.fpclass.{suffix}");
                    self.declare("i1", &func, &format!("{t}, i32 immarg"));
                    return format!(
                        "call i1 @{func}({a}, i32 {})",
                        if op == "isinf" { 516 } else { 504 }
                    );
                }
                let func = match op {
                    "abs" => format!("llvm.fabs.{suffix}"),
                    "roundeven" | "fma" | "sqrt" | "copysign" => format!("llvm.{op}.{suffix}"),
                    _ if suffix == "f32" => format!("{op}f"),
                    _ => op.to_string(),
                };
                self.declare(result, &func, &vec![t; args.len()].join(", "));
                let params = args
                    .iter()
                    .map(|a| self.typed(a))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("call {result} @{func}({params})")
            }
        }
    }
}
