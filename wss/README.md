# 自建 RustDesk WSS 中继

在两端使用本仓库构建的原生客户端，通过同一个域名访问 Caddy。公网只需放行一个 WSS 端口，默认 TCP 443。设备按 ID 连接，双方都可以在 NAT 后面。无人值守仍需在被控端安装服务并配置访问权限和密码。

| 公网入口 | 仅本机监听的后端 | 用途 |
| --- | --- | --- |
| `wss://rd.example.com/ws/id` | `127.0.0.1:21118` | 设备注册、心跳、在线查询、连接协商 |
| `wss://rd.example.com/ws/relay` | `127.0.0.1:21119` | 双向中继 |

## 构建服务端

从本仓库根目录运行。Linux 需安装 Git、稳定版 Rust、C/C++ 工具链、make、pkg-config 和 OpenSSL 开发包。

```sh
./wss/prepare-server.sh
cd target/wss-server
cargo build --locked --release --bin hbbs --bin hbbr
```

脚本检出 [rustdesk-server 691a45e](https://github.com/rustdesk/rustdesk-server/tree/691a45e851f68fd7144d5936990a7f7eab9278b4) 及其指定的子模块，应用 [hbbs.patch](hbbs.patch) 并加入 [ws_registration.rs](ws_registration.rs)。原版 hbbs 会对 WebSocket 设备注册返回 `NOT_SUPPORT`。hbbr 直接复用该版本的 WebSocket 中继。脚本不会覆盖现有目录，重复构建用同一份源码运行 Cargo，重新准备可传入新的目标目录。

## 启动

在上一步的服务端目录中执行。使用独立、持久化的数据目录。迁移已有服务器时先停机备份密钥和 SQLite 数据库，再复用原数据。

```sh
bin="$PWD/target/release"
umask 077
mkdir -p "$HOME/rustdesk-wss-data"
cd "$HOME/rustdesk-wss-data"
"$bin/hbbs" -b 127.0.0.1 -k _
```

等 hbbs 生成密钥后，在另一个终端从同一个服务端源码目录执行。两个进程共用工作目录，生产环境可由服务管理器分别托管。

```sh
bin="$PWD/target/release"
cd "$HOME/rustdesk-wss-data"
cat id_ed25519.pub
"$bin/hbbr" -b 127.0.0.1 -k _
```

客户端 Key 只填写 `id_ed25519.pub` 的内容。私钥 `id_ed25519` 和 `db_v2.sqlite3` 需保留在服务器。公钥用于校验服务器签名，不能充当远控密码。

## Caddy

域名解析到服务器，使用可信域名证书。在仓库根目录运行以下命令，或把 [Caddyfile](Caddyfile) 的站点块合入现有配置，并在 Caddy 服务环境里设置域名。已有站点共用域名时只合入两个 `handle` 块，保留原站点的默认处理逻辑。

```sh
export RUSTDESK_DOMAIN=rd.example.com  # 或 rd.example.com:8443
caddy validate --config wss/Caddyfile
caddy run --config wss/Caddyfile
```

使用自定义端口时，只改 Caddy 的公网监听端口和客户端 ID 服务器，保留两个后端端口。请确保域名证书能正常签发和续期。

示例假定 Caddy 与两个后端在同一主机和网络命名空间。Caddy 会覆盖 `X-Real-IP`，后端信任该头，请勿向公网开放 21115–21119。使用容器时可用 `HBBS_WS` 和 `HBBR_WS` 指向仅反代可访问的内部地址，并相应调整后端绑定。不要设置短于心跳间隔的代理超时。

## 两端客户端

按仓库原有 [客户端构建说明](../README.md#raw-steps-to-build) 构建本分支，初始化 `libs/hbb_common` 子模块。桌面和移动原生客户端在「设置 → 网络」中使用以下配置。

| 选项 | 值 |
| --- | --- |
| ID 服务器 | `rd.example.com` 或 `rd.example.com:8443` |
| 中继服务器 | 留空，复用 ID 域名和 WSS 端口 |
| API 服务器 | 留空，开源服务端无需 HTTP API |
| Key | 上一步读取的服务器公钥 |
| 使用 WebSocket | 开启 |
| 允许回退到不安全的 TLS 连接 | 关闭，开启时私有 WSS 会拒绝连接 |

两端都填相同的 ID 服务器，无需输入 `wss://` 或路径。支持 1–65535 的端口。例如填 `rd.example.com:8443`，注册、心跳和在线查询走 `wss://rd.example.com:8443/ws/id`，中继走 `wss://rd.example.com:8443/ws/relay`。使用独立中继域名时可在中继服务器填 `relay.example.com:9443`。

旧版 `RustDesk2.toml` 的 `[options]` 中若已设置 `websocket-port`，这个值仍会优先用于本机配置的服务器。要直接使用界面中填写的端口，请移除该覆盖项。

开启 WebSocket 并配置自建 ID 服务器后，按 ID 连接使用 WSS 中继，禁用 WebRTC 直连。已有私服若依赖明文 WS 或 IP 地址，需要改用域名和可信证书。关闭 WebSocket 后沿用原生连接方式。手动直连 IP、局域网发现、显式配置的 HTTP API 和第三方 Web 客户端不在此模式的范围内。原版开源服务端不提供的改 ID 功能仍不支持。

Caddy 终止 TLS。RustDesk 自身的会话加密、身份校验、桌面编码、键鼠和文件传输协议保持原样。网络观察者仍可看到目标地址、流量大小与时间分布。

## 本地验证

在仓库根目录运行，需 Linux、Caddy 2、curl 和 Python 3。测试使用独立临时目录、临时 CA 和本机端口 31115–31119、34443，不安装系统根证书。调试版可将二进制目录作为脚本参数传入。

```sh
git submodule update --init libs/hbb_common
cargo test --locked -p base --lib
(cd target/wss-server && cargo test --locked -p hbbs)
./wss/smoke.sh
```

测试通过原生 Rust 传输层连接真实的 Caddy、hbbs 和 hbbr，覆盖证书拒绝、注册冲突、重连、心跳和过期、在线查询、签名验证、中继重试及加密数据往返。测试未启动图形界面。
