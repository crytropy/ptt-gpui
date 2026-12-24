# PTT BBS 客戶端 MVP 與 GPUI 穩定度驗證

## Problem Statement

我想在 Windows 上用 Rust + GPUI 做桌面工具，但不知道 GPUI 現在穩不穩：中文字和格子對不對得齊、中文輸入法能不能用、能不能在背景測試和截圖、周邊元件夠不夠用。沒有一個真實、夠難的專案跑過一遍，這些問題只能用猜的。

同時我也想要一個自己用的 PTT 客戶端：能登入、看板、讀文章、推文、發文，中文和 ANSI 圖顯示正確。

## Solution

做一個 Windows 上的 PTT 客戶端 MVP，並把過程中對 GPUI 的每一項驗證寫成有結論的驗證報告。兩個產出同等重要：MVP 要能用，驗證報告要每一題都有結論（可以／可以但要繞路／不行），附截圖和數字。

這是獨立專案，不綁其他專案的遷移決定。

**成功的定義**

- 在 Windows 11 上用 WebSocket 連上 PTT，由真人完成一次「登入 → 進看板 → 讀一篇文章 → 推文 → 在 Test 板發一篇文 → 登出」，**格子畫面**和中文顯示沒有明顯錯誤。
- 所有驗證項目都有結論，寫在驗證報告裡。
- 停下來也算完成：只要驗證項目有結論、報告寫清楚卡在哪、上游有沒有相關 issue。

## User Stories

**連線**

1. As a PTT 使用者, I want 用 WebSocket 加密連線連上 PTT, so that 我在只開放 443 的網路也能上站。
2. As a PTT 使用者, I want 斷線時在狀態列看到提示, so that 我知道不是程式當掉。
3. As a PTT 使用者, I want 手動按重連, so that 我自己決定什麼時候再連。
4. As a PTT 使用者, I want 程式不自動重連、不防閒置，自動登入要我自己打開、而且每次開程式最多一次（#97）, so that 我的帳號不會被站方當成機器人。
5. As a PTT 使用者, I want 用 SSH 加 UTF-8 當備援**站台**, so that WebSocket 有問題時還有路可走。
6. As a PTT 使用者, I want 每個**站台**可以設定位址、連線方式、編碼, so that 我能調整連線。
7. As a PTT 使用者, I want 連線中關視窗時先被問一次, so that 我不會誤關。

**畫面**

8. As a PTT 使用者, I want 固定 80×24 的**格子畫面**, so that 每個**頁面**的排版跟站方設計的一樣。
9. As a PTT 使用者, I want 16 色前景與背景、粗體轉亮色、反白、閃爍, so that 文章和 ANSI 圖的顏色正確。
10. As a PTT 使用者, I want 全形字和寬度模糊字元（★☆─│┌┐○●…）剛好佔 2 格, so that 框線和 ANSI 圖不錯位。
11. As a PTT 使用者, I want 雙色字的左右半格各自上色, so that ANSI 圖看起來是對的。
12. As a PTT 使用者, I want 框線字元上下左右無縫接合, so that 表格和框框沒有縫。
13. As a PTT 使用者, I want 游標位置正確、閃爍可以關, so that 我知道現在打字在哪。
14. As a PTT 使用者, I want 字級隨視窗等比縮放, so that 我可以把視窗拉大看。
15. As a PTT 使用者, I want 讀文章時可以往上往下捲, so that 長文讀得完。
16. As a PTT 使用者, I want 預設色盤是大家看慣的 PCMan 16 色, so that 顏色不奇怪。
17. As a PTT 使用者, I want 預設字型隨程式打包, so that 我不用自己裝字型。

**輸入**

18. As a PTT 使用者, I want 方向鍵、Enter、Esc、Backspace、Tab、PgUp/PgDn、Home/End、Ctrl+字母都送出正確的控制序列, so that 所有 PTT 快捷鍵能用。
19. As a PTT 使用者, I want 這些按鍵不被 GPUI 或系統快捷鍵吃掉, so that Ctrl 組合鍵和 Esc 不失效。
20. As a PTT 使用者, I want 用微軟注音打中文, so that 我能推文和發文。
21. As a PTT 使用者, I want 選字視窗出現在游標那一格旁邊, so that 我看得到在選什麼字。
22. As a PTT 使用者, I want 組字中的字顯示在**格子畫面**上, so that 我知道打了什麼。
23. As a PTT 使用者, I want 貼上多行文字時換行被轉好、分段限速送出, so that 伺服器不吃字。
24. As a PTT 使用者, I want 貼上的內容有轉不成 Big5 的字時先被提示, so that 我不會送出亂碼。
25. As a PTT 使用者, I want 以格為單位選取文字、全形字不被切半, so that 複製出來的文字是對的。
26. As a PTT 使用者, I want 複製出來的是 Unicode 文字, so that 貼到別的程式不亂碼。

**帳號與外殼**

27. As a PTT 使用者, I want 密碼存在 Windows 認證管理員、也可以選擇不存, so that 密碼不會出現在設定檔。
28. As a PTT 使用者, I want 自繪標題列的拖曳、雙擊最大化、Win+方向鍵、貼齊版面配置都跟一般 Windows 程式一樣, so that 用起來不彆扭。
29. As a PTT 使用者, I want 一個設定頁可以改字型、字級、色盤、連線, so that 我不用手改設定檔。
30. As a PTT 使用者, I want 一張**站台**清單可以新增、編輯、刪除, so that 我能管理連線設定。
31. As a PTT 使用者, I want 第二次開啟程式時帶出原本的視窗, so that 不會開出兩個連線。
32. As a PTT 使用者, I want 視窗拖到不同 DPI 的螢幕時顯示仍正確, so that 多螢幕能用。

**驗證**

33. As a 評估者, I want 知道 GPUI 能不能不搶焦點地測試和截圖, so that 我知道 agent 能不能在背景驗畫面。
34. As a 評估者, I want 知道中文字型和格子對不對得齊, so that 我知道 GPUI 能不能做精確排版。
35. As a 評估者, I want 知道中文輸入法在自訂元件和元件庫輸入框裡都能不能用, so that 我知道 GPUI 能不能做中文工具。
36. As a 評估者, I want 知道自訂 Element 在大量重畫下能不能維持 60 FPS, so that 我知道效能夠不夠。
37. As a 評估者, I want 知道 tokio 和 GPUI 的執行環境能不能共存, so that 我知道網路程式怎麼接。
38. As a 評估者, I want 知道自繪標題列在 Windows 正不正常, so that 我知道外殼能不能自己畫。
39. As a 評估者, I want 知道能不能只靠 crates.io 把 GPUI 和 gpui-kit 裝起來, so that 我知道相依穩不穩。
40. As a 評估者, I want 知道 gpui-kit 的元件夠不夠做本專案的設定頁、**站台**清單、對話框, so that 我知道周邊介面要不要自己刻。
41. As a 評估者, I want 知道單一執行個體做不做得到, so that 我知道常駐工具的基本需求能滿足。
42. As a 評估者, I want 編譯時間、執行檔大小、遇到的 API 問題、agent 寫 GPUI 的錯誤率都有記錄, so that 我知道開發體驗。
43. As a 評估者, I want 啟動時間和閒置記憶體的數字, so that 我知道資源用量。
44. As a 評估者, I want 生死題卡住時最多試三**輪**就停並寫下原因, so that 不會無止境地磨。
45. As a 評估者, I want 無障礙支援的現況被記一筆, so that 報告完整。

**開發與測試**

46. As a 開發者, I want 一個開關把下行的原始位元組加時間錄成檔, so that 之後的測試不用連正式站台。
47. As a 開發者, I want 錄製檔只含下行資料, so that 密碼不會被錄進去。
48. As a 開發者, I want 錄製檔進公開 repo 前用一樣寬的假字遮罩個人資料, so that 隱私安全而且格子位置不變。
49. As a 開發者, I want 把錄製檔重播進解碼與**畫面模型**、輸出文字快照, so that 不開視窗就能驗畫面對不對。
50. As a 開發者, I want 把錄製檔重播進**格子畫面**並存成 PNG, so that 人或 agent 能檢查實際畫出來的樣子。
51. As a 開發者, I want 連線、編碼、**畫面模型**都不依賴 GPUI, so that GPUI 驗證失敗時這三塊能原封不動接別的框架。
52. As a 開發者, I want 錯誤紀錄寫到 log 檔但不含密碼和畫面內容, so that 出問題查得到又不洩漏資料。

## Implementation Decisions

**模組**

- 四個 crate，GPUI 只出現在 `bbs-app`。
  - `bbs-net`：WebSocket 與 SSH 連線、telnet 協商。跑在自己的 tokio 執行緒，只透過收、送兩條 channel 跟外面交換位元組。
  - `bbs-codec`：位元組和字的互轉、控制序列解析。記住上一個封包沒解完的尾巴。輸出結構化事件。
  - `bbs-screen`：**畫面模型**。不知道編碼和網路，只吃結構化事件。
  - `bbs-app`：**格子畫面**、輸入處理、外殼。不做解析。
- 解碼和**畫面模型**在 GPUI 主執行緒更新，模型放在一個 Entity，更新後通知重畫。閃爍用 GPUI 的計時器。

**解析與編碼（見 ADR 0001）**

- 只寫一套位元組層級的狀態機，Big5-UAO 和 UTF-8 共用。不用 `vte`。
- 雙色字的原始位元組是 `[LeadByte][ESC ... m][TrailByte]`。狀態機收到 LeadByte 先暫存，色碼結束後跟 TrailByte 合併，輸出「字、左半格顏色、右半格顏色」。
- 寬度以 Big5 位元組為準：兩個位元組的字強制佔 2 格。UTF-8 模式改用 `unicode-width` 的 `width_cjk()`。
- Big5-UAO 對照表取自 eight04/pyUAO（MIT）。`b2u` 和 `u2b` 兩張表都轉成編譯期靜態資料放進 `bbs-codec`，各自保留，不從一張反推另一張。來源和 MIT 聲明跟著資料檔放進 repo。不依賴 `uao-rs`，只拿它對答案。
- 編碼時轉不過去的字回報給呼叫端。
- 狀態機要實作捲動區域（`ESC [ top ; bottom r`）和反向捲動（`ESC M`）。

**連線**

- 主要路線：`wss://ws.ptt.cc/bbs`，處理 Origin 標頭。
- telnet IAC 不能全丟：回應 NAWS（80×24）和 TTYPE（`VT100`／`ANSI`），其餘回 WONT／DONT。
- 備援路線：SSH `bbsu@ptt.cc`（UTF-8），先要 80×24 的 vt100 pty 再開 shell。排在最後，時間不夠就砍。
- **站台**是一組連線設定（位址、連線方式、編碼），可以另外記 BBS 帳號和要不要自動登入。PTT 的 WebSocket 和 PTT 的 SSH 是清單裡的兩筆。MVP 只保證 PTT。

**格子畫面**

- 自訂 GPUI Element。不能一格一個 div；同樣式的連續字元合批繪製；逐字定位，不靠一般文字排版。
- 格寬、行高取整數像素。框線字元用程式畫。
- 雙色字走獨立分支：用內容遮罩把左右半格各裁一次、畫兩次。
- 輸入法用 GPUI 的輸入處理介面串接。
- 按鍵在**格子畫面**取得焦點時攔截；列出保留鍵清單。

**外殼**

- 設定頁、**站台**清單、確認對話框用 gpui-kit（含 gpui-component）的元件。
- 密碼用 keyring crate 存 Windows 認證管理員。
- 設定檔用 TOML，放 `%APPDATA%`。log 用 `tracing` 寫到 `%LOCALAPPDATA%`。
- 單一執行個體：具名 mutex 加具名管道，或現成 crate。

**相依**

- `gpui` 鎖 `0.3.0`，`gpui-kit` 鎖 `1.0.0`（它要求 `gpui =0.3.0`）。全部從 crates.io 裝；git 相依要寫明原因。結束前升一次最新版，把改動量記進報告。
- `gpui-terminal`（要 `gpui ^0.2.2`）和 `gpui_xterm`（要 `gpui-kit ^0.9.0`）跟目前版本對不上，不使用。
- gpui-kit 透過 `gpui-pre-macros` 重新匯出巨集；同時用 `gpui` 和 gpui-kit 時要確認 `#[derive(Action)]` 等巨集的展開路徑。
- 授權 `MIT OR Apache-2.0`。不複製 GPL 程式碼（PCMan、PttChrome）。參考 Zed 終端機和 `alacritty_terminal` 的做法，不複製程式碼。

**非功能門檻**（是驗收門檻不是承諾；量不到或差很多就記進報告）

| 項目 | 要求 |
| --- | --- |
| 平台 | Windows 11 x64；Windows 10 能開就好 |
| 冷啟動 | 1 秒內看見視窗 |
| 閒置記憶體 | 連線閒置 150 MB 以內 |
| 畫面更新 | 整頁重畫一幀內完成，60 FPS 不掉幀 |
| 輸入延遲 | 按鍵到送出 16 ms 以內（不含網路） |
| 字型 | 預設更紗等寬黑體 TC，全形寬度剛好是半形兩倍；可換 |
| 安全 | 只用加密連線；密碼不寫進檔案、log、錄製檔 |
| 程式風格 | 見 `CODING_STANDARDS.md` |

**驗證項目**

V-01、V-02、V-03 是生死題：任何一題三**輪**後仍「不行」，就停下來寫原因。其他題只影響工作量。

| 編號 | 問題 | 過關標準 |
| --- | --- | --- |
| V-01 | 能不能不搶焦點地測試和截圖？ | 測試和截圖在背景完成，使用者同時操作電腦不受影響。藏起來、不搶焦點的視窗也算過關。離屏截圖要跟實機視窗截圖對照一次 |
| V-02 | 中文字型和格子對得齊嗎？ | 框線無縫、全形剛好 2 格、沒有字被裁切或重疊。直接在 Big5-UAO 路線上驗 |
| V-03 | 中文輸入法能用嗎？ | 微軟注音在**格子畫面**和 gpui-kit 輸入框都能用：選字視窗在游標旁、組字中的字看得到、按鍵不被吃掉 |
| V-04 | 自訂 Element 的效能和彈性夠嗎？ | 連續翻頁、大量 ANSI 圖、閃爍、縮放下 60 FPS；雙色字做得出來 |
| V-05 | tokio 和 GPUI 能共存嗎？ | 斷線、重連時不卡、不當 |
| V-06 | 自繪標題列正常嗎？ | 拖曳、最大化、貼齊、多螢幕不同 DPI 的行為跟一般 Windows 程式一致 |
| V-07 | 能只靠 crates.io 裝起來嗎？ | 不用 git 相依、沒有版本衝突 |
| V-08 | gpui-kit 夠做本專案的周邊介面嗎？ | 設定頁、**站台**清單、對話框用到的元件都有，或補起來不超過一天 |
| V-09 | 單一執行個體做得到嗎？ | 有可行實作 |
| V-10 | 開發體驗如何？ | 增量編譯 10 秒內；全量編譯時間、執行檔大小、API 問題、agent 錯誤率都有記錄 |
| V-11 | 資源用量多少？ | 啟動時間和閒置記憶體記下來，不設門檻。大小分開記「純執行檔」和「內嵌字型後」 |

**輪**的定義：第一輪直接做；第二輪先查資料（不論有沒有查到）再試第二種做法；第三輪總結前兩種再試第三種。查資料先看 zed-industries/gpui 和 longbridge/gpui-kit 的 issue、討論、範例、原始碼。

**量測**：量 V-04、V-10 時把 `gpui`、`gpui_platform`、`gpui_platform_windows`、`gpui_renderer_d3d11`、`ttf-parser` 在 dev profile 設成 `opt-level = 3`，避免誤判幀率。

**驗證報告**：總覽放 `docs/validation-report.md`，各題依主題分章放 `docs/validation-report/`；截圖放 `docs/validation/`。

**順序與停損點**

1. 最小程式連上 WebSocket，錄下第一段（真人登入一次）。
2. 自己寫最小的**格子畫面**，畫寫死的假**頁面**，驗 V-02 和 V-01。**停損點一。**
3. 接上真的解碼和**畫面模型**，重播錄製檔。
4. 鍵盤和輸入法，驗 V-03。**停損點二。**
5. 外殼、設定頁、**站台**清單、其餘驗證項目。SSH 備援排最後。

兩週是參考估計，不是硬性期限。

## Testing Decisions

好的測試只看外部行為：給位元組、看結果，不碰狀態機內部的狀態。

**主要的縫只有一條：位元組進、畫面模型快照出。** 把錄製檔（或手寫的位元組）餵進 `bbs-codec` 加 `bbs-screen`，把最後的格子內容（字、前景色、背景色、半格色、游標）輸出成文字快照，跟預期比對。解碼、控制序列、雙色字、捲動區域、封包切割都從這條縫測。

- 封包切割：同一段位元組在每一個可能的位置切成兩包，快照必須跟不切時一樣。包含切在全形字中間、控制序列中間、雙色字中間。
- 編碼方向：Unicode 字進、Big5-UAO 位元組出，表格式測試；轉不過去的字要回報。對照 `uao-rs` 的結果抽查。
- 按鍵對應：每個按鍵組合轉出來的位元組，表格式測試。
- **格子畫面**截圖：重播錄製檔到 GPUI、存 PNG，給人或 agent 檢查。能不能在背景做就是 V-01。
- 手動測試清單：輸入法、標題列、多螢幕（100% 與 150% 縮放）、真實連線、推文、在 Test 板發文。由真人跑，結果記進驗證報告。

連真的 PTT 只在手動測試和錄製時、由真人來做。

錄製檔：只錄下行；進 repo 前用一樣寬的假字遮罩帳號 ID、上次登入 IP、信箱、私人通知。

CI：`cargo fmt`、`clippy`、單元測試跑在 Windows runner。

加測試前先看既有的：位元組進、快照出在 `crates/bbs-codec/tests/bytes_to_snapshot.rs`，編碼方向在同一個資料夾的 `text_to_bytes.rs`，按鍵對應在 `crates/bbs-app/tests/keys.rs`，重播錄製檔在 `crates/bbs-net/tests/replay.rs`，**格子畫面**截圖在 `crates/bbs-app/tests/screenshot.rs`。

## Out of Scope

- 推文對齊、圖片和連結預覽、文章收藏、推文追蹤、黑名單、多分頁、多站台同時連線。
- 自動重連、防閒置、任何自動化腳本。自動登入只做開程式時的那一次（#97，見 ADR 0005），不代按登入後的提示。
- macOS、Linux 版本（程式碼不刻意綁 Windows，但只在 Windows 驗證）。
- 安裝程式、自動更新、自我更新的設計。
- 滑鼠點選操作、網址點擊開瀏覽器、匯入自訂色盤。
- 無障礙支援（只在驗證報告記一筆現況）。
- PTT2 及其他 BBS 站。
- 跟其他專案（Tauri 版工具）的數字對照，以及任何遷移決定。
- 公開發布執行檔與程式碼簽章。

## Further Notes

- 詞彙見 `GLOSSARY.md`；解析器的決定見 ADR 0001。
- 已知的坑：WebSocket 可能要特定 Origin 標頭（第一天先用最小程式驗）；Big5-UAO 不是 WHATWG Big5；UTF-8 模式表示不了雙色字，所以只當備援；貼上太快伺服器會吃字。
- 微軟注音必驗；新酷音、嘸蝦米、倉頡有空順便驗。
