//! Bounded, sequential JSON-RPC framing. No frontend operation writes files.
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
pub const MAX_REQUEST: usize = 64 * 1024 * 1024;
#[derive(Debug)]
pub struct RpcError {
    pub code: i32,
    pub reason: &'static str,
    pub message: String,
    pub details: Value,
}
impl RpcError {
    pub fn new(code: i32, reason: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            reason,
            message: message.into(),
            details: json!({}),
        }
    }
}
pub fn object<'a>(
    value: &'a Value,
    keys: &[&str],
) -> Result<&'a serde_json::Map<String, Value>, RpcError> {
    let value = value
        .as_object()
        .ok_or_else(|| RpcError::new(-32602, "invalid_params", "params must be object"))?;
    if value.keys().any(|key| !keys.contains(&key.as_str())) {
        return Err(RpcError::new(-32602, "invalid_params", "unknown parameter"));
    }
    Ok(value)
}
pub fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, RpcError> {
    value[key]
        .as_str()
        .ok_or_else(|| RpcError::new(-32602, "invalid_params", format!("{key} must be string")))
}
pub trait Operations {
    fn capabilities(&self) -> &[&str];
    fn call(&mut self, method: &str, params: &Value) -> Result<Value, RpcError>;
}
pub struct Server<T> {
    initialized: bool,
    operations: T,
}
impl<T: Operations> Server<T> {
    pub fn new(operations: T) -> Self {
        Self {
            initialized: false,
            operations,
        }
    }
    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, RpcError> {
        if method == "handshake" {
            object(params, &["protocol", "irVersions", "core"])?;
            if !params["protocol"].is_u64()
                || params["irVersions"]
                    .as_array()
                    .is_none_or(|a| a.is_empty() || a.iter().any(|x| !x.is_string()))
            {
                return Err(RpcError::new(
                    -32602,
                    "invalid_params",
                    "invalid protocol or IR versions",
                ));
            }
            object(&params["core"], &["name", "version"])?;
            if params["core"]["name"] != "plugness"
                || string(&params["core"], "version")?
                    .parse::<plugness_ir::version::Version>()
                    .is_err()
            {
                return Err(RpcError::new(
                    -32602,
                    "invalid_params",
                    "invalid core identity",
                ));
            }
            if self.initialized {
                return Err(RpcError::new(
                    -32001,
                    "fep_already_initialized",
                    "handshake already completed",
                ));
            }
            self.initialized = true;
            return Ok(
                json!({"name":"onto","version":env!("CARGO_PKG_VERSION"),"protocol":1,"irVersion":plugness_types::IR_VERSION,"irVersions":[plugness_types::IR_VERSION],"capabilities":self.operations.capabilities()}),
            );
        }
        if !self.initialized {
            return Err(RpcError::new(
                -32001,
                "fep_not_initialized",
                "handshake must be first",
            ));
        }
        if !["detect", "compile"].contains(&method)
            && !self.operations.capabilities().contains(&method)
        {
            return Err(RpcError::new(
                -32601,
                "method_not_found",
                "unsupported method",
            ));
        }
        self.operations.call(method, params)
    }
    pub fn handle(&mut self, request: &Value) -> Value {
        let id = request
            .get("id")
            .filter(|id| id.is_string() || id.is_i64() || id.is_u64())
            .cloned()
            .unwrap_or(Value::Null);
        let invalid = || RpcError::new(-32600, "invalid_request", "invalid JSON-RPC request");
        if id.is_null()
            || request["jsonrpc"] != "2.0"
            || object(request, &["jsonrpc", "id", "method", "params"]).is_err()
        {
            return error(id, invalid());
        }
        let Some(method) = request["method"].as_str() else {
            return error(id, invalid());
        };
        let params = request.get("params").cloned().unwrap_or(json!({}));
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.dispatch(method, &params)
        })) {
            Ok(Ok(value)) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Ok(Err(e)) => error(id, e),
            Err(_) => error(
                id,
                RpcError::new(-32004, "frontend_failure", "request failed"),
            ),
        }
    }
}
fn error(id: Value, e: RpcError) -> Value {
    let mut details = e.details;
    details["reason"] = json!(e.reason);
    json!({"jsonrpc":"2.0","id":id,"error":{"code":e.code,"message":e.message,"data":details}})
}
pub fn serve<T: Operations>(
    input: impl BufRead,
    output: impl Write,
    server: &mut Server<T>,
) -> io::Result<()> {
    serve_bounded(input, output, server, MAX_REQUEST)
}
fn serve_bounded<T: Operations>(
    mut input: impl BufRead,
    mut output: impl Write,
    server: &mut Server<T>,
    limit: usize,
) -> io::Result<()> {
    loop {
        let mut line = Vec::new();
        let mut oversized = false;
        let mut terminated = false;
        let mut saw = false;
        loop {
            let buffer = input.fill_buf()?;
            if buffer.is_empty() {
                break;
            }
            saw = true;
            let end = buffer.iter().position(|b| *b == b'\n').map(|n| n + 1);
            let count = end.unwrap_or(buffer.len());
            if !oversized {
                if line.len().saturating_add(count) > limit {
                    oversized = true;
                    line.clear();
                } else {
                    line.extend_from_slice(&buffer[..count]);
                }
            }
            input.consume(count);
            if end.is_some() {
                terminated = true;
                break;
            }
        }
        if !saw {
            break;
        }
        let response = if oversized || !terminated {
            error(
                Value::Null,
                RpcError::new(-32600, "invalid_request", "request line size or terminator"),
            )
        } else {
            match plugness_ir::document::parse_unique_json(&line) {
                Ok(value) => server.handle(&value),
                Err(_) => error(
                    Value::Null,
                    RpcError::new(-32700, "parse_error", "invalid JSON"),
                ),
            }
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Noop;
    impl Operations for Noop {
        fn capabilities(&self) -> &[&str] {
            &[]
        }
        fn call(&mut self, _: &str, _: &Value) -> Result<Value, RpcError> {
            Ok(json!({}))
        }
    }
    #[test]
    fn malformed_requests_never_initialize_and_stream_recovers() {
        let mut server = Server::new(Noop);
        assert_eq!(
            server.handle(&json!({"jsonrpc":"2.0","id":1,"method":"compile"}))["error"]["code"],
            -32001
        );
        let input = b"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n{}\n";
        let mut output = Vec::new();
        serve_bounded(&input[..], &mut output, &mut server, 20).unwrap();
        let rows: Vec<Value> = output
            .split(|b| *b == b'\n')
            .filter(|s| !s.is_empty())
            .map(|s| serde_json::from_slice(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["error"]["code"], -32600);
        let hs = json!({"jsonrpc":"2.0","id":"h","method":"handshake","params":{"protocol":1,"irVersions":[plugness_types::IR_VERSION],"core":{"name":"plugness","version":"0.1.0"}}});
        assert_eq!(server.handle(&hs)["result"]["name"], "onto");
        assert_eq!(server.handle(&hs)["error"]["code"], -32001);
    }
}
