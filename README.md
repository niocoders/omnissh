# OmniSSH

集 **Xshell（SSH 终端）** 与 **Xftp（SFTP 文件管理）** 为一体的跨平台 SSH 客户端，基于 **Tauri 2 + Rust (`russh` / `russh-sftp`) + Vue 3 + xterm.js** 构建，支持通过 GitHub Actions 自动编译全平台安装包。

## 功能特性

- **SSH 终端（Xshell 体验）**
  - 多标签页会话管理、分组与搜索、最近连接
  - 支持密码认证、keyboard-interactive、私钥文件/粘贴私钥（Ed25519 / RSA / ECDSA + 私钥口令）
  - TOFU 主机密钥指纹校验与变更告警
  - 选中即复制、右键粘贴、字体缩放、断线一键重连
  - 移动端虚拟按键栏（`Ctrl` / `Alt` / `Esc` / `Tab` / 方向键 / `^C` 等）
- **SFTP 文件管理（Xftp 体验）**
  - 本地 / 远程双栏文件浏览，支持终端 + 文件上下分屏拖动
  - 跨栏拖拽上传/下载、双击传输、多选批量操作、目录递归上传下载
  - 传输队列与实时速率/进度显示，支持取消与重试
  - 远程文本文件在线编辑（`Ctrl+S` 保存）、新建文件/文件夹、重命名、修改权限（`chmod`）、一键在终端中 `cd` 到当前目录

## 支持平台（GitHub Actions 自动编译）

| 平台 | 产物 | 说明 |
| --- | --- | --- |
| Windows (x64) | `.msi` / `-setup.exe` | 开箱安装 |
| macOS (Apple Silicon) | `aarch64.dmg` | M1/M2/M3/M4 |
| macOS (Intel) | `x64.dmg` | Intel Mac |
| Linux (x64) | `.deb` / `.rpm` / `.AppImage` | 主流发行版 |
| Android | `OmniSSH-android-universal.apk` | ARM64 / ARMv7 / x86_64 通用包 |
| iOS | `OmniSSH-ios-unsigned.ipa` | 未签名 IPA（可用 AltStore / SideStore / TrollStore / Sideloadly 自签安装） |

### 触发编译与发布

1. **每次推送到 `main`** 或在 GitHub 仓库的 **Actions** 页面手动点击 **Run workflow**，都会编译全部 5 端并在对应构建的 **Artifacts** 中提供下载。
2. **发布正式版本（Release）**：打一个 `v` 开头的标签并推送即可自动创建 GitHub Release 并附带所有平台安装包：
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
3. **（可选）Android 自定义签名**：在仓库 `Settings -> Secrets and variables -> Actions` 中配置以下 Secret，未配置时 CI 会自动生成临时自签证书以便直接安装：
   - `ANDROID_KEYSTORE_BASE64`
   - `ANDROID_KEY_ALIAS`
   - `ANDROID_KEY_PASSWORD`
   - `ANDROID_STORE_PASSWORD`

## 本地开发

```bash
npm install
npm run tauri dev
```
