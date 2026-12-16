# ptt-gpui

打開 `bbs-app.exe` 就會連上 PTT。斷線時狀態列會顯示，要自己按「重新連線」。網路悄悄斷掉時狀態列可能還寫「已連線」，這時也可以按。加上 `--fake-page` 只顯示內建的假**頁面**，不連線。

錯誤紀錄在 `%LOCALAPPDATA%\ptt-gpui\bbs-app.log`，不含密碼和畫面內容。程式 panic 時只記在哪裡發生，不記訊息。

預設字型是[更紗等寬黑體 TC](https://github.com/be5invis/Sarasa-Gothic) v1.0.44（SIL OFL 1.1），放在 `crates/bbs-app/assets/fonts/sarasa-mono-tc/`，編譯時包進執行檔。
