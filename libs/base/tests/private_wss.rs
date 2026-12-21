// Run with wss/smoke.sh. Both the client settings and the server DB are disposable.
use base::{config::keys::*, wss};
use hbb_common::{
    base64::{engine::general_purpose::STANDARD, Engine},
    config::OVERWRITE_SETTINGS,
    protobuf::Message,
    rendezvous_proto::{register_pk_response::Result as Registration, *},
    sodiumoxide::crypto::{secretbox, sign},
    Stream,
};
use tokio::time::{sleep, Duration};

const ID: &str = "123456789";
const SERVER: &str = "localhost:34443";
const RELAY: &str = "localhost:21117";

fn configure() {
    let mut options = OVERWRITE_SETTINGS.write().unwrap();
    for (key, value) in [
        (OPTION_ALLOW_WEBSOCKET, "Y"),
        (OPTION_CUSTOM_RENDEZVOUS_SERVER, SERVER),
        (OPTION_API_SERVER, ""),
        (OPTION_WEBSOCKET_PORT, ""),
        (OPTION_ALLOW_INSECURE_TLS_FALLBACK, "N"),
    ] {
        options.insert(key.into(), value.into());
    }
}

async fn open(target: &str) -> Stream {
    let stream = wss::connect_tcp(target, 5_000).await.unwrap();
    assert!(matches!(stream, Stream::WebSocket(_)));
    stream
}

async fn receive(stream: &mut Stream) -> RendezvousMessage {
    let data = stream.next_timeout(5_000).await.unwrap().unwrap();
    RendezvousMessage::parse_from_bytes(&data).unwrap()
}

async fn register(id: &str, pk: &[u8], uuid: u8, expected: Registration) -> Stream {
    let mut stream = open(SERVER).await;
    let mut msg = RendezvousMessage::new();
    msg.set_register_pk(RegisterPk {
        id: id.into(),
        pk: pk.to_vec().into(),
        uuid: vec![uuid; 16].into(),
        ..Default::default()
    });
    stream.send(&msg).await.unwrap();
    let response = receive(&mut stream).await;
    assert!(response.has_register_pk_response());
    assert_eq!(
        response.register_pk_response().result.enum_value(),
        Ok(expected)
    );
    stream
}

async fn online() -> u8 {
    let mut socket = open(SERVER).await;
    let mut msg = RendezvousMessage::new();
    msg.set_online_request(OnlineRequest {
        peers: vec!["no-echo".into(), ID.into()],
        ..Default::default()
    });
    socket.send(&msg).await.unwrap();
    let reply = receive(&mut socket).await;
    assert!(reply.has_online_response());
    reply.online_response().states[0]
}

#[tokio::test]
#[ignore = "requires the isolated Caddy fixture in wss/smoke.sh"]
async fn untrusted_certificate() {
    configure();
    assert!(wss::connect_tcp(SERVER, 5_000).await.is_err());
    assert!(wss::connect_relay(RELAY, 5_000).await.is_err());
}

#[tokio::test]
#[ignore = "requires the isolated Caddy fixture in wss/smoke.sh"]
async fn private_session() {
    configure();
    OVERWRITE_SETTINGS
        .write()
        .unwrap()
        .insert(OPTION_ALLOW_INSECURE_TLS_FALLBACK.into(), "Y".into());
    assert!(wss::connect_tcp(SERVER, 5000).await.is_err());
    configure();
    let key = std::env::var("TEST_HBBS_KEY").unwrap();
    let server_pk = sign::PublicKey::from_slice(&STANDARD.decode(&key).unwrap()).unwrap();
    let pk = sign::gen_keypair().0;
    let _silent = register("no-echo", &pk.0, 3, Registration::OK).await;
    let old = register(ID, &pk.0, 1, Registration::OK).await;
    let mut host = register(ID, &pk.0, 1, Registration::OK).await;
    drop(old);
    register(ID, &pk.0, 2, Registration::UUID_MISMATCH).await;
    assert_eq!(online().await, 0xc0);
    // Stay online past the server's original 30-second registration timeout.
    for _ in 0..3 {
        assert!(host.next_timeout(15_000).await.unwrap().unwrap().is_empty());
        host.send_bytes(Default::default()).await.unwrap();
    }
    assert_eq!(online().await, 0x40);
    let mut denied = open(SERVER).await;
    let mut invalid = RendezvousMessage::new();
    invalid.set_punch_hole_request(PunchHoleRequest {
        id: ID.into(),
        ..Default::default()
    });
    denied.send(&invalid).await.unwrap();
    assert_eq!(
        receive(&mut denied)
            .await
            .punch_hole_response()
            .failure
            .enum_value(),
        Ok(punch_hole_response::Failure::LICENSE_MISMATCH)
    );
    let mut controller = open(SERVER).await;
    let mut msg = RendezvousMessage::new();
    msg.set_punch_hole_request(PunchHoleRequest {
        id: ID.into(),
        licence_key: key.clone(),
        ..Default::default()
    });
    controller.send(&msg).await.unwrap();
    let punch = receive(&mut host).await;
    assert!(punch.punch_hole().force_relay);
    let mut response = RelayResponse {
        socket_addr: punch.punch_hole().socket_addr.clone(),
        relay_server: RELAY.into(),
        uuid: "private-wss-test".into(),
        version: "1.5.5".into(),
        ..Default::default()
    };
    response.set_id(ID.into());
    msg.set_relay_response(response);
    open(SERVER).await.send(&msg).await.unwrap();
    let reply = receive(&mut controller).await;
    let relay = reply.relay_response();
    assert_eq!(relay.relay_server, RELAY);
    let signed = sign::verify(relay.pk(), &server_pk).unwrap();
    let peer = IdPk::parse_from_bytes(&signed).unwrap();
    assert_eq!(peer.id, ID);
    assert_eq!(&peer.pk[..], &pk.0);

    msg.set_request_relay(RequestRelay {
        uuid: relay.uuid.clone(),
        licence_key: key,
        ..Default::default()
    });
    let mut a = wss::connect_relay(RELAY, 5_000).await.unwrap();
    let mut b = wss::connect_relay(RELAY, 5_000).await.unwrap();
    a.send(&msg).await.unwrap();
    b.send(&msg).await.unwrap();
    let encryption_key = secretbox::gen_key();
    a.set_key(encryption_key.clone());
    b.set_key(encryption_key);
    let payload = vec![42; 128 * 1024];
    a.send_raw(payload.clone()).await.unwrap();
    assert_eq!(b.next_timeout(5000).await.unwrap().unwrap()[..], payload);
    b.send_raw(b"reply".to_vec()).await.unwrap();
    assert_eq!(&a.next_timeout(5000).await.unwrap().unwrap()[..], b"reply");

    // The controller's explicit relay retry also reaches the registered socket.
    let mut retry = open(SERVER).await;
    msg.set_request_relay(RequestRelay {
        id: ID.into(),
        uuid: "second-relay".into(),
        relay_server: RELAY.into(),
        secure: true,
        ..Default::default()
    });
    retry.send(&msg).await.unwrap();
    let forwarded = receive(&mut host).await;
    assert_eq!(forwarded.request_relay().uuid, "second-relay");
    msg.set_relay_response(RelayResponse {
        socket_addr: forwarded.request_relay().socket_addr.clone(),
        ..Default::default()
    });
    open(SERVER).await.send(&msg).await.unwrap();
    assert!(receive(&mut retry).await.has_relay_response());

    drop(host);
    for _ in 0..20 {
        if online().await == 0 {
            return;
        }
        sleep(Duration::from_millis(100)).await;
    }
    panic!("host still online after disconnect");
}

#[tokio::test]
#[ignore = "requires the isolated Caddy fixture in wss/smoke.sh"]
async fn pinned_certificate() {
    configure();
    let pin = std::env::var("TEST_WSS_PIN").unwrap();
    let set_pin = |value: &str| {
        OVERWRITE_SETTINGS
            .write()
            .unwrap()
            .insert(OPTION_WSS_CERT_FINGERPRINT.into(), value.into());
    };
    let port = std::env::var("TEST_WSS_PORT").unwrap();
    OVERWRITE_SETTINGS
        .write()
        .unwrap()
        .insert(OPTION_WEBSOCKET_PORT.into(), port.clone());
    let trusted = port == "34443";
    assert_eq!(wss::connect_tcp(SERVER, 5_000).await.is_ok(), trusted);
    for invalid in ["not-a-pin", &"00".repeat(32)] {
        set_pin(invalid);
        assert!(wss::connect_tcp(SERVER, 5_000).await.is_err());
        assert!(wss::connect_relay(RELAY, 5_000).await.is_err());
    }
    set_pin(&pin);
    let id = open(SERVER).await;
    let relay = wss::connect_relay(RELAY, 5_000).await.unwrap();
    assert!(matches!(relay, Stream::WebSocket(_)));
    drop((id, relay));
    // A pinned connection must not leak its trust into the ordinary TLS cache.
    set_pin("");
    assert_eq!(wss::connect_relay(RELAY, 5_000).await.is_ok(), trusted);
}
