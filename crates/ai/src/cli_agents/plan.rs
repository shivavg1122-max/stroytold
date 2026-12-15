//! Which model Claude Code really runs, and how much of the person's plan is used, so the chat can
//! show both while it works.
//!
//! Everything here comes from Claude Code's documented output: the model from its `init` line and
//! each reply, the plan's limits from `rate_limit_event` (only near a limit) and from the
//! structured copy of `/usage`. `/usage` is a command Claude Code answers itself: no message goes to a
//! model. We never read the person's sign-in. What isn't reported is left out, never guessed.

use super::adapters::AgentAdapter;
use crate::AgentEvent;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

/// The first Claude Code whose `/usage` answer has a structured copy (Agent SDK 0.3.273, which
/// bundles it). An older one isn't asked.
const REPORTS_SINCE: (u64, u64, u64) = (2, 1, 273);
/// How often a working agent's plan use is asked for again.
const ASK_EVERY: Duration = Duration::from_secs(120);
/// How long one answer may take.
const ANSWER_WITHIN: Duration = Duration::from_secs(45);
/// Answers without plan use (an API key, no network) before we stop asking for this turn.
const GIVE_UP_AFTER: u32 = 2;

/// One limit of a plan, and how much of it is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanLimit {
    /// `session` (the 5-hour window), `weekly_all`, `weekly_scoped`, or another kind the service names.
    pub kind: String,
    /// What a narrower limit is for: a model's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Share used, 0 to 100.
    pub used_percent: f64,
    /// When it starts again, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<u64>,
}

impl PlanLimit {
    /// The percentage to show: rounded down, so "100%" is only said of a limit that's used up.
    pub fn percent(&self) -> u32 {
        self.used_percent.clamp(0.0, 100.0).floor() as u32
    }

    /// "5-hour limit 42% used", for logs and the terminal.
    pub fn words(&self) -> String {
        let name = match self.kind.as_str() {
            "session" => "5-hour limit".to_string(),
            k if k.starts_with("weekly") => "weekly limit".to_string(),
            other => other.replace('_', " "),
        };
        let scope = self.scope.as_deref().map(|s| format!(" ({s})")).unwrap_or_default();
        format!("{name}{scope} {}% used", self.percent())
    }
}

/// Take in what was just reported: a complete report replaces what was known, a single limit
/// updates its own row.
pub fn merge(known: &mut Vec<PlanLimit>, limits: &[PlanLimit], complete: bool) {
    if complete {
        *known = limits.to_vec();
        return;
    }
    for new in limits {
        match known.iter_mut().find(|k| k.kind == new.kind && k.scope == new.scope) {
            Some(k) => *k = new.clone(),
            None => known.push(new.clone()),
        }
    }
}

/// "Claude Opus 5.5" for `claude-opus-5-5`; an id that isn't one of Claude's is shown as it is.
pub fn model_words(id: &str) -> String {
    let id = id.trim();
    let (base, variant) = id.split_once('[').map_or((id, None), |(base, rest)| (base, Some(rest.trim_end_matches(']'))));
    let Some(rest) = base.strip_prefix("claude-") else { return id.to_string() };
    let (mut names, mut version) = (Vec::new(), Vec::new());
    for part in rest.split('-').filter(|p| !p.is_empty()) {
        if part.bytes().all(|b| b.is_ascii_digit()) {
            // A release date isn't part of the name.
            if part.len() < 6 {
                version.push(part);
            }
        } else {
            let mut chars = part.chars();
            names.extend(chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()));
        }
    }
    if names.is_empty() {
        return id.to_string();
    }
    let mut words = format!("Claude {}", names.join(" "));
    if !version.is_empty() {
        words.push_str(&format!(" {}", version.join(".")));
    }
    if let Some(v) = variant.filter(|v| !v.is_empty()) {
        words.push_str(&format!(" ({})", v.to_uppercase()));
    }
    words
}

/// The model `id` if it's news beside `known`. A reply names the plain model where the `init` line
/// may add a variant (`[1m]`) or leave out the date: that's the same model.
pub(super) fn new_model(known: Option<&str>, id: &str) -> Option<String> {
    let id = id.trim();
    // `<synthetic>` marks a message Claude Code wrote itself.
    if id.is_empty() || id.starts_with('<') {
        return None;
    }
    let plain = |m: &str| model_words(m.split('[').next().unwrap_or(m));
    (known.map(plain) != Some(plain(id))).then(|| id.to_string())
}

/// Whether the Claude Code that wrote this `init` line can report its plan use.
pub(super) fn reports(init: &Value) -> bool {
    let version = init.get("claude_code_version").and_then(Value::as_str).unwrap_or_default();
    let mut parts = version.split(['.', '-', ' ']).map(|p| p.parse::<u64>().ok());
    match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten()) {
        (Some(a), Some(b), Some(c)) => (a, b, c) >= REPORTS_SINCE,
        _ => false,
    }
}

/// The limit a `rate_limit_event` is about, when it says how much of it is used (a fraction here,
/// unlike the report's percentage).
pub(super) fn from_event(info: &Value) -> Option<PlanLimit> {
    let used = info.get("utilization").and_then(Value::as_f64).filter(|u| u.is_finite() && *u >= 0.0)?;
    let (kind, scope) = match info.get("rateLimitType").and_then(Value::as_str)? {
        "five_hour" => ("session", None),
        "seven_day" => ("weekly_all", None),
        "seven_day_opus" => ("weekly_scoped", Some("Opus")),
        "seven_day_sonnet" => ("weekly_scoped", Some("Sonnet")),
        // Paid credits beyond the plan aren't one of its limits.
        _ => return None,
    };
    Some(PlanLimit {
        kind: kind.into(),
        scope: scope.map(String::from),
        used_percent: (used * 100.0).min(100.0),
        resets_at: info.get("resetsAt").and_then(Value::as_u64),
    })
}

/// The limits in one line of `/usage`'s answer: `None` when the line has no report, or the report
/// no plan limits (an API key, or Claude Code couldn't get them).
fn from_report(line: &str) -> Option<Vec<PlanLimit>> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let rows = v.pointer("/usage_report/rate_limits/limits")?.as_array()?;
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    Some(
        rows.iter()
            .filter_map(|row| {
                Some(PlanLimit {
                    kind: text(row.get("kind"))?,
                    scope: text(row.pointer("/scope/model/display_name")).or_else(|| text(row.pointer("/scope/surface/display_name"))),
                    used_percent: row.get("percent").and_then(Value::as_f64).filter(|p| p.is_finite())?.clamp(0.0, 100.0),
                    resets_at: row
                        .get("resets_at")
                        .and_then(Value::as_str)
                        .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
                        .and_then(|at| u64::try_from(at.timestamp()).ok()),
                })
            })
            .collect(),
    )
}

/// `/usage`, asked of `program` the way `adapter` starts it (so of the same account), with nothing
/// saved and none of the person's hooks or tool servers started.
pub(super) fn ask(adapter: &dyn AgentAdapter, program: &str, finished: &Arc<AtomicBool>) -> Option<Vec<PlanLimit>> {
    let stop = finished.clone();
    let out = adapter
        .process(program)
        .args(["-p", "/usage", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--strict-mcp-config"])
        .args(["--settings", r#"{"disableAllHooks":true}"#])
        .cwd(std::env::temp_dir())
        .timeout(ANSWER_WITHIN)
        .stdout_cap(1024 * 1024)
        .cancel_when(move || stop.load(Ordering::SeqCst))
        .run();
    match out {
        Ok(out) => out.stdout_text().lines().find_map(from_report),
        Err(e) => {
            log::debug!("the plan's use couldn't be read: {e}");
            None
        }
    }
}

/// The plan's use as Claude Code on this computer reports it now, outside any turn. `None`: it
/// isn't installed, is too old to say, or has no plan.
pub fn now(config: &crate::BackendConfig, options: &crate::BackendOptions) -> Option<Vec<PlanLimit>> {
    let program = super::program_of(config, options).ok()?;
    let program = program.as_str();
    // In the AI's own folder, so the answer is about its account.
    let adapter = super::adapters::AgentAdapters::built_in().for_backend("claude-code", options);
    let version = adapter.process(program).args(["--version"]).timeout(ANSWER_WITHIN).stdout_cap(4096).run().ok()?;
    if !reports(&serde_json::json!({"claude_code_version": version.stdout_text().trim()})) {
        return None;
    }
    ask(adapter.as_ref(), program, &Arc::default())
}

/// The account an agent runs on, as far as its setup says: the folder that holds its sign-in and
/// the program chosen for it. News of a plan carries the one it was asked with, so a change in
/// Settings afterwards can't file it under another account.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanAccount {
    pub folder: Option<String>,
    pub command: Option<String>,
}

impl PlanAccount {
    pub fn of(options: &crate::BackendOptions) -> PlanAccount {
        PlanAccount { folder: options.config_dir.clone(), command: options.command.clone() }
    }

    /// Say that a report in `event` is about this account.
    pub(super) fn stamp(&self, event: &mut AgentEvent) {
        if let AgentEvent::PlanUse { account, .. } = event {
            *account = Some(self.clone());
        }
    }
}

/// Asks for the plan's use while a turn works, and stops when it's dropped (the turn ended).
#[derive(Default)]
pub(super) struct Watch {
    finished: Arc<AtomicBool>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.finished.store(true, Ordering::SeqCst);
    }
}

impl Watch {
    /// What starts the asking, once, from the thread that reads the agent's output.
    pub(super) fn starter(
        &self,
        adapter: Arc<dyn AgentAdapter>,
        program: String,
        account: PlanAccount,
        tx: Sender<AgentEvent>,
    ) -> impl Fn() + Send + Sync + 'static {
        let waiting = craft_anything_platform::sync::Mutex::new(Some((adapter, program, account, tx)));
        let finished = self.finished.clone();
        move || {
            let Some((adapter, program, account, tx)) = waiting.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
            let finished = finished.clone();
            let _ = std::thread::Builder::new().name("plan-use".into()).spawn(move || watch(adapter.as_ref(), &program, &account, &finished, &tx));
        }
    }
}

fn watch(adapter: &dyn AgentAdapter, program: &str, account: &PlanAccount, finished: &Arc<AtomicBool>, tx: &Sender<AgentEvent>) {
    let mut said: Option<Vec<PlanLimit>> = None;
    let mut missed = 0;
    while !finished.load(Ordering::SeqCst) && missed < GIVE_UP_AFTER {
        match adapter.plan_use(program, finished) {
            None => missed += 1,
            Some(limits) => {
                missed = 0;
                let mut news = AgentEvent::PlanUse { limits: limits.clone(), complete: true, account: None };
                account.stamp(&mut news);
                if said.as_ref() != Some(&limits) && tx.send(news).is_err() {
                    return;
                }
                said = Some(limits);
            }
        }
        let asked = Instant::now();
        while asked.elapsed() < ASK_EVERY && !finished.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli_agents::StreamParser;
    use serde_json::json;

    #[test]
    fn a_usage_report_gives_every_limit_and_when_it_resets() {
        let line = json!({"type":"assistant","message":{"content":[]},"usage_report":{"session":{},"rate_limits":{"limits":[
            {"kind":"session","group":"session","percent":42.9,"resets_at":"2026-12-13T18:00:00Z","severity":"normal","is_active":true},
            {"kind":"weekly_all","group":"weekly","percent":12,"resets_at":null,"severity":"normal","is_active":false},
            {"kind":"weekly_scoped","group":"weekly","percent":130,"resets_at":"2026-12-13T19:00:00+01:00","scope":{"model":{"display_name":"Opus"}}},
            {"kind":"broken","percent":"lots"}]}}})
        .to_string();
        let limits = from_report(&line).unwrap();
        assert_eq!(limits.iter().map(PlanLimit::percent).collect::<Vec<_>>(), [42, 12, 100]);
        assert!(limits[0].resets_at.is_some() && limits[0].resets_at == limits[2].resets_at, "the same moment in two time zones");
        assert_eq!((limits[1].resets_at, limits[2].scope.as_deref()), (None, Some("Opus")));
        // Text only (an API key, an older version), or a report without limits: unknown, not zero.
        for none in [json!({"type":"assistant"}), json!({"usage_report":{"rate_limits":null}}), json!({"usage_report":{"rate_limits":{"limits":null}}})] {
            assert_eq!(from_report(&none.to_string()), None);
        }
        assert_eq!(from_report("a banner"), None);
    }

    #[test]
    fn one_limits_news_updates_only_its_own_row() {
        let limit = |kind: &str, used_percent| PlanLimit { kind: kind.into(), scope: None, used_percent, resets_at: None };
        let mut known = vec![limit("session", 40.0), limit("weekly_all", 10.0)];
        let news = from_event(&json!({"status":"allowed_warning","rateLimitType":"five_hour","utilization":0.91})).unwrap();
        merge(&mut known, &[news], false);
        assert_eq!(known.iter().map(PlanLimit::percent).collect::<Vec<_>>(), [91, 10]);
        merge(&mut known, &[limit("session", 1.0)], true);
        assert_eq!(known.len(), 1, "a complete report leaves nothing old");
        assert_eq!(from_event(&json!({"status":"allowed","rateLimitType":"five_hour"})), None, "how much is used isn't said");
    }

    #[test]
    fn a_models_id_reads_as_its_name() {
        for (id, words) in [
            ("claude-opus-5-5", "Claude Opus 5.5"),
            ("claude-haiku-4-5-20251001", "Claude Haiku 4.5"),
            ("claude-3-5-sonnet-20241022", "Claude Sonnet 3.5"),
            ("claude-sonnet-5-5[1m]", "Claude Sonnet 5.5 (1M)"),
            ("my-own/model-7", "my-own/model-7"),
        ] {
            assert_eq!(model_words(id), words);
        }
    }

    /// The model is said once, and again only when another one takes over; a subagent's model isn't
    /// the one the person talks to.
    #[test]
    fn the_model_is_said_when_it_changes() {
        let mut p = StreamParser::new(crate::cli_agents::adapters::AgentAdapters::built_in().for_agent("claude-code"));
        let mut models = |line: Value| -> Vec<String> {
            let said = p.line(&line.to_string());
            said.into_iter().filter_map(|e| if let AgentEvent::ModelInUse { model } = e { Some(model) } else { None }).collect()
        };
        let reply = |model: &str, parent: Value| json!({"type":"assistant","parent_tool_use_id":parent,"message":{"model":model,"content":[]}});
        assert_eq!(models(json!({"type":"system","subtype":"init","model":"claude-opus-5-5[1m]"})), ["claude-opus-5-5[1m]"]);
        assert!(models(reply("claude-opus-5-5", Value::Null)).is_empty());
        assert!(models(reply("claude-haiku-5-5", json!("toolu_1"))).is_empty());
        assert!(models(reply("<synthetic>", Value::Null)).is_empty());
        assert_eq!(models(reply("claude-sonnet-5-5", Value::Null)), ["claude-sonnet-5-5"]);
    }

    #[test]
    fn only_a_version_that_reports_is_asked() {
        for (version, can) in [("2.1.273", true), ("2.2.0", true), ("2.1.272", false), ("1.9.999", false), ("", false), ("next", false)] {
            assert_eq!(reports(&json!({"claude_code_version": version})), can, "{version}");
        }
    }
}
