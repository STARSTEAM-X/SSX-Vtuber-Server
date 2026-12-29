use ssx_vtuber_server::budget::Budget;
use std::io::{IsTerminal, stdin};
use std::net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket};

/// For whoever double-clicks the EXE, which leaves no chance to set a variable.
fn ask() -> Option<String> {
    if !stdin().is_terminal() {
        return None;
    }
    // The window would close before anyone could read what went wrong.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        report(info);
        println!("press Enter to close");
        let _ = stdin().read_line(&mut String::new());
    }));
    println!("password for opening rooms:");
    let mut line = String::new();
    stdin().read_line(&mut line).ok()?;
    Some(line.trim_end_matches(['\r', '\n']).to_owned())
}

/// The address of this PC in Radmin VPN, if it is on.
fn radmin() -> Option<Ipv4Addr> {
    // Sends nothing. It only makes the system choose the address it would send from.
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(26, 0, 0, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.octets()[0] == 26 => Some(ip),
        _ => None,
    }
}

fn main() {
    let port = std::env::var("PORT").map_or(Ok(8080), |p| p.parse::<u16>()).expect("PORT is no number");
    let password = std::env::var("CREATE_PASSWORD").ok().or_else(ask).filter(|p| !p.is_empty()).expect("set CREATE_PASSWORD, which whoever opens a room has to know");
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).expect("the port is taken");
    // Both or neither, so that a limit never goes without what remembers it.
    let budget = match (std::env::var("MOST_GB"), std::env::var("USAGE_FILE")) {
        (Err(_), Err(_)) => Budget::endless(),
        (Ok(most), Ok(file)) => Budget::new(most.parse::<u64>().expect("MOST_GB is no number") * 1_000_000_000, file.into()).expect("USAGE_FILE cannot be used"),
        _ => panic!("MOST_GB and USAGE_FILE belong together"),
    };
    println!("listening on port {port}");
    if let Some(ip) = radmin() {
        println!("address for Radmin VPN: ws://{ip}:{port}");
    }
    ssx_vtuber_server::serve(listener, password, budget);
}
