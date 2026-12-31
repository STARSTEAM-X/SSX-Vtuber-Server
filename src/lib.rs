//! Passes messages between the people in a room. They are encrypted before they get here, nothing is kept, and
//! nothing about them is logged.
pub mod budget;

use budget::Budget;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    io::ErrorKind,
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tungstenite::{Bytes, Error, Message, WebSocket, protocol::WebSocketConfig};

const MOST_CONNECTIONS: usize = 64;
const LARGEST: usize = 1 << 20;
/// With so many bytes waiting, whatever may get lost is left out.
const BUSY: usize = 256 << 10;
/// With so many, the connection is given up.
const STUCK: usize = 8 << 20;
const PING: Duration = Duration::from_secs(20);
/// How often people are told what is left of the budget.
const TELL: Duration = Duration::from_secs(10);
const SILENT: Duration = Duration::from_secs(60);
const REJOIN: Duration = Duration::from_secs(60);

/// What waits to be sent to someone.
#[derive(Default)]
struct Waiting {
    messages: VecDeque<Message>,
    bytes: usize,
    stuck: bool,
}

type Person = Arc<Mutex<Waiting>>;

#[derive(Default)]
struct Rooms {
    /// The people in each room, by the numbers of their connections.
    rooms: BTreeMap<String, BTreeMap<u32, Person>>,
    empty_since: BTreeMap<String, Instant>,
    /// Never used twice, so nobody takes one for somebody who has left.
    last: u32,
}

type Shared = Arc<Mutex<Rooms>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn give(to: &Person, message: Message, keep: bool) {
    let mut w = lock(to);
    if w.stuck || (!keep && w.bytes > BUSY) {
        return;
    }
    w.bytes += message.len();
    w.messages.push_back(message);
    if w.bytes > STUCK {
        *w = Waiting { stuck: true, ..Waiting::default() };
    }
}

/// Tells everyone in a room who is there.
fn tell(people: &BTreeMap<u32, Person>) {
    let here = json!({"here": people.keys().collect::<Vec<_>>()}).to_string();
    people.values().for_each(|p| give(p, Message::text(here.clone()), true));
}

/// Works until the program ends.
pub fn serve(listener: TcpListener, password: String, budget: Budget) {
    let (rooms, count, password, budget) = (Shared::default(), Arc::new(AtomicUsize::new(0)), Arc::new(password), Arc::new(Mutex::new(budget)));
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        // One too many is dropped, which closes it.
        if count.fetch_add(1, Ordering::Relaxed) >= MOST_CONNECTIONS {
            count.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let (rooms, count, password, budget) = (rooms.clone(), count.clone(), password.clone(), budget.clone());
        std::thread::spawn(move || {
            /// Also counts one that ends in a panic.
            struct Leaves(Arc<AtomicUsize>);
            impl Drop for Leaves {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::Relaxed);
                }
            }
            let _leaves = Leaves(count);
            welcome(stream, &rooms, &password, &budget);
        });
    }
}

fn is_same(a: &str, b: &str) -> bool {
    // Takes as long for a wrong one that begins right.
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

/// Lets someone into a room, and says who that is there.
fn enter(rooms: &Shared, hello: &Value, password: &str) -> Result<(String, u32, Person), &'static str> {
    let room = hello["room"].as_str().filter(|r| r.len() == 64 && r.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("bad")?;
    let creates = hello["create"].as_str();
    if creates.is_some_and(|p| !is_same(p, password)) {
        // Makes guessing slow. Nobody else waits for it.
        std::thread::sleep(Duration::from_secs(1));
        return Err("password");
    }
    let mut all = lock(rooms);
    let all = &mut *all;
    for (name, _) in all.empty_since.extract_if(.., |_, at| at.elapsed() >= REJOIN) {
        all.rooms.remove(&name);
    }
    if creates.is_some() {
        all.rooms.entry(room.to_owned()).or_default();
    }
    let people = all.rooms.get_mut(room).ok_or("none")?;
    all.empty_since.remove(room);
    all.last += 1;
    let person = Person::default();
    people.insert(all.last, person.clone());
    give(&person, Message::text(json!({"you": all.last}).to_string()), true);
    tell(people);
    Ok((room.to_owned(), all.last, person))
}

fn welcome(stream: TcpStream, rooms: &Shared, password: &str, budget: &Mutex<Budget>) {
    let wait = Some(Duration::from_secs(10));
    if stream.set_read_timeout(wait).and_then(|()| stream.set_write_timeout(wait)).and_then(|()| stream.set_nodelay(true)).is_err() {
        return;
    }
    let config = WebSocketConfig::default().max_message_size(Some(LARGEST)).max_frame_size(Some(LARGEST));
    let Ok(mut socket) = tungstenite::accept_with_config(stream, Some(config)) else { return };
    let Ok(Message::Text(hello)) = socket.read() else { return };
    let entered = if lock(budget).is_left() { enter(rooms, &serde_json::from_str(&hello).unwrap_or_default(), password) } else { Err("limit") };
    match entered {
        Ok((room, me, person)) => {
            let end = talk(&mut socket, rooms, &room, me, &person, budget);
            let mut all = lock(rooms);
            if let Some(people) = all.rooms.get_mut(&room) {
                people.remove(&me);
                tell(people);
                if people.is_empty() {
                    match end {
                        End::Lost => { all.empty_since.insert(room.clone(), Instant::now()); }
                        End::Left | End::Quota => { all.rooms.remove(&room); }
                    }
                }
            }
            drop(all);
            if end == End::Quota {
                let _ = socket.get_ref().set_nonblocking(false);
                let _ = socket.send(Message::text(json!({"error": "limit"}).to_string()));
            }
        }
        Err(e) => drop(socket.send(Message::text(json!({"error": e}).to_string()))),
    }
    let _ = socket.get_ref().set_nonblocking(false);
    let _ = socket.close(None);
    let _ = socket.flush();
}

#[derive(PartialEq)]
enum End {
    Left,
    Lost,
    Quota,
}

fn talk(socket: &mut WebSocket<TcpStream>, rooms: &Shared, room: &str, me: u32, person: &Person, budget: &Mutex<Budget>) -> End {
    // Reading with a short timeout instead now and then ends the connection on Windows, with error 997.
    if socket.get_ref().set_nonblocking(true).is_err() {
        return End::Lost;
    }
    let (mut heard, mut pinged, mut told) = (Instant::now(), Instant::now(), None::<Instant>);
    loop {
        let mut is_idle = false;
        if !lock(budget).is_left() {
            return End::Quota;
        }
        match socket.read() {
            Ok(Message::Binary(data)) => {
                heard = Instant::now();
                if !pass_on(rooms, room, me, &data) {
                    return End::Lost;
                }
            }
            Ok(Message::Close(_)) => return End::Left,
            Ok(other) => {
                heard = Instant::now();
                // A ping is answered with as much.
                lock(budget).add(other.len());
            }
            Err(e) if is_later(&e) => is_idle = true,
            Err(_) => return End::Lost,
        }
        if heard.elapsed() > SILENT {
            return End::Lost;
        }
        if told.is_none_or(|t| t.elapsed() > TELL) {
            told = Some(Instant::now());
            let state = lock(budget).state();
            if let Some((used, most)) = state {
                give(person, Message::text(json!({"used": used, "most": most}).to_string()), false);
            }
        }
        if pinged.elapsed() > PING {
            pinged = Instant::now();
            if socket.write(Message::Ping(Bytes::new())).is_err_and(|e| !is_later(&e)) {
                return End::Lost;
            }
        }
        loop {
            match socket.flush() {
                Ok(()) => {}
                // The rest waits here, where it is counted.
                Err(e) if is_later(&e) => break,
                Err(_) => return End::Lost,
            }
            // Not sent while it is locked, or one slow line would stop the whole room.
            let next = {
                let mut w = lock(person);
                if w.stuck {
                    return End::Lost;
                }
                let next = w.messages.pop_front();
                w.bytes -= next.as_ref().map_or(0, Message::len);
                next
            };
            let Some(message) = next else { break };
            is_idle = false;
            lock(budget).add(message.len());
            if socket.write(message).is_err_and(|e| !is_later(&e)) {
                return End::Lost;
            }
        }
        if is_idle {
            std::thread::sleep(Duration::from_millis(3));
        }
    }
}

/// Whether it only has to be tried again.
fn is_later(e: &Error) -> bool {
    matches!(e, Error::Io(e) if e.kind() == ErrorKind::WouldBlock)
}

/// `false` if it makes no sense.
fn pass_on(rooms: &Shared, room: &str, me: u32, data: &[u8]) -> bool {
    let Some((to, rest)) = data.split_first_chunk::<4>() else { return false };
    let Some((keep, body)) = rest.split_first() else { return false };
    let to = u32::from_le_bytes(*to);
    let message = Message::binary([&me.to_le_bytes(), body].concat());
    let all = lock(rooms);
    let people = all.rooms.get(room).into_iter().flatten();
    people.filter(|(id, _)| **id != me && (to == 0 || **id == to)).for_each(|(_, p)| give(p, message.clone(), *keep != 0));
    true
}
