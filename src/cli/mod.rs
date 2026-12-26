//! The command line, and the MCP server on standard input and output. Neither opens a network connection.

mod commands;
#[cfg(test)]
mod tests;

pub use commands::*;

use crate::core::*;
use crate::store::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::process::ExitCode;

const USAGE: &str = "\
comic: read and change a Comic Studio data folder. Every answer is JSON.

  comic [--data FOLDER] COMMAND [--name value ...]
  comic [--data FOLDER] COMMAND --json '{\"name\": \"value\"}'     or --json - to read it from standard input
  comic help COMMAND        what a command takes
  comic mcp                 the same commands as MCP tools, over standard input and output

The data folder is --data, or COMIC_DATA, or the one chosen in the app.

";

/// What the app remembers between runs, in comic-settings.json beside the program.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub data: String,
    /// Put before a program that uses the graphics card, for a PC where such jobs take turns.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub graphics_gate: Vec<String>,
}

fn settings_path() -> String {
    format!("{}/comic-settings.json", app_dir())
}

pub fn load_settings() -> Settings {
    read_text(&settings_path()).ok().and_then(|t| decode(&t).ok()).unwrap_or_default()
}

pub fn save_settings(s: &Settings) -> Res<()> {
    let path = settings_path();
    write_whole(&path, encode(s).as_bytes()).map_err(io_why(&path))
}

/// Forward slashes and none at the end, so paths can be joined by hand.
pub fn clean_dir(p: &str) -> String {
    let s = p.replace('\\', "/");
    match s.trim_end_matches('/') {
        "" if !s.is_empty() => "/".into(),
        t => t.into(),
    }
}

/// Prints a line. False when the reader has gone away and there is nobody left to tell.
fn say(s: &str) -> bool {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{s}").and_then(|()| out.flush()).is_ok()
}

pub fn main() -> ExitCode {
    let done = std::env::args_os().skip(1).map(|a| a.into_string().or_else(|_| refuse("an argument is not Unicode text"))).collect::<Res<Vec<_>>>().and_then(|argv| cli(&argv));
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            say(&failure(&e.0).to_string());
            ExitCode::FAILURE
        }
    }
}

fn cli(argv: &[String]) -> Res<()> {
    let (mut data, mut rest) = (std::env::var("COMIC_DATA").unwrap_or_default(), argv);
    if let [flag, folder, more @ ..] = argv
        && flag == "--data"
    {
        (data, rest) = (folder.clone(), more);
    }
    if data.is_empty() {
        data = load_settings().data;
    }
    let data = clean_dir(&data);
    let name = match rest {
        [] => "",
        [n, ..] => n.as_str(),
    };
    match name {
        "" | "help" | "--help" => {
            say(&help_text(rest.get(1).map_or("", |s| s))?);
        }
        "mcp" if data.is_empty() => return refuse("no data folder: use comic --data FOLDER mcp, or choose one in the app"),
        "mcp" => return serve_mcp(&data, std::io::stdin().lock(), &mut |a| say(&a.to_string())),
        _ => {
            let Ok(cmd) = command(name) else { return refuse(format!("there is no command called {name}; try: comic help")) };
            if data.is_empty() {
                return refuse("no data folder: use --data FOLDER, or choose one in the app");
            }
            say(&run_safe(&data, name, &read_args(&cmd, &rest[1..])?)?.to_string());
        }
    }
    Ok(())
}

/// `--name value`, `--json TEXT`, and bare words, which fill the command's arguments in order.
fn read_args(cmd: &Command, words: &[String]) -> Res<Args> {
    let mut out = Args::default();
    let mut place = cmd.args.iter();
    let mut words = words.iter();
    while let Some(w) = words.next() {
        let Some(flag) = w.strip_prefix("--") else {
            let Some(a) = place.next() else { return refuse(format!("too many words after {}", cmd.name)) };
            out.0.insert(a.name.into(), w.clone());
            continue;
        };
        let Some(value) = words.next() else { return refuse(format!("{w} needs a value")) };
        if flag != "json" {
            out.0.insert(flag.into(), value.clone());
            continue;
        }
        let text = if value == "-" { read_stdin()? } else { value.clone() };
        let Ok(v) = serde_json::from_str(&text) else { return refuse("--json is not valid JSON") };
        out.0.extend(Args::from_json(&v)?.0);
    }
    Ok(out)
}

fn read_stdin() -> Res<String> {
    let mut b = vec![];
    if std::io::stdin().take(MAX_DOC + 1).read_to_end(&mut b).is_err() || b.len() as u64 > MAX_DOC {
        return refuse("standard input could not be read");
    }
    String::from_utf8(b).or_else(|_| refuse("standard input is not UTF-8"))
}

/// Runs a command. A fault inside it becomes an answer like any other, so one bad call cannot stop the server.
/// Documents are written whole or not at all, and the lock ends with the call, so nothing is left half done.
fn run_safe(root: &str, name: &str, a: &Args) -> Res<Value> {
    std::panic::catch_unwind(|| run(root, name, a)).unwrap_or_else(|_| refuse(format!("{name} went wrong inside the program; nothing more was written")))
}

fn help_text(only: &str) -> Res<String> {
    let all = commands();
    if only.is_empty() {
        return Ok(USAGE.to_string() + &all.iter().map(|c| format!("{}\n    {}\n", c.name, c.help)).collect::<String>());
    }
    let c = command(only)?;
    let mut out = format!("{}\n    {}\n", c.name, c.help);
    for a in c.args {
        let needed = if a.needed { " (needed)" } else { "" };
        out += format!("    --{}{needed}  {}", a.name, a.help).trim_end();
        out.push('\n');
    }
    Ok(out)
}

// ---- MCP ----

/// The commands as MCP tools.
fn tools() -> Value {
    let tool = |c: Command| {
        let about = |a: &Arg| (a.name.to_string(), json!({"type": "string", "description": if a.help.is_empty() { a.name } else { a.help }}));
        let props: serde_json::Map<String, Value> = c.args.iter().map(about).collect();
        let needed: Vec<&str> = c.args.iter().filter(|a| a.needed).map(|a| a.name).collect();
        json!({"name": c.name, "description": c.help, "inputSchema": {"type": "object", "properties": props, "required": needed, "additionalProperties": false}})
    };
    commands().into_iter().map(tool).collect()
}

fn call_tool(params: &Value, data: &str) -> Value {
    let name = params["name"].as_str().unwrap_or("");
    let none = json!({});
    let args = Args::from_json(params.get("arguments").unwrap_or(&none));
    let done = match command(name) {
        Ok(_) => args.and_then(|a| run_safe(data, name, &a)),
        Err(_) => no_such(format!("tool called {name}")),
    };
    let failed = done.is_err();
    let text = done.unwrap_or_else(|e| failure(&e.0)).to_string();
    json!({"content": [{"type": "text", "text": text}], "isError": failed})
}

/// Answers one JSON-RPC message, or gives `None` when no answer is due.
fn mcp_answer(line: &[u8], data: &str) -> Option<Value> {
    let v: Value = serde_json::from_slice(line).unwrap_or_default();
    if !v.is_object() {
        return Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not a JSON message"}}));
    }
    let id = v.get("id")?;
    let params = &v["params"];
    let result = match v["method"].as_str().unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "comic-studio", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Start with info, then show. Things are named by id; printed numbers change when beats or pages move. Beats and scripts are separate: changing one never changes the other.",
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => call_tool(params, data),
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "unknown method"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// One message a line until the input ends, or until `tell` finds nobody listening.
fn serve_mcp(data: &str, mut from: impl BufRead, tell: &mut dyn FnMut(Value) -> bool) -> Res<()> {
    loop {
        let mut line = vec![];
        match from.by_ref().take(MAX_DOC + 1).read_until(b'\n', &mut line) {
            Ok(0) => return Ok(()),
            Ok(n) if n as u64 <= MAX_DOC => {}
            _ => return refuse("standard input broke off"),
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        if let Some(a) = mcp_answer(&line, data)
            && !tell(a)
        {
            return Ok(());
        }
    }
}
