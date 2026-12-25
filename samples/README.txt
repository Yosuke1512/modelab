modelab の授業のサンプル

スクリプト（.m）はダブルクリックでエディタに開く。F5（「実行」）で全体を、Ctrl+Enter でカーソルのあるセクション（%% から次の %% まで）を実行する。
図（.mld）はダブルクリックで開く。式のないブロックは、記号と同じ名前のワークスペースの変数を使うので、先に対応するスクリプトを実行する。
書き換えても、アプリの「授業のサンプルを開く」で元のファイルが上書きされることはない（元に戻したいファイルは、消してからもう一度開く）。

  lesson01_basics.m               言語の基本（行列の計算、グラフ、くり返し、help）
  lesson02_transfer_functions.m   伝達関数の作り方、極と零点、直列・並列・フィードバック、約分
  lesson03_step_response.m        1 次遅れ系と 2 次遅れ系のステップ応答、減衰比、特性値
  lesson04_frequency_response.m   ボード線図、ゲイン余裕と位相余裕、ナイキスト線図
  lesson05_stability.m            極と安定性、ゲインを変えたときの閉ループの極、ラウスの安定判別
  lesson06_steady_state_error.m   定常偏差（0 型・1 型、ステップ入力・ランプ入力）
  lesson07_block_diagrams.m       ブロック線図（feedback.mld、servo.mld と motor.mld）
  lesson08_pid.m                  PID 制御と外乱（pid_control.mld、disturbance.mld）
  lesson09_discrete.m             離散時間の系（c2d、サンプル時間の影響）
  lesson10_simulation.m           図のシミュレーションと、多入出力のブロック（tank_control.mld と tanks.mld）

  feedback.mld       センサー H のあるフィードバック
  servo.mld          モーターの角度の制御。M ブロックの中身は motor.mld
  motor.mld          モーター（電圧 → 角速度 → 角度）
  pid_control.mld    PID 制御のループ
  disturbance.mld    制御対象の入力に外乱 D が加わるループ
  tank_control.mld   つながった 2 つの水槽の水位の制御。P ブロックの中身は tanks.mld
  tanks.mld          つながった 2 つの水槽（2 入力 2 出力）

手順を追う説明は、アプリの上の「チュートリアル」にある（同じ文書: https://github.com/Yosuke1512/modelab/blob/main/docs/tutorial.md）。
