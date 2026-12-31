# コマンドライン

`crumb` は Crumb のテキストを読み込み、検証したモジュールを LLVM IR に変換します。[インストール](index.md#インストールする)していない場合は、`crumb` の代わりに `target/release/crumb` を使います。

## 使い方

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

## ファイルから変換する

```sh
crumb main.crumb -o main.ll
```

解析や検証に失敗すると標準エラーに診断を出して終了します。`-o` で指定したファイルは検証に成功してから開きます。

## 標準入出力を使う

```sh
crumb < main.crumb > main.ll
```

シェルのリダイレクトでは、コマンドの実行前に出力ファイルが開かれます。検証に失敗したときに以前の出力を残したい場合は `-o` を使ってください。

## LLVM IR を検証する

```sh
clang -Xclang -llvm-verify-each -O2 main.ll -lm -o main
```

`@main` を定義しないライブラリは、`clang -c main.ll -o main.o` でオブジェクトファイルに変換できます。
