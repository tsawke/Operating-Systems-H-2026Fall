const P0: &[u8] = include_bytes_aligned::include_bytes_aligned!(32,"../../target/user_prog/priority");
const P1: &[u8] = include_bytes_aligned::include_bytes_aligned!(32,"../../target/user_prog/timer");
pub fn init(){super::USER_PROGS.call_once(||{let mut p=alloc::collections::BTreeMap::new();p.insert("priority",P0);p.insert("timer",P1);p});}
