//! Compile real Crumb programs, run LLVM's verifier and check native behavior.
use std::{
    collections::BTreeSet,
    env, fs,
    io::Write,
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

fn run(src: &str, input: &[u8], status: i32, out: &[u8], err: &[u8]) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let ll = crumb::compile(src).unwrap();
    let dir = env::temp_dir().join(format!(
        "crumb-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("test.ll");
    fs::write(&file, ll).unwrap();
    for opt in ["-O0", "-O2"] {
        let exe = dir.join("test");
        let compile = Command::new(env::var_os("CLANG").unwrap_or("clang".into()))
            .args(["-Xclang", "-llvm-verify-each", opt])
            .arg(&file)
            .args(["-lm", "-o"])
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            compile.status.success(),
            "{file:?} {opt}: {}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let mut child = Command::new(exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        let got = child.wait_with_output().unwrap();
        assert_eq!(
            (got.status.code(), &got.stdout[..], &got.stderr[..]),
            (Some(status), out, err),
            "{file:?} {opt}: {got:?}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn examples() {
    run(include_str!("../examples/sum.crumb"), b"", 55, b"", b"");
    run(include_str!("../examples/flags.crumb"), b"", 1, b"", b"");
    run(include_str!("../examples/point.crumb"), b"", 42, b"", b"");
    run(
        include_str!("../examples/write.crumb"),
        b"",
        0,
        "日本\n".as_bytes(),
        b"",
    );
}

#[test]
fn checked_wide_division_preserves_the_first_error() {
    for op in ["sdiv", "srem", "udiv", "urem"] {
        run(
            &format!(
                r#"fn @main() -> i32 {{
^entry:
    %p = alloca i64
    store i64 0, %p
    %step = load i64, %p
    %bad = sle i64 %step, 0
    trap_if %bad, "invalid stride"
    %d = sext i64 %step to i128
    %bias = sub i128 %d, 1
    %span = add i128 -3, %bias
    %q = {op} i128 %span, %d
    %code = trunc i128 %q to i32
    ret %code
}}"#
            ),
            b"",
            1,
            b"",
            b"invalid stride\n",
        );
    }
}

#[test]
fn runtime_errors() {
    for (body, msg) in [
        ("sdiv i32 0,0", "integer division by zero"),
        ("udiv i128 1,0", "integer division by zero"),
        (
            r#"srem i8 0,0,loc "日",42,5"#,
            "日:42:5: integer remainder by zero",
        ),
        ("urem i1 1,0", "integer remainder by zero"),
        ("calloc -1,2", "memory allocation failed"),
        (r#"calloc 2,-1,on_fail "huge""#, "huge"),
        (r#"alloc -1,on_fail "no space""#, "no space"),
        (r#"trap_if 1,"first" sdiv i32 1,0"#, "first"),
        (r#"trap_unless 0,"oops""#, "oops"),
    ] {
        run(
            &format!("fn @main()->i32{{^e:{body} ret 99}}"),
            b"",
            1,
            b"",
            format!("{msg}\n").as_bytes(),
        );
    }
}
#[test]
fn io() {
    run(
        r#"fn @main()->i32{^e:
        %p=alloca [10 x i8]
        %n,%err=call @crumb.io.read(%p,10)
        call @crumb.io.write(%p,%n)
        call @crumb.io.write_error(%p,%n)
        call @crumb.io.write(null,0)
        call @crumb.process.exit(7)
        unreachable
    }"#,
        b"A\0B",
        7,
        b"A\0B",
        b"A\0B",
    );
}
#[test]
fn memory_and_flow() {
    run(
        r#"
    $S=type{i1,i32,ptr}
    const @func:ptr=@choose
    global @g:$S={1,42,@func}
    fn @choose(%n:i32)->i32{
    ^a: switch i32 %n {41:^end(1),42:^end(2),default:^end(3)}
    ^end(%i:i32):ret %i
    }
    fn @main()->i32{
    ^e:
        %z=alloca {}
        store {} zero,null
        load {},null
        %nil=eq ptr %z,null
        trap_unless %nil,"zero"
        %p=alloc sizeof($S),align 64
        %g=globaladdr @g
        memcpy %p,%g,sizeof($S),dst_align 64,src_align alignof($S)
        %q=realloc %p,64,align 128
        %i=ptrtoint %q
        %align=and iptr %i,127
        %ok=eq iptr %align,0
        trap_unless %ok,"alignment"
        %q2=inttoptr %i
        %field=fieldptr $S,%q2,1
        %offset=ptrdiff %field,%q
        %good=eq iptr %offset,offsetof($S,1)
        trap_unless %good,"offset"
        %s=load $S,%q
        %fp=extract $S %s,2
        %fn=load ptr,%fp
        %v=extract $S %s,1
        %ret=call_indirect (i32)->i32 %fn(%v)
        %b=ptradd %q,1
        memmove %b,%q,16
        memset %q,2,1
        %s2=load $S,%q
        %flag=extract $S %s2,0
        trap_if %flag,"i1"
        %s3=insert $S %s2,0,1
        store $S %s3,%q
        %byte=load i8,%q
        %bad=ne i8 %byte,1
        trap_if %bad,"i1 store"
        %r=realloc %q,0
        free %r
        free null
        %c=calloc 0,-1
        %empty=eq ptr %c,null
        br_if %empty,^ok(%ret),^ok(8)
    ^ok(%result:i32):ret %result
    }"#,
        b"",
        2,
        b"",
        b"",
    );
}
#[test]
fn numeric_boundaries() {
    run(
        r#"
    fn @main()->i32{
    ^e:
        %q=sdiv i8 -128,-1
        %r=srem i8 -128,-1
        %eq=eq i8 %q,-128
        trap_unless %eq,"sdiv"
        %nz=ne i8 %r,0
        trap_if %nz,"srem"
        %a=shl i32 1,33
        %x=eq i32 %a,2
        trap_unless %x,"shift"
        %b=ctz i64 0
        %y=eq i64 %b,64
        trap_unless %y,"ctz"
        %c=fptosi f32 0x7FC00001 to i32
        %d=fptoui f64 0x7FF0000000000000 to i32
        %nan=isnan f32 0x7FC00001
        trap_unless %nan,"nan"
        %sum=add i32 %c,%d
        %e=eq i32 %sum,-1
        trap_unless %e,"saturate"
        %f=fneg f32 0x7FC00001
        %bits=bitcast f32 %f to i32
        %same=eq i32 %bits,0xFFC00001
        trap_unless %same,"payload"
        %finite=call @crumb.math.isfinite.f32(1.0)
        %inf=call @crumb.math.isinf.f64(0xFFF0000000000000)
        %sign=call @crumb.math.signbit.f32(-0.0)
        trap_unless %finite,"finite"
        trap_unless %inf,"inf"
        trap_unless %sign,"sign"
        ret 0
    }"#,
        b"",
        0,
        b"",
        b"",
    );
}

#[test]
fn inventory() {
    let mut src = String::from(
        r#"
    global @data:i32=1
    fn @id(%n:i32)->i32{^e:ret %n}
    fn @main()->i32{
    ^start:
        %p=alloca i32
        %g=globaladdr @data
        %a=alloc 4
        %b=realloc %a,8
        %c=calloc 1,8
        memcpy %b,%g,4
        memmove %p,%b,4
        memset %c,0,8
        free %b free %c
        %v=load i32,%p
        store i32 %v,%p
        ptradd %p,0 indexptr i32,%p,0 fieldptr {i32},%p,0
        ptrdiff %p,%g %ip=ptrtoint %p inttoptr %ip
        %s=make {i32} %v
        extract {i32} %s,0 insert {i32} %s,0,2
        select i32 1,2,3
        %f=funcaddr @id call_indirect (i32)->i32 %f(3)
        call @id(2)
        trap_if 0,"bad" trap_unless 1,"bad"
        call @crumb.io.read(null,0)
        call @crumb.io.write(null,0)
        call @crumb.io.write_error(null,0)
        call @crumb.io.flush()
        fpext f32 0.0 to f64 fptrunc f64 1.0 to f32
        bitcast f32 0.0 to i32
    "#,
    );
    for int in ["i1", "i8", "i16", "i32", "i64", "iptr", "i128"] {
        for op in "add sub mul sdiv srem udiv urem and or xor shl lshr ashr rotl rotr eq ne slt sle sgt sge ult ule ugt uge sadd.with.overflow ssub.with.overflow smul.with.overflow uadd.with.overflow usub.with.overflow umul.with.overflow".split_whitespace(){
            src+=&format!("{op} {int} 1,1\n");
        }
        for op in "neg not clz ctz popcount bitreverse bswap".split_whitespace() {
            if op != "bswap" || int != "i1" {
                src += &format!("{op} {int} 1\n")
            }
        }
        src += &format!("trunc {int} 1 to i1 zext {int} 1 to i128 sext {int} 1 to i128\n");
        for float in ["f32", "f64"] {
            src += &format!(
                "sitofp {int} 1 to {float} uitofp {int} 1 to {float} fptosi {float} 1.0 to {int} fptoui {float} 1.0 to {int}\n"
            );
        }
    }
    for float in ["f32", "f64"] {
        for op in "fadd fsub fmul fdiv frem feq fne flt fle fgt fge".split_whitespace() {
            src += &format!("{op} {float} 1.0,1.0\n")
        }
        src += &format!("fneg {float} 1.0 isnan {float} 1.0\n");
        for (names, args) in [
            (
                "abs sqrt cbrt floor ceil trunc round roundeven exp exp2 log log2 log10 sin cos tan asin acos atan sinh cosh tanh isinf isfinite signbit",
                "1.0",
            ),
            ("copysign pow atan2 hypot", "1.0,1.0"),
            ("fma", "1.0,1.0,1.0"),
        ] {
            for name in names.split_whitespace() {
                src += &format!("call @crumb.math.{name}.{float}({args})\n")
            }
        }
    }
    src += r#"
      br ^next
    ^next:br_if 1,^ok,^bad
    ^bad:trap "bad"
    ^ok:switch i32 %v {1:^done,default:^fail}
    ^fail:call @crumb.process.exit(1) unreachable
    ^done:ret 0
    }"#;
    let module = crumb::parse(&src).unwrap();
    let mut ops = BTreeSet::new();
    let mut builtins = BTreeSet::new();
    for inst in module
        .functions
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.instructions)
    {
        ops.insert(inst.op.as_str());
        if let Some(name) = &inst.symbol
            && name.starts_with("@crumb.")
        {
            builtins.insert(name);
        }
    }
    let documented = include_str!("../docs/instructions.md")
        .lines()
        .filter(|l| l.starts_with("| `"))
        .flat_map(|l| l.split('|').nth(1).unwrap().split_whitespace())
        .map(|s| s.trim_matches('`'))
        .collect::<BTreeSet<_>>();
    assert_eq!(ops, documented);
    assert_eq!(ops.len(), 93);
    assert_eq!(builtins.len(), 65);
    run(&src, b"", 0, b"", b"");
}
#[test]
fn nested_boolean_storage() {
    run(
        r#"
    $Bool=type{i1,i8}
    fn @main()->i32{
    ^start:
        %src=alloca [2 x $Bool]
        %dst=alloca [2 x $Bool]
        store [4 x i8] [255, 34, 2, 68],%src
        %x=load [2 x $Bool],%src
        store [2 x $Bool] %x,%dst
        %word=load i32,%dst,align 1
        %ok=eq i32 %word,0x44002201
        trap_unless %ok,"boolean normalization"
        memcpy %dst,%src,4
        %raw=load i32,%dst,align 1
        %unchanged=eq i32 %raw,0x440222FF
        trap_unless %unchanged,"raw copy"
        ret 0
    }"#,
        b"",
        0,
        b"",
        b"",
    );
}

#[test]
fn variable_math_and_multiple_returns() {
    run(
        r#"
    fn @divmod(%x:i64,%d:i64)->(i64,i64){
    ^a:
        %q=sdiv i64 %x,%d
        %r=srem i64 %x,%d
        ret %q,%r
    }
    fn @check(%n:i128,%f:f64)->i1{
    ^a:
        %rounded=uitofp i128 %n to f64
        %back=fptoui f64 %rounded to i128
        %large=eq i128 %back,-1
        %sat=fptosi f64 %f to i128
        %zero=eq i128 %sat,0
        %both=and i1 %large,%zero
        ret %both
    }
    fn @main()->i32{
    ^a:
        %q,%r=call @divmod(-9223372036854775808,-1)
        %ok=eq i64 %q,-9223372036854775808
        trap_unless %ok,"wrapped division"
        %sum=add i64 %r,1
        %one=eq i64 %sum,1
        trap_unless %one,"remainder"
        %check=call @check(-1,0x7FF8000000000001)
        trap_unless %check,"cast"
        %bits=bitcast iptr pointer_width to i64
        %wide=eq i64 %bits,64
        trap_unless %wide,"width"
        %zero=eq i1 little_endian,0
        trap_if %zero,"endian"
        ret 0
    }"#,
        b"",
        0,
        b"",
        b"",
    )
}
