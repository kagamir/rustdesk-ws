# rustdesk-ws 修改声明与记录

> **修改声明**　[鏡（@kagamir）](https://github.com/kagamir) 于 2026-12-21 至 2026-12-30 修改了 RustDesk 客户端、RustDesk Server 及两者使用的 hbb_common。本修改版 [rustdesk-ws](https://github.com/kagamir/rustdesk-ws) 依据 [GNU Affero General Public License 第 3 版（AGPLv3）](LICENCE) 发布。上游版权和许可声明予以保留。
>
> **Notice of modification**　@kagamir modified RustDesk, RustDesk Server and their hbb_common dependencies between 2026-12-21 and 2026-12-30. This modified version, rustdesk-ws, is distributed under the [GNU AGPLv3](LICENCE).

## 上游源码

| 组件 | 上游版本与提交 | 本项目如何修改 |
| --- | --- | --- |
| RustDesk 客户端 | 1.5.5 · [0d0ed8b](https://github.com/rustdesk/rustdesk/tree/0d0ed8b3ebaffb79f996c24dd583f84fc1c8ce37) | 在上游源码基础上修改原生客户端、设置界面和构建流程。 |
| RustDesk Server | 1.1.17 · [691a45e](https://github.com/rustdesk/rustdesk-server/tree/691a45e851f68fd7144d5936990a7f7eab9278b4) | [服务端准备脚本](wss/prepare-server.sh) 检出上游源码，应用 [hbbs.patch](wss/hbbs.patch)，并加入 [WSS 注册模块](wss/ws_registration.rs)。自 `v0.0.9` 起还加入了[命令行版本显示模块](src/cli_version.rs)。 |
| 客户端 hbb_common | [4aa4ed2](https://github.com/rustdesk/hbb_common/tree/4aa4ed26519b15ede45ca3fa5b955c687b4cd3ae) | [客户端准备脚本](wss/prepare-client.sh) 应用[自建服务限制](wss/self-hosted.patch)和 [WSS 连接补丁](wss/hbb_common.patch)。 |
| 服务端 hbb_common | [69cea8d](https://github.com/rustdesk/hbb_common/tree/69cea8dafee147848ae88702029f4bf7df7224c3) | 服务端准备脚本对该版本应用[自建服务限制](wss/self-hosted.patch)。 |

## 修改记录

日期按 Git 提交时间（UTC+8）计算。标签链接指向该版本的源码，提交链接可查看具体差异。

### 尚未发布

2026-12-30 新增摄像头单向麦克风收听。被控端须单独授权，连接管理器显示共享状态并可停止。主控端不采集或回传麦克风音频。[使用说明](wss/README.md#摄像头单向收听)

### 已有标签

| 标签源码 | 修改日期 | 修改内容与提交 |
| --- | --- | --- |
| [v0.0.11](https://github.com/kagamir/rustdesk-ws/tree/v0.0.11) | 2026-12-28 | [c88a986](https://github.com/kagamir/rustdesk-ws/commit/c88a9861fa464a31a94f75b68c4e557b06bce733) 原生客户端的 [WSS 连接](libs/base/src/wss.rs)和[服务器设置](src/ui_interface.rs)支持用 IPv4 或 IPv6 地址指定 ID 服务器和中继服务器。默认端口为 443，仍校验证书中的 IP 地址。 |
| [v0.0.11](https://github.com/kagamir/rustdesk-ws/tree/v0.0.11) | 2026-12-28 | [454fe73](https://github.com/kagamir/rustdesk-ws/commit/454fe73c03a8b7c703a97feac4604e9ae02702e3) 和 [99f9739](https://github.com/kagamir/rustdesk-ws/commit/99f97393496d7e2a4c01c72853f4938d967dccd7) 调整 [macOS ARM64 构建](.github/workflows/macos.yml)，在 macos-26-intel 上交叉编译，复用依赖缓存，仅构建发布所需的原生依赖和 Rust 目标。 |
| [v0.0.10](https://github.com/kagamir/rustdesk-ws/tree/v0.0.10) | 2026-12-28 | [facacdd](https://github.com/kagamir/rustdesk-ws/commit/facacdd5387c16f968ba741ae04b79d0e9dd2369) 桌面端和 Android 端未接入网络时，可点击连接状态查看和复制[上次接入日志](src/rendezvous_mediator/registration_log.rs)。日志只保留在服务进程内存中，自动重试时仍可查看上一次失败原因。 |
| [v0.0.10](https://github.com/kagamir/rustdesk-ws/tree/v0.0.10) | 2026-12-28 | [d7a1253](https://github.com/kagamir/rustdesk-ws/commit/d7a125378b96804cbf22733589c67207176589b1) 新增 [Nginx WSS 反向代理示例](wss/rustdesk-ws.conf)和[部署说明](wss/README.md)，两个架构的 Linux 服务端压缩包均包含示例配置。 |
| [v0.0.10](https://github.com/kagamir/rustdesk-ws/tree/v0.0.10) | 2026-12-27 | [df78e30](https://github.com/kagamir/rustdesk-ws/commit/df78e306d228ba3c83c25a1478a3ac7918974b18) 原生客户端的[服务注册](src/rendezvous_mediator.rs)在启动失败和断线后按域名持续重连，缩短 WSS 注册无响应和原生 UDP 地址变更后的恢复时间。手动重启可中断连接和重试等待。 |
| [v0.0.9](https://github.com/kagamir/rustdesk-ws/tree/v0.0.9) | 2026-12-23 | [dc08ba1](https://github.com/kagamir/rustdesk-ws/commit/dc08ba1c8a65bde4db83c22f8d7e7ccfde6869c0) 原生客户端对远程桌面、文件传输、端口转发、RDP、终端和摄像头统一检查中继策略。切换设置后，旧直连隧道不能承接新的转发请求。同时开启 WebSocket 与强制中继时，缺少本机 ID 服务器配置会拒绝连接，避免使用明文 WS。 |
| [v0.0.9](https://github.com/kagamir/rustdesk-ws/tree/v0.0.9) | 2026-12-23 | [00ea177](https://github.com/kagamir/rustdesk-ws/commit/00ea1772bd044d8951ae75122eea68fc116b82e3) 桌面端和移动端的「设置 → 关于」新增「获取源代码」按钮，打开本项目对应版本的 GitHub 源码页。发布版使用原始 Git 标签，开发版使用构建时的提交号，两者都缺失时打开 `master`。 |
| [v0.0.9](https://github.com/kagamir/rustdesk-ws/tree/v0.0.9) | 2026-12-23 | [4d7c1ad](https://github.com/kagamir/rustdesk-ws/commit/4d7c1ad4eceb390a86e45a525f87d85dfc3d9785) 新增修改声明、逐版变更记录和获取对应源码的步骤，并在 README 中提供入口。 |
| [v0.0.9](https://github.com/kagamir/rustdesk-ws/tree/v0.0.9) | 2026-12-23 | [fceea8f](https://github.com/kagamir/rustdesk-ws/commit/fceea8f8dbae2bc2d91f31ea3660ec683e252543) 桌面客户端、Windows 便携版、`hbbs` 和 `hbbr` 的 `--version` 与「关于」页面使用相同的版本格式。保留各自的上游版本，协议和安装包的内部版本号保持不变。 |
| [v0.0.9](https://github.com/kagamir/rustdesk-ws/tree/v0.0.9) | 2026-12-23 | [e97af08](https://github.com/kagamir/rustdesk-ws/commit/e97af0856c19b28152ea49c7d8476f9c4f447fc5) 桌面端和移动端的「设置 → 关于」以 `上游版本号-本项目版本号` 显示版本。没有构建标签时，项目版本显示为 `dev`。 |
| [v0.0.8](https://github.com/kagamir/rustdesk-ws/tree/v0.0.8) | 2026-12-23 | [b308129](https://github.com/kagamir/rustdesk-ws/commit/b30812982e888ac881805508a1e43d7a4ec07e90) 调整 macOS 本地签名，修复系统拒绝加载 FlutterMacOS 框架导致的启动崩溃。 |
| [v0.0.8](https://github.com/kagamir/rustdesk-ws/tree/v0.0.8) | 2026-12-22 | [5c7eab0](https://github.com/kagamir/rustdesk-ws/commit/5c7eab0488ccaf9d8fb1c074ebaff7444ec808f7) 限制 Android 构建的 Gradle 并发数，遇到 Maven Central 限流时延迟重试。 |
| [v0.0.7](https://github.com/kagamir/rustdesk-ws/tree/v0.0.7) | 2026-12-22 | [813b749](https://github.com/kagamir/rustdesk-ws/commit/813b7499d5e3f944778eec6f12449b3a26a5f4c6) 在 Intel Mac 上交叉编译 Apple Silicon 客户端，检查应用和 FFmpeg 的目标架构。 |
| [v0.0.6](https://github.com/kagamir/rustdesk-ws/tree/v0.0.6) | 2026-12-22 | [70e3fa2](https://github.com/kagamir/rustdesk-ws/commit/70e3fa2f0ee68d51980c49e3f4c03d45e24bb2cb) macOS 发布目标改为仅提供 Apple Silicon（ARM64）DMG。 |
| [v0.0.5](https://github.com/kagamir/rustdesk-ws/tree/v0.0.5) | 2026-12-22 | [1133bb8](https://github.com/kagamir/rustdesk-ws/commit/1133bb85211d53fa3cc333837db7acc8068dd032) 固定 WSS 脚本和补丁的 LF 换行符，修复 Windows 检出后补丁无法应用的问题。 |
| [v0.0.4](https://github.com/kagamir/rustdesk-ws/tree/v0.0.4) | 2026-12-21 | [42ee727](https://github.com/kagamir/rustdesk-ws/commit/42ee7276bcf325fa0c9a1ccaee6cfef3db1103a0) 增加强制中继和 WSS 证书指纹选项，默认关闭局域网发现。[8f47eea](https://github.com/kagamir/rustdesk-ws/commit/8f47eeaa70901ee648b839071ec1c7e9bc8f0ee4) 所有传输模式均要求自建服务，移除客户端和 `hbbs` 的上游更新检查。 |
| [v0.0.3](https://github.com/kagamir/rustdesk-ws/tree/v0.0.3) | 2026-12-21 | [6a1d30b](https://github.com/kagamir/rustdesk-ws/commit/6a1d30b5c2d601a7fbbcf3ab84ca4b04f77127cd) 创建 macOS 磁盘映像时遇到资源占用会重试，打包后校验 DMG。 |
| [v0.0.2](https://github.com/kagamir/rustdesk-ws/tree/v0.0.2) | 2026-12-21 | [10c683f](https://github.com/kagamir/rustdesk-ws/commit/10c683fd12945552f3f200e7d7dea5c810dbf358) 补齐 Windows 构建所需的 unzip 和 macOS ARM64 构建所需的 NASM。 |
| [v0.0.1](https://github.com/kagamir/rustdesk-ws/tree/v0.0.1) | 2026-12-21 | [ea6c67e](https://github.com/kagamir/rustdesk-ws/commit/ea6c67ea1ac074d6ebe17a6395aeaf1af69c8eb3) 为自建服务增加 WSS 注册、在线查询、连接协商和加密中继，提供 Caddy 配置与联调测试。[5e94186](https://github.com/kagamir/rustdesk-ws/commit/5e9418667e6f5068d8532211e9a70e7569ce68d9) 支持自定义 WSS 端口。[c2007b4](https://github.com/kagamir/rustdesk-ws/commit/c2007b4ce8adb5620d90069c11803dd259ebd5f8) 改为按 Git 标签构建客户端、服务端和多架构容器镜像。 |

## 获取对应版本的源码

请按所用安装包或镜像的 Git 标签选择源码。开发构建请使用构建时的完整提交号。`hbb_common` 是 Git 子模块，服务端源码由脚本另行检出，仅下载 GitHub 自动生成的源码压缩包会缺少这些内容。

以下命令以 `v0.0.11` 为例。在空目录中运行，其他版本只需替换 `rev` 的值。

```sh
(
    set -eu
    rev=v0.0.11
    git init rustdesk-ws
    cd rustdesk-ws
    git remote add origin https://github.com/kagamir/rustdesk-ws.git
    git fetch --depth=1 origin "$rev"
    git checkout --detach FETCH_HEAD
    git submodule update --init --recursive --depth=1
    if test -f wss/prepare-client.sh; then
        bash wss/prepare-client.sh
    fi
    bash wss/prepare-server.sh
)
```

执行后，客户端源码位于 `rustdesk-ws/`，服务端源码位于 `rustdesk-ws/target/wss-server/`。命令会自动应用相应版本的补丁。构建步骤和工具版本请查看所选提交中的 [`.github/workflows/release.yml`](.github/workflows/release.yml) 和 [`wss/README.md`](wss/README.md)。
