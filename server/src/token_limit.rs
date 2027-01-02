//! Slows down clients that keep sending wrong tokens, so that nobody can guess the right one.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Wrong tokens a client may send at once.
const BURST: u32 = 5;
/// How long it takes until one wrong token is forgotten. Long enough that someone who types wrong
/// tokens by hand is blocked too, as they are also forgotten while typing.
const INTERVAL: Duration = Duration::from_secs(60);
/// With more than this left to forget, a client is blocked.
const TOLERANCE: Duration = Duration::from_secs(INTERVAL.as_secs() * (BURST as u64 - 1));
/// Bounds the memory an attacker with many addresses can take.
const MAX_CLIENTS: usize = 10_000;

/// Counts wrong tokens per client address.
#[derive(Default)]
pub struct TokenLimit {
    /// When all wrong tokens of a client will be forgotten. Each one moves it by `INTERVAL`.
    forgotten_at: Mutex<HashMap<IpAddr, Instant>>,
}

impl TokenLimit {
    /// Counts a token if it is wrong. `Err` is how long a blocked client has to wait.
    ///
    /// A blocked client is refused whatever it sends, the right token included: if that one got
    /// another answer, guessing could go on at full speed. Being refused doesn't extend the wait.
    ///
    /// The right token doesn't reset the count. Otherwise someone who shares the address with a
    /// signed-in user could guess without limit.
    pub fn judge(&self, client: IpAddr, correct: bool, now: Instant) -> Result<(), Duration> {
        let key = client_key(client);
        // One lock for the check and the count, so that parallel requests can't slip past.
        let mut clients = self.forgotten_at.lock().unwrap();
        let known = clients.get(&key).copied();
        let left = known.map_or(Duration::ZERO, |at| at.saturating_duration_since(now));
        if left > TOLERANCE {
            return Err(left - TOLERANCE);
        }
        if correct {
            return Ok(());
        }
        if known.is_none() && clients.len() >= MAX_CLIENTS {
            make_room(&mut clients, now);
        }
        let left = left + INTERVAL;
        clients.insert(key, now + left);
        drop(clients);
        if left > TOLERANCE {
            tracing::warn!("too many wrong tokens from {client}, refusing its requests for now");
        }
        Ok(())
    }
}

/// Drops the clients with nothing left to forget, or else the one closest to that.
fn make_room(clients: &mut HashMap<IpAddr, Instant>, now: Instant) {
    clients.retain(|_, at| *at > now);
    if clients.len() >= MAX_CLIENTS {
        let first = clients.iter().min_by_key(|(_, at)| **at);
        if let Some(client) = first.map(|(client, _)| *client) {
            clients.remove(&client);
        }
    }
}

/// One IPv6 client usually has a whole /64 network, so that counts as one address.
fn client_key(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => Ipv6Addr::from_bits(v6.to_bits() & (u128::MAX << 64)).into(),
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn ip(address: &str) -> IpAddr {
        address.parse().unwrap()
    }

    /// Sends wrong tokens until the client is blocked.
    fn block(limit: &TokenLimit, client: IpAddr, now: Instant) {
        for _ in 0..BURST {
            assert_eq!(limit.judge(client, false, now), Ok(()));
        }
        assert_eq!(limit.judge(client, false, now), Err(INTERVAL));
    }

    #[test]
    fn a_blocked_client_waits_whatever_it_sends() {
        let (limit, client, start) = (TokenLimit::default(), ip("1.2.3.4"), Instant::now());
        block(&limit, client, start);
        let later = start + 4 * SECOND;
        for correct in [false, true, false, true] {
            let refused = limit.judge(client, correct, later);
            assert_eq!(refused, Err(INTERVAL - 4 * SECOND), "{correct}");
        }
        // The refused ones didn't count.
        assert_eq!(limit.judge(client, true, start + INTERVAL), Ok(()));
    }

    #[test]
    fn typing_wrong_tokens_by_hand_leads_to_a_noticeable_wait() {
        let (limit, client, start) = (TokenLimit::default(), ip("1.2.3.4"), Instant::now());
        for n in 0..BURST {
            assert_eq!(limit.judge(client, false, start + n * 5 * SECOND), Ok(()));
        }
        let next = start + BURST * 5 * SECOND;
        assert!(limit.judge(client, true, next).unwrap_err() >= 30 * SECOND);
    }

    #[test]
    fn one_more_wrong_token_is_allowed_per_interval() {
        let (limit, client, start) = (TokenLimit::default(), ip("1.2.3.4"), Instant::now());
        block(&limit, client, start);
        let later = start + INTERVAL;
        assert_eq!(limit.judge(client, false, later), Ok(()));
        assert_eq!(limit.judge(client, false, later), Err(INTERVAL));
        block(&limit, client, later + INTERVAL * BURST);
    }

    #[test]
    fn the_right_token_does_not_reset_the_count() {
        let (limit, client, now) = (TokenLimit::default(), ip("1.2.3.4"), Instant::now());
        for _ in 1..BURST {
            limit.judge(client, false, now).unwrap();
        }
        for _ in 0..100 {
            assert_eq!(limit.judge(client, true, now), Ok(()));
        }
        assert_eq!(limit.judge(client, false, now), Ok(()));
        assert!(limit.judge(client, false, now).is_err());
    }

    #[test]
    fn clients_are_counted_apart() {
        let (limit, now) = (TokenLimit::default(), Instant::now());
        block(&limit, ip("1.2.3.4"), now);
        assert!(limit.judge(ip("::ffff:1.2.3.4"), true, now).is_err());
        assert!(limit.judge(ip("1.2.3.5"), true, now).is_ok());

        block(&limit, ip("2001:db8:0:1::1"), now);
        assert!(limit.judge(ip("2001:db8:0:1:ffff::2"), true, now).is_err());
        assert!(limit.judge(ip("2001:db8:0:2::1"), true, now).is_ok());
    }

    #[test]
    fn remembers_a_bounded_number_of_clients() {
        let (limit, start) = (TokenLimit::default(), Instant::now());
        let known = |client| limit.forgotten_at.lock().unwrap().contains_key(&client);
        let count = || limit.forgotten_at.lock().unwrap().len();
        let (blocked, one_wrong) = (ip("1.2.3.4"), ip("1.2.3.5"));
        limit.judge(one_wrong, false, start).unwrap();
        let now = start + SECOND;
        block(&limit, blocked, now);
        for n in 2..MAX_CLIENTS as u32 {
            let client = IpAddr::from((0x0a00_0000 + n).to_be_bytes());
            limit.judge(client, false, now).unwrap();
        }
        assert_eq!(count(), MAX_CLIENTS);

        // The right token needs no room, and neither does a client that is known already.
        limit.judge(ip("9.9.9.9"), true, now).unwrap();
        limit.judge(ip("10.0.0.2"), false, now).unwrap();
        assert!(known(one_wrong) && count() == MAX_CLIENTS);

        // Full: the one closest to recovery goes.
        limit.judge(ip("9.9.9.9"), false, now).unwrap();
        assert!(!known(one_wrong) && known(blocked) && known(ip("9.9.9.9")));
        assert_eq!(count(), MAX_CLIENTS);

        // Later, all that have recovered go.
        let later = now + INTERVAL;
        limit.judge(ip("9.9.9.8"), false, later).unwrap();
        assert!(known(blocked) && known(ip("10.0.0.2")));
        assert_eq!(count(), 3);
    }
}
