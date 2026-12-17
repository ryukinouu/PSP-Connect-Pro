// Part of PSP-Connect Pro. Copyright (C) 2026 Mahir Hassan. All rights reserved.
// Not covered by the licence of the files outside this folder.

//! What Raven Suite Pro adds to friends (pc/app/src/friends.rs, whose worker this continues):
//! adding a friend first, and inviting a friend into the game this PC hosts.

use super::*;

impl Worker {
    /// Adds the friend with `key` before they added this PC. False without Raven Suite Pro: then
    /// they can only be added back.
    pub(super) fn add_first(&mut self, id: &Identity, key: [u8; 32]) -> bool {
        if !(self.pro)() {
            return false;
        }
        let Some(p) = Peer::new(id, key, &Saved::default()) else {
            self.problem(Some(not_a_code()));
            return true;
        };
        self.peers.push(p);
        self.save_peers();
        self.update(|s| s.problem = None);
        self.toast("Added. Send them your friend code too: you are friends once they add you");
        true
    }

    /// Invites the friend with `code` into the game this PC hosts: the join code goes to them
    /// alone, in this PC's presence.
    pub(super) fn invite(&mut self, code: &str, join: &str) {
        if !(self.pro)() {
            return self.problem(Some(PRO_TO_INVITE.into()));
        }
        let Some(key) = parse_code(code) else { return };
        let Some(p) = self.peers.iter().find(|p| p.key == key && p.circle.is_some()) else { return };
        let sent = Sent { mark: mark(&p.pair, "invite"), at: now_unix(), join: Some(b64(&seal(&p.pair, b"invite", join.as_bytes()))) };
        let name = p.shown_name();
        let ask = ask_id(&p.code);
        self.invites.retain(|(s, _)| s.mark != sent.mark);
        self.invites.push((sent, Instant::now()));
        self.dismissed.extend(self.first_seen.keys().filter(|k| k.starts_with(&ask)).cloned().collect::<Vec<_>>());
        self.publish_at = Some(Instant::now());
        self.update(|s| s.problem = None);
        self.toast(format!("Invited {name}"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{code, dir_of, fast, friend, pc, wait};
    use super::super::*;

    /// Ana (Pro) and Ben (no Pro) become friends: Ana adds first, Ben adds back.
    fn ana_and_ben(test: &str, stores: [Arc<dyn Store>; 2], secs: u64, timing: Timing) -> (Friends, Friends, String, String) {
        let [store, ben_store] = stores;
        let (ana, ben) = (pc(test, "Ana", store.clone(), true, timing.clone()), pc(test, "Ben", ben_store, false, timing));
        let (a, b) = (code(&ana), code(&ben));
        ben.send(Do::Add(a.clone()));
        wait(&ben, secs, "Ben cannot add Ana first", |s| s.problem.as_deref() == Some(PRO_TO_ADD));
        ana.send(Do::Add(b.clone()));
        let (s, toasts) = wait(&ana, secs, "Ana waits for Ben", |s| s.synced.as_ref().is_some_and(|y| y.sent.iter().any(|p| p.code == b)));
        assert!(friend(&s, &b).is_none());
        assert!(toasts.iter().any(|t| t.starts_with("Added")), "{toasts:?}");
        // Once Ana's record for Ben is out there, Ben adds her back for free.
        let ben_id = Identity::load(&dir_of(&format!("{test}-Ben"))).unwrap();
        let ana_key = parse_code(&a).unwrap();
        let salt = circle_salt(&ben_id.pair_key(&ana_key).unwrap());
        let deadline = Instant::now() + Duration::from_secs(secs);
        while store.get(&ana_key, Some(&salt)).is_none() {
            assert!(Instant::now() < deadline, "Ana's record for Ben");
            thread::sleep(Duration::from_millis(50));
        }
        ben.send(Do::Add(a.clone()));
        wait(&ben, secs, "Ben adds Ana back", |s| friend(s, &a).is_some());
        let (_, toasts) = wait(&ana, secs, "Ana sees Ben as a friend, online", |s| friend(s, &b).is_some_and(|f| f.online && f.name == "Ben"));
        assert!(toasts.iter().any(|t| t == "You and Ben are friends now"), "{toasts:?}");
        wait(&ben, secs, "Ben sees Ana online", |s| friend(s, &a).is_some_and(|f| f.online && f.name == "Ana"));
        (ana, ben, a, b)
    }

    #[test]
    fn friends_add_each_other_see_each_other_and_invite() {
        let store: Arc<dyn Store> = Arc::new(Memory::default());
        let (ana, ben, a, b) = ana_and_ben("invite", [store.clone(), store.clone()], 10, fast());

        // What Ana's PSP plays and that she hosts reach Ben.
        ana.send(Do::Presence { game: Some("BlazBlue".into()), hosting: true });
        wait(&ben, 10, "Ben sees Ana host", |s| friend(s, &a).is_some_and(|f| f.hosting && f.game.as_deref() == Some("BlazBlue")));

        // Ben asks, Ana invites; the invite carries the join code to Ben alone.
        ben.send(Do::Ask(a.clone()));
        let (s, toasts) = wait(&ana, 10, "Ana hears Ben ask", |s| s.synced.as_ref().is_some_and(|y| y.asks.len() == 1));
        assert!(toasts.contains(&"Ben asks to join your game".to_string()), "{toasts:?}");
        assert_eq!(s.synced.unwrap().asks[0].from, b);
        ana.send(Do::Invite { code: b.clone(), join: "PSPC-JOIN".into() });
        let (s, toasts) = wait(&ben, 10, "Ben gets the invite", |s| s.synced.as_ref().is_some_and(|y| y.invites.len() == 1));
        let invite = s.synced.unwrap().invites[0].clone();
        assert_eq!((invite.join.as_str(), invite.name.as_str(), invite.game.as_deref()), ("PSPC-JOIN", "Ana", Some("BlazBlue")));
        assert!(toasts.contains(&"Ana invites you to play BlazBlue".to_string()), "{toasts:?}");
        wait(&ana, 10, "the invite answered the ask", |s| s.synced.as_ref().is_some_and(|y| y.asks.is_empty()));
        ben.send(Do::DismissInvite(invite.id.clone()));
        wait(&ben, 10, "dismissed", |s| s.synced.as_ref().is_some_and(|y| y.invites.is_empty()));

        // Without Pro, Ben cannot invite.
        ben.send(Do::Presence { game: None, hosting: true });
        ben.send(Do::Invite { code: a.clone(), join: "PSPC-B".into() });
        wait(&ben, 10, "inviting is Pro", |s| s.problem.as_deref() == Some(PRO_TO_INVITE));

        // Ben switches off: Ana sees him offline at once.
        ben.send(Do::TurnOff);
        wait(&ana, 10, "Ben offline", |s| friend(s, &b).is_some_and(|f| !f.online && f.seen.is_some()));
        ana.stop();
        ben.stop();
    }

    #[test]
    fn a_friend_removed_can_no_longer_read() {
        let store: Arc<dyn Store> = Arc::new(Memory::default());
        let (ana, ben, a, b) = ana_and_ben("remove", [store.clone(), store.clone()], 10, fast());
        let cai = pc("remove", "Cai", store.clone(), true, fast());
        let c = code(&cai);
        cai.send(Do::Add(a.clone()));
        ana.send(Do::Add(c.clone()));
        wait(&ana, 10, "Ana and Cai", |s| friend(s, &c).is_some_and(|f| f.online));
        wait(&cai, 10, "Cai sees Ana", |s| friend(s, &a).is_some_and(|f| f.online));

        ana.send(Do::Remove(b.clone()));
        wait(&ana, 10, "Ben gone from Ana's list", |s| s.synced.as_ref().is_some_and(|y| y.friend(&b).is_none() && y.sent.is_empty()));
        // Ben no longer has Ana's circle key: she becomes someone he waits for.
        wait(&ben, 20, "Ben waits for Ana again", |s| s.synced.as_ref().is_some_and(|y| y.sent.iter().any(|p| p.code == a)));
        // Cai got the new key and still sees Ana, hosting now.
        ana.send(Do::Presence { game: Some("MHFU".into()), hosting: true });
        wait(&cai, 10, "Cai still sees Ana", |s| friend(s, &a).is_some_and(|f| f.online && f.game.as_deref() == Some("MHFU")));
        for f in [ana, ben, cai] {
            f.stop();
        }
    }

    #[test]
    fn friends_kept_across_a_restart_and_forgotten() {
        let store: Arc<dyn Store> = Arc::new(Memory::default());
        let (ana, ben, a, b) = ana_and_ben("restart", [store.clone(), store.clone()], 10, fast());
        ana.stop();
        let dir = dir_of("restart-Ana");
        let s2 = store.clone();
        let again = Friends::start(
            Options { dir: dir.clone(), store: Box::new(move || Ok(s2.clone())), pro: Box::new(|| true), timing: fast() },
            Box::new(|| {}),
        );
        assert_eq!(code(&again), a, "the same key");
        let (_, toasts) = wait(&again, 10, "Ben again", |s| friend(s, &b).is_some_and(|f| f.online));
        assert!(!toasts.iter().any(|t| t.contains("are friends now")), "not news: {toasts:?}");
        again.send(Do::Forget);
        wait(&again, 10, "forgotten", |s| s.code.is_none() && !s.on);
        assert!(!dir.join(KEY_FILE).exists());
        wait(&ben, 10, "Ana offline for Ben", |s| friend(s, &a).is_some_and(|f| !f.online));
        again.stop();
        ben.stop();
    }

    /// Two PCs through a DHT of ten nodes on this PC (mainline's test network).
    #[test]
    fn through_a_test_dht() {
        let net = mainline::Testnet::new(10).unwrap();
        let stores = [Dht::with_bootstrap(&net.bootstrap).unwrap(), Dht::with_bootstrap(&net.bootstrap).unwrap()];
        let (ana, ben, a, _) = ana_and_ben("dht", stores, 60, fast());
        ana.send(Do::Presence { game: Some("BlazBlue".into()), hosting: true });
        wait(&ben, 60, "Ben sees Ana host", |s| friend(s, &a).is_some_and(|f| f.hosting));
        ana.stop();
        ben.stop();
    }

    /// Two PCs (two DHT clients on this one) become friends through BitTorrent's real DHT, and
    /// an invite goes from one to the other: how long each step takes.
    /// `cargo test -p pspconnect --lib -- --ignored real_dht_friends --nocapture`
    #[test]
    #[ignore]
    fn real_dht_friends() {
        let timing = Timing {
            publish: Duration::from_secs(10),
            circles: Duration::from_secs(60),
            read_online: Duration::from_secs(3),
            read_offline: Duration::from_secs(5),
            read_pending: Duration::from_secs(5),
            online_for: Duration::from_secs(40),
            invite_for: Duration::from_secs(120),
            soon: Duration::from_millis(200),
            tick: Duration::from_millis(100),
        };
        let t = Instant::now();
        let (ana, ben, _, b) = ana_and_ben("real", [Dht::start().unwrap(), Dht::start().unwrap()], 120, timing);
        println!("friends, both online, in {:.1?}", t.elapsed());
        let t = Instant::now();
        ana.send(Do::Presence { game: Some("BlazBlue".into()), hosting: true });
        ana.send(Do::Invite { code: b.clone(), join: "PSPC-REAL".into() });
        wait(&ben, 120, "Ben gets the invite", |s| s.synced.as_ref().is_some_and(|y| y.invites.iter().any(|i| i.join == "PSPC-REAL")));
        println!("the invite arrived in {:.1?}", t.elapsed());
        let t = Instant::now();
        ben.send(Do::TurnOff);
        wait(&ana, 120, "Ben offline", |s| friend(s, &b).is_some_and(|f| !f.online));
        println!("offline seen in {:.1?}", t.elapsed());
        ana.stop();
        ben.stop();
    }
}
