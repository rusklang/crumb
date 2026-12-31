use crumb::{ir::*, parse, verify};

fn reject(s: &str, msg: &str) {
    let ast = parse(s).unwrap();
    let errors = verify(&ast).unwrap_err();
    assert!(errors.iter().any(|e| e.message.contains(msg)), "{errors:?}");
}

#[test]
fn dominance() {
    reject(
        "fn @f(){^a:br_if 1,^b,^c ^b:%x=add i32 0,0 br ^c ^c:add i32 %x,%x ret}",
        "does not dominate",
    );
    reject(
        "fn @f(){^a:ret ^b:add i32 %x,1 %x=add i32 0,0 ret}",
        "before definition",
    );
    reject("fn @f(){^a:br ^a}", "entry");
    reject("fn @f(){^a:br ^b(0) ^b:ret}", "expected 0 arguments");
    let ast =
        parse("fn @f(){^a:br ^b ^c:add i32 %x,%x ret ^b:%x=add i32 0,0 br ^c ^d:add i32 %x,1 ret}")
            .unwrap();
    let ir = verify(&ast).unwrap();
    assert!(!ir.functions[0].blocks[BlockId(3)].reachable);
}
#[test]
fn independent_errors() {
    let ast = parse("fn @f(){^a:add i64 %bad,1,loc \"a\",12,3 ret ^b:}").unwrap();
    let errors = verify(&ast).unwrap_err();
    assert_eq!(errors.len(), 2);
    assert!(
        errors
            .iter()
            .any(|e| e.loc.as_ref().is_some_and(|l| l.line == 12))
    );
}
#[test]
fn constants() {
    reject("const @g:i8=-129", "out of range");
    reject("const @g:[2 x i8]=\"日\"", "invalid constant");
    reject("const @g:f32=0x1234", "width");
    reject("const @g:iptr=offsetof({i8},1)", "offsetof");
    reject(
        "fn @f(){^a:switch i8 1 {-1:^b,255:^b,default:^b} ^b:ret}",
        "duplicate",
    );
    let ast=parse("const @x:i128=-0x80000000000000000000000000000000 const @y:i128=0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF").unwrap();
    assert!(matches!(
        verify(&ast).unwrap().globals[1].init,
        Constant::Int(u128::MAX)
    ));
}
#[test]
fn rules() {
    for (body, msg) in [
        ("alloc 1,align 3", "power of two"),
        ("%x=add i64 1,2 alloc %x", "mismatch"),
        ("sdiv ptr null,null", "invalid type"),
        ("bitcast i64 0 to f32", "invalid bitcast"),
        ("fieldptr [2 x i8],null,1", "requires struct"),
        ("call @crumb.math.isnan.f32(0.0)", "unknown function"),
        ("funcaddr @crumb.io.flush", "invalid funcaddr"),
        ("call @crumb.process.exit(1)", "unreachable"),
        ("br ^b ^b:alloca i8", "outside entry"),
        ("br ^b ^b(%x:i1):", "arguments"),
        ("ret", "terminator"),
        ("%x=call @crumb.io.read(null,0)", "number of results"),
    ] {
        reject(&format!("fn @f(){{^a:{body} ret}}"), msg)
    }
}
#[test]
fn discarded() {
    let ast =
        parse("fn @f(){^a:_,%c=sadd.with.overflow i8 127,1 trap_if %c,\"overflow\" ret}").unwrap();
    let m = verify(&ast).unwrap();
    let f = &m.functions[0];
    assert_eq!(f.insts[InstId(0)].results.len(), 2);
    assert!(matches!(
        f.values[ValueId(1)].def,
        ValueDef::InstResult(InstId(0), 1)
    ));
}

#[test]
fn diagnostic_kind_and_position() {
    use crumb::{DiagnosticKind, compile_detailed};
    for (text, kind, col) in [
        ("fn @f(){^e:bad}", DiagnosticKind::Syntax, 12),
        ("global @x:$Missing", DiagnosticKind::Validation, 11),
        ("global @x:i32,align 8589934592", DiagnosticKind::Backend, 1),
    ] {
        let errors = compile_detailed(text).unwrap_err();
        assert_eq!(errors[0].kind, kind);
        assert_eq!(errors[0].offset + 1, col);
    }
}
