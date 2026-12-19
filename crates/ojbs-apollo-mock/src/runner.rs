//! Scenario runner for the Apollo mock (research/46 G-09 follow-on).
//!
//! The runner replays a [`ScenarioScript`] at the plugin-message boundary: the
//! mock side is the real [`handle_inbound`](crate::handle_inbound) /
//! [`Session`](crate::Session) / REGISTER intersection logic, and the client
//! side is a scripted agent that decodes every push with the `ojbs_core` Apollo
//! codecs (`apollo::decode_any_ext`, [`json_decode`](crate::json_decode),
//! [`json_decode_module`](crate::json_decode_module)).
//!
//! # In-process assertion mode vs a live agent DLL
//!
//! `--agent in-process` (the default) keeps a bounded [`AgentModel`]: the
//! decoded message is applied to a typed view of the module families the
//! scenarios assert (waypoints, beams, borders, cooldowns, notifications,
//! titles, team, staff mods, holograms, chat) plus per-module counters and
//! last-event summaries for every other family. `expect_agent_state` probes
//! that model. It proves the wire bytes decode and the expected transition
//! happens, but it is not the agent binary: it does not run the agent's
//! `ApolloModuleState` (JNI/render push, expiry deadlines, caps beyond the
//! model's own) and it does not drive a real Minecraft client.
//!
//! `--agent <ojbs_agent.dll>` is accepted for interface compatibility and the
//! path is checked by the CLI, but live DLL driving is not wired: the report
//! says so in its `agent=` field and assertions still come from the in-process
//! model. Wiring a real agent needs the client process, not just the DLL, so
//! the honest path is the decoded-message replay documented here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ojbs_core::apollo::{
    self, ApolloAnyMessage, ApolloMessage, ApolloModuleMessage, BeamMessage, BorderMessage,
    ChatButton, ChatMessage, ChatPopup, ChatTab, CooldownMessage, DisplayBeaconBeam, DisplayBorder,
    DisplayCooldown, DisplayHologram, DisplayLiveChatMessage, DisplayNotification,
    DisplayTitle, DisplayWaypoint, HologramMessage, NotificationMessage, StaffModMessage, TeamMember,
    TeamMessage, TitleMessage,
};

use crate::scenario::{FixtureEncoding, ScenarioScript, ScriptStep};
use crate::{
    family_of, handle_inbound, json_decode, json_decode_module, offers, parse_register_channels,
    register_payload, InboundAction, Session, CHANNEL, JSON_CHANNEL, LEGACY_CHANNEL,
    MAX_PLUGIN_PAYLOAD, MAX_REGISTER_BYTES, REGISTER_CHANNEL, SUPPORTED_CHANNELS,
};

/// Where `expect_agent_state` reads from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentMode {
    /// Bounded in-process model fed by the `ojbs_core` codecs.
    InProcess,
    /// An external agent DLL the runner cannot drive (validated, not wired).
    ExternalDll(PathBuf),
}

impl AgentMode {
    pub fn label(&self) -> String {
        match self {
            Self::InProcess => "in-process".to_string(),
            Self::ExternalDll(path) => format!("external dll {} (not driven)", path.display()),
        }
    }
}

/// Knobs for one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOptions {
    pub agent: AgentMode,
    /// Keep per-step trace lines in the report.
    pub verbose: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            agent: AgentMode::InProcess,
            verbose: false,
        }
    }
}

/// One step result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    pub index: usize,
    pub name: String,
    pub label: String,
    pub ok: bool,
    pub detail: String,
    pub trace: Vec<String>,
}

/// One scenario run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    pub scenario: String,
    pub source: PathBuf,
    pub agent: String,
    pub steps: Vec<StepReport>,
    pub elapsed: Duration,
}

impl RunReport {
    pub fn passed(&self) -> usize {
        self.steps.iter().filter(|s| s.ok).count()
    }

    pub fn failed(&self) -> usize {
        self.steps.iter().filter(|s| !s.ok).count()
    }

    pub fn ok(&self) -> bool {
        self.steps.iter().all(|s| s.ok)
    }

    pub fn summary(&self) -> String {
        format!(
            "summary: {}/{} steps passed{} in {} ms (agent={})",
            self.passed(),
            self.steps.len(),
            if self.failed() == 0 {
                String::new()
            } else {
                format!(", {} failed", self.failed())
            },
            self.elapsed.as_millis(),
            self.agent
        )
    }
}

impl fmt::Display for RunReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "scenario: {} - {} steps ({})",
            self.scenario,
            self.steps.len(),
            self.source.display()
        )?;
        for step in &self.steps {
            writeln!(
                f,
                "  {} {:>2}  {} - {}",
                if step.ok { "PASS" } else { "FAIL" },
                step.index,
                step.label,
                step.detail
            )?;
            for line in &step.trace {
                writeln!(f, "        {line}")?;
            }
        }
        write!(f, "{}", self.summary())
    }
}

/// Run a loaded scenario in-process.
pub fn run_script(script: &ScenarioScript, options: &RunOptions) -> RunReport {
    let started = Instant::now();
    let mut wire = Wire::new(options.verbose);
    // The mock announces its channels on accept, before step 1 runs.
    let _ = wire.connect();
    let mut initial_trace = std::mem::take(&mut wire.trace);
    let mut steps = Vec::with_capacity(script.steps.len());
    for (index, step) in script.steps.iter().enumerate() {
        let outcome = wire.play(step);
        let (ok, detail) = match outcome {
            Ok(detail) => (true, detail),
            Err(detail) => (false, detail),
        };
        let mut trace = std::mem::take(&mut wire.trace);
        if index == 0 {
            trace.splice(0..0, initial_trace.drain(..));
        }
        steps.push(StepReport {
            index: index + 1,
            name: step.name().to_string(),
            label: step.label(),
            ok,
            detail,
            trace,
        });
    }
    RunReport {
        scenario: script.name.clone(),
        source: script.source.clone(),
        agent: options.agent.label(),
        steps,
        elapsed: started.elapsed(),
    }
}

// ---------------------------------------------------------------------------------------------
// Scripted wire: mock session on one side, agent model on the other
// ---------------------------------------------------------------------------------------------

struct Outbound {
    connection: u64,
    channel: String,
    payload: Vec<u8>,
    type_name: Option<String>,
}

struct Wire {
    session: Session,
    connected: bool,
    registered: bool,
    connection: u64,
    outbox: Vec<Outbound>,
    reply_cursor: usize,
    model: AgentModel,
    verbose: bool,
    trace: Vec<String>,
}

impl Wire {
    fn new(verbose: bool) -> Self {
        Self {
            session: Session::new(),
            connected: false,
            registered: false,
            connection: 0,
            outbox: Vec::new(),
            reply_cursor: 0,
            model: AgentModel::default(),
            verbose,
            trace: Vec::new(),
        }
    }

    fn play(&mut self, step: &ScriptStep) -> Result<String, String> {
        self.trace.clear();
        match step {
            ScriptStep::ExpectClientRegister {
                channels,
                handshake,
                expect_intersection,
            } => self.expect_client_register(channels, *handshake, expect_intersection.as_deref()),
            ScriptStep::SendFixture {
                module,
                case,
                encoding,
                binary,
                json,
            } => self.send_fixture(module, case, *encoding, binary, json.as_deref()),
            ScriptStep::SendRaw {
                channel,
                bytes,
                decodable,
                source,
            } => self.send_raw(channel.as_deref(), bytes, *decodable, source),
            ScriptStep::ExpectAgentState {
                module,
                field,
                value,
                substring,
            } => self.expect_state(module, field, value, *substring),
            ScriptStep::SleepMs(ms) => {
                std::thread::sleep(Duration::from_millis(*ms));
                Ok(format!("slept {ms} ms"))
            }
            ScriptStep::ExpectReply { matcher } => self.expect_reply(matcher),
            ScriptStep::Disconnect => self.disconnect(),
            ScriptStep::Reconnect => self.reconnect(),
        }
    }

    fn note(&mut self, line: impl Into<String>) {
        if self.verbose {
            self.trace.push(line.into());
        }
    }

    fn push_out(&mut self, channel: &str, payload: Vec<u8>, type_name: Option<String>) -> usize {
        self.outbox.push(Outbound {
            connection: self.connection,
            channel: channel.to_string(),
            payload,
            type_name,
        });
        self.outbox.len() - 1
    }

    fn connect(&mut self) -> Result<String, String> {
        self.connection += 1;
        self.session = Session::new();
        self.connected = true;
        self.registered = false;
        let ours: Vec<String> = SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect();
        let payload = register_payload(&ours);
        if parse_register_channels(&payload) != ours {
            return Err("internal: server REGISTER payload does not round-trip".into());
        }
        self.push_out(REGISTER_CHANNEL, payload, None);
        self.note(format!(
            "out {REGISTER_CHANNEL} channels={}",
            ours.join(",")
        ));
        Ok(format!(
            "connection={} out {REGISTER_CHANNEL} channels={}",
            self.connection,
            ours.join(",")
        ))
    }

    fn require_registered(&self) -> Result<(), String> {
        if !self.connected {
            return Err("client is not connected (add a reconnect step)".into());
        }
        if !self.registered {
            return Err("client has not registered on this connection (add expect_client_register)".into());
        }
        Ok(())
    }

    fn expect_client_register(
        &mut self,
        channels: &[String],
        handshake: bool,
        expect_intersection: Option<&[String]>,
    ) -> Result<String, String> {
        if !self.connected {
            return Err("client is not connected (add a reconnect step)".into());
        }
        let register = self
            .outbox
            .iter()
            .find(|out| out.connection == self.connection && out.channel == REGISTER_CHANNEL)
            .ok_or("mock did not send REGISTER on this connection")?;
        let announced = parse_register_channels(&register.payload);
        let ours: Vec<String> = SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect();
        if announced != ours {
            return Err(format!(
                "mock REGISTER announced [{}], expected [{}]",
                announced.join(","),
                ours.join(",")
            ));
        }
        let payload = register_payload(channels);
        if payload.len() > MAX_REGISTER_BYTES {
            return Err(format!(
                "client REGISTER payload is {} bytes (cap {MAX_REGISTER_BYTES})",
                payload.len()
            ));
        }
        match handle_inbound(&mut self.session, REGISTER_CHANNEL, &payload) {
            InboundAction::Registered {
                offered,
                intersection,
            } => {
                if intersection.is_empty() {
                    return Err(format!(
                        "mock intersection is empty for client channels [{}]",
                        offered.join(",")
                    ));
                }
                if let Some(expected) = expect_intersection {
                    if expected != intersection.as_slice() {
                        return Err(format!(
                            "mock intersection [{}], expected [{}]",
                            intersection.join(","),
                            expected.join(",")
                        ));
                    }
                }
                self.registered = true;
                let mut detail = format!(
                    "in {REGISTER_CHANNEL} channels={} intersection={}",
                    offered.join(","),
                    intersection.join(",")
                );
                if handshake {
                    let message = ApolloAnyMessage::PlayerHandshake(
                        apollo::PlayerHandshake::for_1_8_9(
                            apollo::LunarClientVersion::new("v0.1.0"),
                            0,
                        ),
                    );
                    let bytes = apollo::encode_any_ext(&message)
                        .ok_or("client handshake encode failed")?;
                    match handle_inbound(&mut self.session, CHANNEL, &bytes) {
                        InboundAction::Summary(line) if line.contains("handshake") => {
                            self.model.note_handshake();
                            self.note(format!("in {CHANNEL} {line}"));
                            detail.push_str(" handshake=ok");
                        }
                        other => {
                            return Err(format!(
                                "mock did not decode the client PlayerHandshakeMessage: {other:?}"
                            ))
                        }
                    }
                }
                Ok(detail)
            }
            other => Err(format!("mock refused client REGISTER: {other:?}")),
        }
    }

    fn send_fixture(
        &mut self,
        module: &str,
        case: &str,
        encoding: FixtureEncoding,
        binary: &[u8],
        json: Option<&[u8]>,
    ) -> Result<String, String> {
        self.require_registered()?;
        let binary_offered = offers(&self.session.intersection, CHANNEL);
        let json_offered = offers(&self.session.intersection, JSON_CHANNEL) && json.is_some();
        let (channel, payload) = match encoding {
            FixtureEncoding::Binary if binary_offered => (CHANNEL, binary.to_vec()),
            FixtureEncoding::Binary => {
                return Err(format!(
                    "binary route needs {CHANNEL} in the intersection [{}]",
                    self.session.intersection.join(",")
                ))
            }
            FixtureEncoding::Json if json_offered => (JSON_CHANNEL, json.expect("checked").to_vec()),
            FixtureEncoding::Json => {
                return Err(format!(
                    "json route needs {JSON_CHANNEL} in the intersection [{}] and a .json fixture for {module}/{case}",
                    self.session.intersection.join(",")
                ))
            }
            FixtureEncoding::Auto if binary_offered => (CHANNEL, binary.to_vec()),
            FixtureEncoding::Auto if json_offered => (JSON_CHANNEL, json.expect("checked").to_vec()),
            FixtureEncoding::Auto => {
                return Err(format!(
                    "no route for {module}/{case} in the intersection [{}]",
                    self.session.intersection.join(",")
                ))
            }
        };
        if payload.len() > MAX_PLUGIN_PAYLOAD {
            return Err(format!(
                "{module}/{case} payload is {} bytes (cap {MAX_PLUGIN_PAYLOAD})",
                payload.len()
            ));
        }
        let index = self.push_out(channel, payload.clone(), None);
        self.note(format!(
            "out {channel} {module}/{case} {} bytes",
            payload.len()
        ));
        let (type_name, summary) = self.client_decode(channel, &payload)?;
        self.outbox[index].type_name = Some(type_name.clone());
        Ok(format!(
            "out {channel} {module}/{case} type={type_name} {summary}"
        ))
    }

    fn send_raw(
        &mut self,
        channel: Option<&str>,
        bytes: &[u8],
        decodable: bool,
        source: &str,
    ) -> Result<String, String> {
        if !self.connected {
            return Err("client is not connected (add a reconnect step)".into());
        }
        let channel = match channel {
            Some(channel) => channel.to_string(),
            None => {
                self.require_registered()?;
                if offers(&self.session.intersection, CHANNEL) {
                    CHANNEL.to_string()
                } else if offers(&self.session.intersection, JSON_CHANNEL) {
                    JSON_CHANNEL.to_string()
                } else {
                    return Err(format!(
                        "no route in the intersection [{}]",
                        self.session.intersection.join(",")
                    ));
                }
            }
        };
        if bytes.len() > MAX_PLUGIN_PAYLOAD {
            return Err(format!(
                "{source} is {} bytes (cap {MAX_PLUGIN_PAYLOAD})",
                bytes.len()
            ));
        }
        let index = self.push_out(&channel, bytes.to_vec(), None);
        self.note(format!("out {channel} {source} {} bytes", bytes.len()));
        if !decodable {
            if channel == CHANNEL || channel == JSON_CHANNEL {
                return match self.client_decode(&channel, bytes) {
                    Ok((type_name, _)) => Err(format!(
                        "{source} decoded as {type_name} but the step expects a rejected payload"
                    )),
                    Err(_) => Ok(format!(
                        "out {channel} {source} {} bytes rejected by the client decoder",
                        bytes.len()
                    )),
                };
            }
            return Ok(format!(
                "out {channel} {source} {} bytes (channel has no client decoder)",
                bytes.len()
            ));
        }
        let (type_name, summary) = self.client_decode(&channel, bytes)?;
        self.outbox[index].type_name = Some(type_name.clone());
        Ok(format!("out {channel} type={type_name} {summary}"))
    }

    fn client_decode(&mut self, channel: &str, payload: &[u8]) -> Result<(String, String), String> {
        match channel {
            CHANNEL => {
                let message = apollo::decode_any_ext(payload)
                    .map_err(|e| format!("agent binary decode failed: {e}"))?;
                if message.is_unsupported() {
                    return Err(format!(
                        "agent has no binary arm for {}",
                        message.type_name()
                    ));
                }
                let type_name = message.type_name().to_string();
                let summary = message.summary();
                self.model.apply(&message);
                Ok((type_name, summary))
            }
            JSON_CHANNEL => {
                let first = json_decode(payload);
                if let Ok(message) = &first {
                    if !message.is_unsupported() {
                        let type_name = message.type_name().to_string();
                        let summary = message.message.summary();
                        self.model.apply(&message.message);
                        return Ok((type_name, summary));
                    }
                }
                match json_decode_module(payload) {
                    Ok(message) if !message.is_unsupported() => {
                        let type_name = message.type_name().to_string();
                        let summary = message.message.summary();
                        self.model.apply_module(&message.message).ok_or_else(|| {
                            format!("agent has no module arm for {type_name}")
                        })?;
                        Ok((type_name, summary))
                    }
                    Ok(message) => Err(format!(
                        "agent has no json arm for {}",
                        message.type_name()
                    )),
                    Err(err) => Err(format!("agent json decode failed: {err}")),
                }
            }
            other => Err(format!("no client decoder for channel '{other}'")),
        }
    }

    fn expect_state(
        &mut self,
        module: &str,
        field: &str,
        value: &str,
        substring: bool,
    ) -> Result<String, String> {
        let actual = self
            .model
            .probe(module, field)
            .ok_or_else(|| format!("no probe '{field}' for module '{module}'"))?;
        let matched = if substring {
            actual.contains(value)
        } else {
            actual == value
        };
        if matched {
            Ok(format!("{module}.{field}={actual}"))
        } else if substring {
            Err(format!(
                "{module}.{field}={actual:?}, expected to contain {value:?}"
            ))
        } else {
            Err(format!(
                "{module}.{field}={actual:?}, expected {value:?}"
            ))
        }
    }

    fn expect_reply(&mut self, matcher: &str) -> Result<String, String> {
        let normalized = matcher
            .strip_prefix(apollo::TYPE_URL_PREFIX)
            .unwrap_or(matcher);
        let channel_match = matches!(
            normalized,
            REGISTER_CHANNEL | CHANNEL | JSON_CHANNEL | LEGACY_CHANNEL
        );
        let mut seen = Vec::new();
        let mut hit: Option<(usize, String, String)> = None;
        for (index, out) in self.outbox.iter().enumerate().skip(self.reply_cursor) {
            if out.connection != self.connection {
                continue;
            }
            let matched = if channel_match {
                out.channel == normalized
            } else {
                out.type_name.as_deref() == Some(normalized)
            };
            if matched {
                hit = Some((
                    index,
                    out.channel.clone(),
                    out.type_name.clone().unwrap_or_else(|| "-".to_string()),
                ));
                break;
            }
            if seen.len() < 8 {
                seen.push(format!(
                    "{}({})",
                    out.channel,
                    out.type_name.as_deref().unwrap_or("-")
                ));
            }
        }
        if let Some((index, channel, type_name)) = hit {
            self.reply_cursor = index + 1;
            self.note(format!(
                "reply #{index} channel={channel} type={type_name}"
            ));
            return Ok(format!(
                "matched out #{index} channel={channel} type={type_name}"
            ));
        }
        if seen.is_empty() {
            Err(format!(
                "no outbound message matching '{matcher}' on connection {}",
                self.connection
            ))
        } else {
            Err(format!(
                "no outbound message matching '{matcher}' on connection {} (seen: {})",
                self.connection,
                seen.join(", ")
            ))
        }
    }

    fn disconnect(&mut self) -> Result<String, String> {
        if !self.connected {
            return Err("client is already disconnected".into());
        }
        self.connected = false;
        self.registered = false;
        Ok(format!(
            "client closed connection {}; mock session state dropped",
            self.connection
        ))
    }

    fn reconnect(&mut self) -> Result<String, String> {
        if self.connected {
            return Err("client is still connected (disconnect first)".into());
        }
        self.connect()
    }
}

// ---------------------------------------------------------------------------------------------
// In-process agent model
// ---------------------------------------------------------------------------------------------

/// Bounded typed view of what the agent would hold after decoding the pushes.
///
/// Families with typed state here: waypoint, beam, border, cooldown,
/// notification, title, team, staffmod, hologram, chat. Every family also gets
/// `count`, `present`, `last_type` and `last_summary` probes. The model is a
/// replay aid, not the agent's `ApolloModuleState`.
#[derive(Debug, Clone, Default)]
pub struct AgentModel {
    counts: BTreeMap<String, u64>,
    last: BTreeMap<String, (String, String)>,
    last_key: BTreeMap<String, String>,
    waypoints: BTreeMap<String, DisplayWaypoint>,
    beams: BTreeMap<String, DisplayBeaconBeam>,
    borders: BTreeMap<String, DisplayBorder>,
    cooldowns: BTreeMap<String, DisplayCooldown>,
    notifications: Vec<DisplayNotification>,
    titles: BTreeMap<i32, DisplayTitle>,
    team: Vec<TeamMember>,
    holograms: BTreeMap<String, DisplayHologram>,
    chat_tabs: BTreeMap<String, ChatTab>,
    chat_buttons: BTreeMap<String, ChatButton>,
    chat_popups: BTreeMap<String, ChatPopup>,
    live_chat: BTreeMap<i32, DisplayLiveChatMessage>,
    staff_mods: BTreeSet<i32>,
    last_waypoint: Option<DisplayWaypoint>,
    last_title: Option<DisplayTitle>,
    last_notification: Option<DisplayNotification>,
    last_hologram: Option<DisplayHologram>,
    last_live: Option<DisplayLiveChatMessage>,
    handshakes: u64,
}

impl AgentModel {
    /// Apply one decoded `Any` message. Returns false for `Unsupported`.
    pub fn apply(&mut self, message: &ApolloAnyMessage) -> bool {
        if message.is_unsupported() {
            return false;
        }
        let type_name = message.type_name().to_string();
        let module = family_of(&type_name).to_string();
        *self.counts.entry(module.clone()).or_default() += 1;
        self.last
            .insert(module.clone(), (type_name, message.summary()));
        match message {
            ApolloAnyMessage::Waypoint(message) => match message {
                ApolloMessage::Display(waypoint) => {
                    self.last_key
                        .insert(module.clone(), waypoint.name.clone());
                    self.last_waypoint = Some(waypoint.clone());
                    self.waypoints.insert(waypoint.name.clone(), waypoint.clone());
                }
                ApolloMessage::Show(name) | ApolloMessage::Hide(name) => {
                    self.last_key.insert(module.clone(), name.clone());
                    if let Some(waypoint) = self.waypoints.get_mut(name) {
                        waypoint.hidden = matches!(message, ApolloMessage::Hide(_));
                    }
                }
                ApolloMessage::Remove(name) => {
                    self.last_key.insert(module.clone(), name.clone());
                    self.waypoints.remove(name);
                }
                ApolloMessage::Reset => {
                    self.waypoints.clear();
                    self.last_key.remove(&module);
                }
                ApolloMessage::Unsupported(_) => {}
            },
            ApolloAnyMessage::Beam(message) => match message {
                BeamMessage::Display(beam) => {
                    self.last_key.insert(module.clone(), beam.id.clone());
                    self.beams.insert(beam.id.clone(), beam.clone());
                }
                BeamMessage::Remove(id) => {
                    self.last_key.insert(module.clone(), id.clone());
                    self.beams.remove(id);
                }
                BeamMessage::Reset => {
                    self.beams.clear();
                    self.last_key.remove(&module);
                }
            },
            ApolloAnyMessage::Border(message) => match message {
                BorderMessage::Display(border) => {
                    self.last_key.insert(module.clone(), border.id.clone());
                    self.borders.insert(border.id.clone(), border.clone());
                }
                BorderMessage::Remove(id) => {
                    self.last_key.insert(module.clone(), id.clone());
                    self.borders.remove(id);
                }
                BorderMessage::Reset => {
                    self.borders.clear();
                    self.last_key.remove(&module);
                }
            },
            ApolloAnyMessage::Cooldown(message) => match message {
                CooldownMessage::Display(cooldown) => {
                    self.last_key
                        .insert(module.clone(), cooldown.name.clone());
                    self.cooldowns
                        .insert(cooldown.name.clone(), cooldown.clone());
                }
                CooldownMessage::Remove(name) => {
                    self.last_key.insert(module.clone(), name.clone());
                    self.cooldowns.remove(name);
                }
                CooldownMessage::Reset => {
                    self.cooldowns.clear();
                    self.last_key.remove(&module);
                }
            },
            ApolloAnyMessage::Notification(message) => match message {
                NotificationMessage::Display(notification) => {
                    self.last_notification = Some(notification.clone());
                    self.notifications.push(notification.clone());
                    if self.notifications.len() > 8 {
                        self.notifications.remove(0);
                    }
                }
                NotificationMessage::Reset => self.notifications.clear(),
            },
            ApolloAnyMessage::Title(message) => match message {
                TitleMessage::Display(title) => {
                    self.last_title = Some(title.clone());
                    self.titles.insert(title.title_type, title.clone());
                }
                TitleMessage::Reset => self.titles.clear(),
            },
            ApolloAnyMessage::Team(message) => match message {
                TeamMessage::Update(update) => self.team = update.members.clone(),
                TeamMessage::Reset => self.team.clear(),
            },
            ApolloAnyMessage::StaffMod(message) => match message {
                StaffModMessage::Enable(enable) => {
                    self.staff_mods.extend(enable.staff_mods.iter().copied());
                }
                StaffModMessage::Disable(disable) => {
                    for id in &disable.staff_mods {
                        self.staff_mods.remove(id);
                    }
                }
            },
            ApolloAnyMessage::Hologram(message) => match message {
                HologramMessage::Display(hologram) => {
                    self.last_key.insert(module.clone(), hologram.id.clone());
                    self.last_hologram = Some(hologram.clone());
                    self.holograms
                        .insert(hologram.id.clone(), hologram.clone());
                }
                HologramMessage::Remove(id) => {
                    self.last_key.insert(module.clone(), id.clone());
                    self.holograms.remove(id);
                }
                HologramMessage::Reset => {
                    self.holograms.clear();
                    self.last_key.remove(&module);
                }
            },
            ApolloAnyMessage::Chat(message) => match message {
                ChatMessage::DisplayLive(live) => {
                    self.last_key
                        .insert(module.clone(), live.message_id.to_string());
                    self.last_live = Some(live.clone());
                    self.live_chat.insert(live.message_id, live.clone());
                }
                ChatMessage::RemoveLive(remove) => {
                    self.live_chat.remove(&remove.message_id);
                }
                ChatMessage::DisplayTabs(tabs) => {
                    for tab in &tabs.chat_tabs {
                        self.last_key.insert(module.clone(), tab.id.clone());
                        self.chat_tabs.insert(tab.id.clone(), tab.clone());
                    }
                }
                ChatMessage::Tab(tab) => {
                    self.last_key.insert(module.clone(), tab.id.clone());
                    self.chat_tabs.insert(tab.id.clone(), tab.clone());
                }
                ChatMessage::RemoveTab(remove) => {
                    self.chat_tabs.remove(&remove.id);
                }
                ChatMessage::ResetTabs => self.chat_tabs.clear(),
                ChatMessage::DisplayButtons(buttons) => {
                    for button in &buttons.chat_buttons {
                        if let Some(inner) = &button.button {
                            self.last_key.insert(module.clone(), inner.id.clone());
                            self.chat_buttons.insert(inner.id.clone(), button.clone());
                        }
                    }
                }
                ChatMessage::Button(button) => {
                    if let Some(inner) = &button.button {
                        self.last_key.insert(module.clone(), inner.id.clone());
                        self.chat_buttons.insert(inner.id.clone(), button.clone());
                    }
                }
                ChatMessage::RemoveButton(remove) => {
                    self.chat_buttons.remove(&remove.id);
                }
                ChatMessage::ResetButtons => self.chat_buttons.clear(),
                ChatMessage::DisplayPopup(display) => {
                    if let Some(popup) = &display.chat_popup {
                        self.last_key.insert(module.clone(), popup.id.clone());
                        self.chat_popups.insert(popup.id.clone(), popup.clone());
                    }
                }
                ChatMessage::Popup(popup) => {
                    self.last_key.insert(module.clone(), popup.id.clone());
                    self.chat_popups.insert(popup.id.clone(), popup.clone());
                }
                ChatMessage::RemovePopup(remove) => {
                    self.chat_popups.remove(&remove.id);
                }
                ChatMessage::ResetPopups => self.chat_popups.clear(),
                _ => {}
            },
            _ => {}
        }
        true
    }

    /// Apply one decoded module aggregate (the `apollo:json` fallback path).
    /// Re-wrapped as a binary `Any` so both paths share one state transition.
    pub fn apply_module(&mut self, message: &ApolloModuleMessage) -> Option<bool> {
        let bytes = apollo::encode_any_module(message)?;
        let any = apollo::decode_any_ext(&bytes).ok()?;
        Some(self.apply(&any))
    }

    pub fn note_handshake(&mut self) {
        self.handshakes += 1;
        *self.counts.entry("player".to_string()).or_default() += 1;
        self.last.insert(
            "player".to_string(),
            (
                apollo::PLAYER_HANDSHAKE_TYPE.to_string(),
                "player handshake".to_string(),
            ),
        );
    }

    /// Read one assertion probe. `None` means the field is not supported for
    /// that module (a scenario authoring error, reported as a FAIL).
    pub fn probe(&self, module: &str, field: &str) -> Option<String> {
        let module = module.to_ascii_lowercase();
        let module = module.as_str();
        match field {
            "count" => return Some(self.counts.get(module).copied().unwrap_or(0).to_string()),
            "present" => {
                return Some(
                    (self.counts.get(module).copied().unwrap_or(0) > 0).to_string(),
                )
            }
            "last_type" | "type" => {
                return Some(
                    self.last
                        .get(module)
                        .map(|(type_name, _)| type_name.clone())
                        .unwrap_or_default(),
                )
            }
            "last_summary" => {
                return Some(
                    self.last
                        .get(module)
                        .map(|(_, summary)| summary.clone())
                        .unwrap_or_default(),
                )
            }
            _ => {}
        }
        let key = self.last_key.get(module).map(String::as_str);
        match module {
            "waypoint" => {
                let waypoint = key
                    .and_then(|key| self.waypoints.get(key))
                    .or(self.last_waypoint.as_ref());
                match field {
                    "names" => Some(self.waypoints.keys().cloned().collect::<Vec<_>>().join(",")),
                    "name" => Some(key.unwrap_or_default().to_string()),
                    "world" => Some(
                        waypoint
                            .map(|w| w.location.world.clone())
                            .unwrap_or_default(),
                    ),
                    "x" => Some(waypoint.map(|w| fmt_f64(w.location.x as f64)).unwrap_or_default()),
                    "y" => Some(waypoint.map(|w| fmt_f64(w.location.y as f64)).unwrap_or_default()),
                    "z" => Some(waypoint.map(|w| fmt_f64(w.location.z as f64)).unwrap_or_default()),
                    "color" => Some(
                        waypoint
                            .and_then(|w| w.color)
                            .map(|c| c.to_string())
                            .unwrap_or_default(),
                    ),
                    "hidden" => Some(waypoint.map(|w| w.hidden).unwrap_or(false).to_string()),
                    "show_beam" => {
                        Some(waypoint.map(|w| w.show_beam).unwrap_or(false).to_string())
                    }
                    "prevent_removal" => Some(
                        waypoint
                            .map(|w| w.prevent_removal)
                            .unwrap_or(false)
                            .to_string(),
                    ),
                    _ => None,
                }
            }
            "beam" => {
                let beam = key.and_then(|key| self.beams.get(key));
                match field {
                    "names" => Some(self.beams.keys().cloned().collect::<Vec<_>>().join(",")),
                    "name" => Some(key.unwrap_or_default().to_string()),
                    "world" => Some(
                        beam.and_then(|b| b.location.as_ref())
                            .map(|l| l.world.clone())
                            .unwrap_or_default(),
                    ),
                    "x" => Some(
                        beam.and_then(|b| b.location.as_ref())
                            .map(|l| fmt_f64(l.x as f64))
                            .unwrap_or_default(),
                    ),
                    "y" => Some(
                        beam.and_then(|b| b.location.as_ref())
                            .map(|l| fmt_f64(l.y as f64))
                            .unwrap_or_default(),
                    ),
                    "z" => Some(
                        beam.and_then(|b| b.location.as_ref())
                            .map(|l| fmt_f64(l.z as f64))
                            .unwrap_or_default(),
                    ),
                    "color" => Some(
                        beam.and_then(|b| b.color)
                            .map(|c| c.to_string())
                            .unwrap_or_default(),
                    ),
                    _ => None,
                }
            }
            "border" => {
                let border = key.and_then(|key| self.borders.get(key));
                match field {
                    "names" => Some(self.borders.keys().cloned().collect::<Vec<_>>().join(",")),
                    "name" => Some(key.unwrap_or_default().to_string()),
                    "world" => Some(border.map(|b| b.world.clone()).unwrap_or_default()),
                    "min_x" => Some(
                        border
                            .and_then(|b| b.bounds.as_ref())
                            .map(|b| fmt_f64(b.min_x))
                            .unwrap_or_default(),
                    ),
                    "min_z" => Some(
                        border
                            .and_then(|b| b.bounds.as_ref())
                            .map(|b| fmt_f64(b.min_z))
                            .unwrap_or_default(),
                    ),
                    "max_x" => Some(
                        border
                            .and_then(|b| b.bounds.as_ref())
                            .map(|b| fmt_f64(b.max_x))
                            .unwrap_or_default(),
                    ),
                    "max_z" => Some(
                        border
                            .and_then(|b| b.bounds.as_ref())
                            .map(|b| fmt_f64(b.max_z))
                            .unwrap_or_default(),
                    ),
                    "color" => Some(
                        border
                            .and_then(|b| b.color)
                            .map(|c| c.to_string())
                            .unwrap_or_default(),
                    ),
                    _ => None,
                }
            }
            "cooldown" => {
                let cooldown = key.and_then(|key| self.cooldowns.get(key));
                match field {
                    "names" => Some(self.cooldowns.keys().cloned().collect::<Vec<_>>().join(",")),
                    "name" => Some(key.unwrap_or_default().to_string()),
                    "duration_ms" => Some(
                        cooldown
                            .and_then(|c| c.duration)
                            .map(duration_ms)
                            .unwrap_or_default(),
                    ),
                    _ => None,
                }
            }
            "notification" => match field {
                "notifications" => Some(self.notifications.len().to_string()),
                "title" => Some(
                    self.last_notification
                        .as_ref()
                        .map(|n| n.title.clone())
                        .unwrap_or_default(),
                ),
                "description" => Some(
                    self.last_notification
                        .as_ref()
                        .map(|n| n.description.clone())
                        .unwrap_or_default(),
                ),
                "resource" => Some(
                    self.last_notification
                        .as_ref()
                        .map(|n| n.resource_location.clone())
                        .unwrap_or_default(),
                ),
                _ => None,
            },
            "title" => match field {
                "titles" => Some(self.titles.len().to_string()),
                "title_type" => Some(
                    self.last_title
                        .as_ref()
                        .map(|t| t.title_type.to_string())
                        .unwrap_or_default(),
                ),
                "scale" => Some(
                    self.last_title
                        .as_ref()
                        .map(|t| fmt_f64(t.scale as f64))
                        .unwrap_or_default(),
                ),
                "message" => Some(
                    self.last_title
                        .as_ref()
                        .map(|t| t.adventure_json_message.clone())
                        .unwrap_or_default(),
                ),
                _ => None,
            },
            "team" => match field {
                "members" => Some(self.team.len().to_string()),
                "players" => Some(
                    self.team
                        .iter()
                        .map(|m| m.adventure_json_player_name.clone())
                        .collect::<Vec<_>>()
                        .join(","),
                ),
                _ => None,
            },
            "staffmod" => match field {
                "mods" => Some(
                    self.staff_mods
                        .iter()
                        .map(i32::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                ),
                "mod_count" => Some(self.staff_mods.len().to_string()),
                _ => None,
            },
            "hologram" => {
                let hologram = key
                    .and_then(|key| self.holograms.get(key))
                    .or(self.last_hologram.as_ref());
                match field {
                    "names" => Some(self.holograms.keys().cloned().collect::<Vec<_>>().join(",")),
                    "name" => Some(key.unwrap_or_default().to_string()),
                    "lines" => Some(
                        hologram
                            .map(|h| h.adventure_json_lines.len())
                            .unwrap_or(0)
                            .to_string(),
                    ),
                    "text" => Some(
                        hologram
                            .and_then(|h| h.adventure_json_lines.first().cloned())
                            .unwrap_or_default(),
                    ),
                    "world" => Some(
                        hologram
                            .and_then(|h| h.location.as_ref())
                            .map(|l| l.world.clone())
                            .unwrap_or_default(),
                    ),
                    "x" => Some(
                        hologram
                            .and_then(|h| h.location.as_ref())
                            .map(|l| fmt_f64(l.x))
                            .unwrap_or_default(),
                    ),
                    "y" => Some(
                        hologram
                            .and_then(|h| h.location.as_ref())
                            .map(|l| fmt_f64(l.y))
                            .unwrap_or_default(),
                    ),
                    "z" => Some(
                        hologram
                            .and_then(|h| h.location.as_ref())
                            .map(|l| fmt_f64(l.z))
                            .unwrap_or_default(),
                    ),
                    "through_walls" => Some(
                        hologram
                            .map(|h| h.show_through_walls)
                            .unwrap_or(false)
                            .to_string(),
                    ),
                    _ => None,
                }
            }
            "chat" => match field {
                "tabs" => Some(self.chat_tabs.len().to_string()),
                "buttons" => Some(self.chat_buttons.len().to_string()),
                "popups" => Some(self.chat_popups.len().to_string()),
                "live" => Some(self.live_chat.len().to_string()),
                "name" => Some(key.unwrap_or_default().to_string()),
                "text" => Some(
                    self.last_live
                        .as_ref()
                        .map(|m| m.adventure_json_lines.clone())
                        .unwrap_or_default(),
                ),
                "tab_id" => Some(
                    self.last_live
                        .as_ref()
                        .map(|m| m.tab_id.clone())
                        .unwrap_or_default(),
                ),
                _ => None,
            },
            "player" => match field {
                "handshakes" => Some(self.handshakes.to_string()),
                _ => None,
            },
            _ => None,
        }
    }
}

fn duration_ms(duration: apollo::Duration) -> String {
    (duration.seconds * 1000 + duration.nanos as i64 / 1_000_000).to_string()
}

fn fmt_f64(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}
