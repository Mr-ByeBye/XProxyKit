pub mod annotations;
pub mod clients;
pub mod config;
pub mod nodes;
pub mod storage;
pub mod v2;

pub const VERSION: &str = env!("KIT_VERSION");
pub const NEW: &str = "mixed-port: 7890
allow-lan: false
mode: rule
log-level: info
find-process-mode: strict
geo-auto-update: false
geo-update-interval: 24
proxies: []
proxy-groups: []
rules:
  - IP-CIDR,127.0.0.0/8,DIRECT,no-resolve
  - IP-CIDR,192.168.0.0/16,DIRECT,no-resolve
  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve
  - IP-CIDR,172.16.0.0/12,DIRECT,no-resolve
  - MATCH,DIRECT
";
