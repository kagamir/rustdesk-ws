# 自建 RustDesk WSS 中继

在两端使用本仓库构建的原生客户端，通过同一个域名或 IP 地址访问 [Caddy](#caddy) 或 [Nginx](#nginx)。公网只需放行一个 WSS 端口，默认 TCP 443。设备按 ID 连接，双方都可以在 NAT 后面。无人值守仍需在被控端安装服务并配置访问权限和密码。

| 公网入口 | 仅本机监听的后端 | 用途 |
| --- | --- | --- |
| `wss://rd.example.com/ws/id` | `127.0.0.1:21118` | 设备注册、心跳、在线查询、连接协商 |
| `wss://rd.example.com/ws/relay` | `127.0.0.1:21119` | 双向中继 |

## 下载与自动发布

推送 Git 标签会运行[本项目的发布工作流](../.github/workflows/release.yml)。普通分支提交、PR 和定时任务不会发布。所有客户端和服务端构建成功、WSS 联调通过后，工作流先向 GHCR 推送多架构镜像，再将下列文件和 `SHA256SUMS` 上传到 [GitHub Releases](https://github.com/kagamir/rustdesk-ws/releases)。重新运行同一标签会更新同名附件。

| 平台 | 产物 |
| --- | --- |
| Windows x64 | 便携 EXE，未做 Authenticode 签名 |
| macOS Apple Silicon（ARM64） | DMG，使用本地签名，未经 Apple 公证 |
| Linux x64 | DEB 客户端 |
| Android ARM64 | APK 客户端 |
| Linux amd64、arm64 | 各一份服务端 tar.gz，含 hbbs、hbbr、Caddyfile、rustdesk-ws.conf、说明和许可证 |

Android 默认使用本次构建的临时调试签名，后续构建无法直接覆盖安装。若需固定签名，请在首次正式打标签前设置四个 GitHub Actions Secrets，分别为 `ANDROID_SIGNING_KEY`（Base64 格式的密钥库）、`ANDROID_ALIAS`、`ANDROID_KEY_STORE_PASSWORD` 和 `ANDROID_KEY_PASSWORD`。只设置其中一部分会导致构建失败。

## 摄像头单向收听

两端都需使用支持此功能的客户端。被控端支持 Windows、macOS 和 Linux，主控端支持桌面版和 Android。

1. 在被控端的「设置 → 安全 → 权限」中允许查看摄像头和传输音频，再单独勾选「允许查看摄像头时免通话收听麦克风」。此项默认关闭，在「完全访问」模式下也需单独开启。启用后，所有通过身份验证且具有这两项权限的摄像头连接都可主动收听。系统若提示麦克风权限，请在被控端授权。
2. 在主控端打开「查看摄像头」，点击工具栏的耳朵图标收听被控端系统默认输入设备，再次点击停止。不会发起语音通话，也不会采集主控端的麦克风。若主控端已静音，在显示设置里取消「静音」后再开启。旧版被控端不显示此按钮。
3. 分享时被控端的连接管理器会显示「正在共享麦克风 · 停止」。点击可撤销本次连接的麦克风收听权限，摄像头画面保持连接。取消安全设置中的单独授权会停止所有摄像头收听。断线重连后需手动重新开启收听。

## Docker 部署

GHCR 镜像 `ghcr.io/kagamir/rustdesk-ws` 直接使用两份服务端压缩包里的程序。镜像标签与 Git 标签相同，形如 `v1.2.3` 或 `1.2.3` 的稳定版本还会更新 `latest`。不符合 Docker 格式的 Git 标签会转换为 `tag-` 加标签名 SHA-256 的前 16 位，实际镜像地址写入 Release 说明。

把下面的 `v1.2.3` 换成已发布的标签。在反向代理所在的 Linux 主机运行。两个容器共用数据目录，只把 WebSocket 后端映射到宿主机回环地址。

```sh
image=ghcr.io/kagamir/rustdesk-ws:v1.2.3
mkdir -p "$HOME/rustdesk-wss-data"
data="$HOME/rustdesk-wss-data"
docker run -d --name hbbs --restart unless-stopped \
  -v "$data:/data" -p 127.0.0.1:21118:21118 "$image" hbbs -k _
```

等 hbbs 生成密钥后，在同一终端执行。随后配置 [Caddy](#caddy) 或 [Nginx](#nginx)，客户端只使用输出的公钥。

```sh
docker exec hbbs cat /data/id_ed25519.pub
docker run -d --name hbbr --restart unless-stopped \
  -v "$data:/data" -p 127.0.0.1:21119:21119 "$image" hbbr -k _
```

## 构建服务端

从本仓库根目录运行。Linux 需安装 Git、稳定版 Rust、C/C++ 工具链、make、pkg-config 和 OpenSSL 开发包。

```sh
./wss/prepare-server.sh
cd target/wss-server
cargo build --locked --release --bin hbbs --bin hbbr
```

脚本检出 [rustdesk-server 691a45e](https://github.com/rustdesk/rustdesk-server/tree/691a45e851f68fd7144d5936990a7f7eab9278b4) 及其指定的子模块，应用[自建服务器限制](self-hosted.patch)和 [hbbs.patch](hbbs.patch) 并加入 [ws_registration.rs](ws_registration.rs)。原版 hbbs 会对 WebSocket 设备注册返回 `NOT_SUPPORT`。hbbr 直接复用该版本的 WebSocket 中继。脚本不会覆盖现有目录，重复构建用同一份源码运行 Cargo，重新准备可传入新的目标目录。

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

## Nginx

将域名解析到服务器，把 [rustdesk-ws.conf](rustdesk-ws.conf) 放入 Nginx 的 `/etc/nginx/conf.d/` 目录。主配置的 `http` 块需包含 `include /etc/nginx/conf.d/*.conf;`。将 `server_name`、证书链和私钥路径改成实际值。使用[自签名证书](#自签名证书)时，还需在两端填写证书指纹。

示例使用独立域名，其他路径返回 404。与已有 HTTPS 站点共用域名时，只把 `location = /ws/id` 和 `location = /ws/relay` 两个块复制到已有的 `server` 块。若公网改用 8443，将监听指令改为 `listen 8443 ssl;`，客户端 ID 服务器填 `rd.example.com:8443`，后端端口保持不变。

示例假定 Nginx 直接接收客户端连接，并能通过本机回环地址访问 hbbs 和 hbbr。后端信任来源 IP 请求头，因此示例用 `$remote_addr` 覆盖 `X-Real-IP` 和 `X-Forwarded-For`。请勿向公网开放 21115–21119。

在宿主机上检查配置并重载正在运行的 Nginx。

```sh
sudo nginx -t && sudo nginx -s reload
```

如果 Nginx 也运行在 Docker 桥接网络中，容器内的 `127.0.0.1` 指向 Nginx 自身。将三个容器加入同一个自定义网络，两个 `proxy_pass` 地址分别改为 `http://hbbs:21118` 和 `http://hbbr:21119`，可省略上面两个后端的 `-p` 映射。将配置和证书挂载到容器内对应路径后执行以下命令（假设容器名为 `nginx`）。

```sh
docker exec nginx nginx -t && docker exec nginx nginx -s reload
```

## 两端客户端

按仓库原有 [客户端构建说明](../README.md#raw-steps-to-build) 构建本分支，初始化 `libs/hbb_common` 子模块后执行 `bash wss/prepare-client.sh`。此脚本对客户端子模块应用[自建服务器限制](self-hosted.patch)和 [WebSocket 连接补丁](hbb_common.patch)，可以重复执行，发布工作流已包含这一步。桌面和移动原生客户端在「设置 → 网络」中使用以下配置。

| 选项 | 值 |
| --- | --- |
| ID 服务器 | 域名或 IP，例如 `rd.example.com`、`192.0.2.10`、`192.0.2.10:8443` 或 `[2001:db8::10]:8443` |
| 中继服务器 | 留空，复用 ID 服务器地址和 WSS 端口。也可单独填写域名或 IP 和端口 |
| API 服务器 | 留空，开源服务端无需 HTTP API |
| Key | 上一步读取的服务器公钥 |
| 使用 WebSocket | 开启 |
| 强制流量中继 | 默认关闭，开启后远程桌面、文件传输、端口转发、RDP、终端和摄像头都必须走中继 |
| TLS 证书指纹 | 默认留空，使用自签名证书时填写服务器叶证书的 SHA-256 指纹 |
| 允许回退到不安全的 TLS 连接 | 关闭，开启时私有 WSS 会拒绝连接 |

两端都填相同的 ID 服务器，无需输入 `wss://` 或路径。端口默认为 443，可指定 1–65535。IPv6 带端口时用方括号括住地址。例如填 `192.0.2.10:8443`，注册、心跳和在线查询走 `wss://192.0.2.10:8443/ws/id`，中继走 `wss://192.0.2.10:8443/ws/relay`。

使用 IP 时，证书的使用者可选名称（SAN）必须包含对应的 IP 地址条目，例如 `IP:192.0.2.10`。仅有域名或把 IP 写在 DNS 条目中均无法通过校验。若 Nginx 在同一端口托管多个站点，确保未提供域名 SNI 时也会返回这张证书。

旧版 `RustDesk2.toml` 的 `[options]` 中若已设置 `websocket-port`，这个值仍会优先用于本机配置的服务器。要直接使用界面中填写的端口，请移除该覆盖项。

### 服务自动重连

被控端启动时会立即尝试注册。域名暂时解析失败、连接失败或断线后，服务会按 1、2、4、8、10 秒的间隔重试，此后每 10 秒继续尝试，不限次数。等待时间从每次尝试结束时算起。注册成功后，下次断线从 1 秒重新开始。手动停止服务会中断重试。

每次重连都使用当前配置的 ID 服务器地址。使用域名时，由系统或配置的代理重新解析，DNS 缓存和 TTL 仍然生效。WSS 收到心跳但约 15 秒内未收到注册确认时，也会重新建连。此机制恢复设备在线注册，已中断的远控、终端或转发会话需要重新连接。

### 网络范围

本项目的原生客户端和服务端只使用自建服务。无论 WebSocket 是否开启，未配置 ID 服务器时都不会注册，也不会读取历史缓存或服务器下发的地址作为备用 ID 服务器。客户端拒绝 `@public`、`rustdesk.com` 及其子域名。这项检查也适用于手填的 ID、中继、API 和代理地址，以及 HTTP 重定向。hbbs 会在解析服务器地址前执行相同检查。

客户端和 hbbs 不再检查或下载上游更新。升级时请从[本项目发布页](https://github.com/kagamir/rustdesk-ws/releases)手动下载安装包。

开启 WebSocket 后，按 ID 连接使用 WSS 中继。关闭后使用原生协议，未填写 API 地址时仍可根据自建 ID 服务器推导自建 API 地址。域名检查无法判断任意 IP、DNS 别名或第三方代理最终转发到哪台服务器。仓库外的 Web 会话引擎不受本项目控制。

局域网发现与被控端的直接 IP 访问默认关闭。需要局域网发现时，在安全设置中取消「拒绝局域网发现」。开启「强制流量中继」后，控制端和被控端都禁止 IP 或域名直连、局域网发现、网络唤醒、TCP 和 UDP 打洞、IPv6 P2P 及 WebRTC。中继失败会返回连接错误，不会回退直连。设备注册和在线查询继续通过 ID 服务器，显式配置的自建 HTTP API 仍独立访问。

同时开启「使用 WebSocket」和「强制流量中继」时，所有原生会话都必须经 WSS 中继。请先配置本机 ID 服务器，即使输入跨服务器 ID 也需要此配置。关闭 WebSocket 时仍可使用原生 TCP 中继。切换设置后，不符合要求的会话会在下一次状态检查时断开，需要重新连接。新转发请求不能复用不符合要求的旧隧道。

普通端口转发和多路复用转发遵循相同规则。中继覆盖两台 RustDesk 设备之间的链路。被控端仍需通过 TCP 访问指定服务。若服务就在被控机上，可将目标填为 `127.0.0.1`，这段连接只经过本机回环接口。

### 自签名证书

在可信的服务器上读取 WSS 入口实际使用的叶证书，复制等号右侧的指纹并通过可信渠道交给两端。支持 64 位十六进制，字节之间可带冒号，大小写均可。

```sh
openssl x509 -in server.crt -noout -fingerprint -sha256
```

指纹为空时仍校验常规证书链和服务器地址，不接受未受信的自签名证书。填写后只信任该证书，仍检查域名或 IP 是否与证书 SAN 匹配、证书有效期和 TLS 握手签名。指纹用于注册、在线查询、连接协商与中继，两个入口需要出示同一张证书。证书续签后需要更新指纹，不能用 RustDesk 的 `id_ed25519.pub` 代替。HTTP API 和代理服务器的证书不使用该指纹。

Caddy 或 Nginx 终止 TLS。RustDesk 自身的会话加密、身份校验、桌面编码、键鼠和文件传输协议保持原样。网络观察者仍可看到目标地址、流量大小与时间分布。

### Linux

遇到 Wayland 登录界面无法控制或屏幕采集不可用时，请在被控机上选择 X11 会话。登录界面和用户桌面的显示协议可能不同，需分别检查。

### macOS

在被控机的「系统设置 → 隐私与安全性」中为客户端开启屏幕录制、辅助功能和输入监控权限。系统提示重新打开应用时，退出后重新启动客户端。

## 本地验证

在仓库根目录运行，需 Linux、Caddy 2、OpenSSL、curl 和 Python 3。测试使用独立临时目录、临时 CA 和本机端口 31115–31119、34443–34444，不安装系统根证书。调试版可将二进制目录作为脚本参数传入。

```sh
git submodule update --init libs/hbb_common
bash wss/prepare-client.sh
cargo test --locked -p base --lib
(cd target/wss-server && cargo test --locked -p hbbs)
./wss/smoke.sh
```

测试通过原生 Rust 传输层连接真实的 Caddy、hbbs 和 hbbr，覆盖可信和自签名证书、指纹错误和清空、注册冲突、重连、心跳和过期、在线查询、签名验证、中继重试及加密数据往返。测试未启动图形界面。

已配置 Linux 客户端编译依赖时，可以通过本地代理验证两种传输模式的服务器限制、官方域名重定向和已建立的直连。以下用例会改动进程内的配置，需分开执行。

```sh
cargo test --locked --lib --features linux-pkg-config -- --ignored --exact common::tests::no_transport_dials_the_official_services
cargo test --locked --lib --features linux-pkg-config -- --ignored --exact port_forward::login_tests::relay_policy_cuts_off_direct_forwarding_and_blocks_new_dials
cargo test --locked --lib --features linux-pkg-config -- --ignored --exact port_forward::login_tests::relay_policy_rechecks_open_tunnels_before_reuse
```
