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
例は `patches/echo_pluck.patch` を参照してください。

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

編集は `Document::edit` を通し、連続操作は `begin_gesture` と `end_gesture` で囲みます。
`set_value` の項目番号と `Port::port` は catalogue の並びに対応する 0 始まりの番号です。
`on_change` は文書のロック中に同期実行されるので、コールバックから文書を再度呼ばないでください。
DAW 保存用の TOML は `.patch` 本文、ファイルの場所、dirty、比較用の baseline を含みます。
画面は `instance.shared::<Shared>()` で共有状態を取得できます。
仮画面は復元番号の同期、ファイル確認、`Link::collect` も呼んでいます。
