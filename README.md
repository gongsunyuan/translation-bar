# xchi-floating-bar

Windows 桌面悬浮翻译窗口。选中任意文字，自动在光标旁弹出 DeepSeek 翻译浮窗。

## 功能

- 选中文字后自动检测，弹出毛玻璃风格翻译浮窗
- 流式显示 DeepSeek API 翻译结果（任意语言 → 简体中文）
- 光标附近弹出，点击外部自动关闭
- 支持复制译文、重试翻译
- 系统托盘驻留，右键菜单退出 / 打开设置
- 设置面板：在线修改 API Key 和 Base URL，即时生效并持久化

## 安装

### 方式一：安装器（推荐）

1. 下载 [Release](../../releases) 中的 `xchi-floating-bar-install-v*.exe`
2. 运行安装器，按向导完成安装
3. 编辑安装目录下的 `config.toml`，填入 API Key：

```toml
api_key = "sk-your-deepseek-api-key"
```

安装器会自动创建桌面快捷方式和开始菜单入口。

### 方式二：便携版

1. 下载 [Release](../../releases) 中的 `xchi-floating-bar.exe`
2. 在 exe 同级目录创建 `config.toml`：

```toml
api_key = "sk-your-deepseek-api-key"
```

或设置环境变量 `DEEPSEEK_API_TOKEN`（推荐）。

## 使用

1. 运行 `xchi-floating-bar.exe`，通知区域出现青色托盘图标
2. 在任意应用中选中文字
3. 翻译浮窗自动弹出在光标附近
4. 点击 📋 复制译文，点击 ✕ 或浮窗外关闭
5. 右键托盘图标 → **Settings** 可修改 API Key / Base URL
6. 右键托盘图标 → **Exit** 退出程序

## 配置

优先级：`DEEPSEEK_API_TOKEN` 环境变量 > `DEEPSEEK_API_KEY` 环境变量 > `config.toml`

```toml
# config.toml（可选，不纳入版本控制）
api_key = "sk-your-deepseek-api-key"
model = "deepseek-v4-flash"                   # 可选
api_base = "https://api.deepseek.com"     # 可选，也可通过设置面板修改
```

> 💡 运行后也可通过托盘菜单中的 Settings 面板在线修改 API Key 和 Base URL，无需手动编辑配置文件。

## 开发

```bash
# 运行所有测试
cargo test -- --test-threads=1

# 运行特定测试套件
cargo test --test config_test
cargo test --test detector_test
cargo test --test llm_client_test -- --test-threads=1
cargo test --test window_test

# 运行真实 API 连通性测试（需要 Token）
DEEPSEEK_API_TOKEN=sk-xxx cargo test --test api_smoke_test -- --ignored --test-threads=1

# 编译 Release
cargo build --release

# 构建安装器（需要 Inno Setup 6+）
.\scripts\build-installer.ps1
```

## 技术栈

- Rust (stable)
- tao + wry（窗口 + WebView）
- tray-icon（系统托盘）
- windows crate（全局鼠标钩子 + UI Automation）
- reqwest + tokio（异步 HTTP + SSE 流式）
- DeepSeek API（兼容 OpenAI 协议）

## 已知限制

- 仅支持 Windows 10+（依赖 WebView2 运行时，系统自带）
- 部分非标准 Windows 控件可能无法读取选中文本
- 以管理员权限运行的应用中，需要本程序也以管理员权限运行
