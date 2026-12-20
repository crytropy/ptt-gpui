# Windows VM from the Docker container

`scripts/windows-vm.sh` and `scripts/windows-screenshot.sh` need `prlctl` and `lockf`, which only the Mac has. Inside the Docker container, reach the same VM through the Parallels MCP tools instead. Everything below was tried on 2026-12-18.

## The VM

- `vm_id`: `Windows 11`. Commands run as the logged-in user, so windows they open appear on that desktop.
- 4 virtual cores, 16 GB, Apple Silicon. The Rust toolchain is `x86_64-pc-windows-msvc` under emulation: a release build of `bbs-app` from an empty target folder takes about 6 minutes, so build times measured here say nothing about real Windows.
- Microsoft Defender is on. The first run of a newly built or copied `.exe` takes 1–2 s longer.
- `Z:` is the Mac home, not the container's `~/dev`, so files cannot be passed through it. Get code in with `git fetch` from GitHub: push first.

## Use your own clone

The script's shared clone `%TEMP%\ptt-gpui-agent` is queued by `lockf` on the Mac; the MCP skips that queue. Clone into `%TEMP%\ptt-gpui-<branch>` instead, then fetch and check out like the script does:

```powershell
$clone = Join-Path $env:TEMP 'ptt-gpui-<branch>'
if (-not (Test-Path $clone)) { git init -q $clone }
Set-Location $clone
git fetch -q https://github.com/crytropy/ptt-gpui '+refs/heads/<branch>:refs/remotes/origin/<branch>'
git checkout -q --detach origin/<branch>
```

Set `$env:CLAUDECODE = '1'` before starting `bbs-app`, as the script does, so it cannot reach the real PTT. Delete the clone when the branch is merged.

## Sending a command

- `parallels_vm_exec` starts no shell: wrap commands in `powershell -NoProfile -Command "..."`.
- Anything with nested quotes, here-strings or C# goes as `powershell -NoProfile -EncodedCommand <base64>`. Write the script to the scratchpad, then encode it: `iconv -f utf-8 -t utf-16le script.ps1 | base64 -w0`. The whole command line must stay under 4096 characters, which is a script of about 1500 characters. Commit a longer script to the branch and run it from the clone.
- `PrlJob_GetRetCode: Invalid argument` with exit code 255 is the call failing, not the command: send it again.
- Repo scripts need `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\x.ps1`; the default policy refuses them.
- Output in the VM's code page comes back garbled. Put `[Console]::OutputEncoding = [Text.Encoding]::UTF8` first when you need to read Chinese.

## Long runs

- A `parallels_vm_exec` call that outlasts its limit returns `The operation timed out.`, but the command keeps running in the VM. The tool says 5 minutes; on 2026-12-20 calls of about 90 seconds already timed out. For a build or a test run longer than that, send output to a log (`cargo build ... *> $env:TEMP\x.log`), let the call time out, and read the log with later short calls until it says done.
- A file that a running command still writes cannot be opened with `[IO.File]::ReadAllText`; `Get-Content` can read it.
- `parallels_vm_exec_start` and `parallels_vm_exec_result` lost the job (`job not found`) right after it started. Use the log pattern above.
- A process started with `Start-Process` from a call that returns normally is killed when the call returns. Keep a server or app that the measurement needs inside the same call.
- Leave nothing running: end every call by stopping the `bbs-app` and helper processes it started.

## Getting a large file out

One call returns at most about 1,000,000 characters of output and sets `stdout_truncated` beyond that. To fetch a log, print it compressed and in pieces, then join and unpack the pieces in the container (tried on 2026-12-20 with a 7.5 MB log):

```powershell
$bytes = [IO.File]::ReadAllBytes("$env:TEMP\x.log")
$packed = New-Object IO.MemoryStream
$gzip = New-Object IO.Compression.GZipStream($packed, [IO.Compression.CompressionMode]::Compress)
$gzip.Write($bytes, 0, $bytes.Length); $gzip.Close()
$text = [Convert]::ToBase64String($packed.ToArray())
"total $($text.Length)"
$text.Substring(0, [Math]::Min(900000, $text.Length))
```

Ask for the next piece with `Substring(900000, ...)`, and so on up to the total.

## Screenshots

`windows-screenshot.sh` prints the PNG as base64 and decodes it on the Mac. The same works through `parallels_vm_exec`, but it has not been tried; fetch a large PNG in pieces as above.

To see what is on the VM's desktop, `parallels_vm_capture` returns a picture of the whole screen (tried on 2026-12-20).
