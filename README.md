# ptt-gpui

Windows 11 上的 PTT BBS 客戶端，使用 Rust 與 [GPUI](https://www.gpui.rs/) 開發，同時用來驗證 GPUI 在 Windows 桌面工具上的可行性與穩定度。

- 專案規格與目標見 [`docs/spec.md`](docs/spec.md)
- GPUI 各項驗證結論、截圖與數據見 [`docs/validation-report.md`](docs/validation-report.md)
- 專案用語規範見 [`GLOSSARY.md`](GLOSSARY.md)

## 截圖預覽

| ANSI 進板頁面 | 看板列表 |
| :---: | :---: |
| ![進板頁面](docs/validation/v02-replay-windows-150-gossiping-entry-art.png) | ![看板列表](docs/validation/v02-replay-windows-150-board-list.png) |

| 設定頁 | 站台清單 |
| :---: | :---: |
| ![設定頁](docs/validation/v08-bbs-app-settings-windows-200.png) | ![站台清單](docs/validation/v08-bbs-app-site-list-windows-200.png) |

## 功能特色

- **完整 80×24 格子畫面**：支援 16 色前景／背景、粗體轉亮色、反白、閃爍、雙色字左右半格獨立著色，以及無縫接合的框線字元。
- **字型與色盤**：內附更紗等寬黑體 TC，可切換系統中全形剛好為半形兩倍寬的字型；字級支援隨視窗自動縮放或固定大小，內建 PCMan、VGA、Campbell 三套色盤。
- **加密連線與節制設計**：透過 WebSocket（`wss://`）與 Big5-UAO 連線，或透過 SSH 與 UTF-8 連線；不自動重連、不防閒置；自動登入預設關閉，打開後每次開程式最多登入一次。
- **只開一個視窗**：已經開著時再開一次，原本的視窗會跳到最前面，不會多開一個；連線中按關閉會先問一次（見 [ADR-0007](docs/adr/0007-one-window-per-launch-mode-through-a-win32-mutex-and-pipe.md)）。
- **原生輸入與剪貼簿**：支援 Windows 中文輸入法（IME）游標處組字、滑鼠拖曳選取複製，以及分段節流貼上。
- **多站台與密碼管理**：可管理多個**站台**設定，密碼選擇性存於 Windows 認證管理員，不寫入設定檔或紀錄檔。
- **自繪標題列**：使用 `gpui-kit` 的 `TitleBar` 繪製，拖曳、雙擊、視窗按鈕、`Win + 方向鍵` 與貼齊版面配置皆交由 Windows 處理（驗證進度見 [`docs/validation-report/03-windows-shell-and-ui.md`](docs/validation-report/03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎) 的 V-06）。

## 快速開始

### 取得執行檔

- **從 CI 下載**：到 GitHub Actions 的 CI 執行結果下載 `bbs-app-windows` artifact，解壓後即可直接執行 `bbs-app.exe`。
- **從原始碼編譯**（需 Rust `1.100.1`，由 [`rust-toolchain.toml`](rust-toolchain.toml) 鎖定）：

```powershell
cargo build --locked --release -p bbs-app
```

編譯完成後的執行檔位於 `target\release\bbs-app.exe`。

### 啟動方式與命令列參數

直接執行 `bbs-app.exe` 就會連上**站台**清單的第一筆（預設為 PTT）。斷線時狀態列會顯示提示，需手動按「重新連線」；若網路悄悄中斷、狀態列仍顯示「已連線」，也可以直接按「重新連線」。

| 指令 | 說明 |
| --- | --- |
| `bbs-app.exe` | 正常啟動並連線至預設**站台** |
| `bbs-app.exe --fake-page` | 顯示內建假**頁面**，不建立連線（無狀態列，仍會套用設定檔） |
| `bbs-app.exe --fake-page --try-typing` | 不連線試打字模式：輸入會回顯於假**頁面**，下方附有 `gpui-kit` 輸入框，狀態列會顯示送往**站台**的位元組；此模式可開啟「設定」與「站台」，操作的是**真實**設定檔與 Windows 認證管理員 |
| `--steady-cursor` | 可搭配上述任一模式使用，僅本次啟動關閉游標閃爍，不修改設定檔（啟用時設定頁的閃爍開關無效） |

## 設定

點擊狀態列右側的「設定」即可開啟設定頁（想在不連線的情況下試用設定頁，請用 `--fake-page --try-typing`）：

- **字型**：僅列出全形寬度剛好為半形兩倍的字型。切換字型不會改變格子大小（原因見 [ADR-0004](docs/adr/0004-chosen-fonts-are-drawn-in-the-bundled-grid.md)）。若設定檔指定的字型未安裝，會回退使用內附字型，並在設定頁與錯誤紀錄中提示。
- **字級**：預設隨視窗大小自動縮放；亦可指定固定字級，但視窗空間不足時仍會縮小，以維持完整的 80×24 **格子畫面**。
- **色盤**：`pcman`（預設）、`vga`、`campbell`（Windows 終端機色盤）。
- **游標閃爍**：預設開啟，可於設定頁關閉。
- **站台**：位於「連線」分頁，詳見下方〈站台與密碼〉。

### 設定檔格式與容錯

變更會立即寫入 `%APPDATA%\ptt-gpui\settings.toml`（不含任何密碼）：

```toml
cursor_blinks = true
palette = "pcman"

[font]
family = "Sarasa Mono TC"
size = 22

[[sites]]
connection = "websocket"
address = "wss://ws.ptt.cc/bbs"
encoding = "big5-uao"

[[sites]]
connection = "ssh"
address = "ssh://bbsu@ptt.cc"
encoding = "utf-8"
bbs_account = "myid"
auto_login = true
```

- 每次改設定都會先重讀檔案，所以另一個視窗存的、或你自己改的內容不會被蓋掉（原因見 [ADR-0009](docs/adr/0009-a-change-starts-from-the-settings-file-as-it-is-now.md)）。
- 未填寫的欄位使用預設值；未寫 `size` 即表示隨視窗自動縮放。
- `bbs_account` 和 `auto_login` 沒填或沒開就不會寫進檔案。`auto_login = true` 但沒有能用的帳號，當成沒開。
- `[[sites]]` 可設定多筆，啟動時連線至第一筆。
- **檔案不存在**：全部採用預設值。
- **整份檔案無法解析**：全部採用預設值，設定頁會標示出錯行號；下次變更設定時，原檔會更名為 `settings.broken.toml` 保留。
- **單筆 `[[sites]]` 無效**（例如 WebSocket 填了 `ws://`、SSH 沒寫帳號）：其餘設定照常套用，該筆不會出現在清單中，設定頁會標示行號；下次存檔時該筆內容仍會保留在檔案末尾。

## 站台與密碼

點擊狀態列右側的「站台」可開啟站台清單，進行新增、編輯、刪除，或按「連線」切換過去：

- 按「連線」會立即離開目前的連線，尚未貼完的文字也會丟棄；連過的**站台**會自動移到清單最前面，下次啟動即連向該**站台**。
- 連線方式可選 WebSocket 或 SSH，編碼可選 Big5-UAO 或 UTF-8，兩者可任意搭配。
- WebSocket 位址僅接受 `wss://`，不可包含帳號密碼。SSH 位址寫成 `ssh://帳號@主機[:埠]`（例如 `ssh://bbsu@ptt.cc`，埠預設 22），帳號後面不可加密碼。位址不可與清單內其他**站台**重複。
- SSH 第一次連到某個主機時，會把它的主機金鑰記在 `%APPDATA%\ptt-gpui\known_hosts`；之後金鑰不同就拒絕連線，原因寫在記錄檔（見 [ADR-0006](docs/adr/0006-ssh-trusts-the-first-host-key-and-nothing-without-a-file.md)）。
- UTF-8 **站台**上，寬度模糊的字（如 `α`、`★`、`─`）一律佔 2 格，跟 Big5-UAO 相同（見 [ADR-0008](docs/adr/0008-ambiguous-width-characters-take-two-cells.md)）。
- 編輯或刪除目前正在連線的**站台**時，現有連線不會中斷，狀態列會顯示目前實際連線位置；之後按「重新連線」才會連向清單第一筆。
- 刪除最後一個**站台**時，清單會自動補回預設的兩筆：PTT（WebSocket、Big5-UAO）和 PTT 的 SSH（`ssh://bbsu@ptt.cc`、UTF-8）。已經存過站台清單的設定檔不會自動加上 SSH 那一筆。

### 密碼管理

密碼可自由選擇是否儲存：

- 勾選「存密碼」後，密碼會存於 **Windows 認證管理員**（名稱為 `<位址>.ptt-gpui`），絕不會寫入設定檔、錯誤紀錄或錄製檔。
- **沒有打開自動登入時**：輸入帳號並看到密碼提示後，請手動點擊狀態列左側的「送出密碼」，再按 `Enter`。
- 「送出密碼」按鈕每次連線僅可使用一次，送出後即消失，重新連線才會再出現；若密碼輸入錯誤或需重送，請手動輸入或重新連線。
- > **注意**：如果是自己手動打密碼登入，「送出密碼」按鈕會一直保留在狀態列上；寫文章時若不小心按到，密碼會直接送進文章內（不會自動按 `Enter`）。
- **自動登入**（預設關閉）：編輯**站台**，填「BBS 帳號」、勾「存密碼」並填密碼，再勾「自動登入」。BBS 帳號是登入頁上打的代號，不是 SSH 位址裡的 `bbsu`；它會寫進設定檔，密碼不會。
  - 開程式後第一次成功連上時，程式看到帳號和密碼的提示才送出，各帶一個 `Enter`，然後就停。「刪除其他重複登入的連線」和「請按任意鍵繼續」要自己按。
  - 每次開程式最多一次。一開始連不上、之後按「重新連線」才連上也算第一次；登入過再重新連線，或先改連別的**站台**，就不會自動登入。
  - 你先打字、貼上，或輸入法正在組字，程式就不再自動送。認不出提示時什麼都不送，這時「送出密碼」還在。
  - 密碼錯誤時，程式會關掉這個**站台**的自動登入，並在狀態列提示。設定檔存不進去時關不掉，狀態列會寫下次開程式還會自動登入。之後改任何設定時存進去了，就會一起關掉，狀態列的提示也跟著改。
- 無法讀取已存密碼時，狀態列、清單與表單都會提示，可重試、重新輸入，或取消勾選「存密碼」將其刪除。
- 修改**站台**位址後須重新輸入密碼；刪除**站台**時，對應的密碼也會一併刪除（原因見 [ADR-0005](docs/adr/0005-a-saved-password-belongs-to-an-address.md)）。

## 鍵盤、輸入法與剪貼簿

### 鍵盤與焦點

- **格子畫面**在開啟與按「重新連線」後都會自動取得焦點，無需先點擊畫面。未連線時輸入的字元會直接丟棄，不會暫存到連上後補送。
- 以下按鍵會直接送給**站台**：可列印英數字與符號、方向鍵、`Enter`、`Esc`、`Backspace`、`Tab`、`Shift+Tab`、`PgUp`、`PgDn`、`Home`、`End`、`Ctrl+A`～`Z`。
- 除了一般字元外，送往**站台**的按鍵優先權高於程式與 `gpui-kit` 的快捷鍵（原因見 [ADR-0002](docs/adr/0002-site-keys-first-characters-at-key-down.md)）。`Ctrl+C`、`Ctrl+V`、`Ctrl+Q` 皆會送往**站台**，因此關閉程式請使用 `Alt+F4` 或視窗右上角的 `✕`。

### 中文輸入法

- 使用 Windows 系統輸入法輸入中文。組字中的文字會以藍底白字顯示於游標處，確認後才轉成該**站台**的編碼送出。
- Big5-UAO **站台**上，Big5-UAO 無法表示的字元（如 emoji）不會送出，同段其他字元照常送出，狀態列會列出被略過的字，按下一個鍵後提示即消失。
- 未連線時確認的字不會送出；按「重新連線」、開啟對話框或點到其他輸入框時，組到一半的字會直接捨棄。
- **格子畫面**取得焦點時輸入法預設為開啟狀態，使用微軟注音輸入帳號、密碼或單鍵指令前，請先按 `Shift` 切回英文。組字期間方向鍵、`Enter`、`Esc` 由輸入法處理，非組字期間則送往**站台**（已由真人以微軟注音驗證，未驗證項目見 [`docs/validation-report/02-input-and-interaction.md`](docs/validation-report/02-input-and-interaction.md#v-03-中文輸入法能用嗎) 的 V-03）。

### 選取、複製與貼上

- **選取與複製**：以滑鼠在**格子畫面**拖曳即可選取文字（選到全形字任一半即選取整字），按 `Ctrl+Shift+C` 或 `Ctrl+Insert` 複製；多行之間保留換行並去除行尾空白。點擊畫面或選取區內容被新**頁面**覆寫時選取即取消。滑鼠操作不會送出任何資料給**站台**。
- **貼上**：按 `Ctrl+Shift+V` 或 `Shift+Insert` 貼上。換行會轉為 `Enter`，`Tab` 轉為 4 個空白，並移除 `ESC` 等控制字元。
  - 長文會分段節流送出（每秒約五、六百個中文字），狀態列顯示「貼上中」，期間打字會排隊等待貼完再送；按「停止貼上」、重新連線或斷線時，剩餘內容會立即丟棄，不會流入新連線（原因見 [ADR-0003](docs/adr/0003-a-paste-belongs-to-its-connection.md)）。
  - Big5-UAO **站台**上，若內容含 Big5-UAO 缺少的字元，會先彈窗列出缺字並詢問是否移除後再貼，確認前不會送出任何內容。
  - 在文章編輯器以外的**頁面**貼上多行文字，效果等同連續按下多次 `Enter`，請留意操作位置。

### 保留鍵清單

以下按鍵**不會**送給**站台**：

| 鍵 | 給誰用 |
| --- | --- |
| `Alt+F4`、`Alt+空白鍵`、`Alt+Tab`、`Win` 鍵組合、`Ctrl+Esc`、`Ctrl+Shift+Esc` | Windows |
| `Shift+F10` | `gpui-kit` 的右鍵選單 |
| `Ctrl+Shift+V`、`Shift+Insert` | 貼上 |
| `Ctrl+Shift+C`、`Ctrl+Insert` | 複製選取的文字 |
| 其他 `Alt` 組合（包括 `Ctrl+Alt`，但打得出字的 `AltGr` 會送）、其他 `F1`～`F12`（單獨按，或加 `Shift`、`Ctrl`）、`Insert`、`Delete`、`Shift+Delete` | 還沒有人用 |
| `Ctrl+Shift` 加其他鍵 | 還沒有人用（除錯版的 `Ctrl+Shift+I` 是 `gpui-kit` 的檢查器） |
| `Ctrl+數字`、`Ctrl+符號` | 還沒有人用（縮放跟著視窗大小走，不需要快捷鍵） |
| `Ctrl+空白鍵`、`Ctrl+Enter`、`Ctrl+Backspace`、`Ctrl+Tab`、`Ctrl+Delete`、`Ctrl+方向鍵`、`Ctrl+Home`、`Ctrl+End`、`Ctrl+PgUp`、`Ctrl+PgDn` | 還沒有人用（`Ctrl+空白鍵` 不要拿來用，有些輸入法用它開關） |
| `Shift+方向鍵`、`Shift+Home`、`Shift+End`、`Shift+PgUp`、`Shift+PgDn` | 還沒有人用 |

> 新增快捷鍵時，請從「還沒有人用」的鍵位中挑選，使用 `cx.bind_keys` 綁定，並同步更新上表。按鍵位元組對應定義於 [`crates/bbs-app/src/keys.rs`](crates/bbs-app/src/keys.rs)，測試位於 [`crates/bbs-app/tests/session/keyboard.rs`](crates/bbs-app/tests/session/keyboard.rs) 與 [`crates/bbs-app/tests/keyboard_on_windows/`](crates/bbs-app/tests/keyboard_on_windows/)（`Alt+F4`、`Alt+空白鍵` 與真實 `Alt+Tab` 需人工驗證）。

## 專案架構與開發

Workspace 由四個 crate 組成，核心層（`bbs-screen`、`bbs-codec`、`bbs-net`）皆不依賴 GPUI：

| Crate | 職責 |
| --- | --- |
| [`crates/bbs-screen`](crates/bbs-screen) | 80×24 **畫面模型**與格線資料結構 |
| [`crates/bbs-codec`](crates/bbs-codec) | 手寫 Big5-UAO、UTF-8 與 ANSI 控制碼解碼／編碼器（見 [ADR-0001](docs/adr/0001-single-hand-written-parser-big5-first.md)） |
| [`crates/bbs-net`](crates/bbs-net) | WebSocket / Telnet 與 SSH 連線管理、錄製與重播工具（`ptt-record`、`ptt-replay`） |
| [`crates/bbs-app`](crates/bbs-app) | GPUI 視窗、自訂格子繪製元件、輸入法、設定頁、站台管理與背景截圖／效能工具 |

### 開發檢查與測試

推送前請執行完整檢查腳本（與 CI `check` job 相同，包含格式、clippy、依賴邊界與測試）：

```bash
scripts/check.sh
```

單獨執行測試：

```bash
cargo test --locked --workspace
cargo test-screenshots
```

第二行執行 `bbs-app` 需要 `screenshot` feature 的測試（例如 `session`、設定頁、密碼與截圖）；第一行會略過這些測試，而且不會提示。

### 架構決策紀錄（ADR）

- [0001 - 只寫一套自己的解析器，Big5-UAO 優先，不用 vte](docs/adr/0001-single-hand-written-parser-big5-first.md)
- [0002 - 站台的鍵排在快捷鍵前面，字在按下時就送](docs/adr/0002-site-keys-first-characters-at-key-down.md)
- [0003 - 貼上屬於一條連線，一段一段送，其他要送的排在後面](docs/adr/0003-a-paste-belongs-to-its-connection.md)
- [0004 - 換字型不換格子：格子一直照內附字型量](docs/adr/0004-chosen-fonts-are-drawn-in-the-bundled-grid.md)
- [0005 - 存的密碼跟著位址，按了才送，每次連線只送一次，而且不帶 Enter](docs/adr/0005-a-saved-password-belongs-to-an-address.md)
- [0006 - SSH 記住第一次看到的主機金鑰，沒有地方記就不連](docs/adr/0006-ssh-trusts-the-first-host-key-and-nothing-without-a-file.md)
- [0007 - 每種開法只開一個視窗，用 Win32 的 mutex 和管道](docs/adr/0007-one-window-per-launch-mode-through-a-win32-mutex-and-pipe.md)
- [0008 - UTF-8 裡寬度模糊的字一律佔 2 格](docs/adr/0008-ambiguous-width-characters-take-two-cells.md)
- [0009 - 改設定前先重讀設定檔，不加鎖](docs/adr/0009-a-change-starts-from-the-settings-file-as-it-is-now.md)

## 紀錄檔、字型與授權

- **錯誤紀錄**：位於 `%LOCALAPPDATA%\ptt-gpui\bbs-app.log`，不含密碼、輸入文字與**頁面**內容；程式 panic 時僅記錄發生位置，不記錄訊息內容。
- **內附字型**：[更紗等寬黑體 TC](https://github.com/be5invis/Sarasa-Gothic) v1.0.44（SIL OFL 1.1），置於 [`crates/bbs-app/assets/fonts/sarasa-mono-tc/`](crates/bbs-app/assets/fonts/sarasa-mono-tc/)，編譯時打包進執行檔。
- **專案授權**：本專案採 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 雙授權。
