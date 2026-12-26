# パッチファイル

`.patch` は TOML です。`name`、`cables`、`[modules.id]` を書きます。
id は英小文字で始め、英小文字・数字・`_`・`-` を使えます。
各モジュールに `type` と項目を書き、`at = [x, y]` で位置を指定します。
項目と位置は省略できます。項目は既定値、位置は自動配置になります。
数は数値または `"1.2 kHz"`、`"250 ms"` のような文字列です。
選択項目は `"saw"` のような文字列です。数値も選択肢の文字として照合します（例: `number = 1` は選択肢 `"1"`）。
ケーブルは `"osc.out -> filter.in"` の形です。同じ入力への接続は加算されます。
CV はオクターブ（1.0 が 1 オクターブ）、gate は 0 または 1 です。
MIDI pitch_cv は A3（MIDI 57、220 Hz）を 0 とします。
フィードバックは深さ優先で輪を閉じる接続だけをエンジン側で遅らせます。
短い例は `patches/echo_pluck.patch`、長い例は `patches/song.patch` です。

## ファイルに保存する設定

**Save** と **Save As…** はパッチ名、接続、モジュールの種類と位置、各モジュールの値を TOML で書き出します。省略していた値にも保存時の設定が入ります。コメントや元の書式は残りません。
**Inspector → Master** の Level、Macro 1〜8 と再生状態はホストのパラメーターです。**Colors** の配色はインスタンス共通の設定です。これらは `.patch` に含まれません。

以前の小さなタイル用の格子に沿った配置は、開くと画面のモジュールの大きさに合わせて表示します。開いただけでは `at` を変更しません。モジュールを移動すると、表示中の配置をパッチに反映します。

## モジュールの項目と端子

| type | 項目 key | 入力 | 出力 |
| --- | --- | --- | --- |
| oscillator | waveform, frequency, amplitude | pitch_cv | out |
| noise | color, amplitude |  | out |
| midi_input | glide |  | pitch_cv, gate, velocity |
| macro | number, scale, offset |  | out |
| clock | rate, width |  | gate |
| sequencer | steps, step_1, step_2, step_3, step_4, step_5, step_6, step_7, step_8, step_9, step_10, step_11, step_12, step_13, step_14, step_15, step_16, rest_mask, root_note, scale_mode, solfege, tail_initialized | clock | pitch_cv |
| lfo | rate, waveform, depth, offset |  | out |
| adsr_envelope | attack, decay, sustain, release | gate | out |
| scale | amount, offset | in | out |
| filter | mode, cutoff, resonance | in, cutoff_cv | out |
| vca | gain | in, cv | out |
| mixer | level_1, level_2, level_3, level_4 | in1, in2, in3, in4 | out |
| drive | drive, mix | in | out |
| delay | time, feedback, mix | in | out |
| reverb | size, damping, mix | in | left, right |
| output | level | left, right |  |

## シーケンサーの段数と休符

`sequencer` は画面では **Steps** と表示されます。`steps` は 1〜16 の整数です。省略すると従来どおり 8 段になります。`clock` 入力の最初の立ち上がりで 1 段目から始まり、最後の段の次は 1 段目に戻ります。`step_1` から `step_16` の値は発振器の周波数に対する半音数（−36〜38 の整数、既定値 0）です。段数を短くしても、範囲外の段の設定は保存されます。

画面で 8 段から 16 段に伸ばすと、後半が未初期化の場合は前半の音と休符をコピーします。ファイルで `steps = 16` と直接指定した場合、省略した段の値は 0 です。すべて 0 の後半を 8 段表示の間も明示的に保持したい場合は `tail_initialized = 1` と書きます。

`rest_mask` は 0〜65535 の整数です。最下位ビットが 1 段目、最上位ビットが 16 段目に対応します。既定値の 0 では全段が鳴ります。例えば `rest_mask = 32769` なら 1 段目と 16 段目が休符です。休符中の `pitch_cv` は 0 を出力し、直結した発振器を消音します。複数のシーケンサーを直結した場合は、どれか 1 つが休符ならその発振器が休みます。`scale` などを経由した場合は数値だけを渡します。休符を解除すると保存していた半音数に戻ります。

次の 4 項目は編集画面の設定です。画面の **Root Note** や **Scale** を変えると、元の音階に含まれる段の半音数も書き換わります。音階の音数が同じなら同じ位置の音に、異なる場合は移調先に近い音に移します。元の音階にない音の値はそのままです。ファイル上で `root_note` や `scale_mode` だけを変えても、保存済みの半音数は変わりません。

- `root_note` はグリッドの基準音の MIDI ノート番号です（12〜59、既定値 33）。音名表示では `step_1 = 0` のような変化量 0 の段を A1（55 Hz）とみなします。実際の高さは接続先の発振器と入力 CV の合計で決まります。
- `scale_mode` は 0 が Natural Minor、1 が Major、2 が Dorian、3 が Mixolydian、4 が Minor Pentatonic、5 が Major Pentatonic、6 が Chromatic です。既定値は 0 です。
- `solfege` は 0 が ABC、1 が Do Re Mi の表記です。既定値は 0 です。
- `tail_initialized` は 9〜16 段目の初期化状態です。0 が未初期化、1 が初期化済みで、既定値は 0 です。

## 1 つの時計で曲を作る

`patches/song.patch` は、上の部品だけでできています。組み立て方は 3 つです。

- 時計を割る。`sequencer` の 12 は 1.0 なので、gate の 1 として使えます。段を 12、0 の 2 つにして `clock` につなぐと、半分の速さの時計になります。12 を 7 つと 0 を 1 つ並べると、8 回に 1 回の時計になります。
- 高さを足す。同じ `pitch_cv` に 2 本つなぐと足し算になります。和音の進行の上で、短い繰り返しを動かせます。
- 音を間引く。`gain = 0` の `vca` は、`cv` が 0 以下の間は gate を通しません。`cv` に、刻みの `sequencer`（12 か 0）と、節の `sequencer`（-12、0、12）の両方をつなぐと、節ごとに、休む、刻む、全部鳴らす、を選べます。
