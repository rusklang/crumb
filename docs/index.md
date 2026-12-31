# Crumb {{version}} を使う

Crumb は SSA 形式の低水準中間表現です。整数の 20 と 22 を足し、合計を終了コードで返す例を `main.crumb` に保存します。

```text
fn @main() -> i32 {
^entry:
    %answer = add i32 20, 22
    ret %answer
}
```

## インストールする

x86-64 Linux 向けの実行ファイルは [GitHub Releases](https://github.com/rusklang/crumb/releases) から入手できます。[ダウンロード後の確認手順](cli.md)を参照してください。

Rust stable でソースからビルドする場合は、[Crumb のリポジトリ](https://github.com/rusklang/crumb)のルートで次のコマンドを実行します。実行ファイルの生成には x86-64 Linux と Clang 21 を使います。

```sh
cargo install --path . --locked
crumb --help
```

インストールせずに試す方法は[チュートリアル](start.md)で説明します。

## 実行する

Crumb で型と制御フローを検証して LLVM IR を生成し、Clang でコンパイルします。最後のコマンドで終了コードの `42` が表示されます。

```sh
crumb main.crumb -o main.ll
clang -O2 main.ll -lm -o main
./main
echo $?
```

`crumb main.crumb` で LLVM IR を標準出力に表示できます。生成された `add` の結果が `ret` に渡されることを確認してみましょう。

## 命令を調べる

[命令リファレンス](instructions.md)では、命令名、入力と結果の型、説明文から命令を検索できます。例えば `overflow` でオーバーフローを検出する算術命令を探せます。

## 次に読む

- [チュートリアル](start.md)で、基本ブロックの書き方やエラーの読み方を確認できます。
- [コマンドライン](cli.md)で、標準入出力とファイルの使い分けを説明します。
- [サンプル集](examples.md)で、ループや間接呼び出しを試せます。
- [Rust API](rust.md)で、ライブラリから LLVM IR や診断を取得する方法を説明します。
