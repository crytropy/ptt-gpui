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

CI 用 `.github/scripts/background-screenshot.ps1` 比對。解析度或縮放設定失敗、視窗的 DPI 不對、兩張圖不一樣大、桌面的圖全黑、或差異太大，都會紅。容許的差異是最多 16 個像素、每個最多差 1；整張圖只要偏一個像素就會差 59,383 個。200% 明寫跳過。

#14 之後字級跟著視窗大小走，兩張圖要一樣大才能比，所以腳本改成先擷取桌面，再照那個大小拍一張背景截圖來比，`bbs-app.exe` 也加上 `--steady-cursor`。

一開始 125% 差 23 個像素、150% 差 27 個，每個只差 1，全部在第 3 列的 `—` 那一橫上（CI run 49832434041、49834579839，兩次差的像素一樣）。原因是背景截圖那一次的系統縮放：同一支程式、同樣的參數，系統在 100% 時拍的 125% 圖跟桌面完全一樣，系統在 125% 時拍的就差那 23 個。現在先擷取三種縮放的桌面，再把系統調回 100% 一次拍完背景截圖，三種縮放都是 0 個像素不同（CI run 49842480256）。上限一度放寬到 64，已經改回 16。系統縮放為什麼會讓 `—` 差 1，沒有追到 GPUI 裡面。

#18 自己畫標題列之後，`ptt-screenshot --title-bar` 把標題列也畫進去，比的是標題列下面的部分；另外多比同一個視窗在系統縮放改變之後的三張。原因見 V-06。

200% 沒有比：runner 的螢幕是 1920 × 1080，Windows 最多只給到 175%（`evidence.txt` 的 `highest 3`）。

這支腳本會改螢幕解析度和縮放，還會送按鍵，所以只能在 CI 上跑，在自己的電腦上會直接停下來。內容只能用 ASCII，因為 Windows PowerShell 會把沒有 BOM 的檔案當成 ANSI 讀。

還沒驗到的：

- 真人在自己的 Windows 11 桌面上一邊做事一邊截圖。runner 上打字的是腳本，也沒有試輸入法或全螢幕程式。
- 真的顯示卡。runner 是 Windows Server（10.0.26100），用的是微軟的軟體算圖（Microsoft Basic Render Driver）。
- 沒有互動桌面的環境（例如 SSH 登入、服務）。GPUI 的原始碼寫這種情況開不了視窗，沒有實際試。

## V-02 中文字型和格子對得齊嗎？

結論：**可以**（第一輪就過，錄製檔經過 Big5-UAO 解碼畫出來的**頁面**也看過了；依據是 CI 的 Windows runner 上的截圖，還沒看過真的顯示卡畫的）

### 第一輪（2026-12-15，#5）

做法：

- 先把**畫面模型**算成一份「畫圖清單」（背景矩形、框線圖形、文字段），座標全是整數裝置像素，再由自訂 Element 照著畫。格寬是 10 × 縮放比例後四捨五入（#14 之後改成跟著視窗大小算），字級固定是格寬的兩倍，所以 125%、150% 縮放時格子也不會落在半個像素上。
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

- 有測試（`crates/bbs-app/tests/screenshot.rs`，CI 每次在 Windows 上跑；#14 之後是七種視窗）：五個表格的直線和橫線在格子交界兩邊落在同樣的像素上；底色的左右邊界落在格線上；全形字的筆畫沒有跑到後面的空白格。
- 只用眼睛看：沒有字被裁切或重疊、雙色字斷在正中間、斜線和色塊的樣子。`crates/bbs-app/tests/bundled_font.rs` 從字型檔算 Big5-UAO 的每個字放不放得進格子，沒有檢查畫出來的圖。放不進的有 29 個：`À`、`Ñ`、`Ý` 這類有重音的大寫字母、`ǘǚǜ`、四個私用區的字，最多超出字級的 2.2%，會被裁掉一點點。中文字都放得進。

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
- 閃爍和游標那時還沒有畫，#14 補上了，見下面「游標、閃爍、縮放」。

macOS 上看到的（四種縮放都拍了；五個**頁面**在 125% 都放大看過局部，其他縮放只挑幾張看）：框線和色塊無縫、沒有錯位、顏色跟文字快照一樣、主選單的「寂寞」左灰右青斷在正中間。macOS 的圖不算數。

Windows 的判定（2026-12-16，CI run 49739551428）：五個**頁面**在四種縮放都拍了。五個**頁面**的 150% 都看過整張，另外看了主選單 200%、看板列表 100%，還有主選單和登入頁 125% 的局部放大。框線和色塊無縫、沒有錯位、顏色正確、雙色字斷在正中間。沒有新的問題，上面「先記著」的幾項在 Windows 上也一樣。其他組合只靠下面的測試。

| 登入頁 150% | 看板列表 150% |
| --- | --- |
| ![登入頁 Windows 150%](validation/v02-replay-windows-150-login.png) | ![看板列表 Windows 150%](validation/v02-replay-windows-150-board-list.png) |

含雙色字的八卦板進場圖，150%：

![八卦板進場圖 Windows 150%](validation/v02-replay-windows-150-gossiping-entry-art.png)

新增的測試（`crates/bbs-app/tests/screenshot.rs`，CI 在 Windows 上跑；那時是四種縮放，#14 之後是七種視窗）：上面五個**頁面**的每一格跟 `crates/bbs-net/tests/snapshots/ptt-login/` 的文字快照比，空白格只能有底色，有字的格子只能有底色、字色和兩者之間的顏色；「寂寞」左右兩半都有筆畫。它不檢查字形對不對，也不檢查字有沒有少一塊，那些要用眼睛看。

### 第一輪，游標、閃爍、縮放（2026-12-16，#14）

做法：

- **縮放**：格寬取「80 格放得進寬、24 列放得進高」的最大整數裝置像素，字級還是格寬的兩倍，行高還是從字型檔的數字算。所以字級是一級一級跳的，格子四周會留黑邊，**格子畫面**放在正中間。視窗小於 80 × 72 個裝置像素時放不下，格寬停在 1，超出的部分看不到。
- **游標**：格子底部一條線，高度是行高的八分之一。顏色只用白或黑，看底色哪個比較清楚；`█` 這種填滿格子底部的色塊看色塊的顏色。`◢◣` 還是看底色，所以游標停在亮白的 `◢◣` 上時看不清楚。游標停在全形字上時，不管停在左半還是右半，整個字都畫底線；PTT 的選單就是停在 `●` 的右半格。組字時（#13）游標畫在組字的插入點；組字頂到最右邊、插入點沒有空格可放時，畫在最後一個字底下。
- **閃爍**：亮 0.5 秒、暗 0.5 秒，游標和字一起閃，字暗掉時底色留著。游標一移動就先亮著重新計時。用 GPUI 的計時器，沒有東西要閃時計時器就停掉，不會重畫。開著游標閃爍時，每 0.5 秒會重畫一次。
- **關掉游標閃爍**：`bbs-app --steady-cursor`。平常在設定頁關（#19）。
- 截圖用停住的閃爍，不看時間，拍幾次都一樣。

碰到的問題：格寬只有 1 個像素時，雙線框的第二條線會畫到隔壁格，現在裁在自己的格子裡。

Windows 的判定（CI run 49832434041，Windows Server 10.0.26100，軟體算圖，背景截圖，前景切換 0 次、看得見的視窗 0 個）。每張都看過。這次 CI 是紅的，原因有兩個，都是顏色差 1：比對桌面時 125%、150% 超過上限（見 V-01）；測試 `only_the_cursor_and_blinking_text_go_away` 在 640 × 400 時，第 13 列一個不閃的字也差了 1，現在測試容許差 1。之後的 CI run 49834579839 全綠，拍出來的這些圖每個位元組都一樣：

| 圖 | 縮放 | 大小（裝置像素） | 格子 | 看到的 |
| --- | --- | --- | --- | --- |
| 假**頁面** | 100% | 640 × 400 | 6 × 16 | 框線無縫，沒有字被裁切。`龜鬱籲` 筆畫糊在一起，但位置正確 |
| 假**頁面** | 125% | 1600 × 1000 | 16 × 41 | 框線無縫，沒有字被裁切 |
| 假**頁面** | 100% | 240 × 160 | 2 × 6 | 字小到看不懂，但框線無縫、底色對齊 |
| 主選單 | 150% | 1001 × 1300 | 12 × 31 | 色塊無縫，上下留黑邊，游標在 `●` 下面 |
| 主選單，亮和暗 | 150% | 1440 × 1080 | 17 × 43 | 只有游標和要閃的字不見：`υ` 的右半、`∴` 的右半、「寂」後面的 `.`、`;` |

![640 × 400，100%](validation/v02-resized-windows-100-640x400.png)

![1600 × 1000，125%](validation/v02-resized-windows-125-1600x1000.png)

![240 × 160，100%](validation/v02-resized-windows-100-240x160.png)

| 亮 | 暗 |
| --- | --- |
| ![主選單，亮](validation/v02-blink-windows-150-shown.png) | ![主選單，暗](validation/v02-blink-windows-150-hidden.png) |

有測試的：`crates/bbs-app/tests/screenshot.rs` 現在每一項都跑七種視窗（原本四種縮放，加上 640 × 400、1003 × 1400、1601 × 903），另外檢查 240 × 160 的單線框、游標的位置、亮和暗的圖只差在游標和要閃的字；`crates/bbs-app/tests/cell_metrics.rs` 掃過幾千種視窗大小；`crates/bbs-app/tests/blinking.rs` 檢查什麼時候閃、什麼時候不重畫。

還沒驗到的：真人在 Windows 上拖視窗邊框時順不順（每換一個字級，字都要重新算圖，效能在 #15 量），還有真的看著它閃。

## V-03 中文輸入法能用嗎？

結論：**可以**（第一輪就過；真人用微軟注音在**格子畫面**和 gpui-kit 輸入框都打過）

### 第一輪（2026-12-16，#13）

做法：

- 用 GPUI 的輸入處理介面（`EntityInputHandler`）直接接，沒有自己呼叫 Win32。`accepts_text_input` 回 `true`，GPUI 就會把視窗的輸入法打開。
- 組字中的字不寫進**畫面模型**，畫的時候才疊在游標的位置上（藍底白字）。組字時有新**頁面**進來，**頁面**照常更新，組字中的字跟著游標走。超過第 80 欄時整段往左移。
- 選字視窗的位置是用**格子畫面**實際畫出來的範圍除以 80×24 算的，不另外算格寬。
- 確認的字轉成 Big5-UAO 送出。轉不過去的字不送，也不寫進 log，狀態列會寫出是哪些字；同一段的其他字照送。
- 組字時按鍵不排隊。輸入法放過來的鍵，如果這時還在組字就丟掉，不送給**站台**。原因在 `docs/adr/0002-site-keys-first-characters-at-key-down.md`。
- 按「重新連線」會丟掉組字中的字，輸入法那邊也一起清掉：讓 GPUI 以為**格子畫面**有一格時間不收文字，GPUI 就會叫輸入法結束組字，結束時送來的字不要。不然確認的字會跑進新連線的登入頁。
- 沒有連線時確認的字直接丟掉，不留到連上之後，跟一般的鍵一樣。狀態列這時寫「連線中…」「已斷線」，不會另外提醒字沒送出。

自動測試（Windows 11 的 Parallels 虛擬機，dev profile，縮放 200%，commit 046ef9d，`crates/bbs-app/tests/keyboard_on_windows/input_method.rs`）。測試把真的微軟注音打開，用 `SendInput` 送鍵盤的鍵，本機假**站台**收位元組：

| 測什麼 | 結果 |
| --- | --- |
| 打「ㄋㄧˇㄏㄠˇ」、Enter | 組字時**格子畫面**先後顯示「ㄋㄧ」「你好」，**站台**什麼都沒收到；Enter 後只收到 `a7 41 a6 6e`，沒有多出 Enter |
| 組字時按方向鍵、Home、End、PgUp、PgDn、Esc、Tab | 都沒有送給**站台**，組字也沒有中斷 |
| 組字時按 Ctrl+X | 微軟注音先確認組字中的字，**站台**收到「你好」再收到 Ctrl+X |
| 中文模式、沒有在組字時按 Enter、上、Esc、Backspace、Ctrl+X | 照常送出 |
| 按 Shift 切到英文再打 `a` | 按下時就送 `a` |
| 主執行緒忙的時候連打「你好」、Enter 確認、Enter、上、Ctrl+X | 40 次順序都對 |
| 美式鍵盤（沒有輸入法），主執行緒忙的時候連打 14 個鍵 | 40 次順序都對 |
| 微軟注音的英文模式，主執行緒忙的時候連打 14 個鍵 | 40 次順序都對 |
| 組字中「你好」時按「重新連線」 | 組字消失；連上後按 Enter 只送 Enter，「你好」沒有送出。再打一次「你好」照常能組字、送出 |
| 游標在第一格和最後一格時，GPUI 告訴輸入法的選字視窗位置 | 剛好差 79 格寬、23 行高 |
| 在 gpui-kit 的輸入框打「你好」 | 輸入框有字，沒有送給**站台** |

沒有裝微軟注音，或裝了但打不開的機器（CI 的 runner 就是）會跳過要用到它的測試，並印出 `skipped`。組字的顯示、位置的計算、轉不過去的字、log 不含打的字，另外有不分平台的測試（`crates/bbs-app/tests/session/input_method.rs`、`tests/log_file.rs`）。

從虛擬機擷取的螢幕（commit 046ef9d，2026-12-17，縮放 200%，游標設成不閃；鍵是測試程式送的：打「你好」再按「下」，裁掉視窗外面）。選字視窗在組字的下方，沒有蓋住字。**格子畫面**的游標線在「好」下面：打開選字視窗時，微軟注音自己把插入點移到「好」前面（它回報的位置是 1），游標線跟著它。

![格子畫面的組字和選字視窗](validation/v03-round1-windows-200-grid.png)

![gpui-kit 輸入框的組字和選字視窗](validation/v03-round1-windows-200-field.png)

真人實測（2026-12-17，Windows 11，縮放 200%，CI run 49845391108 編的正式版，commit b620b45，用 `--fake-page --try-typing` 開，沒有連線）：

| 輸入法 | 做什麼 | 結果 |
| --- | --- | --- |
| 微軟注音 | 在**格子畫面**打「你好」，按「下」 | 藍底的「你好」出現在游標的位置，選字視窗在字的正下方，沒有蓋住字 |
| 微軟注音 | 關掉選字視窗，按 Enter | 總共只送出 `a7 41 a6 6e`，「下」、Esc、Enter 都沒有送；游標線在「好」右邊 |
| 微軟注音 | 在 gpui-kit 的輸入框重做一次 | 選字視窗在字的下方，確認後字留在輸入框，送出的位元組沒有變多 |
| 微軟注音 | 在**格子畫面**快速打「今天天氣很好，推」 | 使用者回報正常，沒有截圖 |
| 微軟注音 | 打「你」還沒確認，Alt+Tab 切走再切回來，按 Enter | 使用者回報正常，沒有截圖 |
| 0c輸入法 | 在**格子畫面**打「你好」兩次，中間多按了幾個鍵 | 選字視窗在字的下方，兩次都送出 `a7 41 a6 6e`。沒有試輸入框 |

微軟注音在**格子畫面**打開選字視窗時，截圖裡看不到「好」下面的游標線：選字視窗的上緣蓋到那一格的底部，也可能剛好閃到暗的時候，沒有分清楚。

下面兩張是真人的截圖，只留視窗裡面，所以選字視窗的下半截不在圖裡。

![真人在格子畫面用微軟注音](validation/v03-person-windows-200-grid.png)

![真人在 gpui-kit 輸入框用微軟注音](validation/v03-person-windows-200-field.png)

知道但沒有處理的：

- 登入前微軟注音要自己切到英文，程式不會幫忙切。
- 組字時輸入法放過來的鍵會被丟掉。如果有輸入法取消組字卻沒有通知程式，藍底的字會留著，鍵也都送不出去；點「重新連線」或再組一次字才會好。測微軟注音時沒有碰到，別的輸入法沒有試過取消。
- 已經轉成國字的組字，游標移到最前面時，**格子畫面**會把游標線畫在最後面：「你好」按一次「左」在兩字中間，再按一次，微軟注音回報的位置是 0，游標線卻跳到最右邊（實測）。GPUI 只在游標旁邊有還沒轉換的字時才用輸入法給的位置，其他時候一律當成在最後（`should_use_ime_cursor_position`）。
- GPUI 告訴輸入法的位置是游標那一格的正中間，不是底部。微軟注音和 0c輸入法會自己閃開，別的輸入法可能會蓋住字。

組字到一半離開**格子畫面**（2026-12-17，#15～#20 的 code review 找到的）：原本輸入法不會取消，剩下的字會跑到新的輸入框。在 Windows 11 虛擬機用真的微軟注音重現過：在**格子畫面**組「你好」，把焦點移到同一個視窗的輸入框，按 Enter，「你好」就寫進輸入框。現在焦點一離開，就用跟「重新連線」一樣的做法讓輸入法結束組字，結束時送來的字不要。作法是多登記一個不收文字的輸入處理，蓋過新的輸入框一格時間。同一個測試現在是綠的，另外也測了組字到一半打開新增**站台**的表單，位址欄沒有變（`input_method.rs` 最後兩個測試）。

### 要真人試的

微軟注音的第 1、2、4、6、8、9 步試過了（第 2 步沒有按左右，第 4 步沒有再按一次 Enter，第 6 步沒有夾英文）。**其他的還沒有真人試過**，連正式**站台**的手動測試（#24）時順便做。

在有 Windows 11 的實體電腦上做（不是 Mac 裡的 Parallels），要先裝好 `gh` 並用 `gh auth login` 登入。打開開始功能表的「Windows PowerShell」，整段貼上。它會下載 `main` 最新一次全綠的 CI 編的正式版，打開試打字的視窗，不連線：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-v03-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
& ".\$folder\bbs-app.exe" --fake-page --try-typing
```

成功的樣子：PowerShell 印出一串 40 個字的 commit（記下來，寫進這份報告），然後跳出標題是 `ptt-gpui` 的視窗。視窗上面是**格子畫面**，最上面一列寫「【假頁面】」；中間是 gpui-kit 的輸入框；最下面寫「會送給站台：」，後面是空的。沒有跳出視窗就是失敗，把 PowerShell 印的字留下來。

打的字會進**格子畫面**，不用先點。游標在狀態列（「瀏覽 第 1/1 頁」）上面那一列的最左邊，會閃。最下面的位元組只顯示最後 24 個。

1. 切到微軟注音的中文模式，依序按 `s` `u` `3` `c` `l` `3`。成功：**格子畫面**出現藍底的「你好」，游標線在「好」右邊的空格，會閃，最下面的位元組還是空的。
2. 按「下」叫出選字視窗。成功：它在字的旁邊，沒有蓋住字，游標線在「好」下面。**截圖**（Win+Shift+S）。按左右、按 Esc，成功：最下面還是空的。
3. 關掉選字視窗，字還是「你好」時，按「左」一次。成功：游標線移到「好」下面。如果不是，記下來。再按一次「左」，預期它會跳到最右邊（已知的問題，見上面）。按「右」兩次回到最後。
4. 按 Enter。成功：最下面是 `a7 41 a6 6e`，**格子畫面**留下「你好」。再按一次 Enter，成功：後面多一個 `0d`。
5. 按 10 次「上」、30 次「右」，再按 `s` `u` `3` 和「下」。成功：藍底的字和選字視窗都跟到新的位置。按 Enter 確認。再一直按「右」到最右邊，重打一次，成功：組字往左移，不會超出**格子畫面**。
6. 快速打一句話，例如「今天天氣很好，推」，中間夾標點和英文（按 Shift 切換）。成功：沒有掉字、多字、順序反過來。
7. 按 Win+. 選一個 emoji。成功：最下面的位元組不變，右下角寫「Big5-UAO 沒有這些字，沒有送出」和那個 emoji。再按 Enter，成功：那句話消失，位元組多一個 `0d`。
8. 點中間的輸入框，重做第 1、2 步，**截圖**。按 Enter 確認，成功：字留在輸入框，最下面的位元組不變。
9. 點回**格子畫面**，打 `s` `u` `3`，按 Alt+Tab 切走再切回來，按 Enter。成功：只送出一次「你」（`a7 41`），沒有不見、沒有重複。
10. 按 Ctrl+空白鍵、Win+空白鍵切換輸入法。成功：最下面的位元組不變。
11. 把視窗拖到縮放比例不同的螢幕（只有一個螢幕就到「設定 > 系統 > 顯示器」改縮放），重做第 1、2 步。成功：選字視窗還是在字的旁邊。
12. 在**格子畫面**打 `s` `u` `3` `c` `l` `3`，字還是藍底時點中間的輸入框，按 Enter。成功：藍底的「你好」消失，輸入框沒有多出字，最下面的位元組不變。
13. 有裝新酷音、嘸蝦米或倉頡的話，每一種都重做第 1、2、4 步。看選字視窗有沒有蓋住字、Esc 取消組字後藍底的字有沒有消失、消失後按「上」有沒有送出 `1b 5b 41`。

第 3 步跳到最右邊是已知的問題，不算失敗。哪一步失敗，把截圖和 commit 告訴 agent，由它記進這一題。

另外，真人連正式**站台**時再推文一次，看別人看到的字對不對。這一步要自己來，agent 不能連。

## V-04 自訂 Element 的效能和彈性夠嗎？

結論：**未驗**，要在有實體顯示卡的 Windows 11 上量過才能下。目前只在虛擬機量過，虛擬機的顯示卡是假的，不能回答效能問題。**雙色字做得出來**，這一半已經有依據（見下面）。

### 第一輪（2026-12-17，#15）

一個指令量完，印出下面表格的所有數字，不連**站台**：

```
cargo measure-performance
```

加 `--release` 量正式版。dev profile 用的是 `opt-level = 3` 那組設定（見 V-10）。程式在 `crates/bbs-app/src/bin/ptt-performance/`。

做法：

- 開一個真的視窗，照螢幕更新的節奏，每次更新換一頁。預設用 DWM 把視窗隱形（cloak）：Windows 照樣叫它畫，但看不到。加 `--show` 才看得到。兩種都用不搶焦點的方式打開。普通的藏起來（`show: false`）不行，Windows 不會叫它畫。
- 「一幀的時間」是視窗處理 `WM_PAINT` 花的時間：解碼、更新**畫面模型**、排版、產生畫圖指令、交給顯示卡。縮放時再加上處理 `WM_SIZE` 和它引起的重畫。
- 沒有量到的：顯示卡自己畫完要多久、DWM 合成、螢幕真的亮起來的時間。顯示卡如果跟不上，預期會反映在掉幀上，但沒有試過。
- 「掉幀」是兩次開始畫的間隔裡，少了幾個 1/60 秒。
- 讀 GPUI 0.3.0 的原始碼，它預設把沒有焦點的視窗限制在約 30 FPS。量的時候關掉這個限制，所以數字是有焦點時的能力；`bbs-app` 沒有改這個限制。

| 情境 | 每一幀畫什麼 |
| --- | --- |
| 連續翻頁 | 錄製檔裡的 28 個新**頁面**，照順序重播 |
| ANSI 圖（錄製檔） | 八卦板和 C_Chat 的進場圖輪流 |
| ANSI 圖（最密） | 23 列全是雙色字，每一格每一幀都換顏色 |
| 閃爍 | 23 列全是閃爍的字，每一幀都換字，同時每 0.5 秒消失、出現 |
| 縮放 | 看板列表不變，每一幀視窗寬度變 8 點（640～1280 點來回） |
| 全是新字 | 每一幀 920 個沒畫過的字，13 頁共 11,960 個。這是極端情況，規格沒有要求 |

機器：Parallels 虛擬機（Windows 11，ARM，4 個執行緒），開在 Apple M5 Pro 的 Mac 上。顯示卡是 Parallels Display Adapter，60 Hz，視窗 1920 × 1440、縮放 200%、隱形。commit bc4fbf3。「負載」是虛擬機裡面的處理器用量，前面是這支程式，後面是其他程式。

dev profile（`opt-level = 3`，三次裡的最後一次；Mac 的 load average 是 1.4～1.6）：

| 情境 | FPS | 掉幀 | 第一次畫的最慢一幀 | 第一次超過 16.7 毫秒 | 之後：中位數 | 之後：99% | 之後：最慢 | 之後超過 16.7 毫秒 | 負載 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 連續翻頁 | 60.0 | 1 | 29.3 毫秒 | 28 幀裡 2 幀 | 5.2 毫秒 | 11.9 毫秒 | 12.8 毫秒 | 588 幀裡 0 幀 | 9% / 4% |
| ANSI 圖（錄製檔） | 60.0 | 0 | 12.4 毫秒 | 2 幀裡 0 幀 | 6.3 毫秒 | 8.4 毫秒 | 9.9 毫秒 | 598 幀裡 0 幀 | 10% / 4% |
| ANSI 圖（最密） | 60.0 | 0 | 16.4 毫秒 | 8 幀裡 0 幀 | 7.6 毫秒 | 8.5 毫秒 | 8.7 毫秒 | 592 幀裡 0 幀 | 11% / 2% |
| 閃爍 | 60.0 | 0 | 5.9 毫秒 | 13 幀裡 0 幀 | 4.5 毫秒 | 10.1 毫秒 | 11.4 毫秒 | 598 幀裡 0 幀 | 8% / 3% |
| 縮放 | 59.4 | 6 | 56.3 毫秒 | 160 幀裡 20 幀 | 4.3 毫秒 | 10.1 毫秒 | 12.3 毫秒 | 480 幀裡 0 幀 | 7% / 22% |
| 全是新字 | 8.8 | 68 | 157.9 毫秒 | 13 幀裡 13 幀 | 沒有 | 沒有 | 沒有 | 沒有 | 17% / 18% |

release（另外一次，那時 Mac 上有別的編譯；load average 排隊時 4.08，連後面的測試都跑完時 2.74，中間沒有記）：

| 情境 | FPS | 掉幀 | 第一次畫的最慢一幀 | 第一次超過 16.7 毫秒 | 之後：中位數 | 之後：99% | 之後：最慢 | 之後超過 16.7 毫秒 | 負載 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 連續翻頁 | 59.9 | 2 | 26.8 毫秒 | 28 幀裡 3 幀 | 4.1 毫秒 | 11.3 毫秒 | 12.0 毫秒 | 588 幀裡 0 幀 | 8% / 4% |
| ANSI 圖（錄製檔） | 60.0 | 0 | 9.3 毫秒 | 2 幀裡 0 幀 | 4.6 毫秒 | 6.1 毫秒 | 11.5 毫秒 | 598 幀裡 0 幀 | 7% / 4% |
| ANSI 圖（最密） | 60.0 | 0 | 6.3 毫秒 | 8 幀裡 0 幀 | 6.2 毫秒 | 7.8 毫秒 | 8.5 毫秒 | 592 幀裡 0 幀 | 9% / 2% |
| 閃爍 | 60.0 | 0 | 4.1 毫秒 | 13 幀裡 0 幀 | 1.2 毫秒 | 4.8 毫秒 | 6.8 毫秒 | 598 幀裡 0 幀 | 3% / 3% |
| 縮放 | 56.0 | 46 | 141.1 毫秒 | 160 幀裡 48 幀 | 3.0 毫秒 | 9.2 毫秒 | 17.1 毫秒 | 480 幀裡 1 幀 | 5% / 29% |
| 全是新字 | 9.3 | 67 | 162.3 毫秒 | 13 幀裡 13 幀 | 沒有 | 沒有 | 沒有 | 沒有 | 18% / 18% |

FPS 和掉幀是整段的。「第一次」是字還沒畫過的那一輪，錄製檔的 ANSI 圖只有 2 幀。完整輸出和每一次的負載在 [v04-round1-windows-vm.txt](validation/v04-round1-windows-vm.txt)。

在虛擬機看到的：

- 字都畫過以後，整頁重畫在一幀（16.7 毫秒）以內：dev 版那三次每個情境的中位數都是 4～8 毫秒，最慢 14.8 毫秒。
- 每次都慢的是第一次出現的字。全是新字時，一頁 920 個字約 106 毫秒，平均一個字約 0.12 毫秒。連續翻頁第一輪都有 2 幀超過。縮放時格子每變大一級，用到的字都要重新算圖，所以也會掉幀。
- 數字會被別的工作影響。Mac 上同時有別的編譯時，dev 版最密的 ANSI 圖掉過 39、44 幀，有一幀 416 毫秒；安靜時六次都沒有掉幀。

沒達到 60 FPS 時試過的做法：

- 把 `gpui_renderer_d3d11`、`gpui_platform_windows` 也設成 `opt-level = 3`，跟原本的輪流各量三次：「全是新字」的中位數從 159、160、166 毫秒變成 112、107、106 毫秒，縮放的掉幀從 26、26、25 變成 9、7、6。字都畫過以後沒有差別。已經加進 dev profile。
- 用 release，整個程式都最佳化：畫新字還是約 98 毫秒。時間花在哪裡沒有再拆。

**決定：不先把常用字算好。** 理由：

- 一個字約 0.12 毫秒，Big5 的 5,401 個常用字要在主執行緒算約 0.6 秒。
- 算好的圖只能用在一種字級。字級跟著視窗大小走，所以視窗一變大小就要重算，最慢的縮放幫不到。
- 記憶體：200% 縮放時一個字約 46 × 46 像素，每個像素 4 bytes 的話，5,401 個約 46 MB。閒置記憶體的門檻是 150 MB。這是估的，沒有量。
- 不做的代價：每個視窗、每種字級，一個字慢一次。在虛擬機裡，連續翻頁的第一輪最慢一頁 27～31 毫秒，整段掉 1 幀。

實體電腦量出來，如果「連續翻頁」的 first time 有超過 16.7 毫秒的幀，而且真人翻頁時感覺得到，再重新考慮。

### 雙色字

**做得出來。** 用內容遮罩把同一個字左右各裁一次、畫兩次。依據：

- `crates/bbs-app/tests/screenshot.rs` 的 `the_replayed_pages_with_two_colored_characters_have_the_colors_in_their_snapshots` 和 `both_halves_of_a_replayed_two_colored_chinese_character_have_ink`：在 Windows 上重播錄製檔，七種視窗大小，逐格檢查左右半格的顏色，也檢查兩半都有筆畫。
- V-02 看過的截圖。
- 上面「ANSI 圖（最密）」那一列：整頁 920 個都是雙色字，虛擬機裡的中位數是 6～8 毫秒，安靜時沒有掉幀。

### 要真人試的

在有 Windows 11 的實體電腦上做（不是 Mac 裡的 Parallels），要有 Git 和 Rust（能編這個專案就行）。筆電要插電。先關掉其他程式，尤其是正在編譯的。等這些改動合進 `main` 之後，打開開始功能表的「Windows PowerShell」，整段貼上。第一次要編譯，可能要十幾分鐘；量兩次，每次約 1 分鐘：

```powershell
cd $env:TEMP
if (-not (Test-Path ptt-gpui-v04)) { git clone https://github.com/crytropy/ptt-gpui ptt-gpui-v04 }
cd ptt-gpui-v04
git fetch -q origin
git checkout -q --detach origin/main
cargo build --locked -p bbs-app --features performance --bin ptt-performance
cargo build --locked --release -p bbs-app --features performance --bin ptt-performance
$result = Join-Path $env:TEMP 'ptt-gpui-v04.txt'
& {
  git rev-parse HEAD
  (Get-CimInstance Win32_Processor).Name
  .\target\debug\ptt-performance.exe --show
  .\target\release\ptt-performance.exe --show
} | Tee-Object $result
notepad $result
```

跑的時候會依序跳出 6 個視窗，跑兩輪。不要點、不要蓋住、不要最小化，也不要動滑鼠。

成功的樣子：記事本打開，裡面有兩段，一段開頭是 `build: dev profile`，一段是 `build: release`，每段都有 6 個情境，最後一個是 `new characters only`。`graphics:` 那一行是你的顯示卡，沒有寫 `emulated`。少了任何一段就是失敗，把 PowerShell 印的字留下來。

怎麼看結果：

- `paging`、`recorded ANSI art`、`dense ANSI art`、`blinking`、`zooming` 五段都是 59.5 FPS 以上（螢幕超過 60 Hz 時會更高）、`0 dropped`，而且 `after that` 都是 `0 over 16.7 ms`：效能過關，V-04 可以寫「可以」。
- 其他結果：先不下結論，把數字交給 agent。只有 `first time` 慢，就重新考慮要不要先算好常用字；`after that` 也慢，就要找別的原因。
- `new characters only` 一定比較慢，只供參考，不算失敗。
- 前四段的 `other programs` 超過 10% 就不算，關掉別的程式再跑一次。`zooming` 和 `new characters only` 在安靜的虛擬機裡也有 15～20%，不用管。

把記事本的內容交給 agent，由它寫進這一題。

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

結論：未驗。只差真人在兩個縮放比例不同的螢幕之間拖一次。一個螢幕上能自動測的都過了，目前看起來是**可以**：不用自己呼叫 Win32

### 第一輪（2026-12-17，#18）

做法：

- 先看現成的有什麼。GPUI 0.3.0 可以把畫面上的一塊標成「拖曳」「最小化」「最大化」「關閉」（`WindowControlArea`），Windows 問滑鼠在哪裡時（`WM_NCHITTEST`），它回 `HTCAPTION`、`HTMINBUTTON`、`HTMAXBUTTON`、`HTCLOSE`。拖曳、雙擊、貼齊都交給 Windows 自己做。gpui-kit 1.0.0 的 `TitleBar` 已經用它畫好標題列和三個按鈕，所以直接用，放在 `crates/bbs-app/src/titled_window.rs`，三種開法共用。
- 高度改成 32（`TitleBar` 預設 34）。34 在 125% 是 42.5 個像素，32 在 100%、125%、150%、175%、200% 都是整數，**格子畫面**的上緣才會剛好落在像素上。
- 視窗高度多加標題列的 32，所以第一次打開時**格子畫面**跟以前一樣大。

碰到的問題：

- gpui-kit 的對話框會蓋住整個視窗，蓋住的地方都當成標題，所以對話框打開時三個按鈕按了沒有用（code review 找到的，在虛擬機重現過）。現在標題列用 `deferred` 畫在所有對話框上面，也不會跟著變暗。
- `TitleBar` 照預設用，最左邊 12（它的內距）和最下面 1（它的框線）不算標題列，拖不動。測試先抓到，再把內距移到文字上、拿掉框線。
- 背景截圖原本只畫**格子畫面**，跟桌面比對時每個字的位置差一個標題列，100%、125%、150% 各差 6、22、86 個像素，最多差 2，超過 V-01 的上限。只留空位、不畫標題列，100% 和 125% 變成 0，150% 還差 81 個。現在 `ptt-screenshot --title-bar` 畫出整個視窗，全部是 0，上限沒有放寬。推測是標題列的字也佔 GPUI 放字的貼圖，其他字的位置跟著變，沒有追進 GPUI 確認。

自動測試（`crates/bbs-app/tests/title_bar_on_windows/`，CI 的 Windows runner，縮放 100%，CI run 49975509108，commit 05a3dc9）。拖曳、雙擊、按鈕、Win+方向鍵用 `SendInput` 和 `SetCursorPos` 送真的滑鼠和鍵盤：

| 測什麼 | 結果 |
| --- | --- |
| 從左到右、從上到下每個像素問一次 `WM_NCHITTEST` | 左到右是標題、最小化、最大化、關閉，中間沒有空隙；上到下是調整大小的邊、標題、內容 |
| 視窗的四邊和四個角 | 都可以調整大小 |
| 拖標題列 | 視窗跟著移動一樣的距離，大小不變；放開後直接按 Esc，**格子畫面**收得到 |
| 雙擊標題列兩次 | 最大化後內容剛好填滿工作區，右上角那一個像素是關閉；再雙擊回到原本的位置和大小 |
| 按最小化、最大化、還原、關閉 | 都正常 |
| Win+方向鍵，五種順序 | 每一步的位置都跟用系統標題列的視窗一樣：貼左右半邊、四分之一、最大化、還原、最小化 |
| 送 `WM_DPICHANGED`，同一個視窗依序變成 100%、150%、100%、125%、200%、150% | **格子畫面**跟直接在那個縮放畫的圖一樣，0 個像素不同 |

Windows 11 的 Parallels 虛擬機（縮放 200%，同一個 commit）跑完整的測試，也全部通過，上表每一項的結果都一樣。

CI 的 `screenshots` 工作另外把正式版 `bbs-app.exe` 開在桌面上，不關視窗，真的把系統縮放從 100% 改成 150%、100%、125%，每次都擷取桌面來比：**格子畫面** 0 個像素不同，框線無縫。下面是改成 150% 之後的樣子。最上面那條亮線是 Windows 畫的視窗邊。

![改成 150% 之後的桌面](validation/v06-round1-windows-changed-to-150.png)

滑鼠停在最大化按鈕上，Windows 會跳出貼齊版面配置的選單（同一台虛擬機，縮放 200%，滑鼠是腳本移的，沒有點選裡面的格子；選單右邊超出擷取範圍）：

![貼齊版面配置的選單](validation/v06-round1-windows-200-snap-layouts.png)

知道但沒有處理的：

- 對話框裡的下拉選單打開時，有沒有蓋住標題列的按鈕，沒有測。按 Esc 或點別的地方關掉選單就好。
- 按鈕寬 34，比 Windows 內建的 46 窄一點。

### 要真人試的

多螢幕和縮放不同的部分，虛擬機和 CI 都只有一個螢幕，沒有辦法代替。**還沒有真人試過。**

在有 Windows 11、接兩個螢幕的實體電腦上做（不是 Mac 裡的 Parallels）。先到「設定 > 系統 > 顯示器」，把一個螢幕設成 100%，另一個設成 150%。要先裝好 `gh` 並用 `gh auth login` 登入。打開開始功能表的「Windows PowerShell」，整段貼上。等這些改動合進 `main`、CI 全綠之後再做。它會下載 `main` 最新一次全綠的 CI 編的正式版，打開假**頁面**，不連線：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-v06-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
& ".\$folder\bbs-app.exe" --fake-page
```

成功的樣子：PowerShell 印出一串 40 個字的 commit（記下來，寫進這份報告），然後跳出視窗，左上角寫 `ptt-gpui`，標題列是深色的，右邊有三個按鈕。CI 的檔案只留 14 天；下載失敗就請 agent 重跑一次 `main` 的 CI。

1. 抓住標題列，從 100% 的螢幕慢慢拖到 150% 的螢幕，放開。成功：視窗的大小看起來差不多，標題列和**格子畫面**一起變大，表格的框線沒有縫，字沒有糊、沒有被切掉。**截圖**（Win+Shift+S）。
2. 拖回 100% 的螢幕。成功：跟剛打開時一樣。再來回拖三次，視窗沒有越來越大或越來越小。**截圖**。
3. 拖到兩個螢幕中間停住，一半在左、一半在右。成功：視窗沒有一直閃、一直變大變小。
4. 在 100% 的螢幕雙擊標題列最大化，按 Win+Shift+→（或 ←）搬到 150% 的螢幕。成功：還是最大化，剛好填滿，**格子畫面**的最下面一列（「瀏覽 第 1/1 頁」）看得到，沒有被切掉。**截圖**。按同樣的鍵搬回來，再雙擊還原。
5. 在最大化的時候抓住標題列往下拖。成功：視窗還原，跟著滑鼠走。
6. 滑鼠停在最大化按鈕上，不要按。成功：一秒內跳出貼齊版面配置的選單，選一格，視窗貼過去。兩個螢幕都試。
7. 把視窗拖到螢幕的左邊緣、右邊緣、最上面。成功：分別貼左半邊、貼右半邊、最大化。
8. 在 150% 的螢幕按 Win+←、Win+→、Win+↑、Win+↓。成功：跟檔案總管的視窗一樣。
9. 在標題列按右鍵，再按 Alt+空白鍵。成功：兩次都跳出有「還原、移動、大小」的系統選單。

全部成功就把這一題的結論改成**可以**。第 1、2、4 步是沒辦法自動測的重點；哪一步失敗，把截圖和 commit 告訴 agent，由它記進這一題。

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

結論：**可以但要繞路**（要的元件都有，缺的自己補；在 Windows 11 虛擬機上驗的，還沒有真人試過）

### 第一輪，設定頁（2026-12-17，#19）

設定頁是一個對話框，從狀態列的「設定」按鈕打開。怎麼用、設定檔長什麼樣子在 `README.md`「設定」。

這一輪的「連線」那一頁只有一個位址欄，#20 換成**站台**清單，下面講位址欄的是當時的做法。

用到的 gpui-kit 1.0.0 元件：

| 元件 | 用在哪裡 |
| --- | --- |
| `Dialog`（`window.open_dialog`） | 設定頁的外框、Esc 和 ✕ 關閉、關掉後焦點回到**格子畫面** |
| `Settings`、`SettingPage`、`SettingGroup`、`SettingItem` | 左邊的分頁、右邊的分組和說明、還原預設值的按鈕 |
| `SettingField::scrollable_dropdown` | 字型、字級、色盤 |
| `SettingField::switch` | 游標閃爍 |
| `SettingField::render` 加 `Input` | 位址 |
| `Alert` | 位址不對、設定檔讀不懂 |
| `Button`、`StatusBar` | 打開設定頁 |

缺的，自己補的：

- **會檢查內容的文字欄**：`SettingField::input` 每打一個字就寫進設定，沒有「打完才算」，也沒有地方顯示錯誤。如果拒絕打到一半的位址，它還會把字改回去。所以位址用 `SettingField::render` 自己放 `Input`，按 Enter 或關掉設定頁才檢查和存。
- **選字型的元件**：沒有。用 `TextSystem::all_font_names` 自己列，再挑出對得上格子的（`font_choices.rs`）。量字寬要把每個字型載進來，所以放在背景做。

不是缺，但要知道的：

- `Dialog` 把 Enter 當成確認，在位址欄按 Enter 會把設定頁關掉。`on_ok` 回 `false` 就好。
- 元件自己的字預設是英文，`set_locale("zh-TW")` 之後是繁體中文。

時間（agent 做的，用時鐘量的，不是真人的時間）：從讀票到第一次 commit 共 768 秒。其中從開始寫設定頁到 commit 是 409 秒，包含設定頁、套用設定、測試、截圖工具和跑一次 `scripts/check.sh`。上面兩個缺口沒有分開量，只知道在這 409 秒以內。後來在 Windows 上找到問題再修的時間沒有算進去，也沒有量。

Windows 的判定（Windows 11 的 Parallels 虛擬機，dev profile，commit 7931333，`scripts/windows-vm.sh` 全部通過，沒有跳過的測試）。前兩次跑是紅的，找到這些只有 Windows 才有的問題：

- **打開設定頁會讓程式當掉**：主執行緒印出 `has overflowed its stack`。Windows 的主執行緒預設只有 1 MB 堆疊，設定頁的元件疊太多層。現在 `crates/bbs-app/build.rs` 把堆疊設成 8 MB，截圖測試會打開設定頁，再發生就會紅。只在 dev 版看到，沒有試過正式版在 1 MB 下會不會當。
- **字型名稱是中文的**：`all_font_names` 回「細明體」「等距更紗黑體 TC」，不是 `MingLiU`、`Sarasa Mono TC`。原本內附的字型會列兩次，設定檔寫 `MingLiU` 會被當成沒安裝。現在兩種名稱都認得。
- GPUI 的 headless 平台在 Windows 上沒有字型，列出來是空的。只影響測試的寫法。

虛擬機裝了 91 個字型，對得上格子的有 12 個（細明體、標楷體、MS Gothic、SimSun 等），第一次列要 0.26 秒。

| 設定頁 | 細明體、Campbell、字級 20 |
| --- | --- |
| ![設定頁](validation/v08-settings-page-windows-100.png) | ![細明體](validation/v08-mingliu-campbell-windows-100.png) |

兩張都是背景截圖，100%。細明體的字和框線都在自己的格子裡，沒有看到裁切。Mac 上也看過三種色盤、「連線」那一頁和 640 × 400 的小視窗。

有測試的：`crates/bbs-app/tests/settings_page/main.rs` 在藏起來的視窗用滑鼠和鍵盤操作設定頁，檢查**格子畫面**有跟著變、重開後還在、打的字不會跑到**站台**、關掉後焦點回來、新的位址要重新連線才用；`crates/bbs-app/tests/settings_file.rs` 檢查設定檔壞掉、不存在、有密碼時怎麼辦；`crates/bbs-app/tests/font_choices.rs` 檢查字型。測試都用暫存資料夾，只有 `main.rs` 會去找 `%APPDATA%`，所以真的寫進 `%APPDATA%` 這一段沒有自動測試。

### 站台清單和密碼（2026-12-17，#20）

怎麼用在 `README.md`「站台和密碼」，密碼怎麼存、什麼時候送在 `docs/adr/0005-a-saved-password-belongs-to-an-address.md`。

多用到的 gpui-kit 元件：

| 元件 | 用在哪裡 |
| --- | --- |
| `SettingItem::render` | 把**站台**清單放進設定頁的「連線」那一頁 |
| `Settings::default_selected_index` | 按「站台」直接打開那一頁 |
| `Dialog` 疊在 `Dialog` 上 | 設定頁上面再開表單；關掉上面那個，下面的還在 |
| `open_alert_dialog` | 刪除前先問 |
| `v_form`、`field`、`Input`、`RadioGroup`、`Checkbox` | 新增和編輯的表單 |
| `InputState::masked` | 密碼欄。打的字看不到、複製不出來（測過） |
| `Radio::disabled` | SSH 和 UTF-8 看得到但不能選 |

要繞的路：

- **對話框的 Enter**：焦點在「取消」上按 Enter 也會當成確定，跟貼上（#17）遇到的一樣。兩個新的對話框都用同一個做法：`on_ok` 回 `false`，再用 `NoAction`（`dialog_buttons.rs`）把按鈕那一區的 Enter 還給有焦點的按鈕。
- **清單的每一列自己排**：沒有試 gpui-kit 的 `List`。這裡只有幾列，每列有三個按鈕，用 `div` 加 `Button` 就夠了。
- **表單的錯誤**：`Field::error` 只能掛在一個欄位上，存密碼失敗這種整張表單的錯誤自己用 `Alert` 放在捲動區外面，視窗矮的時候才看得到。

時間（agent 做的，用時鐘量的，不是真人的時間）：從開始寫密碼、清單、表單、送出按鈕到 commit 是 392 秒，包含測試和在 Mac 上看圖。前面讀程式和寫**站台**設定的時間、後面等 Windows 虛擬機和寫文件的時間都沒有算進去。補缺口的時間沒有分開量，只知道在這 392 秒和 #19 的 409 秒以內，離一天的上限很遠。

Windows 的判定（Windows 11 的 Parallels 虛擬機）：

- `scripts/windows-vm.sh` 在 commit ed35d23 全部通過，沒有跳過的測試。裡面有一個測試真的在認證管理員存、讀、換、刪密碼，用只有測試才會用的名稱。
- **正式版**（`--release`，commit ed35d23，8 MB 堆疊）：`bbs-app.exe --fake-page --try-typing` 打開後，用視窗訊息按「站台」、編輯、刪除、「設定」，四個都畫出來，程式一直開著，log 是空的。視窗放在螢幕外面、沒有搶焦點。正式版在 1 MB 堆疊下會不會當，沒有試。
- 正式版的 `bbs-app.exe` 只試了打開對話框，沒有在裡面存密碼，也沒有連線。

| **站台**清單 | 編輯**站台** |
| --- | --- |
| ![站台清單](validation/v08-site-list-windows-100.png) | ![編輯站台](validation/v08-site-form-windows-100.png) |

兩張都是正式版 `ptt-screenshot.exe` 的背景截圖，100%，密碼是假的。

有測試的：`crates/bbs-app/tests/settings_page/sites.rs` 操作清單和表單，包括改位址、密碼刪不掉、存不進去、沒有認證管理員的時候；`crates/bbs-app/tests/session/saved_password.rs` 對假**站台**檢查按了才送、只送給存的那個**站台**、貼上途中不送、錄製檔裡沒有；`crates/bbs-app/tests/log_file.rs` 檢查 log 裡沒有；`crates/bbs-app/tests/passwords.rs` 檢查存密碼的地方。

### 要真人試的

等這些改動合進 `main` 而且 CI 全綠之後，在 Windows 11 電腦上打開開始功能表的「Windows PowerShell」，整段貼上。要先裝好 `gh` 並用 `gh auth login` 登入。第 1 到 8 步不會連線，但是會改到你真的設定檔（`%APPDATA%\ptt-gpui\settings.toml`）和認證管理員：第 7 步會刪掉第 4 步存的假密碼，顏色和字型要自己改回來：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-v08-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
& ".\$folder\bbs-app.exe" --fake-page --try-typing
```

成功的樣子：印出 40 個字的 commit，跳出視窗，右下角有「站台」和「設定」。

1. 按「設定」。成功：跳出設定頁，程式沒有關掉。
2. 色盤選 VGA、字型選細明體、字級選 18、關掉游標閃爍。成功：後面的**格子畫面**馬上跟著變，游標不閃。按 Esc，直接打 `a`。成功：最下面的位元組是 `61`。
3. 按「站台」→「新增站台」，位址填 `ws://example.invalid/bbs` 按 Enter。成功：出現紅框「位址要用 wss:// 開頭」，表單沒有關掉。
4. 位址改成 `wss://example.invalid/bbs`，勾「存密碼」，填 `test1234`，按「儲存」。成功：清單多一筆，寫著「存了密碼」，密碼欄從頭到尾只看到圓點。
5. 不要關程式，再開一個 PowerShell 視窗貼上下面兩行。成功：第一行看得到 `wss://example.invalid/bbs.ptt-gpui`；第二行看得到 `palette = "vga"`、`size = 18` 和兩筆 `[[sites]]`，沒有 `test1234`。

   ```powershell
   cmdkey /list | Select-String ptt-gpui
   Get-Content -Encoding UTF8 "$env:APPDATA\ptt-gpui\settings.toml"
   ```

6. 編輯那一筆，位址改成 `wss://example2.invalid/bbs`，按「儲存」。成功：出現紅框，說原本的密碼不會送到新的位址。按「取消」。
7. 刪除 `example.invalid` 那一筆，再跑一次第 5 步的第一行。成功：什麼都沒印。
8. 關掉程式，再把第一段整段貼一次。成功：顏色和字型還是剛剛的樣子，清單剩 PTT 一筆。
9. 這一步會連上 PTT，要用自己的帳號。關掉程式，貼上下面這段：

   ```powershell
   cd $env:TEMP
   $folder = (Get-ChildItem -Directory 'ptt-gpui-v08-*' | Sort-Object LastWriteTime | Select-Object -Last 1).Name
   & ".\$folder\bbs-app.exe"
   ```

   按「站台」，編輯 PTT，存自己的密碼，按 Esc 關掉設定頁。打好帳號按 Enter，看到要密碼時按狀態列左邊的「送出密碼」，再按 Enter。成功：按之前什麼都沒送；按了以後「送出密碼」消失，登入成功；按「重新連線」它又出現。不想留著密碼，就編輯 PTT、取消勾「存密碼」、按「儲存」。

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

dev profile 把 `gpui`、`gpui_platform`、`gpui_renderer_wgpu`、`ttf-parser` 設成 `opt-level = 3`。`gpui_renderer_wgpu` 不在 Windows 的相依樹裡，在 Windows 上沒有作用；Windows 用的是 `gpui_renderer_d3d11` 和 `gpui_platform_windows`。#15 決定把這兩個也加進去：在虛擬機裡，第一次畫新字的時間少了約三分之一，接近 release（數字在 V-04）。上面的編譯時間是加進去之前量的。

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

為什麼這樣接在 `docs/adr/0002-site-keys-first-characters-at-key-down.md`。下面是讀 GPUI 0.3.0 的原始碼得到的，標「測過」的另外有 `crates/bbs-app/tests/keyboard_on_windows/` 在真的 Windows 上跑。

- 有名字的鍵和 Ctrl+字母在快捷鍵之前拿走，一般的字在按下時送。兩種都停止往下傳，GPUI 就不會再叫 `TranslateMessage`，所以不會多出一個字（測過）。
- Shift、Caps Lock、數字鍵盤的字由 Windows 算好（測過）。按住不放沒有在 Windows 上測。
- AltGr 和 dead key 走 `WM_CHAR`。用德文鍵盤配置測過 `@`、`{`，還有 `^` 加空白鍵。
- 保留鍵不會漏出字（測過，三百多種組合）。改之前 Ctrl+空白鍵會送出空白，Win 加字母、數字、符號、空白鍵會送出那個字。
- #11 的時候 `accepts_text_input` 回 `false`，GPUI 會把視窗的輸入法拿掉。#13 改成 `true`，輸入法一直開著，所以微軟注音停在中文模式時打英數字會變成注音，登入前要先按 Shift 切到英文。
- Alt 組合不攔，留給 Windows（Alt+F4 關視窗、Alt+空白鍵開系統選單）。對藏起來的視窗送 Alt+F4 的訊息關不掉視窗，所以這兩個沒有自動測試，要真人按。

### 打很快時的順序

在最前面的視窗用 `SendInput` 一次送 14 個鍵（字、Enter、方向鍵、Tab、Ctrl+字母混著），每送一個鍵**站台**就回一頁，重複 40 次，比對**站台**收到的位元組。

| 做法 | 主執行緒沒有別的事 | 每次另外排 20 個 3 毫秒的工作 |
| --- | --- | --- |
| 字等 `WM_CHAR`（原本） | 40 次都對 | **40 次都錯**：有名字的鍵和 Ctrl+字母全部跑到字前面，`a`、Enter 變成 Enter、`a` |
| 字在按下時送（現在） | 沒有另外測 | 40 次都對 |

原因是 GPUI 的 `run_foreground_task` 連續做滿 10 毫秒後，會先把鍵盤輸入處理完，這時 `WM_CHAR` 還排在後面。測試留著。

### 延遲

結論：**過了**（門檻 16 毫秒），有一種情況例外。

量的是：測試程式送出 `WM_KEYDOWN` 之前，到位元組放進連線的送出 channel 之後。中間有 Windows 的訊息佇列、GPUI 分派按鍵、轉成位元組。

沒有量到的：鍵盤、驅動程式和 Windows 把按鍵變成訊息的時間；連線執行緒醒來、加密、送上網路的時間；**站台**回應和畫出來的時間。視窗是藏起來的，所以也沒有算到等螢幕更新。測試的視窗裡只有一個 `GridView`，沒有狀態列；新的**頁面**是直接換掉**畫面模型**，所以解碼的時間也不算在內。

Windows 11（Parallels 虛擬機），dev profile，每種 300 次，跑三次（中位數取中間那次，其他取最大），用 `cargo test -p bbs-app --test keyboard_on_windows` 重跑，每次都會印出來：

| 情況 | 中位數 | 99% | 最慢 |
| --- | --- | --- | --- |
| 一般的字，沒有東西要畫 | 0.18 毫秒 | 0.49 毫秒 | 1.8 毫秒 |
| 方向鍵，沒有東西要畫 | 0.15 毫秒 | 0.34 毫秒 | 0.4 毫秒 |
| 一般的字，剛好有新的**頁面**要畫 | 4.4 毫秒 | 7.6 毫秒 | **43 毫秒** |
| 方向鍵，剛好有新的**頁面**要畫 | 4.6 毫秒 | 8.1 毫秒 | 9.8 毫秒 |

GPUI 收到按鍵時，如果有新的**頁面**還沒畫，會先畫完再處理按鍵，所以後兩列比較久。例外是 43 毫秒那一次：每次跑都有一個 39～43 毫秒的，都是第 2 個鍵，也就是第一次畫看板列表那一頁的時候。

平常新**頁面**一到就會畫，按鍵要剛好在收到和畫完之間才會碰到。效能在 #15 量。

原因是第一次用到的字要先算圖。在同一台虛擬機直接量畫一頁的時間（實驗程式沒有留下）：

| 畫什麼 | dev profile | release |
| --- | --- | --- |
| 看板列表，字第一次出現 | 25 毫秒 | 18 毫秒 |
| 同一批字倒過來排成的新**頁面**，字都畫過了 | 5 毫秒 | 2 毫秒 |
| 看板列表，再畫一次 | 5 毫秒 | 3 毫秒 |

先畫倒過來排的那頁，慢的就換成它，所以慢的是字，不是換頁或排版。43 毫秒裡其餘的時間沒有再拆。release 的那個鍵是 17 毫秒，也超過門檻。每個視窗、每個字只慢第一次；要避開得先把常用字算好，改動不小，這裡沒有修。#15 決定不做，理由在 V-04。

只有 99% 超過 16 毫秒，測試才會紅。中位數和最慢的那個鍵只印出來，所以上面這種第一次的慢不會讓測試紅。

### 讀文章捲動

`crates/bbs-app/tests/session/scrolling.rs`：本機假**站台**收到按鍵就捲一行或換一頁，每按一次就拿**畫面模型**的快照，跟整頁重新畫出來的快照比（字、顏色、游標都比）。上、下、PgUp、PgDn、Home、End 都按過。

錄製檔裡沒有捲動區域，也沒有反向捲動，所以位元組是手寫的，兩種都測：

- 照 PTT 公開的原始碼（`ptt/pttbbs` 的 `mbbsd/pfterm.c`）：不設捲動區域，往下是在最後一列送換行，往上是在第一列送 `ESC M`，整頁一起捲，再重畫狀態列。規格寫 PTT 靠捲動區域來捲，跟這份原始碼不一樣。
- 設捲動區域（`ESC[1;23r`）再捲。

**正式站台的捲動還沒有驗過，要真人試。**

### 要真人試的

- 用英數字登入正式站台、逛看板、讀一篇長文，上下捲時看**格子畫面**有沒有錯。
- 實體鍵盤按住方向鍵不放、Ctrl+字母、Esc。
- Alt+F4 關視窗；切到別的視窗再切回來，不用點就能繼續打字。
- 有 AltGr 或 dead key 的鍵盤配置（有空再試）。

## 附錄：選取與複製（#16）

2026-12-17。怎麼操作在 `README.md`「鍵盤」。

- 選取照閱讀順序：第一列從起點到行尾，中間整列，最後一列到終點，不是方塊。
- 拖超過半格才開始選，所以手抖的點一下不會選到字。只選一個半形字也要拖半格。
- 選到的範圍蓋一層半透明的藍色，字、ANSI 圖和雙色字的顏色還看得出來。在 Windows 11（Parallels 虛擬機，藏起來的視窗，150%）和 macOS（150%）看過圖：

  ![選取的樣子](validation/selection-windows-150-hidden.png)

- 沒有選取，或只選到一列裡的空白時，按複製不會動剪貼簿。
- GPUI 0.3.0 的原始碼：在 Windows 用 `CF_UNICODETEXT` 寫剪貼簿，換行會自己換成 CRLF；按住滑鼠時有 `SetCapture`，拖到視窗外也收得到。這兩件都是讀原始碼，沒有在 Windows 上實際貼到別的程式。

自動測試在 `crates/bbs-screen/tests/selection.rs`（**畫面模型**加範圍得到文字）和 `crates/bbs-app/tests/session/selecting.rs`（模擬滑鼠拖曳和快捷鍵，用 GPUI 的測試剪貼簿，不碰系統的剪貼簿）。`crates/bbs-app/tests/screenshot.rs` 檢查只有選到的格子變色。

### 要真人試的

還沒有真人試過。

這個功能合併到 `main`、CI 全綠之後，在有 Windows 11 的電腦上做，要先裝好 `gh` 並用 `gh auth login` 登入。打開開始功能表的「Windows PowerShell」，整段貼上。它不連線：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-copy-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
Start-Process notepad
& ".\$folder\bbs-app.exe" --fake-page --try-typing
```

成功的樣子：PowerShell 印出一串 40 個字的 commit（記下來），跳出記事本和標題是 `ptt-gpui` 的視窗，最上面一列寫「【假頁面】」。

1. 從第三列「中文abc」的「中」**右半邊**拖到「混」的**左半邊**。成功：「中文abc混」整段變藍底，兩個字都沒有被切半。
2. 按 Ctrl+Shift+C，到記事本按 Ctrl+V。成功：貼出 `中文abc混`，沒有亂碼。
3. 從第三列拖到第六列以下，拖的時候把滑鼠移出視窗再放開。成功：移出去時選取還跟著走，放開後就不動。按 Ctrl+Insert，到記事本貼上，成功：每一列各自一行，行尾沒有多的空白。
4. 在**格子畫面**點一下。成功：藍底消失。直接打 `a`，成功：不用再點，最下面「會送給站台：」只有 `61`，前面的拖曳和複製都沒有送東西。

哪一步失敗，把截圖和 commit 告訴 agent，由它記進這裡。

## 附錄：貼上（#17）

2026-12-17。怎麼決定的在 `docs/adr/0003-a-paste-belongs-to-its-connection.md`。

### 限速的數值

| 項目 | 數值 | 在哪裡 |
| --- | --- | --- |
| 一段最多 | 64 個位元組（32 個全形字） | `BYTES_PER_PIECE`，`crates/bbs-app/src/pasted_text.rs` |
| 兩段之間 | 50 毫秒 | `PAUSE_BETWEEN_PIECES`，`crates/bbs-app/src/upstream.rs` |
| 算起來最快 | 每秒 1280 個位元組，640 個全形字 | |

**這兩個數字是估的，還沒有對正式站台試過。**PTT 公開的原始碼（`ptt/pttbbs` 的 `mbbsd/nios.c`）輸入緩衝區是 128 個位元組，所以一段取它的一半。只讀了這個檔，沒有找到貼太快會丟字的地方，所以不知道真正的上限。

用真的計時器貼 300 行中英混排（2590 個位元組）到本機假**站台**，位元組沒有少、順序沒有亂（`cargo test -p bbs-app --test pasting_on_the_real_event_loop`，每次都會印數字）：

| 平台 | 段數 | 花的時間 | 每秒 |
| --- | --- | --- | --- |
| macOS | 41 | 2.06 秒 | 1258 個位元組 |
| Windows 11（Parallels 虛擬機） | 41 | 2.31 秒 | 1121 個位元組 |

假**站台**不會吃字，所以這只證明客戶端送對了。

### 自動測過的

- `crates/bbs-app/tests/session/pasting.rs`：2000 行沒有少也沒有亂；貼的途中打字、再貼、停止、斷線、重連；有轉不成的字時回答之前什麼都沒送。剪貼簿是 GPUI 測試用的假剪貼簿。
- `crates/bbs-app/tests/keyboard_on_windows/`：在 Windows 上用真的按鍵訊息按 Ctrl+Shift+V 和 Shift+Insert，確認會觸發貼上、不會漏出字。**沒有讀 Windows 真的剪貼簿**，因為 Parallels 的剪貼簿跟 Mac 共用，測試會動到使用者的東西。
- 對話框和狀態列在 macOS 離屏畫出來看過（150%），字沒有被裁掉，轉不成的字很多時清單可以捲。Windows 上還沒有看過。

### 給 V-08 的發現

gpui-kit 的對話框夠用，但有兩個地方要注意（#19、#20 也會碰到）：

- Enter 綁在整個對話框上當「確定」，**焦點在「取消」時按 Enter 也是確定**。要讓 Enter 按有焦點的按鈕，得在按鈕外面包一層 `key_context`，把 Enter 綁成 `NoAction`。
- `DialogClose`、`DialogAction` 會撐滿空間，放在靠右的按鈕列裡寬度會不對。這裡改用一般的 `Button` 加 `window.close_dialog`。

### 要真人試的

要連正式**站台**，所以要自己來，agent 不能連。等這個改動進 `main`、CI 全綠之後，在有 Windows 11 的電腦上做，要先裝好 `gh` 並用 `gh auth login` 登入。打開開始功能表的「Windows PowerShell」，整段貼上。它會把 200 行測試文字放進剪貼簿（蓋掉原本的內容），再打開程式連上 PTT：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-paste-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
Set-Clipboard -Value ((1..200 | ForEach-Object { '{0:000} 貼上測試，功能許蓋 abc' -f $_ }) -join "`r`n")
& ".\$folder\bbs-app.exe"
```

成功的樣子：PowerShell 印出一串 40 個字的 commit（記下來，寫進這份報告），然後跳出 `ptt-gpui` 的視窗，顯示登入頁。

1. 登入，進 Test 板，按 Ctrl+P 發文，標題隨便打，走到編輯器。按 Ctrl+Shift+V。成功：狀態列出現「貼上中」和「停止貼上」，大約 5 秒後消失，最後一行是 `200 貼上測試，功能許蓋 abc`。
2. 用 PgUp 從頭看到尾。成功：001 到 200 每一行都在、順序對、每行的字都一樣，沒有亂碼。
3. 再貼一次，馬上打 `xyz`。成功：`xyz` 出現在第二份的最後面，不在中間。
4. 再貼一次，馬上按「停止貼上」。成功：後面的行沒有再出現，之後打字照常。
5. 複製一段有 emoji 的字（按 Win+. 在記事本打一個），回到編輯器按 Shift+Insert。成功：跳出「有些字貼不上去」，列出那個 emoji，編輯器沒有變。按 Enter，成功：對話框關掉，什麼都沒貼。再貼一次，按「去掉這些字再貼上」，成功：只貼了其他的字。**截圖**（Win+Shift+S）。
6. 按 Ctrl+X，選放棄文章，不要真的發出去。

第 2 步有少字就是 64 和 50 太快。把少的是哪幾行、commit 告訴 agent，由它改數字並記在這裡。
