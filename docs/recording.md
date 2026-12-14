# 錄製檔

`bbs-net` 錄下行（站台送來）的原始位元組，給之後的測試重播，不用再連正式站台。

## 格式

UTF-8 純文字，一行一筆：

```
ptt-gpui-recording 1
0 1b5b324a1b5b48
153 a5bfa6a1bfe9a44a
2210 fffd18
```

- 第一行固定是 `ptt-gpui-recording 1`（格式版本）。
- 之後每行是 `<毫秒> <十六進位>`：從連線建立開始算的毫秒數，一個空白，再接這一包收到的位元組（每個位元組兩個十六進位字，大小寫都可以）。
- 一行就是 WebSocket 收到的一包，不合併也不拆開。
- 位元組是**原始**的：telnet 的 IAC 協商也在裡面，Big5-UAO 不轉碼。
- 空行會被略過。
- **只有下行。** 鍵盤送出去的位元組（包括密碼）從來不寫進檔案，有測試證明（`crates/bbs-net/tests/connection.rs` 的 `typed_password_never_reaches_the_recording`）。

讀寫用 `bbs_net::recording::Recording::parse`／`to_text`。

## 錄製（真人做）

agent 不可以連正式站台，只有真人可以。

```
cargo run -p bbs-net --bin ptt-record -- connect --record recordings\login.rec
```

- 預設站台是 `wss://ws.ptt.cc/bbs`，Origin 是 `https://term.ptt.cc`。可用 `--url`、`--origin` 改，但只接受 `wss://`。
- 鍵盤直接送上站台；收到的字用 Big5 解碼後印在終端機上，只是給人看的。
- 按 F10 結束。

## 遮罩（進 repo 前一定要做）

```
cargo run -p bbs-net --bin ptt-record -- mask recordings\login.rec recordings\login.masked.rec --text myid --text 203.0.113.7 --hex a4fda470
```

- `--text`：ASCII 字串，例如帳號 ID、IP、信箱。
- `--hex`：原始位元組，例如中文暱稱的 Big5 碼。
- 每個符合的位元組換成 `x`，長度不變，所以 Big5 的格子寬度不變（一個位元組佔一格）。跨兩包的字串也找得到，遮完仍照原本的包切開。
- 時間和其他位元組都不變。會印出每個字串遮了幾處；是 0 就要檢查是不是打錯。

## 重播（測試用）

開 `bbs-net` 的 `test-support` 功能後可以用 `bbs_net::test_support::FakeServer`：

```rust
let recording = Recording::parse(&std::fs::read_to_string(path)?)?;
let server = FakeServer::start(recording);
let connection = bbs_net::connect(ConnectOptions::new(server.endpoint()));
```

假伺服器在本機開 `ws://127.0.0.1:<port>/bbs`，照每行的毫秒把位元組送出去，並記下收到的 Origin 標頭和上行位元組。未加密的 `ws://` 只能透過 `Endpoint::insecure_for_tests` 建立，這個函式只在 `test-support` 功能開著時存在。
