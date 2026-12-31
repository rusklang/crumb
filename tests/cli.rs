use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn file_output_and_verification() {
    let cli = env!("CARGO_BIN_EXE_crumb");
    let dir = std::env::temp_dir().join(format!("crumb-cli-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let out = dir.join("library.ll");
    let input = dir.join("library.crumb");
    let source = r#"
        $Pair=type{i64,i1}
        const @zero:$Pair=zero
        fn @pair(%x:i64)->$Pair{^a:%p=make $Pair %x,1 ret %p}
        fn @lib(%v:i64)->i64{^e:%p=call @pair(%v) %x=extract $Pair %p,0 ret %x}
    "#;
    fs::write(&input, source).unwrap();
    let got = Command::new(cli)
        .arg(&input)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(got.status.success(), "{got:?}");
    assert!(got.stdout.is_empty());
    let ll = fs::read_to_string(&out).unwrap();
    assert_eq!(ll, crumb::compile(source).unwrap());
    assert!(!ll.contains("@malloc"));
    let output = Command::new(std::env::var_os("CLANG").unwrap_or("clang".into()))
        .args(["-Xclang", "-llvm-verify-each", "-c"])
        .arg(&out)
        .arg("-o")
        .arg(dir.join("lib.o"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");

    fs::write(
        &input,
        "fn @bad(){\n^a: add i64 %x, 1,loc \"original\",12,3 ret\n^b:}",
    )
    .unwrap();
    let bad = Command::new(cli)
        .arg(&input)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    let stderr = String::from_utf8(bad.stderr).unwrap();
    assert!(!bad.status.success());
    assert!(stderr.contains("library.crumb:2:5: error: undefined SSA value '%x'"));
    assert!(stderr.contains("original:12:3: note: source location"));
    assert!(stderr.contains("library.crumb:3:1: error: missing terminator"));
    assert_eq!(fs::read_to_string(&out).unwrap(), ll);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn pipes() {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_crumb"))
        .args(["-", "-o", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let src = include_str!("../examples/sum.crumb");
    cli.stdin.take().unwrap().write_all(src.as_bytes()).unwrap();
    let output = cli.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, crumb::compile(src).unwrap().as_bytes());
}

#[test]
fn version_reports_package_version_without_compiling() {
    for flag in ["--version", "-V"] {
        let output = Command::new(env!("CARGO_BIN_EXE_crumb"))
            .arg(flag)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            output.stdout,
            concat!("crumb ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
    }
}
