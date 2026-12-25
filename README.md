# Patch Canvas

モジュールを線でつないで音を作る、楽器プラグインの試作です。
Ferritron 2.5.0 で作り、AU、VST3、CLAP、単体アプリになります。

![Patch Canvas の画面](docs/screen.png)

画面は全部、点とローポリの立体で描いています。押せる物と値の種類は、言葉ではなく印で表します。
字で出るのは、数、自分で付けた名前、間違いの説明と、指している物の名前だけです。名前は下の帯に出ます。
作りは [paultal さんの音作りエンジンの画面](https://x.com/itspaultal/status/2136164159242805575)から始めました。

## 動かす

```sh
open "../patch-canvas-app/Patch Canvas.app"
```

開くとすぐに `echo_pluck` が鳴ります（最大で -21 dBFS ほど）。Space か、上の帯の三角の印で止まります。
2 回目からは、前に終了した時の続きが開きます。
別のパッチで開く時は、終了してから次のように指定します。

```sh
open "../patch-canvas-app/Patch Canvas.app" --args "$PWD/patches/wind.patch"
```

| パッチ | 内容 |
| --- | --- |
| echo_pluck | 一定の間隔で鳴るノコギリ波に、フィルターとエコー |
| acid_steps | 4 音の繰り返しと、強く響くフィルター |
| wind | ノイズとゆっくり動くフィルター、ステレオの残響 |
| midi_lead | MIDI の鍵盤で弾く。音符が来るまで無音 |
| feedback_drone | 出力を入力に戻す輪 |
| macro_sweep | つまみ 1（DAW から動かせる値）でフィルターが開く |

## 絵の読み方

| 見える物 | 意味 |
| --- | --- |
| 色 | 橙は音の元、緑は動かす物、紫は音を変える物、朱は出口 |
| 立体 | モジュールの種類。鳴っている間は、本物の値で動く |
| 線の明るさ | そこを通っている信号の強さ。光は左から右へ流れる |
| 端子の形 | 丸は音、ひし形は動かす値、四角は打つ合図 |
| 珊瑚色 | いま鳴っている物、選んでいる物、知らせ |

## 操作

右上の「?」を押すと、同じ事が印で出ます。

| する事 | 操作 |
| --- | --- |
| モジュールを足す | 左の棚を押すか、中央へ引いて置く |
| つなぐ | 端子から端子へ引く。つながった入力から引くと、付け替えるか外せる |
| 値を変える | モジュールの前面の印を引く。Shift で細かく。ダブルクリックで `1.2k` のように打ち込む |
| 形を選ぶ | 波形などの印を押すと、全部の印が出る |
| 選ぶ | 押す。Shift を押しながら地面を引くと範囲 |
| 複製、削除、外す | 選ぶと出る印。Cmd+D と Delete でもよい |
| 名前を変える | 選んでから、下の帯の名前を押す |
| 移動と拡大 | 地面を引く、2 本指のスクロール、ピンチ。上の帯の印で全体、Cmd+0 で等倍 |
| 並べ直す | 上の帯の、箱が 3 つつながった印 |
| 取り消し | Cmd+Z、Shift+Cmd+Z |
| ファイル | 上の帯の印。Shift を押しながら保存すると別名 |
| 単体アプリだけの鍵 | Space で鳴らす・止める、F で全体、L で整列、Cmd+S、Cmd+O。DAW では DAW の物を優先する |
| 昼と夜 | 右上の太陽か月 |

## 文字で編集する

パッチは文字のファイルです。開いたまま別のエディタや AI で書き換えて保存すると、鳴らしたまま反映されます。
反映されると、ファイル名の横に回る矢印が 2 秒出ます。
書き間違いは、行番号と理由が左下の紙片に出て、それまでの音が続きます。書き方は [docs/patch-format.md](docs/patch-format.md) にあります。

窓を開かず、音も鳴らさずに確かめる道具もあります。

```sh
cargo run --release --bin patch-tool -- check patches/wind.patch
cargo run --release --bin patch-tool -- render patches/wind.patch out.wav --seconds 8
cargo run --release --bin patch-tool -- picture patches/wind.patch out.png --night
cargo run --release --bin patch-tool -- modules
```

## 作る

Rust 1.99 以上と、VST3 と CLAP の SDK（`~/Ferritron/SDK`）が要ります。
`Cargo.toml` は、macOS の修正を入れた Ferritron の作業用フォルダを指しています。

```sh
export FERRITRON_HOME=~/ghq/github.com/Ztraqto/Ferritron/.worktrees/verify-macos-arm64
cargo test --lib
cargo test --lib --features alloc-check
cargo build --release --bin patch-tool
cargo run --release --manifest-path "$FERRITRON_HOME/Cargo.toml" -p ferritron-cli -- ferritron bundle patch-canvas --no-install
scripts/app-icon.sh "target/bundled/Patch Canvas.app" target/release/patch-tool
```

できたプラグインとアプリは `target/bundled/` に入ります。
Ferritron はアプリのアイコンを扱わないので、最後の行で後から入れます。
`alloc-check` を付けたテストは、音の処理がメモリーを確保しない事も見ます。
テストに `PATCH_CANVAS_SHOTS=<フォルダ>` を付けると、画面の画像を書き出します。

## 見た目を直す

1 点は 2 ポイントです。絵は色の番号だけの小さな画像（1280x780 の窓で 640x390 点）で、昼と夜は色の表を替えるだけです。

| 直したい物 | 場所 |
| --- | --- |
| 印 | `src/look/icons.txt`。`#` と `.` で描いてある |
| 英数字 | `src/look/font.txt`。日本語は `src/look/pixelmplus/` の字体 |
| 立体 | `src/look/solids.rs` |
| 色 | `src/look/palette.rs` |

`src/look/golden/` に見本の絵があり、`cargo test --lib golden` が 1 点ずつ比べます。

## ファイルの役割

| ファイル | 役割 |
| --- | --- |
| `src/catalogue.rs` | モジュール 16 種類の名前、値の範囲、端子、説明 |
| `src/patch.rs`、`src/message.rs` | `.patch` の読み書きと、日本語・英語の誤りの文 |
| `src/document.rs` | 編集、取り消し、保存、外からの変更 |
| `src/engine.rs`、`src/dsp.rs` | 鳴らしたまま差し替わる音の処理と、絵に渡す動きの記録 |
| `src/watch.rs` | DAW の復元とファイルの変更を見る係 |
| `src/editor/` | 操作と、本物の信号を絵に渡す部分 |
| `src/look/` | 点とローポリの絵 |

## 決まった制限

- 鍵盤で弾けるのは 1 音ずつで、和音は弾けません。
- 鳴らしている間は、DAW が止まっていても鳴ります。テンポにも合わせません。
- DAW から動かせる値は、音量、鳴らす・止める、つまみ 1〜8 です。ほかの値は、`macro` モジュールをつないで動かします。
- 輪になった接続には、64 サンプルの遅れが入ります。
- 窓の題名の帯、ファイルを選ぶ窓、メニューは macOS の物で、点の絵にはなりません。

## 使わせてもらっている物

日本語の字は PixelMplus 10 です（Copyright (C) 2013 itouhiro、Copyright (C) 2002-2013 M+ FONTS PROJECT）。
使用条件は [src/look/pixelmplus/LICENSE](src/look/pixelmplus/LICENSE) にあります。
