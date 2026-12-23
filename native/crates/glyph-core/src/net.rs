use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::{Action, Attempt, Policy};
use reqwest::{Client, ClientBuilder};
use url::{Host, Url};

const MAX_REDIRECTS: usize = 10;

fn is_forbidden_v4(v4: Ipv4Addr) -> bool {
    let octets = v4.octets();
    v4.is_private()
        || v4.is_loopback()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_documentation()
        || v4.is_unspecified()
        || v4.is_multicast()
        || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
        || octets[0] >= 240
}

fn embedded_6to4_v4(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let octets = v6.octets();
    if octets[0] == 0x20 && octets[1] == 0x02 {
        return Some(Ipv4Addr::new(octets[2], octets[3], octets[4], octets[5]));
    }
    None
}

fn embedded_nat64_well_known_v4(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let octets = v6.octets();
    if octets[..12] == [0x00, 0x64, 0xff, 0x9b, 0, 0, 0, 0, 0, 0, 0, 0] {
        return Some(Ipv4Addr::new(
            octets[12], octets[13], octets[14], octets[15],
        ));
    }
    None
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_v4(v4),
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unicast_link_local()
                || v6.is_unique_local()
                || v6.is_unspecified()
                || v6.is_multicast()
                || v6.to_ipv4_mapped().is_some_and(is_forbidden_v4)
                || embedded_6to4_v4(v6).is_some_and(is_forbidden_v4)
                || embedded_nat64_well_known_v4(v6).is_some_and(is_forbidden_v4)
        }
    }
}

fn refuse_private(addresses: &[SocketAddr]) -> Result<(), String> {
    if addresses.is_empty() {
        return Err("dns lookup failed".to_string());
    }
    if addresses
        .iter()
        .any(|address| is_forbidden_ip(address.ip()))
    {
        return Err("forbidden host".to_string());
    }
    Ok(())
}

fn addresses_of(host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
    let found = (host, port).to_socket_addrs();
    Ok(found
        .map_err(|_| "dns lookup failed".to_string())?
        .collect())
}

pub fn refuse_private_url(url: &Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http(s) urls are allowed".to_string());
    }
    match url.host() {
        None => Err("invalid url host".to_string()),
        Some(Host::Domain(name)) if name.trim_end_matches('.') == "localhost" => {
            Err("forbidden host".to_string())
        }
        Some(Host::Domain(_)) => Ok(()),
        Some(Host::Ipv4(ip)) => refuse_private(&[(ip, 0).into()]),
        Some(Host::Ipv6(ip)) => refuse_private(&[(ip, 0).into()]),
    }
}

pub fn validate_url_host(url: &Url, allow_private_hosts: bool) -> Result<(), String> {
    if allow_private_hosts && matches!(url.scheme(), "http" | "https") {
        return Ok(());
    }
    refuse_private_url(url)?;
    let port = url.port_or_known_default().unwrap_or_default();
    match url.host() {
        Some(Host::Domain(name)) => refuse_private(&addresses_of(name, port)?),
        _ => Ok(()),
    }
}

struct PublicHosts;

impl Resolve for PublicHosts {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let checked = tokio::task::spawn_blocking(move || {
                let addresses = addresses_of(name.as_str(), 0)?;
                refuse_private(&addresses)?;
                Ok::<_, String>(addresses)
            });
            let addresses = checked.await??;
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn follow_public(attempt: Attempt) -> Action {
    if attempt.previous().len() > MAX_REDIRECTS {
        return attempt.error("too many redirects");
    }
    match refuse_private_url(attempt.url()) {
        Ok(()) => attempt.follow(),
        Err(error) => attempt.error(error),
    }
}

pub fn client_builder(allow_private_hosts: bool) -> ClientBuilder {
    let builder = Client::builder();
    match allow_private_hosts {
        true => builder,
        false => builder
            .dns_resolver(Arc::new(PublicHosts))
            .redirect(Policy::custom(follow_public)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(url_str: &str) -> Result<(), String> {
        let url = Url::parse(url_str).unwrap();
        validate_url_host(&url, false)
    }

    #[test]
    fn public_ip_allowed() {
        assert!(check("https://93.184.216.34/").is_ok());
    }

    #[test]
    fn loopback_v4_blocked() {
        assert!(check("http://127.0.0.1/").is_err());
    }

    #[test]
    fn private_v4_blocked() {
        assert!(check("http://10.0.0.1/").is_err());
        assert!(check("http://192.168.1.1/").is_err());
        assert!(check("http://172.16.0.1/").is_err());
    }

    #[test]
    fn loopback_v6_blocked() {
        assert!(check("http://[::1]/").is_err());
    }

    #[test]
    fn mapped_loopback_blocked() {
        assert!(check("http://[::ffff:127.0.0.1]/").is_err());
    }

    #[test]
    fn mapped_private_blocked() {
        assert!(check("http://[::ffff:10.0.0.1]/").is_err());
        assert!(check("http://[::ffff:192.168.1.1]/").is_err());
        assert!(check("http://[::ffff:172.16.0.1]/").is_err());
    }

    #[test]
    fn mapped_public_allowed() {
        assert!(check("http://[::ffff:93.184.216.34]/").is_ok());
    }

    #[test]
    fn public_v6_allowed() {
        assert!(check("http://[2606:4700:4700::1111]/").is_ok());
    }

    #[test]
    fn special_v4_ranges_blocked() {
        assert!(check("http://100.64.0.1/").is_err());
        assert!(check("http://198.18.0.1/").is_err());
        assert!(check("http://240.0.0.1/").is_err());
    }

    #[test]
    fn mapped_special_v4_ranges_blocked() {
        assert!(check("http://[::ffff:100.64.0.1]/").is_err());
        assert!(check("http://[::ffff:198.18.0.1]/").is_err());
        assert!(check("http://[::ffff:240.0.0.1]/").is_err());
    }

    #[test]
    fn six_to_four_private_blocked() {
        assert!(check("http://[2002:7f00:0001::]/").is_err());
        assert!(check("http://[2002:0a00:0001::]/").is_err());
    }

    #[test]
    fn six_to_four_public_allowed() {
        assert!(check("http://[2002:5db8:d822::]/").is_ok());
    }

    #[test]
    fn nat64_well_known_private_blocked() {
        assert!(check("http://[64:ff9b::7f00:1]/").is_err());
        assert!(check("http://[64:ff9b::a00:1]/").is_err());
    }

    #[test]
    fn nat64_well_known_public_allowed() {
        assert!(check("http://[64:ff9b::5db8:d822]/").is_ok());
    }

    #[test]
    fn localhost_string_blocked() {
        assert!(check("http://localhost/").is_err());
        assert!(check("http://LOCALHOST/").is_err());
    }

    fn fetch(url: &str, allow_private_hosts: bool) -> Result<(), String> {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let client = client_builder(allow_private_hosts)
            .no_proxy()
            .build()
            .unwrap();
        runtime.block_on(async {
            let sent = client.get(url).send().await;
            sent.map(|_| ()).map_err(|error| error.to_string())
        })
    }

    #[test]
    fn a_name_that_leads_to_this_computer_is_never_connected_to() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://localhost:{}/", server.local_addr().unwrap().port());
        let connections = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            std::io::Read::read(&mut stream, &mut [0; 4096]).unwrap();
            let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            std::io::Write::write_all(&mut stream, answer).unwrap();
            server.set_nonblocking(true).unwrap();
            server.accept().is_ok()
        });
        assert!(fetch(&url, false).is_err());
        assert_eq!(fetch(&url, true), Ok(()));
        assert!(!connections.join().unwrap());
    }

    #[test]
    fn allow_private_hosts_flag() {
        let url = Url::parse("http://127.0.0.1/").unwrap();
        assert!(validate_url_host(&url, true).is_ok());
    }
}
