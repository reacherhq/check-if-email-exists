use reacher_backend::config::BackendConfig;
use reacher_backend::http::run_warp_server;
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

async fn connect(addr: SocketAddr) -> TcpStream {
	for _ in 0..50 {
		if let Ok(stream) = TcpStream::connect(addr).await {
			return stream;
		}
		sleep(Duration::from_millis(20)).await;
	}
	panic!("server did not start");
}

#[tokio::test]
async fn test_pending_request_is_finished_on_shutdown() {
	// Let the OS pick a free port.
	let addr = TcpListener::bind("127.0.0.1:0")
		.unwrap()
		.local_addr()
		.unwrap();
	let mut config = BackendConfig::empty();
	config.http_host = addr.ip().to_string();
	config.http_port = addr.port();

	let (shutdown, on_shutdown) = oneshot::channel::<()>();
	let server = tokio::spawn(run_warp_server(Arc::new(config), async {
		let _ = on_shutdown.await;
	}));

	// Send a request, but hold back its body.
	let body = r#"{"to_email": "foo@bar"}"#;
	let mut stream = connect(addr).await;
	let headers = format!(
		"POST /v0/check_email HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n",
		body.len()
	);
	stream.write_all(headers.as_bytes()).await.unwrap();
	sleep(Duration::from_millis(100)).await;

	shutdown.send(()).unwrap();
	sleep(Duration::from_millis(100)).await;
	assert!(!server.is_finished(), "server didn't wait for the request");
	assert!(
		TcpStream::connect(addr).await.is_err(),
		"server still accepts connections"
	);

	// The pending request still gets its response, then the server stops.
	stream.write_all(body.as_bytes()).await.unwrap();
	let mut response = String::new();
	stream.read_to_string(&mut response).await.unwrap();
	assert!(response.starts_with("HTTP/1.1 200 OK"), "{}", response);

	timeout(Duration::from_secs(5), server)
		.await
		.expect("server didn't stop")
		.unwrap()
		.unwrap();
}
