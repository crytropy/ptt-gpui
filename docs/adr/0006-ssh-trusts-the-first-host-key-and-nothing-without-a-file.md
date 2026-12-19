# SSH 記住第一次看到的主機金鑰，沒有地方記就不連

SSH 用 `russh`（crates.io，Apache-2.0，純 Rust，有 tokio 的 client 和 server）。加密用它的 `ring` 後端。主機金鑰的處理：

- **第一次連**一個位址和埠：把金鑰記進 `%APPDATA%\ptt-gpui\known_hosts`（OpenSSH 的格式），並在記錄檔寫一行 `remembered its SSH host key SHA256:...`。
- **之後連**：金鑰一樣才連。不一樣就拒絕，記錄檔寫新金鑰的 SHA256 指紋，不覆蓋舊的。
- **沒有 `%APPDATA%`**：不連任何 SSH **站台**（`NetError::NoKnownHostsFile`）。`bbs-net` 本身也一樣，沒有給 known_hosts 檔就拒絕，不會「沒地方記就全部相信」。
- 登入：先試 `none`，被拒再用 keyboard-interactive，每個問題都回空字串。PTT 的帳號密碼是連上以後在**頁面**裡打的，不在 SSH 這一層。

## Considered Options

- **每次都相信**：最簡單，但 SSH 這條路之後要在**頁面**上打 PTT 密碼，中間人攔得到。
- **寫死 PTT 的金鑰指紋**：最安全，但找不到站方公開的指紋，agent 又不能連正式站台去看。留給真人連線那一步核對（`docs/validation-report/04-runtime-and-performance.md`「附錄：SSH 加 UTF-8（#22）」）。
- **第一次連時跳視窗問使用者**：最完整，但這條路只是備援，先只寫記錄檔。
- **`ssh2`（libssh2）**：要編 C 的 libssh2 和 OpenSSL，Windows 上更麻煩。
- **`russh` 的預設 `aws-lc-rs`**：要 CMake 和 NASM。`ring` 在 Windows 只要 MSVC。

## Consequences

- 第一次連就被攔，攔的人的金鑰會被記住。要防就照驗證報告的步驟，第一次連完核對指紋。
- 站方真的換了金鑰，程式會一直拒絕，要使用者自己刪 `known_hosts` 裡那一行。拒絕的原因只寫在記錄檔，畫面上只看到連不上。
- macOS 上沒有 `%APPDATA%`，所以開發時程式連不了 SSH **站台**；測試自己給 known_hosts 檔。
- `ring` 有 C 程式碼。`scripts/check.sh` 在 macOS 上檢查 Windows 的程式碼時，用 `scripts/empty-c-compiler.sh` 代替 MSVC，只讓建置腳本跑得過，不產生能用的程式。
