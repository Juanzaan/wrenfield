//! End-to-end tests for the chat model: parse, filter, route, stack, evict, serde.

use crate::chatmodel::{
    ChatFilters, ChatLog, ChatMessage, ChatModelConfig, ChatTab, ChatTabKind, ChatTabs,
    ProfanityFilter, PushOutcome, TabList, TabListEntry, TabSortKey, TAB_ALL,
};
use crate::chatmodel::log::ChatLogSnapshot;

fn pipeline_tabs() -> ChatTabs {
    let mut tabs = ChatTabs::default();
    tabs.normalize();
    let mut party = ChatTab::new("party", "Party", ChatTabKind::Custom);
    party.add_pattern("Party >*").unwrap();
    tabs.add(party).unwrap();
    let mut trade = ChatTab::new("trade", "Trade", ChatTabKind::Custom);
    trade.add_pattern("*trade*").unwrap();
    trade.add_pattern("-*spam*").unwrap();
    tabs.add(trade).unwrap();
    tabs
}

fn profanity() -> ChatFilters {
    ChatFilters {
        profanity: ProfanityFilter {
            enabled: true,
            words: vec!["damn".into()],
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn pipeline_parse_filter_route_stack() {
    let filters = profanity();
    let mut tabs = pipeline_tabs();
    let mut log = ChatModelConfig::default().to_log();

    let raw = "§9Party §8> §fNotch: §cdamn";
    let mut first = ChatMessage::new(1_000, raw);
    assert_eq!(first.plain, "Party > Notch: damn");
    assert_eq!(first.channel, crate::chatmodel::ChatChannel::Party);
    assert!(filters.apply(&mut first));
    assert_eq!(first.plain, "Party > Notch: d***");
    let matched = tabs.route(&mut first);
    assert!(matched.contains(&"party".to_string()));
    assert_eq!(first.tab_id.as_deref(), Some("party"));
    assert_eq!(log.push(first), PushOutcome::Added);

    // Same line two seconds later stacks instead of appending.
    let mut second = ChatMessage::new(3_000, raw);
    filters.apply(&mut second);
    assert_eq!(log.push(second), PushOutcome::Stacked { count: 2 });
    assert_eq!(log.len(), 1);

    // A different line, or the same one after the window, appends.
    let mut third = ChatMessage::new(20_000, raw);
    filters.apply(&mut third);
    assert_eq!(log.push(third), PushOutcome::Added);
    assert_eq!(log.len(), 2);
}

#[test]
fn pipeline_caps_hostile_text_at_every_stage() {
    let mut hostile = String::from("§9Party §8> §fNotch: ");
    for i in 0..20_000 {
        hostile.push_str(&format!("§{}x§z ", char::from(b'a' + (i % 6) as u8)));
    }
    let mut message = ChatMessage::new(0, &hostile);
    assert!(message.raw.chars().count() <= crate::chatmodel::MAX_MESSAGE_CHARS);
    assert!(message.segments.len() <= crate::chatmodel::MAX_SEGMENTS);

    let filters = profanity();
    filters.apply(&mut message);
    let mut tabs = pipeline_tabs();
    tabs.route(&mut message);
    assert!(message.tab_id.is_some());

    let mut log = ChatLog::new(2);
    log.push(message);
    log.push(ChatMessage::new(1, "next"));
    log.push(ChatMessage::new(2, "next again"));
    assert_eq!(log.len(), 2);
    assert_eq!(log.dropped(), 1);
}

#[test]
fn hostile_glob_does_not_hang() {
    // A pattern built to blow up a recursive matcher, kept inside the length cap.
    let pattern = format!("{}b", "*a".repeat(crate::chatmodel::MAX_PATTERN_CHARS / 4));
    let text = "a".repeat(crate::chatmodel::MAX_MESSAGE_CHARS);
    assert!(!crate::chatmodel::glob_match(&pattern, &text));
    // Truncation at the cap still returns, it never loops.
    let overlong = "*a".repeat(crate::chatmodel::MAX_PATTERN_CHARS);
    let _ = crate::chatmodel::glob_match(&overlong, &text);
}

#[test]
fn config_serde_clamps_and_builds() {
    let config = ChatModelConfig::default();
    let json = serde_json::to_string(&config).unwrap();
    let hostile = json
        .replace("\"maxMessages\":500", "\"maxMessages\":999999")
        .replace("\"stackWindowMs\":10000", "\"stackWindowMs\":999999999");
    let loaded = ChatModelConfig::from_json(&hostile).unwrap();
    assert_eq!(loaded.max_messages, crate::chatmodel::MAX_MESSAGES);
    assert_eq!(loaded.stack_window_ms, crate::chatmodel::MAX_STACK_WINDOW_MS);
    assert_eq!(loaded.to_log().cap(), crate::chatmodel::MAX_MESSAGES);
    let tabs = loaded.to_tabs();
    assert_eq!(tabs.active_id(), Some(TAB_ALL));
    assert!(tabs.find(TAB_ALL).is_some());
    assert!(tabs.find(crate::chatmodel::TAB_PM).is_some());
}

#[test]
fn tab_ops_full_cycle() {
    let mut tabs = pipeline_tabs();
    tabs.set_active("trade").unwrap();
    assert_eq!(tabs.active_id(), Some("trade"));

    // A matching trade line goes to the trade tab and the ALL tab, unread on ALL.
    let mut message = ChatMessage::new(0, "Alex: trade offer");
    let matched = tabs.route(&mut message);
    assert_eq!(message.tab_id.as_deref(), Some("trade"));
    assert!(matched.contains(&TAB_ALL.to_string()));
    assert!(tabs.find("trade").unwrap().unread == 0); // active
    assert_eq!(tabs.find(TAB_ALL).unwrap().unread, 1);

    // Negation keeps spam out of trade.
    let mut spam = ChatMessage::new(1, "trade spam");
    let matched = tabs.route(&mut spam);
    assert!(!matched.contains(&"trade".to_string()));
    assert_eq!(spam.tab_id.as_deref(), Some(TAB_ALL));

    // Reorder then remove.
    tabs.reorder(&["trade", "party", TAB_ALL, crate::chatmodel::TAB_PM]).unwrap();
    assert_eq!(tabs.tabs[0].id, "trade");
    tabs.rename("trade", "Deals").unwrap();
    assert_eq!(tabs.find("trade").unwrap().name, "Deals");
    tabs.remove("trade").unwrap();
    assert!(tabs.find("trade").is_none());

    // Active tab was removed: the first remaining tab takes over.
    assert_eq!(tabs.active_id(), Some("party"));
}

#[test]
fn tablist_end_to_end() {
    let mut list = TabList::new();
    list.set_header_footer("§6Hypixel", "§7players");
    for (uuid, name, ping, team) in [
        ("u1", "Notch", 40u16, "red"),
        ("u2", "Alex", 10, "blue"),
        ("u3", "Steve", 90, "red"),
    ] {
        let mut entry = TabListEntry::new(uuid, name);
        entry.ping = Some(ping);
        entry.team = Some(team.into());
        entry.display_name = format!("§f{name}");
        list.upsert(entry).unwrap();
    }
    let by_ping: Vec<&str> = list.sorted(TabSortKey::Ping).iter().map(|e| e.name.as_str()).collect();
    assert_eq!(by_ping, vec!["Alex", "Notch", "Steve"]);
    let by_team: Vec<&str> = list.sorted(TabSortKey::Team).iter().map(|e| e.name.as_str()).collect();
    assert_eq!(by_team, vec!["Alex", "Notch", "Steve"]);

    list.set_ping("u2", None);
    let by_ping: Vec<&str> = list.sorted(TabSortKey::Ping).iter().map(|e| e.name.as_str()).collect();
    assert_eq!(by_ping, vec!["Notch", "Steve", "Alex"]);

    let json = serde_json::to_string(&list).unwrap();
    assert_eq!(serde_json::from_str::<TabList>(&json).unwrap(), list);
    assert_eq!(list.remove("u1").unwrap().name, "Notch");
}

#[test]
fn snapshot_round_trip() {
    let mut log = ChatLog::new(5);
    for i in 0..8 {
        log.push(ChatMessage::new(i, &format!("§aline {i}")));
    }
    let snapshot = ChatLogSnapshot::from(&log);
    let json = serde_json::to_string(&snapshot).unwrap();
    let restored = serde_json::from_str::<ChatLogSnapshot>(&json).unwrap().into_log(5);
    assert_eq!(restored.len(), 5);
    assert_eq!(restored.last().unwrap().plain, "line 7");
    assert_eq!(restored.get(0).unwrap().plain, "line 3");
}
