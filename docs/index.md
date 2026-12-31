# Crumb {{version}} を使う

Crumb は SSA 形式の低水準中間表現です。処理系は型と制御フローを検証し、LLVM IR を生成します。

次の例を `main.crumb` に保存します。整数の 20 と 22 を足して、結果を終了コードとして返します。

```text
fn @main() -> i32 {
^entry:
    %answer = add i32 20, 22
    ret %answer
}
```

## ビルドする

Rust 2024 に対応する Rust と Cargo を用意し、[Crumb のリポジトリ](https://github.com/rusklang/crumb)のルートで実行します。

```sh
cargo build --release --offline --locked
```

## LLVM IR に変換する

```sh
target/release/crumb main.crumb -o target/main.ll
```

生成された `target/main.ll` を開くと、`add i32 20, 22` の結果を `ret` に渡す処理を確認できます。

## 実行する

x86-64 Linux で Clang 21 を使う例です。最後のコマンドで終了コードの `42` が表示されます。

```sh
clang -O2 target/main.ll -lm -o target/main
target/main
echo $?
```

## 次に読む

- [入門ガイド](start.md)で、基本ブロックの書き方やエラーの読み方を確認できます。
- [サンプル集](examples.md)で、標準出力やループ、間接呼び出しを試せます。
- [命令一覧](instructions.md)では、命令名や説明から入力と結果の型を検索できます。
- [Rust から使う](rust.md)では、ライブラリで LLVM IR や診断を取得する方法を説明します。
