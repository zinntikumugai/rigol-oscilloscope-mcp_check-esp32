# 配線(ESP32-S3-WROOM-1 → RIGOL MHO98 ロジックプローブ)

**配線替えは不要。** 16本すべてを下表どおりに一度つなげば、どのモードもそのまま観測できる。
ピンは全モード固定で、モードによって使わないピンは入力(弱プルアップ)に戻る。

| LA ch | ESP32-S3 GPIO | 信号 | 使うモード |
|---|---|---|---|
| D0 | GPIO1 | PWM 出力 / パラレル CLK | pwm, parallel |
| D1 | GPIO2 | UART TX / LIN | uart, lin |
| D2 | GPIO4 | I2C SCL | i2c |
| D3 | GPIO5 | I2C SDA | i2c |
| D4 | GPIO6 | SPI SCLK | spi |
| D5 | GPIO7 | SPI MOSI | spi |
| D6 | GPIO15 | SPI CS(アクティブLow) | spi |
| D7 | GPIO16 | CAN TX(ロジックレベル) | can |
| D8 | GPIO8 | パラレル bit0 | parallel |
| D9 | GPIO9 | パラレル bit1 | parallel |
| D10 | GPIO10 | パラレル bit2 | parallel |
| D11 | GPIO11 | パラレル bit3 | parallel |
| D12 | GPIO12 | パラレル bit4 | parallel |
| D13 | GPIO13 | パラレル bit5 | parallel |
| D14 | GPIO14 | パラレル bit6 | parallel |
| D15 | GPIO17 | パラレル bit7 | parallel |
| **GND** | **GND** | プローブのGND(**必須**) | 全モード |

**GPIO18 は内部用**(UART ドライバのダミー受信ピン)。何も接続しない。

同じ表は稼働中のデバイスから `GET /api/pins` でも取れる(Web画面の下部にも表示)。

## オシロ側の設定

- **ロジックアナライザ D0〜D15 を有効化**し、**しきい値を 1.65 V 前後**(3.3V CMOS)にする。
  rigol-oscilloscope-mcp なら `configure_logic_analyzer(enabled=true, pods={"1": {"enabled": true, "threshold_v": 1.65}, "2": {"enabled": true, "threshold_v": 1.65}})`。
  この呼び出しは `GET /api/status` の `scope_hint.setup[0]` にそのまま入っている
- GND は必ずESP32のGNDとプローブのGNDを接続する。USBでPCにつないだESP32とオシロのGNDが
  別経路でつながる点に注意(MHO98は非絶縁。ESP32はPCのUSBバス給電で使い、他の電源系と混ぜない)

## 使わないピン(理由)

GPIO0/3/45/46(ストラップ)、GPIO19/20(USB)、GPIO26〜37(Flash/PSRAM。N8R8等のOctal版は35〜37も使用)、
GPIO43/44(UART0 = シリアルログ)は使っていない。GPIO18 は UART のダミー受信ピンとして確保している。WROOM-1 のどのメモリ構成でも同じ配線で動く。

## 信号ごとの注意

| モード | 注意 |
|---|---|
| i2c | ソフトウェア(ビットバング)でSCL/SDAを駆動するオープンドレイン+内部プルアップ(約45kΩ)。**スレーブが居ないため全バイトがNACK**になるのが正常。データバイトもNACKのまま送り続けるので、デコード表に全バイトが出る。外付けプルアップ(4.7kΩ→3.3V)を足すと立ち上がりがきれいになる |
| can | **トランシーバ無しのロジックレベル**(TX=Low がドミナント)。TWAIの self-test モードでACK無しのまま送信する。デコーダ側では ACK エラー(ACKスロットがリセッシブ)が出るのが正常。デコード設定の `signal_type` は `tx` |
| lin | トランシーバ無しのロジックレベル(Low = ドミナント)。UARTでブレーク(13ビット)→ 0x55 → PID → データ → チェックサムを送る |
| parallel | CLK(D0)の**立ち上がりでデータ確定**。データは CLK Low の間に変化する |
