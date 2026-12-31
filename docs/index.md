---
title: ホーム
hide:
  - navigation
  - toc
  - footer
---

<div class="hero" markdown>
<div class="intro" markdown>

<span class="version">{{version}}</span>

# Crumb

**コンパイラのための低水準の中間表現**

Crumb は SSA 形式の IR です。プログラムの型と制御フローを検証し、LLVM IR に変換します。

[使ってみる :material-arrow-right:](start.md){ .md-button .md-button--primary }
[命令一覧](instructions.md){ .md-button }

</div>
<img src="assets/loaf.svg" width="480" height="340" alt="" class="loaf">
</div>

<div class="paths" markdown>

[**:material-code-braces: 言語仕様**<span>型やメモリ操作の規則を調べる。</span>](syntax.md)

[**:material-file-code-outline: サンプル集**<span>ループや間接呼び出しを試す。</span>](examples.md)

[**:material-language-rust: Rust API**<span>変換結果や診断をコードから取得する。</span>](rust.md)

</div>

## 最初のプログラム

```text
fn @main() -> i32 {
^entry:
    %answer = add i32 20, 22
    ret %answer
}
```

`add` が計算した 42 を `@main` の戻り値にします。[ガイド](start.md)で、ファイルへの保存から実行結果の確認までを試せます。
