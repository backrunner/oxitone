use super::*;

#[test]
fn closed_peer_keeps_its_final_response_readable_under_the_original_deadline() {
    let (parent, mut peer) = UnixStream::pair().unwrap();
    codec::write_json(&mut peer, &serde_json::json!({"error":"rejected"})).unwrap();
    drop(peer);
    let mut socket = TimedSocket {
        stream: parent,
        deadline: Instant::now() + Duration::from_secs(1),
    };
    assert_eq!(
        codec::read_json(&mut socket).unwrap(),
        serde_json::json!({"error":"rejected"})
    );
    let mut byte = [0; 1];
    assert_eq!(socket.read(&mut byte).unwrap(), 0);
    socket.deadline = Instant::now() - Duration::from_millis(1);
    assert_eq!(
        socket.read(&mut byte).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
}
