# ptt-gpui

打開 `bbs-app.exe` 就會連上 PTT。斷線時狀態列會顯示，要自己按「重新連線」。網路悄悄斷掉時狀態列可能還寫「已連線」，這時也可以按。加上 `--fake-page` 只顯示內建的假**頁面**，不連線。`--fake-page --try-typing` 可以試打字：打的字會回顯在假**頁面**上，下面有一個 gpui-kit 的輸入框，狀態列顯示會送給**站台**的位元組，也不連線。它的「設定」和「站台」用的是真的：改的是 `%APPDATA%\ptt-gpui\settings.toml`，存和刪的是 Windows 認證管理員裡真的密碼。

## 設定

按狀態列右邊的「設定」打開設定頁，可以改字型、字級、色盤、游標閃爍和**站台**清單。`--fake-page` 沒有狀態列，所以沒有這個按鈕，但一樣照設定檔畫；想不連線試設定頁就用 `--fake-page --try-typing`。

- **字型**：只列出全形剛好是半形兩倍寬的字型。換字型不會改變格子的大小，原因在 `docs/adr/0004-chosen-fonts-are-drawn-in-the-bundled-grid.md`。
- **字級**：預設跟著視窗大小自動縮放。也可以選固定的字級，視窗放不下時還是會縮小，因為**格子畫面**一直是完整的 80×24。
- **色盤**：PCMan（預設）、VGA、Campbell（Windows 終端機的）。
- **游標閃爍**：平常在這裡關。`--steady-cursor` 只讓這一次不閃，不改設定檔，開著時設定頁的開關沒有作用；三種開法都可以加。
- **站台**：在「連線」那一頁，見下面。

改了馬上存進 `%APPDATA%\ptt-gpui\settings.toml`，裡面沒有密碼：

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
```

沒寫的項目用預設值；沒寫 `size` 就是跟著視窗大小。`palette` 可以是 `pcman`、`vga`、`campbell`。`[[sites]]` 可以有好幾筆，打開程式時連第一筆。檔案不存在就全部用預設值。檔案讀不懂也全部用預設值，設定頁會寫是哪一行；下次改設定時，原本的檔案會改名成 `settings.broken.toml` 留著。如果只是某一筆 `[[sites]]` 不能用（例如寫了 `ssh`、`utf-8` 或 `ws://`），其他設定照用，那一筆不會出現在清單裡，設定頁會寫是第幾行；改設定時它的內容會留在檔案裡，排到最後面。設定檔選的字型沒有安裝時用內附的，設定頁和錯誤紀錄都會寫。

## 站台和密碼

按狀態列右邊的「站台」打開清單，可以新增、編輯、刪除，或按「連線」換到那個**站台**。按「連線」會馬上離開現在的連線，還沒貼完的也會丟掉。連過的**站台**會排到清單最前面，下次打開程式就連它。

- 位址只接受 `wss://`，不能放帳號密碼，也不能跟清單裡別的**站台**一樣。
- 連線方式只有 WebSocket、編碼只有 Big5-UAO 能用。SSH 和 UTF-8 看得到但不能選。
- 改了或刪了正在連的**站台**，現在的連線不會斷。之後按「重新連線」會連清單的第一個。狀態列寫著現在連到哪裡。
- 刪掉最後一個**站台**，清單會放回預設的 PTT。

密碼可以存，也可以不存。勾「存密碼」就存進 Windows 認證管理員，名稱是位址加 `.ptt-gpui`；不會寫進設定檔、錯誤紀錄和錄製檔。程式不會自動登入：打好帳號、看到要密碼的時候，自己按狀態列左邊的「送出密碼」，再按 Enter。按鈕每次連線只能用一次，送出後就消失，重新連線才會再出現；密碼打錯或要再送一次，就自己打或重新連線。**自己打密碼登入的話，按鈕會一直留著**，寫文章時按到，密碼就會出現在文章裡（不會自己按 Enter）。讀不到存的密碼時，狀態列、清單和表單都會寫，可以再按一次、重新輸入，或取消「存密碼」刪掉它。改了位址要重新輸入密碼，刪掉**站台**時密碼也會刪掉。原因在 `docs/adr/0005-a-saved-password-belongs-to-an-address.md`。

標題列是自己畫的（gpui-kit 的 `TitleBar`），拖曳、雙擊、按鈕、Win+方向鍵、貼齊版面配置都交給 Windows 處理。驗到哪裡見 `docs/validation-report.md` 的 V-06。

## 鍵盤

**格子畫面**一打開就有焦點，按重新連線之後也還在，不用先點一下。沒連上的時候打的字會直接丟掉，不會等連上再送。

送給**站台**的鍵：可以印出來的英數字和符號、方向鍵、Enter、Esc、Backspace、Tab、Shift+Tab、PgUp、PgDn、Home、End、Ctrl+A～Z。除了一般的字，這些鍵都排在所有快捷鍵前面，程式和 gpui-kit 的快捷鍵都搶不到。Ctrl+C、Ctrl+V、Ctrl+Q 也是給**站台**的，所以關程式用 Alt+F4 或視窗的 ✕。原因在 `docs/adr/0002-site-keys-first-characters-at-key-down.md`。

中文用 Windows 的輸入法打。組字中的字用藍底白字顯示在游標的位置，確認後才轉成 Big5-UAO 送出。Big5-UAO 沒有的字（例如 emoji）不會送，同一段的其他字照送，狀態列會寫出是哪些字，按下一個鍵就消失。沒有連線時確認的字不會送，跟一般的鍵一樣。按「重新連線」、打開對話框或點到別的輸入框，都會丟掉組到一半的字，不會跑到別的地方。真人用微軟注音試過，還沒試的見 `docs/validation-report.md` 的 V-03。

**格子畫面**有焦點時輸入法是開著的，所以打帳號、密碼和單鍵指令前，微軟注音要先按 Shift 切到英文。輸入法在組字時，方向鍵、Enter、Esc 這些鍵由輸入法先用；沒有在組字就照樣送給**站台**。

用滑鼠在**格子畫面**上拖曳可以選取文字，選到全形字的任一半就是整個字。按 Ctrl+Shift+C 或 Ctrl+Insert 複製，多行之間有換行，每行結尾的空白去掉。點一下，或選到的字被新的**頁面**改掉，選取就消失。滑鼠不會送任何東西給**站台**。

按 Ctrl+Shift+V 或 Shift+Insert 貼上。換行會變成 Enter，Tab 變成 4 個空格，ESC 這類控制字元會拿掉。長的內容分段慢慢送（一秒五、六百個中文字），狀態列會寫「貼上中」，這時打的字等貼完才送；按「停止貼上」、重新連線或斷線時，還沒送的都丟掉，不會接著送進新的連線。裡面有 Big5-UAO 沒有的字時，會先列出是哪些字，問要不要去掉它們再貼，回答之前什麼都不送。在編輯器以外的**頁面**貼多行文字，等於真的按了好幾次 Enter。原因在 `docs/adr/0003-a-paste-belongs-to-its-connection.md`。

**保留鍵清單**（不送給**站台**）：

| 鍵 | 給誰用 |
| --- | --- |
| Alt+F4、Alt+空白鍵、Alt+Tab、Win 鍵的組合、Ctrl+Esc、Ctrl+Shift+Esc | Windows |
| Shift+F10 | gpui-kit 的右鍵選單 |
| Ctrl+Shift+V、Shift+Insert | 貼上 |
| 其他 Alt 組合（包括 Ctrl+Alt，但打得出字的 AltGr 會送）、其他 F1～F12（單獨按，或加 Shift、Ctrl）、Insert、Delete、Shift+Delete | 還沒有人用 |
| Ctrl+Shift+C、Ctrl+Insert | 複製選取的文字 |
| Ctrl+Shift 加其他鍵 | 還沒有人用（除錯版的 Ctrl+Shift+I 是 gpui-kit 的檢查器） |
| Ctrl+數字、Ctrl+符號 | 還沒有人用（縮放跟著視窗大小走，不需要快捷鍵） |
| Ctrl+空白鍵、Enter、Backspace、Tab、Delete、方向鍵、Home、End、PgUp、PgDn | 還沒有人用（Ctrl+空白鍵不要拿來用，有些輸入法用它開關） |
| Shift+方向鍵、Home、End、PgUp、PgDn | 還沒有人用 |

要加快捷鍵，就從還沒有人用的挑，用 `cx.bind_keys` 綁，並更新這張表。哪些鍵送什麼位元組在 `crates/bbs-app/src/keys.rs`。`crates/bbs-app/tests/session/keyboard.rs` 和 `crates/bbs-app/tests/keyboard_on_windows/` 按過這張清單，檢查假**站台**什麼都沒收到；Alt+F4、Alt+空白鍵和真的 Alt+Tab 要真人按。

## 其他

錯誤紀錄在 `%LOCALAPPDATA%\ptt-gpui\bbs-app.log`，不含密碼、打的字和**頁面**內容。程式 panic 時只記在哪裡發生，不記訊息。

預設字型是[更紗等寬黑體 TC](https://github.com/be5invis/Sarasa-Gothic) v1.0.44（SIL OFL 1.1），放在 `crates/bbs-app/assets/fonts/sarasa-mono-tc/`，編譯時包進執行檔。
