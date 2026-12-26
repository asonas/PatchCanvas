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

| type | 項目 key | 入力 | 出力 |
| --- | --- | --- | --- |
| oscillator | waveform, frequency, amplitude | pitch_cv | out |
| noise | color, amplitude |  | out |
| midi_input | glide |  | pitch_cv, gate, velocity |
| macro | number, scale, offset |  | out |
| clock | rate, width |  | gate |
| sequencer | steps, step_1, step_2, step_3, step_4, step_5, step_6, step_7, step_8 | clock | pitch_cv |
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

## 1 つの時計で曲を作る

`patches/song.patch` は、上の部品だけでできています。組み立て方は 3 つです。

- 時計を割る。`sequencer` の 12 は 1.0 なので、gate の 1 として使えます。段を 12、0 の 2 つにして `clock` につなぐと、半分の速さの時計になります。12 を 7 つと 0 を 1 つ並べると、8 回に 1 回の時計になります。
- 高さを足す。同じ `pitch_cv` に 2 本つなぐと足し算になります。和音の進行の上で、短い繰り返しを動かせます。
- 音を間引く。`gain = 0` の `vca` は、`cv` が 0 以下の間は gate を通しません。`cv` に、刻みの `sequencer`（12 か 0）と、節の `sequencer`（-12、0、12）の両方をつなぐと、節ごとに、休む、刻む、全部鳴らす、を選べます。
