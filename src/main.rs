#![forbid(unsafe_code)]
//! SigmaOS-network-interface — CLI over the real `ip(8)` backend.
//!
//! Commands:
//!   links                     list interfaces (ip -br link)
//!   addrs                     list addresses (ip -br addr)
//!   routes                    list routes (ip route)
//!   up <iface>                ip link set <iface> up
//!   down <iface>              ip link set <iface> down
//!   add-addr <iface> <cidr>   ip addr add <cidr> dev <iface>
//!   del-addr <iface> <cidr>   ip addr del <cidr> dev <iface>
//!   mac <iface> <addr>        ip link set <iface> address <addr>

use std::process::ExitCode;

use network_interface::ip;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-network-interface: {msg}");
    ExitCode::from(1)
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: sigmaos-network-interface <links|addrs|routes|up|down|add-addr|del-addr|mac> ..."
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        return usage();
    };
    fn run<F: FnOnce() -> Result<(), String>>(f: F) -> ExitCode {
        match f() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(e),
        }
    }
    let need = |n: usize| -> Result<(), String> {
        if args.len() < n + 1 {
            Err(format!("missing arguments for {cmd}"))
        } else {
            Ok(())
        }
    };
    match cmd.as_str() {
        "links" => match ip::list_links() {
            Ok(links) => {
                println!("{:<15} {:<10} {:<18} FLAGS", "NAME", "STATE", "MAC");
                for l in links {
                    println!(
                        "{:<15} {:<10} {:<18} {}",
                        l.name,
                        l.state,
                        l.mac.unwrap_or_else(|| "-".into()),
                        l.flags.join(",")
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "addrs" => match ip::list_addrs() {
            Ok(addrs) => {
                for a in addrs {
                    println!("{}: {}", a.iface, a.addrs.join(" "));
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "routes" => match ip::list_routes() {
            Ok(routes) => {
                for r in routes {
                    let mut line = r.dest.clone();
                    if let Some(v) = &r.via {
                        line.push_str(&format!(" via {v}"));
                    }
                    if let Some(d) = &r.dev {
                        line.push_str(&format!(" dev {d}"));
                    }
                    if let Some(p) = &r.proto {
                        line.push_str(&format!(" proto {p}"));
                    }
                    if let Some(m) = r.metric {
                        line.push_str(&format!(" metric {m}"));
                    }
                    println!("{line}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "up" | "down" => {
            let up = cmd == "up";
            if let Err(e) = need(1) {
                return fail(e);
            }
            run(|| ip::link_set(&args[1], up).map_err(|e| e.to_string()))
        }
        "add-addr" | "del-addr" => {
            if let Err(e) = need(2) {
                return fail(e);
            }
            run(|| {
                if cmd == "add-addr" {
                    ip::addr_add(&args[1], &args[2])
                } else {
                    ip::addr_del(&args[1], &args[2])
                }
                .map_err(|e| e.to_string())
            })
        }
        "mac" => {
            if let Err(e) = need(2) {
                return fail(e);
            }
            run(|| ip::link_set_mac(&args[1], &args[2]).map_err(|e| e.to_string()))
        }
        _ => usage(),
    }
}
