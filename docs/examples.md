# サンプル集

各プログラムは単独で実行できます。ここに掲載したコードは Crumb のテストでも同じファイルを使っています。

## 標準出力への書き込み

`日本` と改行は UTF-8 で計 7 バイトです。[write](functions.md#バイト入出力) が一部だけを書き込んだ場合、転送したバイト数だけポインタを進めて残りを送ります。

<!-- example: write.crumb -->

## ループとブロック引数

1 から 10 の合計を計算し、終了コード 55 を返します。`^loop` の引数に注目してください。初回は 1 と 0、次回からは更新した値が渡されます。

<!-- example: sum.crumb -->

## 構造体と間接呼び出し

`$Point` を分解する関数をポインタ経由で呼び出し、2 つの戻り値の合計 42 を返します。

<!-- example: point.crumb -->

## メモリ上の真偽値

`0xFF` を [i1](memory.md#i1-のメモリ表現) として読み直し、格納すると 1 バイト全体が `0x01` になります。正常時の終了コードは 1 です。

<!-- example: flags.crumb -->

## 手元で試す

[ビルド](start.md)の後、リポジトリのルートで実行します。`write` を `sum`、`point`、`flags` に変えるとほかの例も試せます。

```sh
target/release/crumb examples/write.crumb -o target/example.ll
clang -O2 target/example.ll -lm -o target/example
target/example
echo $?
```
