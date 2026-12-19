[← 回到驗證報告總覽](../validation-report.md)

# 03｜Windows 視窗和周邊介面

驗證自繪標題列與多螢幕縮放（V-06）、`gpui-kit` 周邊介面與密碼管理（V-08），以及 Windows 單一執行個體與關窗確認（V-09）。

**本章內容**：[V-06 自繪標題列](#v-06-自繪標題列正常嗎) · [V-08 gpui-kit 周邊介面](#v-08-gpui-kit-夠做本專案的周邊介面嗎) · [V-09 單一執行個體](#v-09-單一執行個體做得到嗎)

---

## V-06 自繪標題列正常嗎？

> **結論**：**可以**  
> **依據**：Parallels 虛擬機的自動測試，加上真人在實體 Windows 上於兩個縮放比例不同的螢幕之間拖曳與測試。只有標題列按右鍵叫系統選單要自己呼叫 Win32（見下方「第二輪」），其他都不用；右鍵選單在 Parallels 虛擬機自動測試和實體 Windows 上都驗過（#64）。

### 關鍵結果（真人實測）

#### 2026-12-19（#64，CI run 50445279367，commit b6ad4af）

同一台實體電腦，一個螢幕 100%、一個 150%，正式版（`--fake-page`），口頭回報，沒有截圖：

| 試了什麼 | 回報 |
| --- | --- |
| 在 100% 的螢幕對標題列中間、對「ptt-gpui」字按右鍵；按 Esc、點選單外面收起 | 正常 |
| 拖到 150% 的螢幕按右鍵，選單在滑鼠旁邊 | 正常 |
| 最大化後按右鍵：「還原」可以按、「最大化」是灰的；選「還原」 | 正常 |
| 從右鍵選單選「大小」「移動」，用方向鍵調整，按 Enter 停住 | 正常 |
| 在最小化、最大化、關閉按鈕上按右鍵，沒有選單 | 正常 |
| Alt+空白鍵 | 正常 |
| 從右鍵選單選「關閉」，沒有連線，直接關掉 | 正常 |

連線中從右鍵選單選「關閉」會不會先問「關閉視窗？」，沒有試。它跟按 × 一樣走 `WM_CLOSE`，V-09 試過按 ×。

#### 2026-12-19（#24，CI run 50352133395，commit e1a85c4）

同一台實體電腦，一個螢幕 100%、一個 150%，正式版。照下方「要真人試的」第 1～9 步，口頭回報，第 1、2 步有截圖（連著正式**站台**，沒有放進 repo）：

| 步驟 | 回報 |
| --- | --- |
| 1～3：100% 和 150% 之間來回拖、停在兩個螢幕中間 | 正常 |
| 4：最大化後按 Win+Shift+→ 搬到另一個螢幕 | 有時搬得過去、有時不行；記事本最大化時一樣搬不動，所以算 Windows 的行為 |
| 5～8：最大化時往下拖、貼齊版面配置的選單、拖到邊緣、Win+方向鍵 | 正常 |
| 9：Alt+空白鍵 | 有系統選單 |
| 9：標題列按右鍵 | **沒有反應**，開了 #64（已於上方 #64 修完並重測通過） |

#### 2026-12-17（CI run 49999959651，commit bc69dc7）

使用者的實體 Windows 電腦，接一個 4K 和一個 1080 螢幕，正式版，口頭回報，沒有截圖：

| 試了什麼 | 回報 |
| --- | --- |
| 拖標題列、雙擊放大和還原、滑鼠停在最大化按鈕上看貼齊版面配置的選單 | 正常 |
| 打開設定頁時按最小化 | 正常 |
| 在 1080（100%）和 4K（200%）之間來回拖 | 正常 |
| 4K 改成 150%，再來回拖 | 正常 |
| 在 1080 最大化，按 Win+Shift+方向鍵搬到 4K | 正常 |
| 拖到螢幕的左邊緣、最上面 | 正常 |

當時真人沒有試的：停在兩個螢幕中間、最大化時往下拖、從貼齊版面配置的選單選一格、在 150% 的螢幕按 Win+方向鍵、標題列右鍵和 Alt+空白鍵（上述項目後續皆已於 2026-12-19 #24 與 #64 完成實測）。

### 第一輪（2026-12-17，#18）

#### 做法

- 先看現成的有什麼。GPUI 0.3.0 可以把畫面上的一塊標成「拖曳」「最小化」「最大化」「關閉」（`WindowControlArea`），Windows 問滑鼠在哪裡時（`WM_NCHITTEST`），它回 `HTCAPTION`、`HTMINBUTTON`、`HTMAXBUTTON`、`HTCLOSE`。拖曳、雙擊、貼齊都交給 Windows 自己做。gpui-kit 1.0.0 的 `TitleBar` 已經用它畫好標題列和三個按鈕，所以直接用，放在 `crates/bbs-app/src/titled_window.rs`，三種開法共用。
- 高度改成 32（`TitleBar` 預設 34）。34 在 125% 是 42.5 個像素，32 在 100%、125%、150%、175%、200% 都是整數，**格子畫面**的上緣才會剛好落在像素上。
- 視窗高度多加標題列的 32，所以第一次打開時**格子畫面**跟以前一樣大。

#### 碰到的問題

- gpui-kit 的對話框會蓋住整個視窗，蓋住的地方都當成標題，所以對話框打開時三個按鈕按了沒有用（code review 找到的，在虛擬機重現過）。現在標題列用 `deferred` 畫在所有對話框上面，也不會跟著變暗。
- `TitleBar` 照預設用，最左邊 12（它的內距）和最下面 1（它的框線）不算標題列，拖不動。測試先抓到，再把內距移到文字上、拿掉框線。
- 背景截圖原本只畫**格子畫面**，跟桌面比對時每個字的位置差一個標題列，100%、125%、150% 各差 6、22、86 個像素，最多差 2，超過 [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖) 的上限。只留空位、不畫標題列，100% 和 125% 變成 0，150% 還差 81 個。現在 `ptt-screenshot --title-bar` 畫出整個視窗，全部是 0，上限沒有放寬。推測是標題列的字也佔 GPUI 放字的貼圖，其他字的位置跟著變；#51 查到字在貼圖裡的位置確實會讓顏色差 1、2，見 [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)「差 1、差 2 的原因」。

#### 自動測試與截圖

**CI 的 Windows runner**（`crates/bbs-app/tests/title_bar_on_windows/`，縮放 100%，CI run 49975509108，commit 05a3dc9）。拖曳、雙擊、按鈕、Win+方向鍵用 `SendInput` 和 `SetCursorPos` 送真的滑鼠和鍵盤：

| 測什麼 | 結果 |
| --- | --- |
| 從左到右、從上到下每個像素問一次 `WM_NCHITTEST` | 左到右是標題、最小化、最大化、關閉，中間沒有空隙；上到下是調整大小的邊、標題、內容 |
| 視窗的四邊和四個角 | 都可以調整大小 |
| 拖標題列 | 視窗跟著移動一樣的距離，大小不變；放開後直接按 Esc，**格子畫面**收得到 |
| 雙擊標題列兩次 | 最大化後內容剛好填滿工作區，右上角那一個像素是關閉；再雙擊回到原本的位置和大小 |
| 按最小化、最大化、還原、關閉 | 都正常 |
| Win+方向鍵，五種順序 | 每一步的位置都跟用系統標題列的視窗一樣：貼左右半邊、四分之一、最大化、還原、最小化 |
| 送 `WM_DPICHANGED`，同一個視窗依序變成 100%、150%、100%、125%、200%、150% | **格子畫面**跟直接在那個縮放畫的圖一樣，0 個像素不同 |

**Windows 11 的 Parallels 虛擬機**（縮放 200%，commit 91b64ce）跑完整的測試全部通過，另外多了下面兩項（輸出見 [review-windows-vm-tests.txt](../validation/review-windows-vm-tests.txt)）：

| 測什麼 | 結果 |
| --- | --- |
| 打開設定頁、編輯**站台**、刪除**站台**、貼上的問題，各問一次標題列每個像素 | 四種都跟沒有對話框時一樣：標題、最小化、最大化、關閉 |
| 設定頁、刪除**站台**開著時，用真的滑鼠按最小化、最大化、還原、關閉 | 都正常 |

修正前同一個測試是紅的：設定頁開著時，標題列只問得到標題，三個按鈕都不見了。

**桌面動態縮放與貼齊選單截圖**：
- CI 的 `screenshots` 工作另外把正式版 `bbs-app.exe` 開在桌面上，不關視窗，真的把系統縮放從 100% 改成 150%、100%、125%，每次都擷取桌面來比：**格子畫面** 0 個像素不同，框線無縫。最上面那條亮線是 Windows 畫的視窗邊。
- 滑鼠停在最大化按鈕上，Windows 會跳出貼齊版面配置的選單（同一台虛擬機，縮放 200%，滑鼠是腳本移的，沒有點選裡面的格子；選單右邊超出擷取範圍）。

| 改成 150% 之後的桌面 | 貼齊版面配置的選單（200%） |
| --- | --- |
| ![改成 150% 之後的桌面](../validation/v06-round1-windows-changed-to-150.png) | ![貼齊版面配置的選單](../validation/v06-round1-windows-200-snap-layouts.png) |

### 第二輪（2026-12-19，#64）

真人在 #24 發現標題列按右鍵沒有系統選單，Alt+空白鍵有。

#### 原因與修法

- **原因（推測，沒有單獨證實）**：GPUI 0.3.0 的視窗沒有 `WS_CAPTION`，標題列是 GPUI 在 `WM_NCHITTEST` 回 `HTCAPTION` 做出來的。`DefWindowProc` 處理右鍵時用的是自己的判斷，不是這個回答，所以不跳選單。
- **為什麼直接用 Win32**：票上的第一種修法（讓右鍵穿過我們自己的元件）沒有試：讀 GPUI 0.3.0 的原始碼，`occlude` 只擋住下面的元件被滑鼠停到，不會叫 `stop_propagation`，gpui-kit 的 `Root` 也沒有收右鍵，所以推測右鍵本來就有交給 `DefWindowProc`。GPUI 的 `Window::show_window_menu` 在 Windows 上什麼都不做（`gpui` 0.3.0 `platform.rs` 的預設是空的，`gpui_platform_windows` 沒有實作），所以直接用 Win32。
- **修法**（`crates/bbs-app/src/system_menu.rs`，只在 Windows）：在標題列的拖曳區上蓋一層透明的 `div`，右鍵放開時，在放開的位置用 `TrackPopupMenu` 跳出 `GetSystemMenu` 的選單，選到的指令用 `WM_SYSCOMMAND` 送回自己的視窗，`lParam` 給 0，跟從鍵盤選的一樣，所以「移動」「大小」是用方向鍵。所以選「關閉」會變成 `WM_CLOSE`，走 V-09 的「關閉視窗？」。選單項目照最大化與否先設好能不能按（「還原」只在最大化時能按）。
- 選單在 GPUI 處理完這次滑鼠事件以後才跳出來（另外排一個工作），不在事件裡面跑選單自己的訊息迴圈。那一層沒有擋住滑鼠，Windows 問到的還是標題、最小化、最大化、關閉，按鈕上按右鍵跟以前一樣。

#### 自動測試

`crates/bbs-app/tests/title_bar_on_windows/`，Parallels 的 Windows 11 虛擬機，縮放 200%，commit 3257885（「移動」那一行是 commit c79f5b3）：

| 測什麼 | 結果 |
| --- | --- |
| 在標題列正中間、在左上角的「ptt-gpui」上各按一次右鍵 | 都跳出選單（類別 `#32768` 的視窗看得見）；按 Esc 收起，視窗的位置、大小、狀態都沒變；再按 Esc，**格子畫面**收得到 |
| 同上，設定頁開著 | 一樣跳出選單、Esc 收起 |
| 從右鍵選單按 X、R、M（再按 → 和 Enter）、C | 最大化、還原到原本的位置和大小、往右移、關掉視窗 |
| 同一組的其他測試（每個像素問一次 `WM_NCHITTEST`、拖曳、雙擊、按鈕、Win+方向鍵） | 都還是過。commit c79f5b3 跑了兩次，第一次 Win+← 有一次沒貼過去，第二次全過 |

修正前（commit d8500d9）同一個測試是紅的：按右鍵以後等不到選單（`no system menu`）。實體 Windows 上的結果見上方「關鍵結果（2026-12-19，#64）」。自動測試找選單時看的是桌面上任何一個看得見的選單，不只這個程式的。

### 已知限制與已驗證步驟

知道但沒有處理的：

- 對話框裡的下拉選單打開時，有沒有蓋住標題列的按鈕，沒有測。按 Esc 或點別的地方關掉選單就好。
- 按鈕寬 34，比 Windows 內建的 46 窄一點。

<details>
<summary>要真人試的（已驗證，2026-12-19、#24、#64）</summary>

多螢幕和縮放不同的部分，虛擬機和 CI 都只有一個螢幕，沒有辦法代替。2026-12-17 試過大部分，結果和沒試的在上面「關鍵結果」。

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
9. 在標題列按右鍵，再按 Alt+空白鍵。成功：兩次都跳出有「還原、移動、大小」的系統選單，右鍵的選單出現在滑鼠旁邊。在 150% 的螢幕再按一次右鍵，選單一樣在滑鼠旁邊。最大化後按右鍵，「還原」可以按、「最大化」不能按。還原後按右鍵選「大小」，按方向鍵，視窗跟著變大變小，按 Enter 停住。再按右鍵，點選單外面，選單收起、視窗沒變。在最小化、最大化、關閉按鈕上按右鍵，跟以前一樣沒有選單。（#64 修好以後才會跳出來。）

第 1、2、4 步是沒辦法自動測的重點；哪一步失敗，把截圖和 commit 告訴 agent，由它記進這一題。

</details>

---

## V-08 gpui-kit 夠做本專案的周邊介面嗎？

> **結論**：**可以但要繞路**（要的元件都有，缺的自己補）  
> **依據**：Windows 11 虛擬機測試與截圖；真人在實體 Windows 用正式版改過設定、用存的密碼登入過 PTT。

### 關鍵結果（真人試過的，2026-12-17）

使用者的實體 Windows 電腦，CI run 49999959651 編的正式版（commit bc69dc7），口頭回報，沒有截圖：

- 色盤選 VGA、字級選 18，關掉再開還是一樣。
- 存了 PTT 的密碼，按「送出密碼」後按鈕消失，登入成功。
- 在那之前有一次登入後「送出密碼」還在。照程式看，按鈕只有送出密碼後才消失，所以應該是那次自己打了密碼，沒有跟使用者確認。重新連線、改按按鈕就正常。這是 ADR 0005 寫的已知後果，但使用者真的遇到了，當成問題回報。

真人沒有試的：選字型、關掉游標閃爍、位址不對時的紅框、改位址、刪除**站台**、看設定檔和認證管理員的內容（下方「要真人試的」第 3、5、6、7 步）。

### 第一輪，設定頁（2026-12-17，#19）

設定頁是一個對話框，從狀態列的「設定」按鈕打開。怎麼用、設定檔長什麼樣子在 `README.md`「設定」。這一輪的「連線」那一頁只有一個位址欄，#20 換成**站台**清單，下面講位址欄的是當時的做法。

#### 用到的 gpui-kit 1.0.0 元件

| 元件 | 用在哪裡 |
| --- | --- |
| `Dialog`（`window.open_dialog`） | 設定頁的外框、Esc 和 ✕ 關閉、關掉後焦點回到**格子畫面** |
| `Settings`、`SettingPage`、`SettingGroup`、`SettingItem` | 左邊的分頁、右邊的分組和說明、還原預設值的按鈕 |
| `SettingField::scrollable_dropdown` | 字型、字級、色盤 |
| `SettingField::switch` | 游標閃爍 |
| `SettingField::render` 加 `Input` | 位址 |
| `Alert` | 位址不對、設定檔讀不懂 |
| `Button`、`StatusBar` | 打開設定頁 |

#### 缺口、繞法與注意事項

- **缺：會檢查內容的文字欄**：`SettingField::input` 每打一個字就寫進設定，沒有「打完才算」，也沒有地方顯示錯誤。如果拒絕打到一半的位址，它還會把字改回去。所以位址用 `SettingField::render` 自己放 `Input`，按 Enter 或關掉設定頁才檢查和存。
- **缺：選字型的元件**：沒有。用 `TextSystem::all_font_names` 自己列，再挑出對得上格子的（`font_choices.rs`）。量字寬要把每個字型載進來，所以放在背景做。
- **須知**：`Dialog` 把 Enter 當成確認，在位址欄按 Enter 會把設定頁關掉，`on_ok` 回 `false` 就好；元件自己的字預設是英文，`set_locale("zh-TW")` 之後是繁體中文。
- **開發耗時（agent，時鐘量測，非真人）**：從讀票到第一次 commit 共 768 秒。其中從開始寫設定頁到 commit 是 409 秒，包含設定頁、套用設定、測試、截圖工具和跑一次 `scripts/check.sh`。上面兩個缺口沒有分開量，只知道在這 409 秒以內。後來在 Windows 上找到問題再修的時間沒有算進去，也沒有量。

#### Windows 判定與截圖

Windows 11 的 Parallels 虛擬機（dev profile）：`scripts/windows-vm.sh` 在 commit 91b64ce 全部通過，沒有跳過的測試，輸出見 [review-windows-vm-tests.txt](../validation/review-windows-vm-tests.txt)。做 #19 的時候前兩次跑是紅的，找到這些只有 Windows 才有的問題（當時的輸出沒有留下）：

- **打開設定頁會讓程式當掉**：主執行緒印出 `has overflowed its stack`。Windows 的主執行緒預設只有 1 MB 堆疊，設定頁的元件疊太多層。現在 `crates/bbs-app/build.rs` 把堆疊設成 8 MB，截圖測試會打開設定頁，再發生就會紅。只在 dev 版看到，沒有試過正式版在 1 MB 下會不會當。
- **字型名稱是中文的**：`all_font_names` 回「細明體」「等距更紗黑體 TC」，不是 `MingLiU`、`Sarasa Mono TC`。原本內附的字型會列兩次，設定檔寫 `MingLiU` 會被當成沒安裝。現在兩種名稱都認得。
- GPUI 的 headless 平台在 Windows 上沒有字型，列出來是空的。只影響測試的寫法。
- 虛擬機裝了 91 個字型，對得上格子的有 12 個（細明體、標楷體、MS Gothic、SimSun 等），第一次列要 0.26 秒。

以下兩張為 `ptt-screenshot.exe` 背景截圖（100%）。細明體的字和框線都在自己的格子裡，沒有看到裁切。Mac 上也看過三種色盤、「連線」那一頁和 640 × 400 的小視窗：

| 設定頁 | 細明體、Campbell、字級 20 |
| --- | --- |
| ![設定頁](../validation/v08-settings-page-windows-100.png) | ![細明體](../validation/v08-mingliu-campbell-windows-100.png) |

**自動測試**：`crates/bbs-app/tests/settings_page/main.rs` 在藏起來的視窗用滑鼠和鍵盤操作設定頁，檢查**格子畫面**有跟著變、重開後還在、打的字不會跑到**站台**、關掉後焦點回來、新的位址要重新連線才用；`crates/bbs-app/tests/settings_file.rs` 檢查設定檔壞掉、不存在、有密碼、有一筆**站台**不能用時怎麼辦；`crates/bbs-app/tests/font_choices.rs` 檢查字型。測試都用暫存資料夾，只有 `main.rs` 會去找 `%APPDATA%`，所以真的寫進 `%APPDATA%` 這一段沒有自動測試。

### 站台清單和密碼（2026-12-17，#20）

怎麼用在 `README.md`「站台和密碼」，密碼怎麼存、什麼時候送在 `docs/adr/0005-a-saved-password-belongs-to-an-address.md`。

#### 新增用到的 gpui-kit 元件

| 元件 | 用在哪裡 |
| --- | --- |
| `SettingItem::render` | 把**站台**清單放進設定頁的「連線」那一頁 |
| `Settings::default_selected_index` | 按「站台」直接打開那一頁 |
| `Dialog` 疊在 `Dialog` 上 | 設定頁上面再開表單；關掉上面那個，下面的還在 |
| `open_alert_dialog` | 刪除前先問 |
| `v_form`、`field`、`Input`、`RadioGroup`、`Checkbox` | 新增和編輯的表單 |
| `InputState::masked` | 密碼欄。打的字看不到、複製不出來（測過） |
| `Radio::disabled` | SSH 和 UTF-8 看得到但不能選 |

#### 要繞的路與開發耗時

- **對話框的 Enter**：焦點在「取消」上按 Enter 也會當成確定，跟貼上（#17）遇到的一樣。兩個新的對話框都用同一個做法：`on_ok` 回 `false`，再用 `NoAction`（`dialog_buttons.rs`）把按鈕那一區的 Enter 還給有焦點的按鈕。
- **清單的每一列自己排**：沒有試 gpui-kit 的 `List`。這裡只有幾列，每列有三個按鈕，用 `div` 加 `Button` 就夠了。
- **表單的錯誤**：`Field::error` 只能掛在一個欄位上，存密碼失敗這種整張表單的錯誤自己用 `Alert` 放在捲動區外面，視窗矮的時候才看得到。
- **開發耗時（agent，時鐘量測，非真人）**：從開始寫密碼、清單、表單、送出按鈕到 commit 是 392 秒，包含測試和在 Mac 上看圖。前面讀程式和寫**站台**設定的時間、後面等 Windows 虛擬機和寫文件的時間都沒有算進去。補缺口的時間沒有分開量，只知道在這 392 秒和 #19 的 409 秒以內，離一天的上限很遠。

#### Windows 判定與認證管理員排查

Windows 11 的 Parallels 虛擬機：

- `scripts/windows-vm.sh` 在 commit 91b64ce 全部通過，沒有跳過的測試，輸出見 [review-windows-vm-tests.txt](../validation/review-windows-vm-tests.txt)。裡面有三個測試真的用認證管理員，名稱只有測試才會用：存、讀、換、刪密碼；太長的密碼（超過 1280 個字）和名稱（超過 512 個位元組）存不進去；內容不是這個程式會存的密碼時，讀的時候是錯誤，而且刪得掉。測試用的假認證管理員跟真的跑同一組檢查。
- **正式版**（`--release`，commit 91b64ce，8 MB 堆疊）：`bbs-app.exe --fake-page --try-typing` 打開後，用視窗訊息按「站台」、編輯、刪除、「設定」，四個都畫出來，程式一直開著，log 是空的。視窗放在螢幕外面、沒有搶焦點。輸出見 [v08-release-windows-vm.txt](../validation/v08-release-windows-vm.txt)。正式版在 1 MB 堆疊下會不會當，沒有試。在虛擬機裡，正式版的 `bbs-app.exe` 只試了打開對話框，沒有存密碼，也沒有連線。
- **存密碼的測試偶爾會紅（2026-12-18，#52）**：寫進密碼、馬上讀回來，讀到別的密碼。原因是測試，不是 app：
  - 三個用真的認證管理員的測試，`cargo test` 預設讓它們在同一個程式裡同時跑。同時跑的時候，認證管理員的動作順序會亂：刪除回報成功，認證卻還在；寫完馬上讀，可能讀到前一個。`windows-native-keyring-store` 的說明文件（Warnings）也這樣寫。`keyring` 和它都沒有快取。
  - 沒刪掉的認證一直留著。測試用的名字裡有 PID，Windows 會重複用 PID，撞到的那次一開始就讀到上次留下的密碼。
  - 在虛擬機（main f2afd10）每種跑 20 次，數留下幾個沒刪掉的認證：三個各自單獨跑是 0，三個一起跑但 `--test-threads=1` 是 0，同時跑是 25。清空後同時跑 200 次，紅 2 次，留下 213 個。虛擬機裡原本積了 306 個；積這麼多的時候跑 500 次紅了 277 次，寫入也開始失敗，寫入失敗是不是因為積太多沒有查證。
  - **修法**：這三個測試共用一把鎖，一次只跑一個；開始前先刪掉這次會用到的名字，結束時再刪一次。讀到的如果是測試寫死的假密碼，紅的時候會印出是哪一個；其他密碼照樣不印。改完後在虛擬機直接執行測試程式，三個照預設同時跑，連跑 200 次都過，跑完測試用的認證是 0 個，跟開始前一樣。
  - **不影響使用者**：照程式看，app 讀、存、刪密碼都在 GPUI 的主執行緒，一次只做一件事。這是讀程式的結論，沒有在 app 上做壓力測試。以後要從別的執行緒碰認證管理員，要先想到這件事。

#### 截圖與自動測試

正式版 `bbs-app.exe` 自己畫的視窗（`PrintWindow` 擷取，200%，沒有存密碼）：

| **站台**清單 | 編輯**站台** |
| --- | --- |
| ![正式版的站台清單](../validation/v08-bbs-app-site-list-windows-200.png) | ![正式版的編輯站台](../validation/v08-bbs-app-site-form-windows-200.png) |

| 刪除**站台** | 設定 |
| --- | --- |
| ![正式版的刪除站台](../validation/v08-bbs-app-site-removal-windows-200.png) | ![正式版的設定頁](../validation/v08-bbs-app-settings-windows-200.png) |

有「連線」按鈕、也存了密碼的樣子（`ptt-screenshot.exe --release`，commit 91b64ce，100%，密碼是假的）：

| **站台**清單 | 編輯**站台** |
| --- | --- |
| ![站台清單](../validation/v08-site-list-windows-100.png) | ![編輯站台](../validation/v08-site-form-windows-100.png) |

**自動測試**：`crates/bbs-app/tests/settings_page/sites.rs` 操作清單和表單，包括改位址、密碼讀不到、刪不掉、存不進去、沒有認證管理員的時候；`crates/bbs-app/tests/session/saved_password.rs` 對假**站台**檢查按了才送、每次連線只送一次、貼上結束時按鈕不會跑到「停止貼上」的位置、只送給存的那個**站台**、貼上途中不送、錄製檔裡沒有；`crates/bbs-app/tests/log_file.rs` 檢查 log 裡沒有；`crates/bbs-app/tests/passwords.rs` 檢查存密碼的地方。

### 要真人試的

> **還沒做的**：第 3、5、6、7 步，和第 2 步的選字型、關掉游標閃爍。2026-12-17 試過一部分，結果和沒試的見上方「關鍵結果」。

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

---

## V-09 單一執行個體做得到嗎？

> **結論**：**可以但要繞路**  
> **依據**：GPUI 和 gpui-kit 都沒有單一執行個體的功能，要自己寫 Win32 的 mutex、管道、權限和「另一頭是不是自己」的檢查（見 [ADR 0007](../adr/0007-one-window-per-launch-mode-through-a-win32-mutex-and-pipe.md)）。已在 Parallels 的 Windows 11 虛擬機自動測試及實體 Windows 11 真人實測通過；「不同使用者同時開」尚未實測。

### 關鍵結果（真人試過的，2026-12-19，#24）

實體 Windows 11，正式版，連著正式**站台**。口頭回報，第一步有截圖（有帳號和 IP，沒有放進 repo）：

| 試了什麼 | commit | 回報 |
| --- | --- | --- |
| 按 × 跳「關閉視窗？」，按「取消」連線還在 | e1a85c4 | 正常 |
| 接著按 Alt+F4 | e1a85c4 | **沒有反應**，原因與修法見下方「第三輪」 |
| 登出、斷線後按 × 直接關，工作管理員裡沒有留下 `bbs-app.exe` | e1a85c4 | 正常 |
| 從桌面捷徑再開一次：原本的視窗被蓋住、縮到最小、在另一個虛擬桌面時都被叫出來，沒有第二個視窗 | e1a85c4 | 正常 |
| 按「關閉」後馬上再點捷徑，最後有一個視窗 | e1a85c4 | 正常 |
| 按 × →「取消」→ Alt+F4 又跳出來，按「關閉」程式結束 | 5350a2c | 正常 |

不同使用者同時開還是沒有試。

### 第一輪（2026-12-18，#21）

#### 做法與安全取捨

**單一執行個體**（`crates/bbs-app/src/single_instance/named_pipe.rs`）：

- GPUI 0.3.0 和 gpui-kit 1.0.0 都沒有單一執行個體的功能，直接呼叫 Win32：具名 mutex 加具名管道，沒有用現成 crate。
- 第一次開：建 mutex（`Local\<名字>-<使用者 SID>`），再開一個管道（`\\.\pipe\<名字>-<使用者 SID>-session-<工作階段>`）等人來按門鈴。
- 第二次開：mutex 已經在了，就連上管道，送一個位元組，自己結束，不開視窗、不連線。第一個收到後呼叫 GPUI 的 `Window::activate_window()`：縮到最小的會還原，並搶到前景（GPUI 在 Windows 上會先模擬一次按鍵，才叫得動 `SetForegroundWindow`）。第二個在送之前先 `AllowSetForegroundWindow` 給第一個。
- 三種開法各用一個名字（`ptt-gpui`、`ptt-gpui-fake-page`、`ptt-gpui-try-typing`），所以開著連線時還是可以另外開 `--fake-page` 來試。

**安全上的取捨（security review 提出的）**：

- 名字裡有使用者的 SID，mutex 和管道的權限都只給這個使用者，管道加 `FILE_FLAG_FIRST_PIPE_INSTANCE`、拒絕遠端連線。
- 第二個在給前景權限之前，先查管道另一頭的程式：要是同一個使用者、同一個 exe 路徑才按門鈴。不是的話就不給、不送。
- 名字被別的程式先佔走時（`claim` 失敗），照常開視窗，只是沒有門鈴，也就不保證只有一個。寧可多開一個，也不要使用者點了圖示什麼都沒出現。記在 log。

**關視窗前問一次**：

- 連線中（「連線中…」或「已連線」）按關閉，先跳 gpui-kit 的 alert dialog「關閉視窗？」，按「關閉」才關、按「取消」連線不受影響。連續按兩次關閉只會跳一個。已斷線、連不上站台時直接關。`--fake-page` 沒有連線，也直接關。
- 用 GPUI 的 `on_window_should_close`。Windows 上標題列的關閉鈕是 `HTCLOSE`，GPUI 收到的是 `WM_CLOSE`，會先問這個 callback（`gpui_platform_windows` 0.3.0，`events.rs` 的 `handle_close_msg`）；Alt+F4 也是 `WM_CLOSE`。

#### 虛擬機自動測試（`scripts/windows-vm.sh`，commit 949c8a0）

| 測試 | 結果 |
| --- | --- |
| `tests/single_instance.rs`：第一個拿到門鈴；第二個、第三個、第四個都會按到第一個的門鈴；別的名字不會；第一個放手後名字可以再用；PowerShell 先佔走 mutex 和管道時 `claim` 回錯誤、不按；只佔走管道時也回錯誤 | 7 個都過 |
| `tests/starting_twice_on_windows.rs`：開 `bbs-app.exe --fake-page`、縮到最小，再開一次。第二個自己結束（exit 0），活著的時候一個看得見的視窗都沒有；第一個視窗還原、變成前景視窗，而且還是只有那一個 | 過 |
| 同一個檔案：PowerShell 先佔走 `--fake-page` 的 mutex 和管道，`bbs-app.exe --fake-page` 還是開得出視窗 | 過 |
| `tests/session/closing.rs`（GPUI 的測試平台，用 `simulate_close`）：連線中、連線中…都會問；按「關閉」視窗關掉；按「取消」視窗和連線都還在；按兩次只問一次；斷線、連不上時不問 | 7 個都過，macOS 也過 |

第一輪當時記下還沒驗到、要真人在實體 Windows 上試的項目（前三項已於上方 2026-12-19 #24 驗證）：

- 用正式版連上 PTT，按標題列的 ×、按 Alt+F4，看會不會跳「關閉視窗？」，按「關閉」後程式有沒有整個結束。自動測試沒有連真的站台，所以沒有在真的 Windows 視窗上看過這個對話框長什麼樣子，也沒有截圖。
- 從開始功能表或捷徑再點一次，原本的視窗有沒有跳到最前面（虛擬機上是測試程式自己開的第二個，不是從檔案總管點的）。原本的視窗被別的視窗蓋住、在另一個虛擬桌面時也還沒試。
- 第一個正在關（已經按了「關閉」、還沒結束）時再開：第二輪改成第一個要回覆，沒回覆的話第二個自己開（見下方「第二輪」）。自動測試只模擬了「不回覆」，沒有在真的視窗正在關的時候試過。
- 不同使用者在同一台電腦上同時開，只能靠程式碼和權限設定判斷，沒有實際試。

### 第二輪（2026-12-18，code review）

- **第一個正在關時再開**：第一個把視窗叫到前面以後才回一個位元組，第二個收到才結束。沒收到（第一個的視窗已經沒了，或管道斷了）就重新試著拿 mutex，拿到就自己開；5 秒內都拿不到也照樣開，寧可多一個視窗。
- **門鈴不再佔住 GPUI 的背景執行緒**：改在自己的執行緒上等。
- **連上管道卻不說話的程式**：一秒後斷開，之後的門鈴照樣聽得到。

虛擬機上跑過的測試（`scripts/windows-vm.sh`）：

| 測試 | 結果 |
| --- | --- |
| `tests/single_instance.rs`：第一輪的 7 個；第一個不回覆、然後結束時，第二個拿到名字；第一個一直不回覆時，第二個 `claim` 回錯誤（照樣開視窗）；有程式連上管道不說話時，第二個還是按得到門鈴 | 10 個都過（commit 7a84f17） |
| `tests/starting_twice_on_windows.rs`：第一輪的 2 個（第二個按到門鈴、等到回覆才結束） | 都過（commit 7a84f17） |

### 第三輪（2026-12-19，#24 真人找到的）

- **問題（按「取消」以後就再也不問）**：真人在實體 Windows 11 上連著 PTT，按 × 跳出「關閉視窗？」，按「取消」；再按 Alt+F4，什麼都沒有發生，視窗也沒關（commit e1a85c4）。沒連線時 Alt+F4 照常關掉，記事本也關得掉，所以不是鍵盤。
- **原因**：「取消」按鈕用 `window.close_dialog` 關掉對話框，gpui-component 1.0.0 這樣關的時候不會呼叫對話框的 `on_close`，「已經在問了」的記號就一直留著，之後每次關閉都被當成「已經在問」而擋下。第一輪的測試只檢查按「取消」後對話框消失，沒有再關一次。
- **修法**：「取消」按鈕自己清掉記號。新測試 `closing_again_after_keeping_the_window_open_asks_again`（`tests/session/closing.rs`）在改之前是紅的。

---

[← 上一章：02 輸入和操作](02-input-and-interaction.md) · [回到總覽](../validation-report.md) · [下一章：04 效能和執行 →](04-runtime-and-performance.md)
