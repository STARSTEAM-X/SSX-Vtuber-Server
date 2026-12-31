use serde_json::{Value, json};
use ssx_vtuber_server::budget::Budget;
use std::{
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

type Socket = WebSocket<TcpStream>;

fn start() -> u16 {
    start_with(Budget::endless())
}

fn start_with(budget: Budget) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || ssx_vtuber_server::serve(listener, "open".into(), budget));
    port
}

/// Says hello, and returns the first answer.
fn enter(port: u16, room: char, create: Option<&str>) -> (Socket, Value) {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let (mut s, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).unwrap();
    s.send(Message::text(json!({"room": room.to_string().repeat(64), "create": create}).to_string())).unwrap();
    let answer = text(&mut s);
    (s, answer)
}

fn text(s: &mut Socket) -> Value {
    loop {
        if let Message::Text(t) = s.read().unwrap() {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

fn binary(s: &mut Socket) -> Vec<u8> {
    loop {
        if let Message::Binary(b) = s.read().unwrap() {
            return b.to_vec();
        }
    }
}

fn say(s: &mut Socket, to: u32, keep: bool, body: &[u8]) {
    s.send(Message::binary([&to.to_le_bytes()[..], &[u8::from(keep)], body].concat())).unwrap();
}

fn id(v: &Value) -> u32 {
    v["you"].as_u64().unwrap_or_else(|| panic!("{v}")) as u32
}

#[test]
fn messages_stay_in_their_room() {
    let port = start();
    let (mut a, me) = enter(port, 'a', Some("open"));
    let (mut b, you) = enter(port, 'a', None);
    let (mut c, third) = enter(port, 'a', None);
    let (mut other, _) = enter(port, 'b', Some("open"));
    say(&mut a, 0, true, b"all");
    let from = id(&me).to_le_bytes();
    assert_eq!(binary(&mut b), [&from[..], b"all"].concat());
    assert_eq!(binary(&mut c), [&from[..], b"all"].concat());
    say(&mut a, id(&third), true, b"one");
    say(&mut a, 0, true, b"end");
    assert_eq!(binary(&mut b), [&from[..], b"end"].concat(), "not what was for another");
    assert_eq!(binary(&mut c), [&from[..], b"one"].concat());
    // The first that they hear is from others.
    say(&mut b, 0, true, b"back");
    assert_eq!(binary(&mut a), [&id(&you).to_le_bytes()[..], b"back"].concat());
    other.get_ref().set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    assert_eq!(text(&mut other)["here"].as_array().unwrap().len(), 1);
    assert!(other.read().is_err());
}

#[test]
fn not_everyone_gets_in() {
    let port = start();
    assert_eq!(enter(port, 'a', Some("guess")).1["error"], "password");
    assert_eq!(enter(port, 'a', None).1["error"], "none");
    assert_eq!(enter(port, 'x', Some("open")).1["error"], "bad");
}

#[test]
fn a_room_has_no_limit_of_its_own() {
    let port = start();
    let mut all: Vec<_> = (0..12).map(|i| enter(port, 'a', (i == 0).then_some("open"))).collect();
    all.iter().for_each(|p| assert!(id(&p.1) > 0));
    say(&mut all[0].0, 0, true, b"all");
    let from = id(&all[0].1).to_le_bytes();
    all[1..].iter_mut().for_each(|p| assert_eq!(binary(&mut p.0), [&from[..], b"all"].concat()));
}

#[test]
fn whoever_leaves_is_gone() {
    let port = start();
    let (mut a, me) = enter(port, 'a', Some("open"));
    let (b, you) = enter(port, 'a', None);
    assert_eq!(text(&mut a), json!({"here": [id(&me)]}));
    assert_eq!(text(&mut a), json!({"here": [id(&me), id(&you)]}));
    drop(b);
    assert_eq!(text(&mut a), json!({"here": [id(&me)]}));
    a.close(None).unwrap();
    let _ = a.read();
    drop(a);
    // Nothing is left of the room.
    let end = Instant::now() + Duration::from_secs(5);
    while enter(port, 'a', None).1["error"] != "none" {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
}


#[test]
fn last_person_can_rejoin_after_a_broken_connection() {
    let port = start();
    let (mut a, me) = enter(port, 'a', Some("open"));
    assert_eq!(text(&mut a), json!({"here": [id(&me)]}));
    a.get_ref().shutdown(std::net::Shutdown::Write).unwrap();
    let _ = a.read();
    drop(a);
    let (mut b, you) = enter(port, 'a', None);
    assert!(id(&you) > id(&me));
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        if text(&mut b) == json!({"here": [id(&you)]}) {
            break;
        }
        assert!(Instant::now() < end);
    }
}

#[test]
fn one_who_does_not_read_holds_nobody_up() {
    let port = start();
    let (mut a, _) = enter(port, 'a', Some("open"));
    let (_asleep, _) = enter(port, 'a', None);
    let (mut b, _) = enter(port, 'a', None);
    let start = Instant::now();
    let block = vec![7; 100_000];
    for _ in 0..200 {
        say(&mut a, 0, true, &block);
        assert_eq!(binary(&mut b).len(), block.len() + 4);
    }
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}

#[test]
fn nothing_is_sent_beyond_the_limit() {
    let file = std::env::temp_dir().join(format!("ssx-rooms-{}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let port = start_with(Budget::new(1_000_000, file.clone()).unwrap());
    let (mut a, _) = enter(port, 'a', Some("open"));
    let (mut b, _) = enter(port, 'a', None);
    let told = std::iter::repeat_with(|| text(&mut b)).find(|v| v["most"].is_u64()).unwrap();
    assert!(told["most"] == 1_000_000 && told["used"].as_u64().unwrap() > 0);
    let mut got = 0;
    for _ in 0..30 {
        if a.send(Message::binary([&[0, 0, 0, 0, 1][..], &[7; 100_000]].concat())).is_err() {
            break;
        }
        match b.read() {
            Ok(Message::Binary(d)) => got += d.len(),
            Ok(Message::Text(t)) if t.contains("limit") => break,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    assert!((800_000..1_200_000).contains(&got), "{got}");
    assert_eq!(enter(port, 'a', Some("open")).1["error"], "limit");
    std::fs::remove_file(&file).unwrap();
}
