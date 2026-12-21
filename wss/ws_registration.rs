use super::*;
use hbb_common::{futures_util::stream::SplitStream, tokio::sync::oneshot};
use register_pk_response::Result as RegisterResult;
use tokio_tungstenite::WebSocketStream;
use tungstenite::Message as Frame;

const HEARTBEAT_SECS: i32 = 10;
const WRITE_TIMEOUT: u64 = 5_000;

#[derive(Debug)]
pub(super) struct Registration {
    request: RegisterPk,
    addr: SocketAddr,
    route: WsRoute,
    reply: oneshot::Sender<RegisterResult>,
}

impl RendezvousServer {
    pub(super) async fn register_ws(&mut self, reg: Registration) {
        if reg.reply.is_closed() {
            return;
        }
        let result = self
            .register_pk(reg.request, reg.addr, Some(reg.route))
            .await;
        let _ = reg.reply.send(result);
    }

    // Both transports enter here on the main loop, so the UUID check and
    // subsequent database update cannot race another registration.
    pub(super) async fn register_pk(
        &mut self,
        rk: RegisterPk,
        addr: SocketAddr,
        ws: Option<WsRoute>,
    ) -> RegisterResult {
        let id = rk.id;
        let ip = addr.ip().to_string();
        if id.len() < 6 || id.len() > MAX_PEER_ID_LEN {
            return UUID_MISMATCH;
        } else if !self.check_ip_blocker(&ip, &id).await {
            return TOO_FREQUENT;
        }
        let peer = self.pm.get_or(&id).await;
        let (changed, ip_changed) = {
            let mut p = peer.write().await;
            let known = !p.uuid.is_empty();
            let ip_changed = known && p.info.ip != ip;
            if (known && p.uuid != rk.uuid) || (ip_changed && p.pk != rk.pk) {
                return UUID_MISMATCH;
            }
            if p.reg_pk.1.elapsed().as_secs() > 6 {
                p.reg_pk.0 = 0;
            } else if p.reg_pk.0 > 2 {
                return TOO_FREQUENT;
            }
            p.reg_pk.0 += 1;
            p.reg_pk.1 = Instant::now();
            (!known || p.pk != rk.pk || ip_changed, ip_changed)
        };
        if ip_changed {
            let mut lock = IP_CHANGES.lock().await;
            if let Some((tm, ips)) = lock.get_mut(&id) {
                if tm.elapsed().as_secs() > IP_CHANGE_DUR {
                    *tm = Instant::now();
                    ips.clear();
                    ips.insert(ip.clone(), 1);
                } else if let Some(v) = ips.get_mut(&ip) {
                    *v += 1;
                } else {
                    ips.insert(ip.clone(), 1);
                }
            } else {
                lock.insert(
                    id.clone(),
                    (Instant::now(), HashMap::from([(ip.clone(), 1)])),
                );
            }
        }
        if changed {
            return self
                .pm
                .update_pk(id, peer, addr, rk.uuid, rk.pk, ip, ws)
                .await;
        }
        let mut peer = peer.write().await;
        if ws.is_some() || peer.ws.is_some() {
            peer.ws = ws;
            peer.socket_addr = addr;
            peer.last_reg_time = Instant::now();
        }
        RegisterResult::OK
    }

    pub(super) async fn forward_to_peer(
        &self,
        peer: &LockPeer,
        msg: RendezvousMessage,
    ) -> ResultType<()> {
        let peer = peer.read().await;
        if peer.last_reg_time.elapsed().as_millis() as i64 >= REG_TIMEOUT {
            bail!("Peer offline");
        }
        if let Some(route) = &peer.ws {
            // Never send to the reverse proxy's ephemeral port over UDP.
            if route.try_send(msg).is_err() {
                bail!("WebSocket registration busy or closed");
            }
        } else {
            self.tx.send(Data::Msg(msg.into(), peer.socket_addr))?;
        }
        Ok(())
    }

    pub(super) async fn serve_registration(
        &self,
        request: RegisterPk,
        addr: SocketAddr,
        mut writer: WsSink,
        mut reader: SplitStream<WebSocketStream<TcpStream>>,
    ) -> ResultType<()> {
        let id = request.id.clone();
        let (route, mut messages) = mpsc::channel(16);
        let result = if !request.old_id.is_empty() {
            RegisterResult::NOT_SUPPORT
        } else if request.uuid.is_empty()
            || request.uuid.len() > 256
            || request.pk.len() != sign::PUBLICKEYBYTES
        {
            RegisterResult::INVALID_ID_FORMAT
        } else {
            let (reply, response) = oneshot::channel();
            self.tx.send(Data::RegisterWs(Box::new(Registration {
                request,
                addr,
                route: route.clone(),
                reply,
            })))?;
            response.await?
        };
        let mut reply = RendezvousMessage::new();
        reply.set_register_pk_response(RegisterPkResponse {
            result: result.into(),
            keep_alive: HEARTBEAT_SECS,
            ..Default::default()
        });
        let send = Frame::Binary(reply.write_to_bytes()?.into());
        if result != RegisterResult::OK {
            timeout(WRITE_TIMEOUT, writer.send(send)).await??;
            return Ok(());
        }
        let Some(peer) = self.pm.get_in_memory(&id).await else {
            bail!("Missing registered peer");
        };
        let owns_route = |p: &Peer| p.ws.as_ref().is_some_and(|tx| tx.same_channel(&route));
        let session: ResultType<()> = async {
            timeout(WRITE_TIMEOUT, writer.send(send)).await??;
            let mut timer = interval(Duration::from_secs(HEARTBEAT_SECS as u64));
            timer.tick().await;
            loop {
                let frame = tokio::select! {
                    _ = timer.tick() => {
                        let p = peer.read().await;
                        if !owns_route(&p) || p.last_reg_time.elapsed().as_millis() as i64 >= REG_TIMEOUT {
                            break;
                        }
                        // Native clients echo an empty binary message, not a protocol Ping.
                        Frame::Binary(Bytes::new())
                    }
                    Some(msg) = messages.recv() => Frame::Binary(msg.write_to_bytes()?.into()),
                    incoming = reader.next() => match incoming {
                        Some(Ok(Frame::Binary(data))) if data.is_empty() => {
                            let mut p = peer.write().await;
                            if !owns_route(&p) { break; }
                            p.last_reg_time = Instant::now();
                            continue;
                        }
                        Some(Ok(Frame::Ping(_) | Frame::Pong(_))) => continue,
                        Some(Err(e)) => return Err(e.into()),
                        _ => break,
                    }
                };
                timeout(WRITE_TIMEOUT, writer.send(frame)).await??;
            }
            Ok(())
        }.await;
        // A reconnect may already own this ID by the time the old socket closes.
        let mut p = peer.write().await;
        if owns_route(&p) {
            p.ws = None;
            p.last_reg_time = get_expired_time();
        }
        session
    }
}
