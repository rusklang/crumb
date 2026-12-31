use crumb::{parse, types::Type};
#[test]
fn samples() {
    for s in [
        include_str!("../examples/sum.crumb"),
        include_str!("../examples/write.crumb"),
        include_str!("../examples/flags.crumb"),
        include_str!("../examples/point.crumb"),
    ] {
        crumb::verify(&parse(s).unwrap()).unwrap();
    }
}
#[test]
fn forward_layout() {
    let m = parse("$A=type{i8,$B,[0 x i128]} $B=type{i32} global @g:$A").unwrap();
    let l = m.types.layout(m.globals[0].ty);
    assert_eq!((l.size, l.align, &l.offsets), (16, 16, &vec![0, 4, 16]));
    assert_ne!(m.types.id(&Type::Iptr), m.types.id(&Type::Int(64)));
}
#[test]
fn invalid() {
    for src in [
        "$A=type{[0 x $A]}",
        "$A=type{$B} $B=type{$A}",
        "global @g:$Missing",
        "global @g:[9223372036854775808 x {}]",
        "global @g:[9223372036854775807 x i128]",
        "fn @f(){^e: trap \"x\", loc \"f\", 1, 0}",
        "fn @f(){^e: bad i32 1}",
    ] {
        assert!(parse(src).is_err(), "{src}")
    }
}
#[test]
fn instructions() {
    let m=parse(r#"fn @f(%a:i8){^start: %p=make {} %q=alloc 12,align 4,on_fail "error",loc "日",2,3 switch i8 %a { -1:^done(%q),default:^done(null),} ^done(%v:ptr):free %v ret}"#).unwrap();
    let b = &m.functions[0].blocks[0];
    assert_eq!(b.instructions.len(), 3);
    assert_eq!(b.instructions[1].loc.as_ref().unwrap().file, "日");
    assert_eq!(b.instructions[2].edges.len(), 2);
}
