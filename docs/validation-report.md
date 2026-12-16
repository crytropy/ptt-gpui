# GPUI 驗證報告

每一題的結論只有三種：**可以**、**可以但要繞路**、**不行**。還沒驗的寫「未驗」。

截圖放 `docs/validation/`。

環境：Windows 11 Pro 10.0.26300，rustc 1.100.1（由 `rust-toolchain.toml` 鎖定）。

## V-01 能不能不搶焦點地測試和截圖？

結論：**可以但要繞路**（第一輪就過；在 CI 的 Windows runner 上驗的，還沒有真人在自己的桌面上試過）

### 第一輪（2026-12-15，#6）

一個指令把假**頁面**存成 PNG：

```
cargo run -p bbs-app --features screenshot --bin ptt-screenshot -- --scale 1.25 out.png
```

要繞的路：

- GPUI 0.3.0 在 Windows 沒有離屏算圖器（`current_headless_renderer()` 回 `Ok(None)`），`HeadlessAppContext` 在 Windows 拍不到。改成開一個真的視窗，`show: false`、`focus: false`，再叫 `Window::render_to_image()`。視窗從頭到尾沒有顯示。
- `render_to_image()` 要開 GPUI 的 `test-support`。它只掛在 `bbs-app` 的 `screenshot` 功能底下，預設不開；CI 用 `cargo tree` 檢查整個 workspace 的 GPUI 都沒有帶到，所以正式的 `bbs-app.exe` 沒有。
- 藏起來的視窗不會套用 `window_bounds`，大小是系統給的，要自己用 `SetWindowPos` 設。加上 `SWP_NOSENDCHANGING`，視窗才可以比螢幕大。
- 要拍別的縮放比例，就送一個 `WM_DPICHANGED` 給視窗，跟視窗被拖到另一台螢幕時收到的訊息一樣。
- 要用 `AsyncApp::update_window` 畫。用 `WindowHandle<GridView>::update` 的話，根 view 已經被借走，`Window::draw` 會 panic（`cannot update ... while it is already being updated`）。

macOS 用 `HeadlessAppContext` 拍，只給開發時看。

焦點：CI 一邊截圖，一邊對另一個視窗打字，同時記錄系統的前景視窗切換事件。四種縮放都是前景切換 0 次、看得見的視窗 0 個、打的字全部收到。對照組是正常開 `bbs-app.exe --fake-page`，同一套方法每次都抓得到焦點被搶走。

跟實機視窗對照：把 CI 編的正式版 `bbs-app.exe` 開在 runner 的桌面上，真的改系統縮放比例，再從螢幕擷取。

| 縮放 | 差異 |
| --- | --- |
| 100% | 沒有，691,200 個像素全部一樣 |
| 125% | 沒有，1,080,000 個像素全部一樣 |
| 150% | 3 個像素，每個只差 1（滿分 255）。runner 的螢幕最高 1080，視窗被系統壓矮，所以只比中間 1440 × 1008；**格子畫面**整塊都在裡面。兩個像素在 `╱╲` 的斜線上，一個在雙色字 `也` 上。原因是兩個視窗不一樣高：把藏起來的視窗也設成 1008 高再拍一次，1,451,520 個像素全部一樣（CI run 49583123110） |
| 200% | 沒比，runner 的螢幕放不下 |

左右是 125% 的背景截圖和螢幕擷取：

| 背景截圖 | 螢幕擷取 |
| --- | --- |
| ![背景截圖 125%](validation/v01-round1-windows-125-background.png) | ![螢幕擷取 125%](validation/v01-round1-windows-125-desktop.png) |

完整輸出在 [v01-round1-windows-evidence.txt](validation/v01-round1-windows-evidence.txt)。CI 每次都會重跑，圖在 `background-screenshots` 這個 artifact。#9 之後同一支腳本也用一樣的方法拍重播錄製檔的**頁面**：五個**頁面**、四種縮放，也都是前景切換 0 次、看得見的視窗 0 個。

CI 用 `.github/scripts/background-screenshot.ps1` 比對。解析度或縮放設定失敗、視窗的 DPI 不對、**格子畫面**沒有整塊比到、或差異太大，都會紅。容許的差異是最多 16 個像素、每個最多差 1：150% 固定會差 3 個，而整張圖只要偏一個像素就會差 59,383 個。200% 明寫跳過。

這支腳本會改螢幕解析度和縮放，還會送按鍵，所以只能在 CI 上跑，在自己的電腦上會直接停下來。內容只能用 ASCII，因為 Windows PowerShell 會把沒有 BOM 的檔案當成 ANSI 讀。

還沒驗到的：

- 真人在自己的 Windows 11 桌面上一邊做事一邊截圖。runner 上打字的是腳本，也沒有試輸入法或全螢幕程式。
- 真的顯示卡。runner 是 Windows Server（10.0.26100），用的是微軟的軟體算圖（Microsoft Basic Render Driver）。
- 沒有互動桌面的環境（例如 SSH 登入、服務）。GPUI 的原始碼寫這種情況開不了視窗，沒有實際試。

## V-02 中文字型和格子對得齊嗎？

結論：**可以**（第一輪就過，錄製檔經過 Big5-UAO 解碼畫出來的**頁面**也看過了；依據是 CI 的 Windows runner 上的截圖，還沒看過真的顯示卡畫的）

### 第一輪（2026-12-15，#5）

做法：

- 先把**畫面模型**算成一份「畫圖清單」（背景矩形、框線圖形、文字段），座標全是整數裝置像素，再由自訂 Element 照著畫。格寬是 10 × 縮放比例後四捨五入，字級固定是格寬的兩倍，所以 125%、150% 縮放時格子也不會落在半個像素上。
- 行高用字型檔裡 OS/2 表的數字（上 0.965、下 0.285），寫死在程式裡，不問系統。同一個字型的 hhea 表寫的是下 0.215，macOS 讀的是這個，`g` 的尾巴（0.223）會超出去；各系統讀的表不一樣，寫死才會每台都一樣高。
- 文字：同色的連續字一次 shape，再用 `Window::paint_glyph` 一個字一個字放到自己的格子。關掉 `calt`，不然 `->`、`!=` 會變成連字。
- 更紗等寬黑體 TC 裡，Big5 標準字集有 204 個字只有半形寬（例如 `“”`、`±`、`α`、`Ⅳ`、`─`）。這些字照 Big5 佔 2 格，字放在 2 格的正中間。
- 框線、方塊（`▁`～`█`）、網點（`░▒▓`，用半透明色塊）、三角（`◢◣◤◥`）、斜線用程式畫，不用字型，所以會填滿整格。
- 雙色字用內容遮罩左右各裁一次、畫兩次。

碰到的問題：

- `paint_quad` 的圓角邊框，圓角半徑接近整個矩形時，弧線會變短，跟直線接不起來。`╭╮╰╯` 改用 `PathBuilder` 畫，就沒有縫了。

目前看到的：在 macOS 用離屏算圖看過 100%、125%、150%、200% 四種縮放，框線無縫、全形剛好 2 格、沒有字被裁切或重疊。

![macOS 125% 離屏算圖](validation/v02-round1-macos-125.png)

Windows 的判定（2026-12-15，#6）：做法沒有改，用 V-01 的方法在 Windows 上拍 100%、125%、150%、200%，放大看過。

- 框線無縫：單線、雙線、混合、圓角的框都接得起來。
- 全形剛好 2 格：底色的左右邊界剛好落在格線上，全形字的筆畫沒有跑到隔壁格。
- 沒有字被裁切或重疊：`g j p q y` 的尾巴、`龜鬱籲`、注音、假名、只有半形寬的符號都完整。
- 雙色字左右半格各自上色，斷在正中間。

哪些有測試、哪些只用眼睛看：

- 有測試（`crates/bbs-app/tests/screenshot.rs`，CI 每次在 Windows 上跑四種縮放）：五個表格的直線和橫線在格子交界兩邊落在同樣的像素上；底色的左右邊界落在格線上；全形字的筆畫沒有跑到後面的空白格。
- 只用眼睛看：沒有字被裁切或重疊、雙色字斷在正中間、斜線和色塊的樣子。`crates/bbs-app/tests/bundled_font.rs` 只從字型檔算字放不放得進格子，沒有檢查畫出來的圖。

Windows 的文字用 ClearType 次像素算圖，筆畫邊緣帶一點顏色，這是正常的。

假**頁面**是直接寫進**畫面模型**的，沒有經過 Big5-UAO 解碼。規格要 V-02 直接在 Big5-UAO 路線上驗，所以 #9 接上解碼、重播錄製檔後又看了一次圖，見下一段。

| 100% | 150% |
| --- | --- |
| ![Windows 100%](validation/v02-round1-windows-100.png) | ![Windows 150%](validation/v02-round1-windows-150.png) |

![Windows 200%](validation/v02-round1-windows-200.png)

### 第一輪，重播錄製檔（2026-12-16，#9）

做法沒有換，所以還是第一輪。這次**頁面**是 `recordings/ptt-login.masked.rec` 重播出來的，經過 telnet 過濾、Big5-UAO 解碼和**畫面模型**，指令在 `docs/recording.md`「重播成 PNG」。

看的**頁面**：登入頁（5316 ms）、看板列表（14493 ms）、主選單（13260 ms）、八卦板進場圖（15336 ms）、C_Chat 進場圖（25788 ms）。

**雙色字用看板進場圖代替文章。** #9 要的是「含雙色字的文章」，但錄製檔裡三篇文章的內文都沒有雙色字，只有主選單和兩張看板進場圖有。使用者 2026-12-16 同意用進場圖代替。

碰到的問題，都修掉了：

- 筆畫會漏到隔壁格。登入頁的 `￣` 筆畫剛好從格子最左畫到最右，八卦板進場圖的 `︳` 緊貼格子左邊，反鋸齒會讓隔壁的空白格多出一排淡淡的像素，四種縮放都有。現在每個字都裁在自己的格子裡。
- 125% 時雙色字左半的顏色會多蓋右半一排像素，主選單的 `υ` 和 `＼` 看得到。GPUI 的內容遮罩會往外取整數（`cover_bounds`：左上無條件捨去、右下無條件進位），邏輯像素乘回 1.25 有一點點浮點誤差，就多一個像素。現在遮罩四邊先往內縮 0.25 個裝置像素再交給 GPUI。

沒有修，先記著：

- `▲▼△` 用字型畫，比格子小，所以 C_Chat 進場圖眼睛旁邊的 `▲` 跟旁邊的色塊沒有連起來。`◢◣◤◥` 是程式畫的，會填滿。
- `︳` 用字型畫，上下兩列接不起來，八卦板進場圖左邊那個人的輪廓線會斷開。`│` 是程式畫的，沒有這個問題。
- 閃爍和游標還沒有畫（#14），主選單裡要閃的字現在一直亮著。

macOS 上看到的（四種縮放都拍了；五個**頁面**在 125% 都放大看過局部，其他縮放只挑幾張看）：框線和色塊無縫、沒有錯位、顏色跟文字快照一樣、主選單的「寂寞」左灰右青斷在正中間。macOS 的圖不算數。

Windows 的判定（2026-12-16，CI run 49739551428）：五個**頁面**在四種縮放都拍了。五個**頁面**的 150% 都看過整張，另外看了主選單 200%、看板列表 100%，還有主選單和登入頁 125% 的局部放大。框線和色塊無縫、沒有錯位、顏色正確、雙色字斷在正中間。沒有新的問題，上面「先記著」的幾項在 Windows 上也一樣。其他組合只靠下面的測試。

| 登入頁 150% | 看板列表 150% |
| --- | --- |
| ![登入頁 Windows 150%](validation/v02-replay-windows-150-login.png) | ![看板列表 Windows 150%](validation/v02-replay-windows-150-board-list.png) |

含雙色字的八卦板進場圖，150%：

![八卦板進場圖 Windows 150%](validation/v02-replay-windows-150-gossiping-entry-art.png)

新增的測試（`crates/bbs-app/tests/screenshot.rs`，四種縮放，CI 在 Windows 上跑）：上面五個**頁面**的每一格跟 `crates/bbs-net/tests/snapshots/ptt-login/` 的文字快照比，空白格只能有底色，有字的格子只能有底色、字色和兩者之間的顏色；「寂寞」左右兩半都有筆畫。它不檢查字形對不對，也不檢查字有沒有少一塊，那些要用眼睛看。

## V-03 中文輸入法能用嗎？

結論：未驗

## V-04 自訂 Element 的效能和彈性夠嗎？

結論：未驗

## V-05 tokio 和 GPUI 能共存嗎？

結論：**可以**（第一輪就過；依據是 CI 的 Windows runner 對本機假伺服器的測試，加上真人在 Windows 11 上連上正式站台一次。真人還沒試過重連、睡眠和拔網路線）

### 第一輪（2026-12-16，#10）

做法：

- 連線跑在自己的執行緒，裡面有一個單執行緒的 tokio runtime。GPUI 這邊沒有 tokio runtime。
- 收、送是兩條 tokio 的 `mpsc` channel。GPUI 主執行緒用 `cx.spawn` 開一個工作，直接 `await` 收的那條，不用輪詢，也不用轉接：tokio 的 channel 不靠 tokio runtime 也能等。
- 另外有一個只用一次的 `oneshot`，告訴主執行緒「連上了」，不用等站台送第一個字。
- 收到位元組後在主執行緒解碼、更新**畫面模型**，再通知重畫。
- 等連線執行緒結束的 `join` 會卡住呼叫的人，所以放到 GPUI 的背景執行緒等。連線執行緒結束時也不等還在跑的 DNS 查詢（`shutdown_background`）。
- 一次最多處理 4 KB，再大的一包也切開；每次處理完都先繞到 GPUI 的背景執行緒一趟，讓主執行緒去處理按鍵和重畫。沒有這樣做的時候，站台一次送 16 MB 會讓 macOS 的 debug 版卡 1.3 秒。
- 已連線時也可以按重連。舊的工作整個丟掉，還沒顯示的位元組也跟著丟，**畫面模型**清空後才連新的。連線中不能按。
- 連線中就關掉視窗，會馬上放棄連線，不會等到逾時。
- 站台 15 秒沒有回應就放棄。沒有這個上限的話，站台接了連線卻不回話時會一直停在「連線中」，也就不能按重連。

測試：

- `crates/bbs-app/tests/reconnecting_on_the_real_event_loop.rs`：用作業系統真正的事件迴圈和藏起來的視窗，對本機假伺服器連線、畫出登入頁、斷線，共 50 次；再讓站台一次送 16 MB（其中一包就有 8 MB），並在第二次送到一半時重連；再連一個不回話的站台和一個沒開的 port，各兩次。同時每 5 毫秒看一次主執行緒有沒有被卡住，卡超過 500 毫秒就紅。每次都會印出最長卡多久。
- `crates/bbs-app/tests/session.rs`：狀態列、手動重連、不自動重連、不自動送東西。用的是 GPUI 的測試排程器。

結果（dev profile）：四種情況都沒有當掉，主執行緒最長卡多久如下。Windows 是 CI run 49739551428；macOS 的結果不算數，只供對照。

| 情況 | Windows | macOS |
| --- | --- | --- |
| 反覆重連 50 次 | 21 毫秒 | 13 毫秒 |
| 一次送 16 MB | 19 毫秒 | 9 毫秒 |
| 不回話的站台 | 17 毫秒 | 8 毫秒 |
| 沒開的 port | 17 毫秒 | 6 毫秒 |

真人試過的（2026-12-16，Windows 11，Parallels 虛擬機，dev 版）：連正式站台，連得上。只回報了這一件。

還沒驗到的：

- 真人在 Windows 上連著正式站台時按重連、拔網路線、睡眠再醒來。網路斷掉但沒有人通知時，客戶端要等到下次送資料才會發現；程式不防閒置，所以不會自己去試，狀態列會一直寫「已連線」，這時要自己按重連。

## V-06 自繪標題列正常嗎？

結論：未驗

## V-07 能只靠 crates.io 裝起來嗎？

結論：可以

- `bbs-app` 直接相依 `gpui = "=0.3.0"` 和 `gpui-kit = "=1.0.0"`，全部從 crates.io 解析，`Cargo.lock` 沒有任何 `git+` 來源。CI 每次都檢查這件事。
- 沒有版本衝突。`gpui-kit` 要求 `gpui =0.3.0`、`gpui_platform =0.3.0`，跟我們鎖的版本一致。
- 同時用 `gpui` 和 `gpui-kit` 時，三種巨集寫法都能編譯，而且產生的是同一個 `gpui::Action` trait：`#[derive(gpui::Action)]`、`#[derive(gpui_kit::Action)]`、`gpui_kit::actions!`。原因是 `gpui-kit` 的巨集來自 `gpui-pre-macros`，展開時會把 `gpui::` 路徑改寫成 `gpui_kit::`，而 `gpui_kit::*` 就是 `gpui::*`。測試在 `crates/bbs-app/src/main.rs`。
- `gpui::TaskExt` 要自己 `use`，`detach_and_log_err` 才叫得到；`gpui_kit` 的範例用 `use gpui_kit::*` 所以看不出來。

注意事項：

- `gpui-macros 0.3.0` 用了 `str::trim_prefix`，在 rustc 1.99.1 是不穩定功能，編譯失敗；rustc 1.100.1 可以。`gpui` 沒有宣告 `rust-version`，所以 cargo 不會事先警告。repo 用 `rust-toolchain.toml` 鎖 `1.100.1`。
- 鎖檔裡有 `gpui-fast-*` 系列，那是 `gpui-kit` 的選用相依，Windows 上實際不會編譯。
- 相依總數約 474 個 crate（`cargo tree -e normal`，去重複）。

## V-08 gpui-kit 夠做本專案的周邊介面嗎？

結論：未驗

## V-09 單一執行個體做得到嗎？

結論：未驗

## V-10 開發體驗如何？

結論：未驗

### 編譯時間

機器：AMD Ryzen 7 9800X3D（8 核 16 緒）、64 GB RAM。rustc 1.100.1，dev profile，相依已先下載好（不含下載時間）。

| 項目 | 時間 | 備註 |
| --- | --- | --- |
| 第一次全量編譯 `cargo build --workspace` | 332 秒（5 分 31 秒） | 2026-12-14，`cargo clean` 之後，空視窗階段 |
| 增量編譯（改 `bbs-app/src/main.rs`） | 約 4 秒 | 同一天 |

`target/debug/bbs-app.exe` 大小：59,226,112 bytes（約 56 MB，dev 版）。

dev profile 把 `gpui`、`gpui_platform`、`gpui_renderer_wgpu`、`ttf-parser` 設成 `opt-level = 3`。Windows 上 `gpui_platform_windows` 用的是 `gpui_renderer_d3d11`，`gpui_renderer_wgpu` 不在 Windows 的相依樹裡，所以那一條目前沒有作用。量 V-04 前要決定要不要把 `gpui_renderer_d3d11`、`gpui_platform_windows` 也加進去。

## V-11 資源用量多少？

結論：未驗

## 附錄：第一次連正式站台（#4）

2026-12-15，真人用 `ptt-record` 連 `wss://ws.ptt.cc/bbs` 登入，錄製檔在 `recordings/ptt-login.masked.rec`。

- **Origin**：送 `https://term.ptt.cc` 可以連上，也能登入。沒有試其他值，所以不知道站台會不會拒絕別的 Origin。
- **telnet 協商**：站台送 WILL ECHO、WILL SGA，客戶端照規格回 DONT。實際上沒有問題：打的 ID 有回顯，也不用按 Enter 就有反應。
- **錄製檔內容**：登入頁、主選單、我的最愛、八卦板和 C_Chat 的文章列表，加上三篇文章內文，還有看板進場的 ANSI 圖。雙色字只出現在主選單和兩張看板進場圖，文章內文裡沒有。沒有錄到登出。
- **遮罩**：帳號 ID（大小寫各一處）、上次登入 IP、三篇文章作者的發信 IP，都換成一樣寬的 `x`。檔案裡沒有信箱，也沒有私人通知。密碼不在檔案裡，因為錄製檔只有下行，站台也不會回顯密碼。

## 附錄：鍵盤（#11）

2026-12-16。送什麼、保留哪些鍵在 `README.md`「鍵盤」。

### 按鍵怎麼到**格子畫面**

下面是讀 GPUI 0.3.0 的原始碼得到的。標「測過」的另外有 `crates/bbs-app/tests/keyboard_on_windows/` 對藏起來的視窗送真的 Windows 按鍵訊息。

- GPUI 先比對快捷鍵，比不到才把按鍵交給元件。gpui-kit 在整個視窗綁了 Tab、Shift+Tab、Ctrl+C，所以元件自己的 `on_key_down` 收不到。改用 `App::intercept_keystrokes`，它排在快捷鍵前面。
- 有名字的鍵和 Ctrl+字母在按下時就送，並停止往下傳。Windows 上 GPUI 這時不會再叫 `TranslateMessage`，所以不會多出一個字（測過）。
- 一般的字不在按下時處理，走 GPUI 的輸入處理介面（`WM_CHAR`），跟輸入法是同一條路。Shift 和按住不放由 Windows 算好（Shift 測過）。AltGr 在 GPUI 裡是 Ctrl+Alt 加上打出來的字，不會被當成 Ctrl+字母；dead key 組好的字也是從 `WM_CHAR` 來。
- 輸入法開著時，它要的鍵在 Windows 上是 `VK_PROCESSKEY`，GPUI 認不出來就不發按鍵事件，所以攔不到，也不會誤送。#13 要做的是讓 `GridView` 的 `accepts_text_input` 回 `true`，再補上組字和位置那幾個函式。
- 現在 `accepts_text_input` 回 `false`，GPUI 會把視窗的輸入法拿掉（測過），微軟注音停在中文模式也能直接打英數字登入。
- Alt 組合不攔，留給 Windows（Alt+F4 關視窗、Alt+空白鍵開系統選單）。對藏起來的視窗送 Alt+F4 的訊息關不掉視窗，所以這個沒有自動測試，要真人按。

### 延遲

結論：**過了**（門檻 16 毫秒），有一種情況例外。

量的是：測試程式送出 `WM_KEYDOWN` 之前，到位元組放進連線的送出 channel 之後。中間有 Windows 的訊息佇列、GPUI 分派按鍵、`WM_CHAR`（只有一般的字）、轉成位元組。

沒有量到的：鍵盤、驅動程式和 Windows 把按鍵變成訊息的時間；連線執行緒醒來、加密、送上網路的時間；**站台**回應和畫出來的時間。視窗是藏起來的，所以也沒有算到等螢幕更新。

Windows 11（Parallels 虛擬機），dev profile，每種 300 次，用 `cargo test -p bbs-app --test keyboard_on_windows` 重跑，每次都會印出來：

| 情況 | 中位數 | 99% | 最慢 |
| --- | --- | --- | --- |
| 一般的字，沒有東西要畫 | 0.29 毫秒 | 0.68 毫秒 | 1.1 毫秒 |
| 方向鍵，沒有東西要畫 | 0.15 毫秒 | 0.32 毫秒 | 0.5 毫秒 |
| 一般的字，剛好有新的**頁面**要畫 | 4.5 毫秒 | 7.2 毫秒 | **49 毫秒** |
| 方向鍵，剛好有新的**頁面**要畫 | 4.6 毫秒 | 7.8 毫秒 | 9.9 毫秒 |

GPUI 收到按鍵時，如果有新的**頁面**還沒畫，會先畫完再處理按鍵，所以後兩列比較久。例外是 49 毫秒那一次：跑了七次，每次都有一個 41～52 毫秒的。後四次有印出是第幾個鍵，都是第 2 個，也就是第一次畫看板列表那一頁的時候；可能是第一次用到的字要先算圖，沒有查證。平常新**頁面**一到就會畫，按鍵要剛好在收到和畫完之間才會碰到。效能在 #15 量。

99% 超過 16 毫秒，測試就會紅。

### 讀文章捲動

`crates/bbs-app/tests/session/scrolling.rs`：本機假**站台**收到按鍵就捲一行或換一頁，每按一次就拿**畫面模型**的快照，跟整頁重新畫出來的快照比（字、顏色、游標都比）。上、下、PgUp、PgDn、Home、End 都按過。

錄製檔裡沒有捲動區域，也沒有反向捲動，所以位元組是手寫的，兩種都測：

- 照 PTT 公開的原始碼（`ptt/pttbbs` 的 `mbbsd/pfterm.c`）：不設捲動區域，往下是在最後一列送換行，往上是在第一列送 `ESC M`，整個畫面一起捲，再重畫狀態列。規格寫 PTT 靠捲動區域來捲，跟這份原始碼不一樣。
- 設捲動區域（`ESC[1;23r`）再捲。

**正式站台的捲動還沒有驗過，要真人試。**

### 要真人試的

- 用英數字登入正式站台、逛看板、讀一篇長文，上下捲時看**格子畫面**有沒有錯。
- 微軟注音停在中文模式時，直接打英數字。
- 實體鍵盤按住方向鍵不放、Ctrl+字母、Esc。
- Alt+F4 關視窗；切到別的視窗再切回來，不用點就能繼續打字。
- 有 AltGr 或 dead key 的鍵盤配置（有空再試）。
