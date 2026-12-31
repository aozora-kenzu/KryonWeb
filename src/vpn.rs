use crate::config::atomic_write;
use crate::crypto;
use boringtun::noise::{Tunn, TunnResult};
use boringtun::x25519;
use serde::{Deserialize, Serialize};
use smoltcp::iface::{Config as IfaceConfig, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::dns::{self, GetQueryResultError, QueryHandle};
use smoltcp::socket::tcp::{self, State as TcpState};
use smoltcp::time::Instant as SmolInstant;
use smoltcp::wire::{
    DnsQueryType, HardwareAddress, IpAddress, IpCidr, Ipv4Address, Ipv6Address,
};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const VPN_STORE_FILE: &str = "vpn.bin";
const DEFAULT_MTU: usize = 1280;
const MIN_MTU: usize = 576;
const MAX_MTU: usize = 1420;
const WG_OVERHEAD_BUF: usize = 148;
const MAX_WG_PKT: usize = 2048;
const TCP_BUF_SIZE: usize = 65536;
const PROXY_READ_BUF: usize = 16384;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpnProfile {
    pub id: String,
    pub name: String,
    #[allow(dead_code)]
    pub endpoint: String,
    pub address: String,
    pub dns: String,
    pub config_raw: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VpnStore {
    pub profiles: Vec<VpnProfile>,
    pub active_profile_id: Option<String>,
    pub kill_switch: bool,
    pub auto_connect: bool,
}

impl VpnStore {
    pub fn store_path(data_dir: &Path) -> PathBuf {
        data_dir.join(VPN_STORE_FILE)
    }

    pub fn load(data_dir: &Path) -> Self {
        let path = Self::store_path(data_dir);
        let Ok(encrypted) = fs::read(&path) else {
            return Self::default();
        };
        let Ok(plain) = crypto::dpapi_unprotect(&encrypted) else {
            return Self::default();
        };
        serde_json::from_slice(&plain).unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let json = serde_json::to_vec(self).map_err(|e| format!("VPN serialize error: {e}"))?;
        let encrypted = crypto::dpapi_protect(&json)?;
        let path = Self::store_path(data_dir);
        atomic_write(&path, &encrypted).map_err(|e| format!("VPN save error: {e}"))
    }

    pub fn import_conf_file(&mut self, path: &Path) -> Result<VpnProfile, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read .conf file: {e}"))?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("WireGuard")
            .trim()
            .to_string();
        self.import_conf_str(&name, &raw)
    }

    pub fn import_conf_str(&mut self, name: &str, raw: &str) -> Result<VpnProfile, String> {
        let parsed = WireGuardConfig::parse(raw)?;
        let id = crypto::sha256_hex(
            format!("{}:{}:{}", name, parsed.peer.endpoint, chrono_seed()).as_bytes(),
        )[..16]
            .to_string();
        let profile = VpnProfile {
            id: id.clone(),
            name: if name.trim().is_empty() {
                parsed.peer.endpoint.clone()
            } else {
                name.trim().to_string()
            },
            endpoint: parsed.peer.endpoint.clone(),
            address: parsed
                .interface
                .addresses
                .iter()
                .map(|(ip, p)| format!("{ip}/{p}"))
                .collect::<Vec<_>>()
                .join(", "),
            dns: parsed
                .interface
                .dns
                .iter()
                .map(|ip| ip.to_string())
                .collect::<Vec<_>>()
                .join(", "),
            config_raw: raw.to_string(),
        };
        self.profiles.push(profile.clone());
        self.active_profile_id = Some(id);
        Ok(profile)
    }

    pub fn active_profile(&self) -> Option<&VpnProfile> {
        let id = self.active_profile_id.as_deref()?;
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn delete_profile(&mut self, id: &str) -> bool {
        let before = self.profiles.len();
        self.profiles.retain(|p| p.id != id);
        let removed = self.profiles.len() < before;
        if removed && self.active_profile_id.as_deref() == Some(id) {
            self.active_profile_id = self.profiles.first().map(|p| p.id.clone());
        }
        removed
    }

    pub fn select_profile(&mut self, id: &str) -> bool {
        if self.profiles.iter().any(|p| p.id == id) {
            self.active_profile_id = Some(id.to_string());
            true
        } else {
            false
        }
    }
}

fn chrono_seed() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct InterfaceConfig {
    pub private_key: [u8; 32],
    pub addresses: Vec<(IpAddr, u8)>,
    pub dns: Vec<IpAddr>,
    pub mtu: usize,
}

#[derive(Debug, Clone)]
pub struct PeerConfig {
    pub public_key: [u8; 32],
    pub preshared_key: Option<[u8; 32]>,
    #[allow(dead_code)]
    pub endpoint: String,
    #[allow(dead_code)]
    pub allowed_ips: Vec<String>,
    pub persistent_keepalive: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct WireGuardConfig {
    pub interface: InterfaceConfig,
    pub peer: PeerConfig,
}

impl WireGuardConfig {
    pub fn parse(raw: &str) -> Result<Self, String> {
        #[derive(Copy, Clone, PartialEq, Eq)]
        enum Section {
            None,
            Interface,
            Peer,
        }

        let mut section = Section::None;
        let mut private_key: Option<[u8; 32]> = None;
        let mut addresses: Vec<(IpAddr, u8)> = Vec::new();
        let mut dns: Vec<IpAddr> = Vec::new();
        let mut mtu: usize = DEFAULT_MTU;

        let mut public_key: Option<[u8; 32]> = None;
        let mut preshared_key: Option<[u8; 32]> = None;
        let mut endpoint: Option<String> = None;
        let mut allowed_ips: Vec<String> = Vec::new();
        let mut persistent_keepalive: Option<u16> = Some(25);
        let mut seen_first_peer = false;

        for line in raw.lines() {
            // Strip inline comments (# or ;)
            let line = line
                .split('#')
                .next()
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("")
                .trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let name = line[1..line.len() - 1].trim();
                if name.eq_ignore_ascii_case("Interface") {
                    section = Section::Interface;
                } else if name.eq_ignore_ascii_case("Peer") {
                    if seen_first_peer {
                        // Browser tunnel supports a single active peer per profile; ignore extra peers
                        section = Section::None;
                    } else {
                        seen_first_peer = true;
                        section = Section::Peer;
                    }
                } else {
                    section = Section::None;
                }
                continue;
            }

            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();

            match section {
                Section::Interface => match key.as_str() {
                    "privatekey" => {
                        private_key = Some(parse_wg_key(val, "PrivateKey")?);
                    }
                    "address" => {
                        for part in val.split(',') {
                            let part = part.trim();
                            if !part.is_empty() {
                                addresses.push(parse_cidr(part)?);
                            }
                        }
                    }
                    "dns" => {
                        for part in val.split(',') {
                            let part = part.trim();
                            if let Ok(ip) = part.parse::<IpAddr>() {
                                dns.push(ip);
                            }
                        }
                    }
                    "mtu" => {
                        if let Ok(m) = val.parse::<usize>() {
                            mtu = m.clamp(MIN_MTU, MAX_MTU);
                        }
                    }
                    _ => {}
                },
                Section::Peer => match key.as_str() {
                    "publickey" => {
                        public_key = Some(parse_wg_key(val, "PublicKey")?);
                    }
                    "presharedkey" => {
                        if !val.is_empty() {
                            preshared_key = Some(parse_wg_key(val, "PresharedKey")?);
                        }
                    }
                    "endpoint" => {
                        if !val.is_empty() {
                            endpoint = Some(val.to_string());
                        }
                    }
                    "allowedips" => {
                        for part in val.split(',') {
                            let part = part.trim();
                            if !part.is_empty() {
                                allowed_ips.push(part.to_string());
                            }
                        }
                    }
                    "persistentkeepalive" => {
                        if let Ok(sec) = val.parse::<u16>() {
                            persistent_keepalive = if sec == 0 { None } else { Some(sec) };
                        }
                    }
                    _ => {}
                },
                Section::None => {}
            }
        }

        let private_key = private_key.ok_or("Missing [Interface] PrivateKey")?;
        if addresses.is_empty() {
            return Err("Missing [Interface] Address".to_string());
        }
        let public_key = public_key.ok_or("Missing [Peer] PublicKey")?;
        let endpoint = endpoint.ok_or("Missing [Peer] Endpoint")?;
        if dns.is_empty() {
            dns.push(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)));
            dns.push(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)));
        }

        Ok(Self {
            interface: InterfaceConfig {
                private_key,
                addresses,
                dns,
                mtu,
            },
            peer: PeerConfig {
                public_key,
                preshared_key,
                endpoint,
                allowed_ips,
                persistent_keepalive,
            },
        })
    }
}

fn parse_wg_key(val: &str, label: &str) -> Result<[u8; 32], String> {
    let bytes = crypto::base64_decode(val).map_err(|e| format!("Invalid {label}: {e}"))?;
    if bytes.len() != 32 {
        return Err(format!("Invalid {label}: expected 32 bytes, got {}", bytes.len()));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    Ok(key)
}

fn parse_cidr(val: &str) -> Result<(IpAddr, u8), String> {
    let (ip_str, prefix_opt) = match val.split_once('/') {
        Some((a, b)) => (a.trim(), Some(b.trim())),
        None => (val.trim(), None),
    };
    let ip: IpAddr = ip_str
        .parse()
        .map_err(|_| format!("Invalid IP address in Address: '{val}'"))?;
    let max_prefix = match ip {
        IpAddr::V4(_) => 32u8,
        IpAddr::V6(_) => 128u8,
    };
    let prefix = match prefix_opt {
        Some(p) => p
            .parse::<u8>()
            .map_err(|_| format!("Invalid prefix in Address: '{val}'"))?
            .min(max_prefix),
        None => max_prefix,
    };
    Ok((ip, prefix))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnStatus {
    Off,
    Connecting,
    Connected,
    Error(String),
}

impl VpnStatus {
    pub fn is_active(&self) -> bool {
        matches!(self, VpnStatus::Connecting | VpnStatus::Connected)
    }

    pub fn is_connected(&self) -> bool {
        matches!(self, VpnStatus::Connected)
    }

    pub fn short_label(&self) -> &str {
        match self {
            VpnStatus::Off => "Off",
            VpnStatus::Connecting => "Connecting…",
            VpnStatus::Connected => "Connected",
            VpnStatus::Error(_) => "Error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VpnSnapshot {
    pub status: VpnStatus,
    pub active_profile_id: Option<String>,
    pub active_profile_name: String,
    #[allow(dead_code)]
    pub endpoint: String,
    pub kill_switch: bool,
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    pub profiles: Vec<(String, String, String)>, // (id, name, endpoint)
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn format_bytes_compact(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes}B")
    } else if bytes < 1024 * 1024 {
        let kb = bytes as f64 / 1024.0;
        if kb < 10.0 { format!("{kb:.1}K") } else { format!("{kb:.0}K") }
    } else if bytes < 1024 * 1024 * 1024 {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        if mb < 10.0 { format!("{mb:.1}M") } else { format!("{mb:.0}M") }
    } else {
        format!("{:.1}G", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn format_traffic_compact(rx_bytes: u64, tx_bytes: u64) -> String {
    format!("↓ {}   ↑ {}", format_bytes_compact(rx_bytes), format_bytes_compact(tx_bytes))
}

// =========================================================================
// smoltcp Virtual IP Device backed by WireGuard queues
// =========================================================================

struct WgDevice {
    rx_queue: VecDeque<Vec<u8>>,
    tx_queue: VecDeque<Vec<u8>>,
    mtu: usize,
}

impl WgDevice {
    fn new(mtu: usize) -> Self {
        Self {
            rx_queue: VecDeque::new(),
            tx_queue: VecDeque::new(),
            mtu,
        }
    }
}

struct WgRxToken(Vec<u8>);
impl RxToken for WgRxToken {
    fn consume<R, F>(self, f: F) -> R
    where
        F: FnOnce(&[u8]) -> R,
    {
        f(&self.0)
    }
}

struct WgTxToken<'a>(&'a mut VecDeque<Vec<u8>>);
impl<'a> TxToken for WgTxToken<'a> {
    fn consume<R, F>(self, len: usize, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        let mut buf = vec![0u8; len];
        let r = f(&mut buf);
        self.0.push_back(buf);
        r
    }
}

impl Device for WgDevice {
    type RxToken<'a> = WgRxToken where Self: 'a;
    type TxToken<'a> = WgTxToken<'a> where Self: 'a;

    fn receive(&mut self, _timestamp: SmolInstant) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        let pkt = self.rx_queue.pop_front()?;
        Some((WgRxToken(pkt), WgTxToken(&mut self.tx_queue)))
    }

    fn transmit(&mut self, _timestamp: SmolInstant) -> Option<Self::TxToken<'_>> {
        Some(WgTxToken(&mut self.tx_queue))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ip;
        caps.max_transmission_unit = self.mtu;
        caps
    }
}

// =========================================================================
// Proxy request parsing & Tunnel command structures
// =========================================================================

struct TunnelRequest {
    client: TcpStream,
    host: String,
    port: u16,
    is_connect: bool,
    initial_payload: Vec<u8>,
}

enum BridgePhase {
    ResolvingDns {
        query: QueryHandle,
        started: Instant,
    },
    Connecting {
        socket: SocketHandle,
        started: Instant,
    },
    Open {
        socket: SocketHandle,
        client_eof: bool,
        remote_eof: bool,
    },
}

struct BridgeConn {
    client: TcpStream,
    port: u16,
    is_connect: bool,
    client_to_remote: Vec<u8>,
    remote_to_client: Vec<u8>,
    phase: BridgePhase,
}

#[derive(Clone)]
struct SharedState {
    status: Arc<Mutex<VpnStatus>>,
    vpn_enabled: Arc<AtomicBool>,
    vpn_connected: Arc<AtomicBool>,
    kill_switch: Arc<AtomicBool>,
    tx_bytes: Arc<AtomicU64>,
    rx_bytes: Arc<AtomicU64>,
    proxy_port: Arc<AtomicU16>,
    shutdown: Arc<AtomicBool>,
}

pub struct VpnManager {
    data_dir: PathBuf,
    store: VpnStore,
    shared: SharedState,
    tunnel_tx: Arc<Mutex<Option<Sender<TunnelRequest>>>>,
    tunnel_stop: Option<Arc<AtomicBool>>,
    tunnel_thread: Option<JoinHandle<()>>,
    proxy_thread: Option<JoinHandle<()>>,
}

impl VpnManager {
    pub fn new(data_dir: PathBuf) -> Self {
        let store = VpnStore::load(&data_dir);
        let kill_switch = store.kill_switch;
        let auto_connect = store.auto_connect;

        let shared = SharedState {
            status: Arc::new(Mutex::new(VpnStatus::Off)),
            vpn_enabled: Arc::new(AtomicBool::new(false)),
            vpn_connected: Arc::new(AtomicBool::new(false)),
            kill_switch: Arc::new(AtomicBool::new(kill_switch)),
            tx_bytes: Arc::new(AtomicU64::new(0)),
            rx_bytes: Arc::new(AtomicU64::new(0)),
            proxy_port: Arc::new(AtomicU16::new(0)),
            shutdown: Arc::new(AtomicBool::new(false)),
        };

        let tunnel_tx: Arc<Mutex<Option<Sender<TunnelRequest>>>> = Arc::new(Mutex::new(None));

        let proxy_thread = start_proxy_listener(shared.clone(), Arc::clone(&tunnel_tx));

        let mut mgr = Self {
            data_dir,
            store,
            shared,
            tunnel_tx,
            tunnel_stop: None,
            tunnel_thread: None,
            proxy_thread,
        };

        if auto_connect && mgr.store.active_profile().is_some() {
            let _ = mgr.connect();
        }

        mgr
    }

    pub fn proxy_port(&self) -> Option<u16> {
        let p = self.shared.proxy_port.load(Ordering::Acquire);
        if p == 0 { None } else { Some(p) }
    }

    pub fn status(&self) -> VpnStatus {
        self.shared
            .status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(VpnStatus::Off)
    }

    pub fn is_active(&self) -> bool {
        self.shared.vpn_enabled.load(Ordering::Acquire)
    }

    #[allow(dead_code)]
    pub fn kill_switch(&self) -> bool {
        self.store.kill_switch
    }

    pub fn snapshot(&self) -> VpnSnapshot {
        let active = self.store.active_profile();
        VpnSnapshot {
            status: self.status(),
            active_profile_id: self.store.active_profile_id.clone(),
            active_profile_name: active
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "No config".to_string()),
            endpoint: active.map(|p| p.endpoint.clone()).unwrap_or_default(),
            kill_switch: self.store.kill_switch,
            tx_bytes: self.shared.tx_bytes.load(Ordering::Relaxed),
            rx_bytes: self.shared.rx_bytes.load(Ordering::Relaxed),
            profiles: self
                .store
                .profiles
                .iter()
                .map(|p| (p.id.clone(), p.name.clone(), p.endpoint.clone()))
                .collect(),
        }
    }

    pub fn import_conf_file(&mut self, path: &Path) -> Result<VpnProfile, String> {
        let profile = self.store.import_conf_file(path)?;
        self.store.save(&self.data_dir)?;
        Ok(profile)
    }

    pub fn select_profile(&mut self, id: &str) -> Result<(), String> {
        if !self.store.select_profile(id) {
            return Err("Profile not found".to_string());
        }
        self.store.save(&self.data_dir)?;
        if self.is_active() {
            self.disconnect();
            self.connect()?;
        }
        Ok(())
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<(), String> {
        let was_active_id = self.store.active_profile_id.as_deref() == Some(id);
        if self.store.delete_profile(id) {
            self.store.save(&self.data_dir)?;
            if was_active_id && self.is_active() {
                self.disconnect();
            }
        }
        Ok(())
    }

    pub fn toggle_kill_switch(&mut self) -> bool {
        self.store.kill_switch = !self.store.kill_switch;
        self.shared
            .kill_switch
            .store(self.store.kill_switch, Ordering::Release);
        let _ = self.store.save(&self.data_dir);
        self.store.kill_switch
    }

    pub fn toggle_connect(&mut self) -> Result<bool, String> {
        if self.is_active() {
            self.disconnect();
            Ok(false)
        } else {
            self.connect()?;
            Ok(true)
        }
    }

    pub fn connect(&mut self) -> Result<(), String> {
        self.disconnect();

        let profile = self
            .store
            .active_profile()
            .ok_or_else(|| "Import a WireGuard .conf file first".to_string())?
            .clone();
        let cfg = WireGuardConfig::parse(&profile.config_raw)?;

        self.shared.tx_bytes.store(0, Ordering::Relaxed);
        self.shared.rx_bytes.store(0, Ordering::Relaxed);
        self.shared.vpn_connected.store(false, Ordering::Release);
        self.shared.vpn_enabled.store(true, Ordering::Release);
        set_status(&self.shared.status, VpnStatus::Connecting);

        let (tx, rx) = mpsc::channel::<TunnelRequest>();
        if let Ok(mut guard) = self.tunnel_tx.lock() {
            *guard = Some(tx);
        }

        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);
        let shared = self.shared.clone();

        let handle = thread::Builder::new()
            .name("kryonweb-vpn-tunnel".to_string())
            .spawn(move || {
                run_tunnel_worker(cfg, shared, rx, stop_clone);
            })
            .map_err(|e| {
                self.shared.vpn_enabled.store(false, Ordering::Release);
                set_status(&self.shared.status, VpnStatus::Error(e.to_string()));
                format!("Failed to start VPN thread: {e}")
            })?;

        self.tunnel_stop = Some(stop);
        self.tunnel_thread = Some(handle);
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.shared.vpn_enabled.store(false, Ordering::Release);
        self.shared.vpn_connected.store(false, Ordering::Release);
        if let Ok(mut guard) = self.tunnel_tx.lock() {
            *guard = None;
        }
        if let Some(stop) = self.tunnel_stop.take() {
            stop.store(true, Ordering::Release);
        }
        if let Some(handle) = self.tunnel_thread.take() {
            let _ = handle.join();
        }
        set_status(&self.shared.status, VpnStatus::Off);
    }
}

impl Drop for VpnManager {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Release);
        self.disconnect();
        // Wake up proxy listener so it exits immediately
        let port = self.shared.proxy_port.load(Ordering::Acquire);
        if port != 0 {
            let _ = TcpStream::connect_timeout(
                &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
                Duration::from_millis(50),
            );
        }
        if let Some(handle) = self.proxy_thread.take() {
            let _ = handle.join();
        }
    }
}

fn set_status(slot: &Arc<Mutex<VpnStatus>>, status: VpnStatus) {
    if let Ok(mut g) = slot.lock() {
        *g = status;
    }
}

// =========================================================================
// Local Loopback HTTP Proxy Server
// =========================================================================

fn start_proxy_listener(
    shared: SharedState,
    tunnel_tx: Arc<Mutex<Option<Sender<TunnelRequest>>>>,
) -> Option<JoinHandle<()>> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    shared.proxy_port.store(port, Ordering::Release);

    thread::Builder::new()
        .name("kryonweb-vpn-proxy".to_string())
        .spawn(move || {
            for incoming in listener.incoming() {
                if shared.shutdown.load(Ordering::Acquire) {
                    break;
                }
                let Ok(stream) = incoming else {
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let shared_c = shared.clone();
                let tunnel_c = Arc::clone(&tunnel_tx);
                let _ = thread::Builder::new()
                    .name("kryonweb-vpn-conn".to_string())
                    .spawn(move || {
                        handle_proxy_client(stream, shared_c, tunnel_c);
                    });
            }
        })
        .ok()
}

fn handle_proxy_client(
    mut client: TcpStream,
    shared: SharedState,
    tunnel_tx: Arc<Mutex<Option<Sender<TunnelRequest>>>>,
) {
    let _ = client.set_read_timeout(Some(Duration::from_secs(10)));
    let Some(req) = read_http_proxy_request(&mut client) else {
        return;
    };
    let _ = client.set_read_timeout(None);

    let vpn_on = shared.vpn_enabled.load(Ordering::Acquire);
    let kill_switch = shared.kill_switch.load(Ordering::Acquire);

    if vpn_on {
        let sent = tunnel_tx
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .map(|tx| {
                tx.send(TunnelRequest {
                    client,
                    host: req.host,
                    port: req.port,
                    is_connect: req.is_connect,
                    initial_payload: req.initial_payload,
                })
                .is_ok()
            })
            .unwrap_or(false);
        if !sent {
            // Worker already exited
            return;
        }
        return;
    }

    if kill_switch {
        let _ = client.write_all(
            b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 26\r\nConnection: close\r\n\r\nKryonWeb VPN Kill-Switch.\n",
        );
        return;
    }

    // Direct passthrough when VPN is off
    let addr = format!("{}:{}", req.host, req.port);
    let Ok(remote) = TcpStream::connect(&addr) else {
        let _ = client.write_all(
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return;
    };
    let _ = remote.set_nodelay(true);

    if req.is_connect {
        if client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .is_err()
        {
            return;
        }
    } else if !req.initial_payload.is_empty() {
        let mut r = &remote;
        if r.write_all(&req.initial_payload).is_err() {
            return;
        }
    }

    let (Ok(mut c_read), Ok(mut r_write)) = (client.try_clone(), remote.try_clone()) else {
        return;
    };
    let t = thread::spawn(move || {
        let _ = io::copy(&mut c_read, &mut r_write);
        let _ = r_write.shutdown(std::net::Shutdown::Write);
    });
    let mut r_read = remote;
    let mut c_write = client;
    let _ = io::copy(&mut r_read, &mut c_write);
    let _ = c_write.shutdown(std::net::Shutdown::Write);
    let _ = t.join();
}

struct ParsedProxyRequest {
    host: String,
    port: u16,
    is_connect: bool,
    initial_payload: Vec<u8>,
}

fn read_http_proxy_request(stream: &mut TcpStream) -> Option<ParsedProxyRequest> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let header_end = loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_header_end(&buf) {
            break pos;
        }
        if buf.len() > 65536 {
            return None;
        }
    };

    let head = std::str::from_utf8(&buf[..header_end]).ok()?;
    let first_line = head.lines().next()?.trim();
    let mut parts = first_line.split_whitespace();
    let method = parts.next()?;
    let target = parts.next()?;
    let version = parts.next().unwrap_or("HTTP/1.1");

    let remainder = buf[header_end + 4..].to_vec();

    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = parse_host_port(target, 443)?;
        return Some(ParsedProxyRequest {
            host,
            port,
            is_connect: true,
            initial_payload: remainder,
        });
    }

    // Absolute-URI HTTP proxy request (e.g. GET http://example.com/path HTTP/1.1)
    let without_scheme = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("HTTP://"))?;
    let (authority, path) = match without_scheme.find('/') {
        Some(idx) => (&without_scheme[..idx], &without_scheme[idx..]),
        None => (without_scheme, "/"),
    };
    let (host, port) = parse_host_port(authority, 80)?;

    let mut rebuilt = String::with_capacity(buf.len());
    rebuilt.push_str(method);
    rebuilt.push(' ');
    rebuilt.push_str(path);
    rebuilt.push(' ');
    rebuilt.push_str(version);
    rebuilt.push_str("\r\n");
    for line in head.lines().skip(1) {
        if line.to_ascii_lowercase().starts_with("proxy-connection:") {
            continue;
        }
        rebuilt.push_str(line);
        rebuilt.push_str("\r\n");
    }
    rebuilt.push_str("\r\n");

    let mut initial_payload = rebuilt.into_bytes();
    initial_payload.extend_from_slice(&remainder);

    Some(ParsedProxyRequest {
        host,
        port,
        is_connect: false,
        initial_payload,
    })
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_host_port(authority: &str, default_port: u16) -> Option<(String, u16)> {
    let authority = authority.trim();
    if authority.is_empty() {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let (ip, after) = rest.split_once(']')?;
        let port = if let Some(p) = after.strip_prefix(':') {
            p.parse::<u16>().ok()?
        } else {
            default_port
        };
        return Some((ip.to_string(), port));
    }
    if let Some((h, p)) = authority.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Some((h.to_string(), port));
        }
    }
    Some((authority.to_string(), default_port))
}

// =========================================================================
// WireGuard + smoltcp Userspace Tunnel Worker
// =========================================================================

fn run_tunnel_worker(
    cfg: WireGuardConfig,
    shared: SharedState,
    req_rx: Receiver<TunnelRequest>,
    stop: Arc<AtomicBool>,
) {
    let peer_addr = match cfg.peer.endpoint.to_socket_addrs() {
        Ok(mut addrs) => match addrs.next() {
            Some(a) => a,
            None => {
                fail_tunnel(&shared, format!("Could not resolve endpoint: {}", cfg.peer.endpoint));
                return;
            }
        },
        Err(e) => {
            fail_tunnel(&shared, format!("Endpoint DNS error: {e}"));
            return;
        }
    };

    let bind_addr = if peer_addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
    let udp = match UdpSocket::bind(bind_addr) {
        Ok(s) => s,
        Err(e) => {
            fail_tunnel(&shared, format!("UDP bind error: {e}"));
            return;
        }
    };
    if let Err(e) = udp.connect(peer_addr) {
        fail_tunnel(&shared, format!("UDP connect error: {e}"));
        return;
    }
    let _ = udp.set_nonblocking(true);

    let private_key = x25519::StaticSecret::from(cfg.interface.private_key);
    let peer_public = x25519::PublicKey::from(cfg.peer.public_key);
    let mut tunn = Tunn::new(
        private_key,
        peer_public,
        cfg.peer.preshared_key,
        cfg.peer.persistent_keepalive,
        1,
        None,
    );

    let mut device = WgDevice::new(cfg.interface.mtu);
    let mut iface_cfg = IfaceConfig::new(HardwareAddress::Ip);
    iface_cfg.random_seed = chrono_seed() as u64;
    let mut iface = Interface::new(iface_cfg, &mut device, SmolInstant::now());

    let mut has_v4 = false;
    let mut has_v6 = false;
    iface.update_ip_addrs(|addrs| {
        for &(ip, prefix) in &cfg.interface.addresses {
            let cidr = match ip {
                IpAddr::V4(v4) => {
                    has_v4 = true;
                    IpCidr::new(IpAddress::Ipv4(v4.into()), prefix)
                }
                IpAddr::V6(v6) => {
                    has_v6 = true;
                    IpCidr::new(IpAddress::Ipv6(v6.into()), prefix)
                }
            };
            let _ = addrs.push(cidr);
        }
    });
    if has_v4 {
        let _ = iface
            .routes_mut()
            .add_default_ipv4_route(Ipv4Address::new(0, 0, 0, 0));
    }
    if has_v6 {
        let _ = iface
            .routes_mut()
            .add_default_ipv6_route(Ipv6Address::UNSPECIFIED);
    }

    let mut sockets = SocketSet::new(vec![]);
    let dns_servers: Vec<IpAddress> = cfg
        .interface
        .dns
        .iter()
        .copied()
        .filter(|ip| (has_v4 && ip.is_ipv4()) || (has_v6 && ip.is_ipv6()))
        .map(|ip| match ip {
            IpAddr::V4(v4) => IpAddress::Ipv4(v4.into()),
            IpAddr::V6(v6) => IpAddress::Ipv6(v6.into()),
        })
        .collect();
    let dns_servers = if dns_servers.is_empty() {
        vec![IpAddress::Ipv4(Ipv4Address::new(1, 1, 1, 1))]
    } else {
        dns_servers
    };
    let dns_handle = sockets.add(dns::Socket::new(&dns_servers, vec![]));

    let mut wg_buf = vec![0u8; MAX_WG_PKT + WG_OVERHEAD_BUF];
    let mut udp_rx_buf = vec![0u8; MAX_WG_PKT + WG_OVERHEAD_BUF];

    // Kick off initial WireGuard handshake immediately
    if let TunnResult::WriteToNetwork(pkt) = tunn.format_handshake_initiation(&mut wg_buf, false) {
        let _ = udp.send(pkt);
        shared.tx_bytes.fetch_add(pkt.len() as u64, Ordering::Relaxed);
    }

    let mut conns: Vec<BridgeConn> = Vec::new();
    let mut next_ephemeral_port: u16 = 49152;
    let mut last_timer = Instant::now();
    let mut connected_once = false;
    let connect_started = Instant::now();
    let mut io_buf = vec![0u8; PROXY_READ_BUF];

    while !stop.load(Ordering::Acquire) && !shared.shutdown.load(Ordering::Acquire) {
        let now = SmolInstant::now();

        // 1. Drain incoming UDP packets from WireGuard peer
        loop {
            match udp.recv(&mut udp_rx_buf) {
                Ok(n) if n > 0 => {
                    shared.rx_bytes.fetch_add(n as u64, Ordering::Relaxed);
                    let mut res = tunn.decapsulate(None, &udp_rx_buf[..n], &mut wg_buf);
                    loop {
                        match res {
                            TunnResult::WriteToNetwork(pkt) => {
                                let _ = udp.send(pkt);
                                shared.tx_bytes.fetch_add(pkt.len() as u64, Ordering::Relaxed);
                                res = tunn.decapsulate(None, &[], &mut wg_buf);
                            }
                            TunnResult::WriteToTunnelV4(pkt, _)
                            | TunnResult::WriteToTunnelV6(pkt, _) => {
                                device.rx_queue.push_back(pkt.to_vec());
                                break;
                            }
                            TunnResult::Done | TunnResult::Err(_) => break,
                        }
                    }
                }
                Ok(_) => break,
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        // 2. WireGuard timers & handshake status
        if last_timer.elapsed() >= Duration::from_millis(200) {
            last_timer = Instant::now();
            if let TunnResult::WriteToNetwork(pkt) = tunn.update_timers(&mut wg_buf) {
                let _ = udp.send(pkt);
                shared.tx_bytes.fetch_add(pkt.len() as u64, Ordering::Relaxed);
            }
            let (last_hs, _, _, _, _) = tunn.stats();
            if last_hs.is_some() && !connected_once {
                connected_once = true;
                shared.vpn_connected.store(true, Ordering::Release);
                set_status(&shared.status, VpnStatus::Connected);
            } else if !connected_once && connect_started.elapsed() > Duration::from_secs(20) {
                fail_tunnel(&shared, "WireGuard handshake timed out".to_string());
                return;
            }
        }

        // 3. Accept newly queued proxy requests
        loop {
            match req_rx.try_recv() {
                Ok(mut req) => {
                    let _ = req.client.set_nonblocking(true);
                    let parsed_ip = req.host.parse::<IpAddr>().ok();
                    if let Some(ip) = parsed_ip {
                        let smol_ip = ip_to_smol(ip);
                        if let Some(sock_handle) =
                            open_smol_tcp(&mut iface, &mut sockets, smol_ip, req.port, &mut next_ephemeral_port)
                        {
                            conns.push(BridgeConn {
                                client: req.client,
                                port: req.port,
                                is_connect: req.is_connect,
                                client_to_remote: req.initial_payload,
                                remote_to_client: Vec::new(),
                                phase: BridgePhase::Connecting {
                                    socket: sock_handle,
                                    started: Instant::now(),
                                },
                            });
                        } else {
                            let _ = req.client.write_all(
                                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                    } else {
                        let dns_sock = sockets.get_mut::<dns::Socket>(dns_handle);
                        let qtype = if has_v4 { DnsQueryType::A } else { DnsQueryType::Aaaa };
                        match dns_sock.start_query(iface.context(), &req.host, qtype) {
                            Ok(query) => {
                                conns.push(BridgeConn {
                                    client: req.client,
                                    port: req.port,
                                    is_connect: req.is_connect,
                                    client_to_remote: req.initial_payload,
                                    remote_to_client: Vec::new(),
                                    phase: BridgePhase::ResolvingDns {
                                        query,
                                        started: Instant::now(),
                                    },
                                });
                            }
                            Err(_) => {
                                let _ = req.client.write_all(
                                    b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        // 4. Poll smoltcp stack
        let _ = iface.poll(now, &mut device, &mut sockets);

        // 5. Pump all active bridge connections
        let mut i = 0;
        while i < conns.len() {
            let mut drop_conn = false;
            let mut remove_socket: Option<SocketHandle> = None;
            let mut transition: Option<BridgePhase> = None;

            let conn = &mut conns[i];
            match &mut conn.phase {
                BridgePhase::ResolvingDns { query, started } => {
                    let dns_sock = sockets.get_mut::<dns::Socket>(dns_handle);
                    match dns_sock.get_query_result(*query) {
                        Ok(addrs) => {
                            if let Some(ip) = addrs.first().copied() {
                                if let Some(sock_handle) = open_smol_tcp(
                                    &mut iface,
                                    &mut sockets,
                                    ip,
                                    conn.port,
                                    &mut next_ephemeral_port,
                                ) {
                                    transition = Some(BridgePhase::Connecting {
                                        socket: sock_handle,
                                        started: Instant::now(),
                                    });
                                } else {
                                    let _ = conn.client.write_all(
                                        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                    );
                                    drop_conn = true;
                                }
                            } else {
                                let _ = conn.client.write_all(
                                    b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                                drop_conn = true;
                            }
                        }
                        Err(GetQueryResultError::Pending) => {
                            if started.elapsed() > Duration::from_secs(12) {
                                let _ = conn.client.write_all(
                                    b"HTTP/1.1 504 Gateway Timeout\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                                drop_conn = true;
                            }
                        }
                        Err(GetQueryResultError::Failed) => {
                            let _ = conn.client.write_all(
                                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                            drop_conn = true;
                        }
                    }
                }
                BridgePhase::Connecting { socket, started } => {
                    let sh = *socket;
                    let state = sockets.get_mut::<tcp::Socket>(sh).state();
                    match state {
                        TcpState::Established => {
                            if conn.is_connect {
                                conn.remote_to_client
                                    .extend_from_slice(b"HTTP/1.1 200 Connection Established\r\n\r\n");
                            }
                            transition = Some(BridgePhase::Open {
                                socket: sh,
                                client_eof: false,
                                remote_eof: false,
                            });
                        }
                        TcpState::Closed | TcpState::Closing | TcpState::TimeWait => {
                            let _ = conn.client.write_all(
                                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                            remove_socket = Some(sh);
                            drop_conn = true;
                        }
                        _ => {
                            if started.elapsed() > Duration::from_secs(15) {
                                sockets.get_mut::<tcp::Socket>(sh).abort();
                                remove_socket = Some(sh);
                                let _ = conn.client.write_all(
                                    b"HTTP/1.1 504 Gateway Timeout\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                                drop_conn = true;
                            }
                        }
                    }
                }
                BridgePhase::Open {
                    socket,
                    client_eof,
                    remote_eof,
                } => {
                    let sh = *socket;
                    // Read from local WebView2 socket -> client_to_remote buffer
                    if !*client_eof && conn.client_to_remote.len() < TCP_BUF_SIZE {
                        match conn.client.read(&mut io_buf) {
                            Ok(0) => *client_eof = true,
                            Ok(n) => conn.client_to_remote.extend_from_slice(&io_buf[..n]),
                            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {}
                            Err(_) => *client_eof = true,
                        }
                    }

                    let sock_active = {
                        let sock = sockets.get_mut::<tcp::Socket>(sh);

                        // Write client_to_remote -> smoltcp TCP socket
                        if !conn.client_to_remote.is_empty() && sock.can_send() {
                            if let Ok(sent) = sock.send_slice(&conn.client_to_remote) {
                                conn.client_to_remote.drain(..sent);
                            }
                        }
                        if *client_eof && conn.client_to_remote.is_empty() && sock.may_send() {
                            sock.close();
                        }

                        // Read from smoltcp TCP socket -> remote_to_client buffer
                        if sock.can_recv() && conn.remote_to_client.len() < TCP_BUF_SIZE {
                            if let Ok(n) = sock.recv_slice(&mut io_buf) {
                                if n > 0 {
                                    conn.remote_to_client.extend_from_slice(&io_buf[..n]);
                                }
                            }
                        } else if !sock.may_recv() {
                            *remote_eof = true;
                        }

                        sock.is_active()
                    };

                    // Write remote_to_client -> local WebView2 socket
                    if !conn.remote_to_client.is_empty() {
                        match conn.client.write(&conn.remote_to_client) {
                            Ok(n) => {
                                conn.remote_to_client.drain(..n);
                            }
                            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {}
                            Err(_) => {
                                sockets.get_mut::<tcp::Socket>(sh).abort();
                                remove_socket = Some(sh);
                                drop_conn = true;
                            }
                        }
                    }

                    if !drop_conn
                        && *remote_eof
                        && conn.remote_to_client.is_empty()
                        && (!sock_active || *client_eof)
                    {
                        let _ = conn.client.shutdown(std::net::Shutdown::Write);
                        remove_socket = Some(sh);
                        drop_conn = true;
                    }
                }
            }

            if let Some(sh) = remove_socket {
                sockets.remove(sh);
            }
            if let Some(next_phase) = transition {
                conns[i].phase = next_phase;
            }
            if drop_conn {
                conns.swap_remove(i);
            } else {
                i += 1;
            }
        }

        // 6. Encrypt and flush outbound IP packets from smoltcp -> WireGuard UDP
        let _ = iface.poll(SmolInstant::now(), &mut device, &mut sockets);
        while let Some(ip_pkt) = device.tx_queue.pop_front() {
            if let TunnResult::WriteToNetwork(wg_pkt) = tunn.encapsulate(&ip_pkt, &mut wg_buf) {
                let _ = udp.send(wg_pkt);
                shared.tx_bytes.fetch_add(wg_pkt.len() as u64, Ordering::Relaxed);
            }
        }

        thread::sleep(Duration::from_millis(2));
    }

    // Clean up any open sockets on disconnect
    for conn in conns {
        match conn.phase {
            BridgePhase::Connecting { socket, .. } | BridgePhase::Open { socket, .. } => {
                sockets.remove(socket);
            }
            BridgePhase::ResolvingDns { .. } => {}
        }
    }
    shared.vpn_connected.store(false, Ordering::Release);
}

fn fail_tunnel(shared: &SharedState, msg: String) {
    shared.vpn_connected.store(false, Ordering::Release);
    shared.vpn_enabled.store(false, Ordering::Release);
    set_status(&shared.status, VpnStatus::Error(msg));
}

fn ip_to_smol(ip: IpAddr) -> IpAddress {
    match ip {
        IpAddr::V4(v4) => IpAddress::Ipv4(v4.into()),
        IpAddr::V6(v6) => IpAddress::Ipv6(v6.into()),
    }
}

fn open_smol_tcp(
    iface: &mut Interface,
    sockets: &mut SocketSet<'_>,
    remote_ip: IpAddress,
    remote_port: u16,
    next_port: &mut u16,
) -> Option<SocketHandle> {
    let rx_buf = tcp::SocketBuffer::new(vec![0u8; TCP_BUF_SIZE]);
    let tx_buf = tcp::SocketBuffer::new(vec![0u8; TCP_BUF_SIZE]);
    let mut sock = tcp::Socket::new(rx_buf, tx_buf);
    let local_port = *next_port;
    *next_port = if *next_port >= 65000 {
        49152
    } else {
        *next_port + 1
    };
    if sock
        .connect(iface.context(), (remote_ip, remote_port), local_port)
        .is_err()
    {
        return None;
    }
    Some(sockets.add(sock))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_CONF: &str = r#"
# My WireGuard config
[Interface]
PrivateKey = cOFA+3p6H8i0e8R1jK2L3mN4oP5qR6sT7uV8wX9yZ0A=
Address = 10.66.66.2/32, fd42:42:42::2/128
DNS = 1.1.1.1, 9.9.9.9 ; quad9
MTU = 1380

[Peer]
PublicKey = A0Zy9Xw8Vu7Ts6Rq5Po4Nm3Lk2Ji1Rh8e0i8H6p3+FA=
PresharedKey = B1Zy9Xw8Vu7Ts6Rq5Po4Nm3Lk2Ji1Rh8e0i8H6p3+FA=
Endpoint = vpn.example.com:51820
AllowedIPs = 0.0.0.0/0, ::/0
PersistentKeepalive = 21
"#;

    #[test]
    fn parses_valid_wireguard_conf() {
        let cfg = WireGuardConfig::parse(SAMPLE_CONF).expect("should parse");
        assert_eq!(cfg.interface.addresses.len(), 2);
        assert_eq!(cfg.interface.dns.len(), 2);
        assert_eq!(cfg.interface.mtu, 1380);
        assert_eq!(cfg.peer.endpoint, "vpn.example.com:51820");
        assert!(cfg.peer.preshared_key.is_some());
        assert_eq!(cfg.peer.persistent_keepalive, Some(21));
    }

    #[test]
    fn rejects_missing_required_fields() {
        assert!(WireGuardConfig::parse("[Interface]\nAddress = 10.0.0.2/32\n").is_err());
        let no_peer = "[Interface]\nPrivateKey = cOFA+3p6H8i0e8R1jK2L3mN4oP5qR6sT7uV8wX9yZ0A=\nAddress = 10.0.0.2/32\n";
        assert!(WireGuardConfig::parse(no_peer).is_err());
    }

    #[test]
    fn parses_host_port_variants() {
        assert_eq!(parse_host_port("example.com", 443), Some(("example.com".into(), 443)));
        assert_eq!(parse_host_port("example.com:8443", 443), Some(("example.com".into(), 8443)));
        assert_eq!(parse_host_port("[::1]:8080", 80), Some(("::1".into(), 8080)));
        assert_eq!(parse_host_port("[2606:4700::1]", 443), Some(("2606:4700::1".into(), 443)));
    }

    #[test]
    fn store_import_select_delete() {
        let mut store = VpnStore::default();
        let p = store.import_conf_str("Singapore", SAMPLE_CONF).expect("import");
        assert_eq!(store.profiles.len(), 1);
        assert_eq!(store.active_profile_id.as_deref(), Some(p.id.as_str()));
        assert!(store.delete_profile(&p.id));
        assert!(store.profiles.is_empty());
        assert!(store.active_profile_id.is_none());
    }
}
