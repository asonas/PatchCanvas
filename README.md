# Patch Canvas

モジュールを線でつないで音を作る、楽器プラグインの試作です。
Ferritron 2.5.0 で作り、AU、VST3、CLAP、単体アプリになります。

![Patch Canvas の画面](docs/screen.png)

画面は英語です。波形やフィルターの特性、シーケンサーの音を 2 色の図で編集します。
画面は Ferritron の WebView で動き、音の処理とパッチの読み書きは Rust が担当します。
作りは [paultal さんの音作りエンジンの画面](https://x.com/itspaultal/status/2136164159242805575)から始めました。

## 動かす

```sh
open "target/bundled/Patch Canvas.app"
```

初回は起動するとすぐに `echo_pluck` が鳴ります。上部の Stop（四角）か Space で止められます。
2 回目からは前回の状態を復元します。
別のパッチで開く時は、終了してから次のように指定します。

```sh
open "target/bundled/Patch Canvas.app" --args "$PWD/patches/wind.patch"
```

## プリセット

左上のファイル名を押して **Presets** を開きます。再生中に選ぶと先頭から鳴ります。停止中はパッチだけが切り替わります。
未保存の変更があるときは、切り替える前に確認が出ます。残したい場合は **Cancel** を選び、**Save As…** で保存してください。

| メニュー | ファイル名 | 内容 |
| --- | --- | --- |
| Bass | `bass.patch` | 8 分音符で 1 オクターブを行き来する低い音 |
| Synth | `synth.patch` | 16 分音符で 8 音を繰り返す。左右で違う間隔のエコー付き |
| Chord | `chord.patch` | 4 音の和音を、長・長・短で刻む |
| Pad | `pad.patch` | 同じ和音を、左右 4 つずつのノコギリ波で長く伸ばす |
| Song | `song.patch` | 上の 4 つをまとめた曲。64 小節、2 分 22 秒で、終わると先頭に戻る |
| Echo pluck | `echo_pluck.patch` | 一定の間隔で鳴るノコギリ波に、フィルターとエコー |
| Acid steps | `acid_steps.patch` | 4 音の繰り返しと、強く響くフィルター |
| Wind | `wind.patch` | ノイズとゆっくり動くフィルター、ステレオの残響 |
| Keyboard lead | `midi_lead.patch` | MIDI 鍵盤で弾くリード。音符が来るまで無音 |
| Feedback drone | `feedback_drone.patch` | 出力を入力に戻して持続音を作る |
| Macro sweep | `macro_sweep.patch` | Macro 1 を上げるとフィルターが開く |

プリセットは `patches/` のファイルをビルド時に取り込んでいます。編集中のファイルを外から書き換えたいときは **Open Patch…** で直接開きます。

### Bass で音を並べる

1. **Presets → Bass** を開き、**Steps · bass line** の右上の矢印でグリッドを拡大します。
2. 1 列が 1 音です。マスを押すとその高さの音が入り、同じマスをもう一度押すと休符になります。横にドラッグすると続けて入力できます。キーボードでは矢印キーで移動し、Enter で音と休符を切り替え、Delete で音を消せます。
3. **Root Note** と **Scale** で基準音と音階を選びます。左上の **Do Re Mi** と **ABC** で音名の表記を切り替えます。音名の基準は 55 Hz（A1）です。発振器の周波数や、同じ入力につないだ別のシーケンサーの値によって実際の音の高さは変わります。
4. **16** を押すと、初回は前半 8 段を後半にコピーします。**8** に戻しても後半の編集は残ります。1〜16 の任意の段数は **Inspector → Module → Steps** で指定できます。
5. 再生中に列番号か画面上部の点の並びを押すと、そのシーケンサーだけが指定した段に移ります。右上の矢印をもう一度押すと拡大前の表示に戻ります。

### 曲を変える

曲の 4 つの音は、1 つずつのプリセットと同じ部品と値でできていて、全部が 1 つの `clock` で動きます。
展開は、8 段のシーケンサーが決めています。1 段が 8 小節です。対象を選ぶと **Inspector → Module** で ID を確認できます。

| 部品 | 決める事 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `bass_on` | ベース | 休み | 刻む | 刻む | 全部 | 休み | 刻む | 全部 | 休み |
| `synth_on` | シンセ | 刻む | 刻む | 全部 | 全部 | 休み | 刻む | 全部 | 刻む |
| `chord_on` | コード | 休み | 休み | 刻む | 刻む | 刻む | 刻む | 全部 | 休み |
| `key` | 全体の高さ（半音） | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 2 |
| `lift` | シンセの高さ（半音） | 0 | 0 | 0 | 12 | 0 | 0 | 14 | 2 |
| `bright` | 音の明るさ | -8 | -3 | -2 | 6 | -5 | 0 | 8 | -9 |

`_on` の部品では、-12 が休み、0 が刻む、12 が全部です。パッドは最初から最後まで鳴ります。
和音は `voice_1` から `voice_4` で決め、1 段が 1 小節です。
速さは `clock` の `rate` で、16 分音符が 1 秒に鳴る回数です（7.2 で 108 BPM）。
変えたら、`synth_echo_l` と `synth_echo_r` の時間も合わせます（いまは 8 分音符 1.5 個分と 2 個分）。

## 画面の読み方

| 見える物 | 意味 |
| --- | --- |
| 線 | 実線は音声、破線は CV やゲート。端子にポインターを置くと名前が出る |
| 端子 | 左が入力、右が出力。四角はゲート |
| 上部の帯 | 選択した Steps の各段と現在位置。Steps がなければ左右の出力レベル |
| BPM | 最初の Clock の周波数を 1 拍 4 パルスとして換算した値。Clock があるときに表示 |
| Filter の曲線 | 48 kHz での変調前の周波数特性 |
| Output のメーター | 停止中は設定したゲイン、再生中は左右のマスター出力レベル |

## 操作

左上のファイル名から **Quick Guide** を開けます。ショートカットはエディターにキー入力が届くときに使えます。

| する事 | 操作 |
| --- | --- |
| 再生・停止 | 上部の Play と Stop、または Space |
| モジュールを足す | 下部の + か A で **Add Module** を開き、種類を選ぶ |
| 選ぶ・動かす | V で選択ツール。見出しをドラッグするか、見出しにフォーカスして矢印キーで動かす。Shift とドラッグでグリッドに合わせる |
| 折りたたむ・戻す | 見出しの右端のボタン、見出しのダブルクリック、または見出しで Enter |
| つなぐ | C で接続ツール。出力と入力を順に押すか、端子から端子へドラッグする。Esc で中断 |
| 外す | 同じ端子の組をもう一度選ぶか、端子を右クリックする。複数の接続がある場合は **Inspector → Connections** で選ぶ |
| 音を変える | Oscillator の波形と周波数を指定する。Filter の点は左右でカットオフ、上下で共振を調整する。Envelope は各点をドラッグする |
| 数値入力・改名 | I で **Inspector** を開く。**Module** で値を入力し、ID は **Rename** で確定する |
| 全体の音量・マクロ | **Inspector → Master** で Level と Macro 1〜8 を調整する |
| 複製・削除 | 選択して Cmd+D または Delete。Inspector の **Duplicate** と **Remove** も使える |
| 画面の移動・拡大 | 余白をドラッグするかスクロール。H で移動ツール。+ と - で拡大・縮小、F で全体表示 |
| 並べ直す | 左上のメニューから **Arrange Modules** |
| 取り消し・やり直し | Cmd+Z、Shift+Cmd+Z |
| 開く・保存・別名保存 | Cmd+O、Cmd+S、Shift+Cmd+S |
| 配色 | 右上の歯車か P で **Colors** を開く |

初期配色は Paper が `#f1f5f9`、Ink が `#1e293b` です。5 組の見本から選ぶか、各色をカラーピッカーや 6 桁の 16 進数で指定できます。**Swap colors** で 2 色を入れ替え、**Reset colors** で初期配色に戻せます。配色は Ferritron の設定に保存され、インスタンス間で共有されます。

## 文字で編集する

**Save As…** で保存する `.patch` は TOML 形式です。モジュール、位置、各設定値、ケーブルをまとめて保存します。書き方は [docs/patch-format.md](docs/patch-format.md) にあります。

開いているファイルを外部のテキストエディターで保存すると、Patch Canvas に未保存の変更がなければ演奏中でも反映します。読み込めない場合は理由を表示し、それまでの音を維持します。
左上のファイル名に `*` が付いているときは未保存です。外部での変更と重なった場合は **Save As…** で編集中の内容を別名で保存するか、**Reload from Disk** でディスク上の内容を読み直せます。

窓を開かず、音も鳴らさずに確かめる道具もあります。

```sh
cargo run --release --bin patch-tool -- check patches/wind.patch
cargo run --release --bin patch-tool -- render patches/wind.patch out.wav --seconds 8
cargo run --release --bin patch-tool -- picture patches/wind.patch out.png --night
cargo run --release --bin patch-tool -- modules
```

`picture` は旧ドット版の画像を書き出します。`--presets` で旧版のプリセット棚、`--night` で夜の配色になります。新しいエディターの画面は単体アプリかプラグインで確認してください。

## 作る

Rust 1.99 以上と、VST3 と CLAP の SDK（`~/Ferritron/SDK`）が要ります。
`Cargo.toml` は、ghq 配下の `github.com/asonas/PatchCanvas` から、`github.com/Ztraqto/Ferritron/.worktrees/verify-macos-arm64` を相対パスで参照します。動作確認に使ったのは macOS 用の修正を含む Ferritron 2.5.0（`f30f137407c4`）です。
別の場所でビルドする場合は、`Cargo.toml` の `ferritron` と `ferritron-graph` のパスと、下記の `FERRITRON_HOME` を手元の配置に合わせてください。

ビルド済みの画面を `ui/index.html` に同梱しているので、通常のビルドと起動には Node.js は不要です。`web/` のソースを変更したときは、先にプロジェクトのルートで次を実行します。

```sh
npm --prefix web ci
npm --prefix web test
npm --prefix web run build
```

これで `ui/index.html` が更新されます。次に Rust 側をビルドし直して、画面をアプリとプラグインに組み込みます。画面は Ferritron の `window.ferritron` を使うので、HTML をブラウザーで直接開いても楽器としては動作しません。

```sh
export FERRITRON_HOME="$PWD/../../Ztraqto/Ferritron/.worktrees/verify-macos-arm64"
cargo test --lib
cargo test --lib --features alloc-check
cargo build --release --bin patch-tool
cargo run --release --manifest-path "$FERRITRON_HOME/Cargo.toml" -p ferritron-cli -- ferritron bundle patch-canvas --no-install
scripts/app-icon.sh "target/bundled/Patch Canvas.app" target/release/patch-tool
```

できたプラグインとアプリは `target/bundled/` に入ります。
Ferritron はアプリのアイコンを扱わないので、最後の行で後から入れます。
`alloc-check` を付けたテストは、音の処理がメモリーを確保しない事も見ます。
テストに `PATCH_CANVAS_SHOTS=<フォルダ>` を付けると、旧ドット版の回帰テスト用画像を書き出します。

## 見た目を直す

| 直したい物 | 場所 |
| --- | --- |
| 画面全体、ショートカット | `web/src/App.jsx`、`web/src/styles.css` |
| モジュールの寸法と配置 | `web/src/modules.js`、`web/src/layout.js` |
| 音階とグリッド | `web/src/Steps.jsx`、`web/src/notes.js` |
| 波形、フィルター、メーター、ケーブル | `web/src/Graphs.jsx`、`web/src/Signal.jsx` |
| 詳細設定と配色 | `web/src/Inspector.jsx`、`web/src/Palette.jsx` |

旧ドット版は `patch-tool picture` と回帰テスト用に残しています。1 点は 2 ポイントで、1280×780 の窓では 640×390 点になります。`src/look/` 内の `icons.txt` と `font.txt` が印と英数字、`solids.rs` と `toys.rs` が立体、`palette.rs` が昼と夜の配色です。`cargo test --lib golden` で `src/look/golden/` の見本と 1 点ずつ比較します。

## ファイルの役割

| ファイル | 役割 |
| --- | --- |
| `src/catalogue.rs` | モジュール 16 種類の名前、値の範囲、端子、説明 |
| `src/patch.rs`、`src/message.rs` | `.patch` の読み書きと、日本語・英語の誤りの文 |
| `src/presets.rs` | Presets メニューの一覧 |
| `src/document.rs` | 編集、取り消し、保存、外からの変更 |
| `src/engine.rs`、`src/dsp.rs` | 鳴らしたまま差し替わる音の処理と、絵に渡す動きの記録 |
| `src/watch.rs` | DAW の復元とファイルの変更を見る係 |
| `web/src/native.js`、`src/bridge.rs` | 画面からの操作と Rust からのパッチ、再生位置、出力レベルを受け渡す |
| `src/dialog.rs` | macOS のファイル選択と保存ダイアログ |
| `src/editor/`、`src/look/` | 旧ドット版の描画と回帰テスト |

## 決まった制限

- 鍵盤で弾けるのは 1 音ずつで、和音は弾けません。
- 鳴らしている間は、DAW が止まっていても鳴ります。テンポにも合わせません。
- プリセットはエディターの **Presets** から選びます。DAW のプリセットの一覧には出ません。
- DAW から動かせる値は、音量、鳴らす・止める、つまみ 1〜8 です。ほかの値は、`macro` モジュールをつないで動かします。
- 輪になった接続には、64 サンプルの遅れが入ります。

## 使わせてもらっている物

新しい画面には React と Phosphor Icons を使っています。ライセンスは `ui/index.html` に同梱しています。

旧ドット版の日本語の字は PixelMplus 10 です（Copyright (C) 2013 itouhiro、Copyright (C) 2002-2013 M+ FONTS PROJECT）。
使用条件は [src/look/pixelmplus/LICENSE](src/look/pixelmplus/LICENSE) にあります。
