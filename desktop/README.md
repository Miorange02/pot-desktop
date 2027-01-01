# 构建 pico

以下命令在 `desktop/` 执行。准备 Node.js 22.18+、Rust stable 和 [Tauri 2 开发依赖](https://v2.tauri.app/start/prerequisites/)。打包 Windows x64 需要 Python 3、Rust 的 x86_64-pc-windows-gnu 目标、MinGW-w64 的 gcc 与 windres、带 amd64-unicode 支持的 NSIS 3.11。交叉构建还需要相应的目标链接器。可通过 MINGW_CC 和 MINGW_WINDRES 指定工具路径。两个包默认输出到 src-tauri/target/x86_64-pc-windows-gnu/release。

```sh
npm ci
npm test
npm run build
npm run tauri -- dev
cargo test --manifest-path src-tauri/Cargo.toml --locked -p pico-services
cargo build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu --features custom-protocol --release --locked
python windows/package.py
```

- `python tests/windows_ui.py` 在构建后以 Playwright 和 Chromium 验证页面与模拟桌面 IPC。环境变量 POT_DICTIONARY_SAMPLES 可指定 lookup 示例生成的词条 JSON。Wine 下的托盘与卸载测试见 tests/windows_tray.py、tests/windows_uninstall.py。
- `cargo run --manifest-path src-tauri/Cargo.toml --locked -p pico-services --example probe -- --all-sites` 主动访问在线服务，任一未取到结果会返回非零值。网页词典只检查页面标记，完整解析由界面检测执行。
