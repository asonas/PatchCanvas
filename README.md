# Patch Canvas

モジュールを線でつないで音を作る、楽器プラグインの試作です。
Ferritron 2.5.0 で作り、AU、VST3、CLAP、単体アプリになります。
画面は [paultal さんの音作りエンジンの画面](https://x.com/itspaultal/status/2136164159242805575)を見本にしました。

## 動かす

```sh
open "../patch-canvas-app/Patch Canvas.app"
```

開くとすぐに `echo_pluck` が鳴ります（最大で -21 dBFS ほど）。Space か、上の RUN で止まります。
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
| macro_sweep | Macro 1（DAW から動かせる値）でフィルターが開く |

## 操作

| する事 | 操作 |
| --- | --- |
| モジュールを足す | 左の一覧をクリックするか、キャンバスへドラッグ |
| つなぐ | 端子から端子へドラッグ。つながった入力から引くと、付け替えるか外せる |
| 値を変える | 値を上下にドラッグ。ダブルクリックで `1.2k` のように打ち込む |
| 選ぶ | クリック、Shift を押しながらドラッグで範囲 |
| 移動と拡大 | 背景をドラッグ、2 本指のスクロール、ピンチ、F で全体、Cmd+0 で 100% |
| 編集 | Delete、Cmd+D、Cmd+Z、Shift+Cmd+Z |
| ファイル | Cmd+S、Cmd+O（単体アプリだけ。DAW では曲の保存を優先し、上の SAVE と OPEN を使う） |

## 文字で編集する

パッチは文字のファイルです。開いたまま別のエディタや AI で書き換えて保存すると、鳴らしたまま反映されます。
書き間違いは、行番号と理由が上に赤く出て、それまでの音が続きます。書き方は [docs/patch-format.md](docs/patch-format.md) にあります。

音を鳴らさずに確かめる道具もあります。

```sh
cargo run --release --bin patch-tool -- check patches/wind.patch
cargo run --release --bin patch-tool -- render patches/wind.patch out.wav --seconds 8
cargo run --release --bin patch-tool -- modules
```

## 作る

Rust 1.99 以上と、VST3 と CLAP の SDK（`~/Ferritron/SDK`）が要ります。
`Cargo.toml` は、macOS の修正を入れた Ferritron の作業用フォルダを指しています。

```sh
export FERRITRON_HOME=~/ghq/github.com/Ztraqto/Ferritron/.worktrees/verify-macos-arm64
cargo test --lib
cargo test --lib --features alloc-check
cargo run --release --manifest-path "$FERRITRON_HOME/Cargo.toml" -p ferritron-cli -- ferritron bundle patch-canvas --no-install
```

できたプラグインとアプリは `target/bundled/` に入ります。
`alloc-check` を付けたテストは、音の処理がメモリーを確保しない事も見ます。
テストに `PATCH_CANVAS_SHOTS=<フォルダ>` を付けると、画面の画像を書き出します。

## ファイルの役割

| ファイル | 役割 |
| --- | --- |
| `src/catalogue.rs` | モジュール 16 種類の名前、値の範囲、端子、説明 |
| `src/patch.rs`、`src/message.rs` | `.patch` の読み書きと、日本語・英語の誤りの文 |
| `src/document.rs` | 編集、取り消し、保存、外からの変更 |
| `src/engine.rs`、`src/dsp.rs` | 鳴らしたまま差し替わる音の処理 |
| `src/watch.rs` | DAW の復元とファイルの変更を見る係 |
| `src/editor/` | 画面 |

## 決まった制限

- 鍵盤で弾けるのは 1 音ずつで、和音は弾けません。
- RUN の間は、DAW が止まっていても鳴ります。テンポにも合わせません。
- DAW から動かせる値は、音量、RUN、Macro 1〜8 です。ほかの値は、`macro` モジュールをつないで動かします。
- 輪になった接続には、64 サンプルの遅れが入ります。
