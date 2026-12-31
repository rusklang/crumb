# Rust から使う

Rust プログラムから Crumb のライブラリを呼び出すと、メモリ上の文字列を渡して LLVM IR やエラーの詳細を受け取れます。

## プロジェクトに追加する

開発中の Crumb をローカルで試す例です。呼び出し元のプロジェクトと `crumb/` が同じ親ディレクトリにある場合、呼び出し元の `Cargo.toml` に次の依存を追加します。

```toml
[dependencies]
crumb = { path = "../crumb" }
```

## LLVM IR を取得する

呼び出し元の `src/main.rs` で次のように使います。

```rust
fn main() -> Result<(), String> {
    let source = "fn @main() -> i32 { ^start: ret 42 }";
    let llvm_ir = crumb::compile(source)?;
    print!("{llvm_ir}");
    Ok(())
}
```

`cargo run --quiet` で生成した LLVM IR が標準出力に表示されます。失敗時は位置を含む診断を文字列として返します。

## 診断を個別に扱う

エディタやコンパイラから使う場合は `compile_detailed` で診断を分けて取得できます。

```rust
fn main() {
    let source = "fn @main() -> i32 { ^start: ret %missing }";
    if let Err(errors) = crumb::compile_detailed(source) {
        for error in errors {
            eprintln!("{:?} {}", error.kind, error.render(source));
        }
    }
}
```

| フィールド | 内容 |
| --- | --- |
| `kind` | `Syntax`、`Validation`、`Backend` のいずれか |
| `offset` | Crumb テキスト先頭からのバイト数。0 始まり |
| `message` | 診断の本文 |
| `loc` | 命令に指定された[元のソース位置](syntax.md#ソース位置)。省略時は `None` |

## 検証済み IR を調べる

`crumb::parse` はテキストからモジュールを作り、型のレイアウトを計算します。`crumb::verify` は命令の型、分岐、SSA の定義と使用を検査します。

```rust
fn main() {
    let parsed = crumb::parse("fn @id(%x: i32) -> i32 { ^e: ret %x }").unwrap();
    let verified = crumb::verify(&parsed).unwrap();
    for function in &verified.functions {
        println!("{}: {} blocks", function.source.name, function.blocks.iter().count());
    }
}
```

検証済み IR は解析したモジュールを借用します。ブロックや値の参照方法は[内部表現](representation.md)を参照してください。
