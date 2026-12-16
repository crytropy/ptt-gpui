# ptt-gpui

打開 `bbs-app.exe` 就會連上 PTT。斷線時狀態列會顯示，要自己按「重新連線」。網路悄悄斷掉時狀態列可能還寫「已連線」，這時也可以按。加上 `--fake-page` 只顯示內建的假**頁面**，不連線。

## 鍵盤

**格子畫面**一打開就有焦點，按重新連線之後也還在，不用先點一下。沒連上的時候打的字會直接丟掉，不會等連上再送。

送給**站台**的鍵：可以印出來的英數字和符號、方向鍵、Enter、Esc、Backspace、Tab、Shift+Tab、PgUp、PgDn、Home、End、Ctrl+A～Z。這些鍵排在所有快捷鍵前面，程式和 gpui-kit 的快捷鍵都搶不到。Ctrl+C、Ctrl+V、Ctrl+Q 也是給**站台**的，所以 Ctrl+Q 不會關程式，關程式用 Alt+F4 或視窗的 ✕。

中文現在還不能打：**格子畫面**有焦點時輸入法是關掉的（#12、#13）。

**保留鍵清單**（不送給**站台**）：

| 鍵 | 給誰用 |
| --- | --- |
| Alt+F4、Alt+空白鍵、Alt+Tab、Win 鍵的組合、Ctrl+Esc | Windows |
| Shift+F10 | gpui-kit 的右鍵選單 |
| 其他 Alt 組合、F1～F12、Insert、Delete | 還沒有人用 |
| Ctrl+Shift+字母、Ctrl+Insert、Shift+Insert | 還沒有人用（除錯版的 Ctrl+Shift+I 是 gpui-kit 的檢查器）；複製（#16）和貼上（#17）從這裡挑，不要拿 Ctrl+C、Ctrl+V |
| Ctrl+數字、Ctrl+符號 | 還沒有人用；縮放（#14）要快捷鍵時從這裡挑 |
| Shift+方向鍵、Home、End、PgUp、PgDn | 還沒有人用 |

要加快捷鍵，就從還沒有人用的挑，用 `cx.bind_keys` 綁，並更新這張表。哪些鍵送什麼位元組在 `crates/bbs-app/src/keys.rs`，`crates/bbs-app/tests/keys.rs` 檢查這張清單的鍵真的沒有送出去。

## 其他

錯誤紀錄在 `%LOCALAPPDATA%\ptt-gpui\bbs-app.log`，不含密碼、打的字和畫面內容。程式 panic 時只記在哪裡發生，不記訊息。

預設字型是[更紗等寬黑體 TC](https://github.com/be5invis/Sarasa-Gothic) v1.0.44（SIL OFL 1.1），放在 `crates/bbs-app/assets/fonts/sarasa-mono-tc/`，編譯時包進執行檔。
