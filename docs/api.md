# HTTP API

ベースURL: STAモードでは `http://rigol-check.local/`(mDNS)またはDHCPで振られたIP、
セットアップAPモードでは `http://192.168.71.1/`。認証なし(ラボLAN専用。信頼できないネットワークに置かないこと)。

すべて JSON。**AI向けの設計方針**:

- `GET /api` が自己記述(全エンドポイント・全モードの既定値と範囲・ピン表)を返すので、ドキュメント無しで使い始められる
- `GET /api/status` が「いま何をどのピンに流しているか」「ワイヤ上の期待バイト列」「rigol-oscilloscope-mcp でそのまま呼べるツール呼び出し(`scope_hint`)」を返す。`scope_hint.setup`(LA 有効化 → 時間軸 → トリガ)を順に呼んでから `scope_hint.tool` に `args` を渡す
- エラーは `400 {"error", "field", "allowed"}`。直すべきフィールドと許容値が分かる
- パラメータは省略すると既定値。未知のキーは拒否(タイプミス検出)
- `PUT /api/mode` は生成側が新モードに切り替わるまで(最大1.5秒)待ってから status を返す。`applied: true` なら実際にその信号が出ている
- ボディを送る PUT/POST は `Content-Type: application/json` 必須(無いと400。ブラウザ経由のCSRF対策)

## エンドポイント

| メソッド | パス | 内容 |
|---|---|---|
| GET | `/` | Web画面 |
| GET | `/api` | 自己記述 |
| GET | `/api/status` | 現在の状態 |
| PUT | `/api/mode` | モード変更 `{"mode": "...", "params": {...}}` → 新しい status |
| POST | `/api/stop` | 出力停止(= `idle`) |
| GET | `/api/pins` | 配線表 |
| GET | `/api/wifi` | ネットワーク状態と保存済みSSID |
| POST | `/api/wifi` | `{"ssid", "password"}` を保存して再起動、STAで接続 |
| DELETE | `/api/wifi` | 保存済み設定を消して再起動、セットアップAPへ |

## モードとパラメータ

同時に動くモードは1つ。`interval_ms` は**フレーム送信後の空き時間**(周期ではない)。1フレームのワイヤ上の長さは1秒以内に制限(長いと400。モード切替がフレーム完了待ちになるため)。バイト列を送るモードは `payload`(文字列)か `payload_hex`(`"DE AD BE EF"`、区切りは空白/カンマ、`0x` 可)のどちらか一方を受け付ける。

| mode | パラメータ(既定値) | 範囲 |
|---|---|---|
| `idle` | なし | |
| `pwm` | `freq_hz`=1000, `duty_pct`=50 | 10〜1,000,000 Hz / 0〜100 %(デューティ分解能は 80MHz/freq で決まり、1 MHz では 6bit ≒ 1.6 % 刻み) |
| `uart` | `baud`=115200, `data_bits`=8, `parity`="none", `stop_bits`=1, payload=`"HELLO\n"`, `interval_ms`=100 | 300〜5,000,000 / 5〜8 / none,even,odd / 1〜2 / 1〜256 B / 1〜10000 |
| `i2c` | `freq_hz`=100000, `address`=80 (0x50), payload=`DE AD BE EF`, `interval_ms`=100 | 1k〜100k Hz / 0x08〜0x77(7bit、JSONでは10進) / 1〜32 B |
| `spi` | `freq_hz`=1000000, `mode`=0, payload=`A5 5A 00 FF`, `interval_ms`=100 | 100k〜10M Hz(S3の分周器下限 約78kHz)/ 0〜3 / 1〜64 B |
| `can` | `bitrate`=500000, `id`=291 (0x123), `extended`=false, payload=`01..08`, `interval_ms`=100 | 125k,250k,500k,1M / 標準 0〜0x7FF, 拡張 0〜0x1FFFFFFF / 1〜8 B |
| `lin` | `baud`=19200, `id`=16 (0x10), `checksum`="enhanced", payload=`01 02 03 04`, `interval_ms`=100 | 2400〜20000(MCPのデコード下限)/ 0〜0x3F / classic,enhanced(ID 0x3C/0x3D は仕様どおり常に classic)/ 1〜8 B |
| `parallel` | `clock_hz`=1000 | 1〜10000(8bitカウンタ 0x00→0xFF をCLK毎に+1) |

## status の例

```json
{
  "mode": "uart",
  "running": true,
  "params": {"baud": 115200, "data_bits": 8, "parity": "none", "stop_bits": 1, "interval_ms": 100},
  "description": "UART 115200 baud 8N1, LSB first, idle high, TX on D1 (GPIO2). Sends 6 bytes, then a 100 ms gap.",
  "pins": [{"la": "D1", "gpio": 2, "signal": "UART TX / LIN"}],
  "expected": {"bytes_hex": "48 45 4C 4C 4F 0A", "ascii": "HELLO\n"},
  "scope_hint": {
    "tool": "configure_decode",
    "args": {"protocol": "uart", "bus": 1, "enabled": true, "event_table": true, "data_format": "hex",
             "settings": {"tx_source": "D1", "rx_source": "off", "baud_bps": 115200, "data_bits": 8,
                          "parity": "none", "stop_bits": 1, "endian": "lsb", "polarity": "positive"}},
    "then": "get_decode_result",
    "note": "Call the `setup` tools in order first: ...",
    "setup": [
      {"tool": "configure_logic_analyzer", "args": {"enabled": true, "pods": {"1": {"enabled": true, "threshold_v": 1.65}, "2": {"enabled": true, "threshold_v": 1.65}}}},
      {"tool": "configure_timebase", "args": {"scale_s_per_div": 0.0002}},
      {"tool": "configure_trigger", "args": {"type": "edge", "source": "D1", "slope": "falling", "sweep_mode": "normal"}}
    ]
  },
  "applied": true,
  "frames_sent": 1234,
  "last_error": null,
  "uptime_s": 321,
  "wifi": {"mode": "sta", "ssid": "lab", "ip": "192.0.2.10"},
  "version": "0.1.2"
}
```

- `frames_sent`: モード設定後に送ったフレーム数(parallel はCLK数、pwm はハードウェア出力のため常に0)。増えていれば送信中
- `applied`: 生成側が現在の mode に切り替わり済みか。false の間は旧モードのフレームが流れている可能性がある
- `last_error`: ドライバ初期化や送信の失敗。`null` 以外なら `running` は false。同じモードを再設定すると再試行する
- `expected`: モード別。lin は `pid`/`checksum`/`frame_hex`、can は `id`/`dlc`/`data_hex`、i2c は `address_byte`(R/W込み)など

## curl 例

```sh
H=http://rigol-check.local
curl -s $H/api/status
curl -s -X PUT $H/api/mode -H 'Content-Type: application/json' -d '{"mode":"uart","params":{"baud":9600,"payload":"ABC"}}'
curl -s -X PUT $H/api/mode -H 'Content-Type: application/json' -d '{"mode":"can","params":{"id":1234,"payload_hex":"11 22 33"}}'
curl -s -X POST $H/api/stop
curl -s -X POST $H/api/wifi -H 'Content-Type: application/json' -d '{"ssid":"lab","password":"secret123"}'
```
