# 每種開法只開一個視窗，用 Win32 的 mutex 和管道

GPUI 0.3.0 和 gpui-kit 1.0.0 都沒有單一執行個體的功能，所以直接呼叫 Win32（`crates/bbs-app/src/single_instance/named_pipe.rs`）：

- **名字**：每種開法（`LaunchMode`）一個名字：`ptt-gpui`、`ptt-gpui-fake-page`、`ptt-gpui-try-typing`。開著連線時還能另外開 `--fake-page` 來試。名字後面加使用者的 SID，管道再加工作階段編號。
- **第一個**：建具名 mutex（`Local\<名字>-<SID>`），再開一個雙向管道等第二個來按門鈴。mutex 和管道的權限都只給這個使用者；管道加 `FILE_FLAG_FIRST_PIPE_INSTANCE`、拒絕遠端連線。門鈴在自己的執行緒上等，不佔 GPUI 的背景執行緒。
- **第二個**：mutex 已經在了，就連上管道，先查另一頭是不是同一個使用者、同一個 exe 路徑，是才 `AllowSetForegroundWindow` 給它並送一個位元組，然後等回覆。
- **回覆**：第一個把視窗叫到前面（`Window::activate_window()`）以後才回一個位元組。第二個收到才結束。
- **沒有回覆**（第一個正在關、視窗已經沒了）：第二個重新試著拿 mutex，拿到就自己開視窗；5 秒內都拿不到也照樣開視窗。
- **名字被別的程式先佔走、或查不出來**：照樣開視窗，只是沒有門鈴，記在 log。寧可多開一個，也不要使用者點了圖示什麼都沒出現。
- **連上管道卻不送東西的程式**：一秒後就被斷開，不會讓之後的門鈴沒人接。

## Considered Options

- **現成的 crate**（`single-instance` 等）：只有 mutex，沒有「把原本的視窗叫出來」，還是要自己做管道。
- **只用 mutex、找視窗再 `SetForegroundWindow`**：第二個要用標題或類別名稱找別人的視窗，而且 Windows 不讓背景程式搶前景。
- **全部開法共用一個名字**：開著連線就不能開 `--fake-page` 試東西。
- **不回覆，送出就結束**：第一個正在關時，第二個按到門鈴就結束，結果什麼都沒出現（#21 要的是「原本的視窗被帶到前面」）。

## Consequences

- 只有 Windows 有這個功能；其他平台每次都開新視窗（`single_instance/elsewhere.rs`）。
- 第一個卡住、不回覆也不結束時，第二個要等 5 秒才開，而且會變成兩個視窗。
- 不同使用者在同一台電腦上各自有自己的名字，互不影響，但只靠權限設定判斷，沒有實際試過（`docs/validation-report/03-windows-shell-and-ui.md` V-09）。
