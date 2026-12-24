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
- 之後每行是 `<毫秒> <十六進位>`：從連線建立開始算的毫秒數，一個空白，再接這一包收到的位元組（每個位元組兩個十六進位字，大小寫都可以）。空的一包只有毫秒數，後面沒有位元組。
- 一行就是 WebSocket 收到的一包，不合併也不拆開。
- 位元組是**原始**的：telnet 的 IAC 協商也在裡面，Big5-UAO 不轉碼。
- **重播的人要自己去掉 IAC。** 拿錄製檔當畫面輸入的程式（`ptt-replay`、#7、#9）一定要先把位元組餵給 `bbs_net::telnet::TelnetFilter`，只用它的 `downstream_data`；直接把檔案內容當畫面資料會把協商位元組畫上去。用 `FakeServer` 重播再 `connect` 的話，連線本身就會過濾。
- 空行會被略過。
- **只有下行。** 鍵盤送出去的位元組（包括密碼）從來不寫進檔案，有測試證明（`crates/bbs-net/tests/connection.rs` 的 `typed_password_never_reaches_the_recording`）。

讀寫用 `bbs_net::recording::Recording::parse`／`to_text`。

## 錄製（真人做）

agent 不可以連正式站台，只有真人可以。`bbs_net::connect` 看到環境變數 `CLAUDECODE`、`AI_AGENT` 或 `CI` 就只肯連本機，所以要在自己開的終端機跑，在 Claude Code 裡用 `!` 跑會被擋。

`ptt-record` 要開 `bbs-net` 的 `cli` 功能才會編（`crossterm`、`encoding_rs` 只有它用）：

```
cargo run -p bbs-net --features cli --bin ptt-record -- connect --record recordings\login.rec
```

- 預設站台是 `Endpoint::ptt()`：`wss://ws.ptt.cc/bbs`，Origin 是 `https://term.ptt.cc`。可用 `--url`、`--origin` 改，但只接受 `wss://`。
- 鍵盤直接送上站台；收到的字用 `encoding_rs` 的 WHATWG Big5 解碼後印在終端機上，打的中文也用它編碼。這只是給人看的除錯畫面，不是 Big5-UAO：真正的轉碼在 `bbs-codec`（#12），見 ADR-0001。沒有 Big5 碼的字（例如 emoji）會被略過，不送出。
- telnet 協商照規格：NAWS 回 80×24、TTYPE 回 `VT100`，其餘回 WONT／DONT，所以站台說 WILL ECHO、WILL SGA 時客戶端回 DONT。同一個選項重複問不會重複回答。#4 對正式站台試過，沒有問題：打的字有回顯，也不用按 Enter（見 `docs/validation-report/07-manual-checks-and-scope.md`「附錄：第一次連正式站台（#4）」）。
- 原始錄製檔有你的 ID 和 IP，`.gitignore` 會擋住它；只有檔名是 `*.masked.rec` 的才會進 repo。
- 按 F10 結束。

## 遮罩（進 repo 前一定要做）

流程是 connect → scan → 複製 scan 印出的 mask 指令來跑。

### 1. scan：找出要遮的東西

```
cargo run -p bbs-net --features cli --bin ptt-record -- scan recordings\login.rec
```

- 去掉 IAC 和控制序列，倒退鍵算進去，再用跟 connect 一樣的 WHATWG Big5 解碼，列出：
  - 畫面上每個 IPv4。PTT 自己的 `140.112.172.11`（歡迎畫面上那個）會標成「PTT's own」，不用遮。帶文字的序列（例如設視窗標題的 `ESC]0;標題`）不顯示文字，但裡面的 IPv4 也會列。
  - 登入後的 ID：從主選單底下狀態列 `| Noir3068 |` 那一格讀，還有登入提示「請輸入代號」後面回顯的 ID。已經是 `xxxxxxxx` 的標成「already masked」。
- 最後印一行可以直接複製的 `mask` 指令：輸入是你給的檔案，輸出是同一個資料夾的 `<檔名>.masked.rec`，每個 ID 是 `--text <ID> --ignore-case`、每個 IP 是 `--text <IP>`。沒東西要遮就印「Nothing left to mask.」。
- scan 只認得 ID 和 IP，也不會列只出現在帶文字的序列裡的 ID。中文暱稱、信箱這些它找不到，要自己看、自己加到指令後面（中文用 `--hex`）。

### 2. mask：照 scan 印的指令跑

```
cargo run -p bbs-net --features cli --bin ptt-record -- mask recordings\login.rec recordings\login.masked.rec --text myid --ignore-case --text 203.0.113.7 --hex a4fda470
```

- `--text`：ASCII 字串，例如帳號 ID、IP、信箱。只收 ASCII。
- `--ignore-case`：接在某個 `--text` 後面，那個字串的英文字母大小寫都算符合，所以一個 `--text noir3068 --ignore-case` 也會遮到 `Noir3068`、`NOIR3068`。只能接在 `--text` 後面。
- `--hex`：原始位元組。**中文一定要用 `--hex` 給 Big5 碼**，例如中文暱稱。
- 每個符合的位元組換成 `x`，長度不變，所以 Big5 的格子寬度不變（一個位元組佔一格）。跨兩包的字串也找得到，遮完仍照原本的包切開。
- 比對的是顯示出來的字，跟 scan 一樣：中間夾著色碼、帶文字的序列、telnet 的 IAC 指令或響鈴的，還有打錯用倒退鍵改過的，都找得到，只換字的位元組，夾在中間的不動。所以 `--hex` 只給字的位元組，不要連色碼一起給。游標移到別處就斷開，前後不算同一個字串。
- 帶文字的序列裡的字不顯示，但一樣會遮。每個序列裡的字自己算一段，不跟前後顯示出來的字連成同一個字串。
- 打好又整個刪掉的字也會遮。只打了一半就刪掉的 ID 不符合整個字串，還會留在檔案裡，要自己加 `--text`。
- 只遮完整的字：符合的地方要從一個字的開頭開始、在一個字的結尾結束，所以 `--text @` 不會改到尾碼剛好是 `@` 的中文字。照 Big5 算：0x81–0xFE 的前導位元組跟後面 0x40–0x7E 或 0xA1–0xFE 的尾碼是一個字，雙色字中間的色碼不影響；沒有尾碼的前導位元組不算字，也不會帶走下一個字。
- 一次給好幾個字串時，長的先遮，所以同時遮 `bob` 和 `bobby` 不會留下 `by`。`--text` 給的是 IPv4 時，前後緊接著數字的不算符合：遮 `140.112.172.1` 不會改到 `140.112.172.11`。中間隔著色碼的數字不算緊接著，scan 也一樣，所以貼著別的顏色數字的 IP 找得到也遮得到。
- 時間和其他位元組都不變。會印出每個字串遮了幾處；是 0 就要檢查是不是打錯。
- 遮完再對 `.masked.rec` 跑一次 scan，應該只剩 PTT 自己的 IP，ID 都是 `xxxxxxxx`。

### CI 的把關

`crates/bbs-net/tests/committed_recordings.rs` 會讀 git 追蹤的每個 `recordings/*.rec`（`git ls-files`，所以本機還沒遮的原始檔不算）：

- 檔名一定要是 `*.masked.rec`。
- scan 會列出的 IPv4，除了 `140.112.172.11` 不可以有任何一個。
- 重播到每一包之後的**頁面**上，除了 `140.112.172.11` 也不可以有任何 IPv4。這抓得到 scan 看不到的：靠移動游標分段印出來的 IP。這種要自己用 `--text` 一段一段遮。

CI 的 `cargo test` 就會跑到它，有漏遮的 IP 就會紅。它不檢查 ID（不知道你的 ID 是什麼），ID 還是要靠 scan。

`.gitattributes` 把 `*.rec` 固定成 LF 換行。

## 重播成文字快照

`ptt-replay` 把錄製檔重播進解碼和**畫面模型**，印出文字快照。不開視窗，也不連線：

```
cargo run -p bbs-net --features replay --bin ptt-replay -- --at 13260 recordings/ptt-login.masked.rec
```

- `--at <毫秒>`：重播到那個時間就停，同一毫秒的每一包都算進去。毫秒就是錄製檔每行的第一個數字。不給就重播到最後。
- `--out <檔名>`：寫進檔案，不印出來。PowerShell 的 `>` 可能改掉編碼，存檔用這個。
- 快照第一行是游標（列,欄，從 0 算起）；之後每列先印字（`text`），再印跟預設不一樣的樣式層：`fg`、`bg`、`bold`、`reverse`、`blink`。樣式層一個字母一格，所以全形字佔兩個字母，雙色字的兩個字母會不一樣。顏色字母是 `krgybmcw`（黑紅綠黃藍洋紅青白），大寫是亮色。
- 不支援的控制序列會列在 stderr 的 `unsupported:` 後面。送到一半就斷掉的序列，還有被拒絕的捲動區域（不到兩列，例如 `ESC[3;3r`），不會列出來。
- 256 色和全彩的色碼整組不理，只列代碼：`ESC[38;5;196m` 列成 `ESC[38m`。同一串裡的其他色碼照樣生效。
- 帶文字的序列（例如設視窗標題的 `ESC]0;標題`）連文字一起不理，只列開頭，例如 `ESC]`；用 `ESC\` 結尾的會再多列一個 `ESC\`。站台沒送結尾時，到下一個控制字元（例如換行或 `ESC`）就當作結束。

程式裡用 `bbs-net` 的 `replay` 功能：`bbs_net::replay::replay` 和 `replay_until`。

### 快照比對

`crates/bbs-net/tests/replay.rs` 拿 `ptt-login.masked.rec` 的每種**頁面**跟 `crates/bbs-net/tests/snapshots/ptt-login/` 裡的檔案比對。**畫面模型**真的該變的時候，用 `--out` 重寫那個檔案，看過 diff 再 commit。

### 刻意不支援的控制序列

同一個測試檔會檢查錄製檔裡不支援的控制序列剛好是下面這些，多一個或少一個都會紅：

| 序列 | 是什麼 | 為什麼不支援 |
| --- | --- | --- |
| `^G` | 響鈴 | 不影響**畫面模型** |
| `^@` | NUL | 填充用，沒有字 |
| `ESC[6n` | 問游標位置 | 要回答就得送上行，解碼只管下行 |
| `ESC[66m` | 登入頁圖裡不存在的色碼 | 標準沒有 66；同一串裡的其他色碼照樣生效 |
| `ESC[?1000l`、`ESC[?1002l`、`ESC[?1003l`、`ESC[?1006l` | 關掉滑鼠回報 | 客戶端本來就不回報滑鼠 |
| `ESC[?2026h`、`ESC[?2026l` | 同步更新的開始和結束 | 只影響什麼時候重畫，不影響內容 |

## 重播成 PNG

`ptt-screenshot` 加上 `--replay`，就把錄製檔重播進**格子畫面**並存成 PNG。在背景畫，不搶焦點（見 `docs/validation-report/01-rendering-and-testing.md` V-01），也不連線：

```
cargo run -p bbs-app --features screenshot --bin ptt-screenshot -- --scale 1.25 --replay recordings/ptt-login.masked.rec --at 5316 login.png
```

- `--at <毫秒>`：跟 `ptt-replay` 的一樣。不給就重播到最後。每種**頁面**的毫秒在 `crates/bbs-net/src/test_support/recorded_page.rs`。
- `--scale <倍數>`：縮放比例，不給就是 1。
- `--size <寬>x<高>`：圖的大小，單位是裝置像素，例如 `640x400`。不給就跟 `bbs-app` 剛打開的視窗一樣大。
- `--title-bar`：連標題列一起畫，圖就是整個視窗。不給就只有標題列下面的部分。
- `--blinked-out`：畫閃爍「暗掉」的那一刻，游標和會閃的字都不見。不給就是亮的那一刻。圖裡的閃爍是停住的，同樣的參數每次拍都一樣。
- 不給 `--replay` 就畫假**頁面**。

`crates/bbs-app/tests/screenshot.rs` 拿畫出來的圖跟上面的文字快照比每一格的顏色。

## 用假伺服器重播（測試用）

開 `bbs-net` 的 `test-support` 功能後可以用 `bbs_net::test_support::FakeServer`：

```rust
let recording = Recording::parse(&std::fs::read_to_string(path)?)?;
let server = FakeServer::start(recording);
let connection = bbs_net::connect(ConnectOptions::new(server.endpoint()));
```

假伺服器在本機開 `ws://127.0.0.1:<port>/bbs`，照每行的毫秒把位元組送出去，並記下收到的 Origin 標頭和上行位元組。`hang_up()` 會先把內容送完再斷線；斷線後再連進來，就從頭再送一次；要每次連進來送不同的內容，用 `FakeServer::start_with_one_script_per_visit`；要看按了什麼鍵再回答，用 `FakeServer::start_answering`。未加密的 `ws://` 只能透過 `Endpoint::insecure_for_tests` 建立，這個函式只在 `test-support` 功能開著時存在。
