# WinRust Dock 1.0

[下载 Windows x64 安装器](https://github.com/colm20060530/WinRust-Dock/releases/latest/download/WinRust.exe) · [版本记录](https://github.com/colm20060530/WinRust-Dock/releases)

基于 [HuhDept/WinRust](https://github.com/HuhDept/WinRust) 的独立社区分支。保留上游 MIT / Apache-2.0 许可证与贡献者信息。基础版本 0.8.7，充电显示沿用 0.8.8，触摸板与任务管理器滚动参考 0.8.9。上游历史文档和开发工具仅供参考，发行内容以本页和 payload.txt 为准。

## 安装和恢复

1. 保存工作。若正在使用上游 WinRust，先用原安装器移除，避免两个版本同时接管桌面。请妥善备份设置。
2. 双击 WinRust.exe，需要管理员权限。无已装组件时可先试用 15 分钟。自选页面初始勾选任务栏，其他组件按需选择。仅安装辅助工具不会安装 Dock。
3. 选装搜索会改变 Windows 搜索服务和搜索入口。选装资源管理器替换会接管桌面并关闭原有 Explorer 窗口。请先阅读每项提示。系统任务管理器入口也可由自选组件接管。
4. 需要恢复时再次运行安装器，取消相应勾选或选择「移除 WinRust」。若桌面异常，可在任务管理器中运行原安装器。必要时重新登录。

组件按上游约定安装到 Program Files。安装包不提供清理 Windows、移除系统应用、记事本或计算器。默认底部固定白色 dock栏，预留工作区，允许真全屏覆盖。设置不透明度为 0 可隐藏底色和边框。个人文件、固定路径和使用记录不随安装包分发。

## 更新

仅在安装器主面板点「自动更新」时检查本仓库的最新正式发布。通过内置公钥校验清单签名，再核对安装器 SHA-256。替换已安装文件后，请重新登录让运行中的组件加载新版本。首次下载请核实仓库来源。更新清单签名与 Windows 代码签名是两回事。

## 从源码构建

Windows x64、PowerShell 7、Rust MSVC、Visual Studio C++ 工具、Windows SDK 和 Python 3。在开发者终端中运行 `./build-dock.ps1`，可按需调整脚本内的 Rust 目录。自建发行版须使用自己的发布地址和签名公钥，私钥不得提交。构建入口仅打包 payload.txt 所列程序。
