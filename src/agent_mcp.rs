use super::{Backend, Operation, Tool, TOOLS};
use crate::model::Result;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};

const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn success(id: Value, data: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":data})
}

fn visible(backend: &Backend, tool: &Tool, write: bool) -> bool {
    (backend.is_local() || write || !tool.mutates)
        && (!backend.is_local()
            || !matches!(
                tool.operation,
                Operation::Preview | Operation::PreviewStatus
            ))
}

async fn request(backend: &mut Backend, write: bool, value: Value) -> Option<Value> {
    if value["jsonrpc"] != "2.0"
        || !value["method"].is_string()
        || value
            .get("id")
            .is_some_and(|id| !id.is_string() && !id.is_number() && !id.is_null())
    {
        return Some(failure(Value::Null, -32600, "Invalid request"));
    }
    let id = value.get("id")?.clone();
    let params = &value["params"];
    let result = match value["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let Some(version) = params["protocolVersion"].as_str() else {
                return Some(failure(id, -32602, "Missing protocolVersion"));
            };
            let version = if PROTOCOLS.contains(&version) {
                version
            } else {
                PROTOCOLS[0]
            };
            json!({"protocolVersion":version,"serverInfo":{"name":"schema-rs","version":env!("CARGO_PKG_VERSION")},
                "capabilities":{"tools":{}},"instructions":"Use catalog to discover block names and properties and state to obtain the authored revision. Offline changes stay in this session. Installation preview updates are temporary and commit is explicit."})
        }
        "ping" => json!({}),
        "tools/list" => {
            json!({"tools":TOOLS.iter().filter(|t|visible(backend,t,write)).map(|tool|json!({
            "name":format!("schema_{}",tool.name),
            "description":tool.description,
            "inputSchema":tool.schema(backend.is_local()),
            "annotations":{"readOnlyHint":!(tool.mutates || matches!(tool.operation, Operation::Capture | Operation::Inspect) && backend.is_local())},
        })).collect::<Vec<_>>()})
        }
        "tools/call" => {
            let tool = params["name"]
                .as_str()
                .and_then(|name| name.strip_prefix("schema_"))
                .and_then(|name| Tool::find(name).ok())
                .filter(|t| visible(backend, t, write));
            let Some(tool) = tool else {
                return Some(failure(id, -32602, "Unknown or disabled tool"));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match backend.call(tool, arguments).await {
                Ok(value) => {
                    let content = serde_json::to_string(&value).expect("JSON value");
                    let structured = if value.is_object() {
                        value
                    } else {
                        json!({"data":value})
                    };
                    json!({"content":[{"type":"text","text":content}],"structuredContent":structured})
                }
                Err(error) => json!({"isError":true,"content":[{"type":"text","text":error}]}),
            }
        }
        _ => return Some(failure(id, -32601, "Method not found")),
    };
    Some(success(id, result))
}

pub(super) async fn serve(backend: &mut Backend, write: bool) -> Result<()> {
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
    let mut line = Vec::new();
    let limit = crate::migrations::MAX_BYTES;
    loop {
        line.clear();
        let count = stdin
            .by_ref()
            .take((limit + 1) as u64)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?;
        if count == 0 {
            return Ok(());
        }
        if count > limit {
            return Err("MCP message exceeds size limit".into());
        }
        let reply = match serde_json::from_slice(&line) {
            Ok(message) => request(backend, write, message).await,
            Err(_) => Some(failure(Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = reply {
            serde_json::to_writer(&mut stdout, &reply).map_err(|e| e.to_string())?;
            writeln!(stdout)
                .and_then(|_| stdout.flush())
                .map_err(|e| e.to_string())?;
        }
    }
}
