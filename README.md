# ptt-gpui

打開 `bbs-app.exe` 就會連上 PTT。斷線時狀態列會顯示，要自己按「重新連線」。網路悄悄斷掉時狀態列可能還寫「已連線」，這時也可以按。加上 `--fake-page` 只顯示內建的假**頁面**，不連線。加上 `--steady-cursor` 游標就不閃，兩個可以一起用；設定頁（#19）做好後改在那裡關。

字級跟著視窗大小自動縮放，**格子畫面**一直是 80×24。

## 鍵盤

**格子畫面**一打開就有焦點，按重新連線之後也還在，不用先點一下。沒連上的時候打的字會直接丟掉，不會等連上再送。

送給**站台**的鍵：可以印出來的英數字和符號、方向鍵、Enter、Esc、Backspace、Tab、Shift+Tab、PgUp、PgDn、Home、End、Ctrl+A～Z。除了一般的字，這些鍵都排在所有快捷鍵前面，程式和 gpui-kit 的快捷鍵都搶不到。Ctrl+C、Ctrl+V、Ctrl+Q 也是給**站台**的，所以關程式用 Alt+F4 或視窗的 ✕。原因在 `docs/adr/0002-site-keys-first-characters-at-key-down.md`。

中文現在還不能打：**格子畫面**有焦點時輸入法是關掉的（#12、#13）。

**保留鍵清單**（不送給**站台**）：

| 鍵 | 給誰用 |
| --- | --- |
| Alt+F4、Alt+空白鍵、Alt+Tab、Win 鍵的組合、Ctrl+Esc、Ctrl+Shift+Esc | Windows |
| Shift+F10 | gpui-kit 的右鍵選單 |
| 其他 Alt 組合（包括 Ctrl+Alt，但打得出字的 AltGr 會送）、其他 F1～F12（單獨按，或加 Shift、Ctrl）、Insert、Delete、Shift+Delete | 還沒有人用 |
| Ctrl+Shift 加任何鍵、Ctrl+Insert、Shift+Insert | 還沒有人用（除錯版的 Ctrl+Shift+I 是 gpui-kit 的檢查器）；複製（#16）和貼上（#17）從這裡挑，不要拿 Ctrl+C、Ctrl+V |
| Ctrl+數字、Ctrl+符號 | 還沒有人用（縮放跟著視窗大小走，不需要快捷鍵） |
| Ctrl+空白鍵、Enter、Backspace、Tab、Delete、方向鍵、Home、End、PgUp、PgDn | 還沒有人用（有些輸入法用 Ctrl+空白鍵開關，#13 要留意） |
| Shift+方向鍵、Home、End、PgUp、PgDn | 還沒有人用 |

要加快捷鍵，就從還沒有人用的挑，用 `cx.bind_keys` 綁，並更新這張表。哪些鍵送什麼位元組在 `crates/bbs-app/src/keys.rs`。`crates/bbs-app/tests/session/keyboard.rs` 和 `crates/bbs-app/tests/keyboard_on_windows/` 按過這張清單，檢查假**站台**什麼都沒收到；Alt+F4、Alt+空白鍵和真的 Alt+Tab 要真人按。

## 其他

錯誤紀錄在 `%LOCALAPPDATA%\ptt-gpui\bbs-app.log`，不含密碼、打的字和**頁面**內容。程式 panic 時只記在哪裡發生，不記訊息。

預設字型是[更紗等寬黑體 TC](https://github.com/be5invis/Sarasa-Gothic) v1.0.44（SIL OFL 1.1），放在 `crates/bbs-app/assets/fonts/sarasa-mono-tc/`，編譯時包進執行檔。
