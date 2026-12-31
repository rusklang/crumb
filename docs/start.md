# はじめての Crumb

2 つの整数を足し、答えを終了コードで返すプログラムを作ります。

## 1. コンパイラをビルドする

Crumb のリポジトリのルートで実行します。Rust 2024 対応の Rust と Cargo が必要です。初期ターゲットは x86-64 Linux です。

```sh
cargo build --release --offline --locked
target/release/crumb --help
```

LLVM IR を生成するところまではこのビルドだけで試せます。実行まで試す場合は Clang 21 と C・数学ライブラリを用意します。

## 2. main.crumb を書く

次の内容を UTF-8 で `main.crumb` に保存します。

```text
fn @main() -> i32 {
^entry:
    %answer = add i32 20, 22
    ret %answer
}
```

- `@main` はプログラムの入口です。引数を取らず、32 ビット整数を 1 つ返します。
- `^entry` は最初の[基本ブロック](control-flow.md#エントリーブロック)です。ブロックが 1 つでもラベルが必要です。
- `%answer` は加算の結果です。SSA では各値を一度だけ定義します。
- `ret` でこのブロックを終え、呼び出し元に値を返します。

## 3. LLVM IR に変換する

```sh
target/release/crumb main.crumb -o target/main.ll
cat target/main.ll
```

出力の `define i32 @main()` から始まる部分を見てください。`add i32 20, 22` の結果を `ret i32` に渡しています。生成する名前は入力の SSA 名と異なることがあります。

## 4. 実行する

```sh
clang -Xclang -llvm-verify-each -O2 target/main.ll -lm -o target/main
target/main
echo $?
```

最後のコマンドで **42** が表示されます。標準出力に文字を表示する方法は[出力のサンプル](examples.md#標準出力への書き込み)で扱います。

## コマンドライン

```text
crumb [INPUT.crumb|-] [-o OUTPUT.ll|-]
```

| 指定 | 動作 |
| --- | --- |
| 入力ファイル名 | 1 ファイルを 1 モジュールとして読み込む |
| 入力を省略、または `-` | 標準入力を読み込む |
| `-o 名前.ll` | 検証成功後にファイルへ書き込む |
| `-o` を省略、または `-o -` | 標準出力へ LLVM IR を書き込む |
| `-h`、`--help` | 使い方を表示する |

例えば次のコマンドで、標準入力から変換できます。

```sh
target/release/crumb < main.crumb > target/main.ll
```

## エラーの読み方

最初の例の `ret %answer` を `ret %missing` に変更して変換すると、次の診断が標準エラーに出ます。

```text
main.crumb:4:5: error: undefined SSA value '%missing'
```

4 行目の 5 バイト目から始まる命令で、未定義の値を使っています。元の名前に戻して変換し直してください。ほかの言語から Crumb を生成する場合は [`loc`](syntax.md#ソース位置) で元のソース位置も指定できます。
