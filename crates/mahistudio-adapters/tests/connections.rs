//! Local protocol fixtures. No user credentials or network services required.
use anyhow::Result;
use mahistudio_adapters::{
    conversation::*,
    integrations::{Operation, ResultData, mcp},
};
use mahistudio_vault::Vault;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

fn fixture(
    n: usize,
    handler: impl Fn(usize, &str, &str, Value) -> Value + Send + 'static,
) -> Result<(String, thread::JoinHandle<()>)> {
    let server = TcpListener::bind("127.0.0.1:0")?;
    let base = format!("http://{}", server.local_addr()?);
    let task = thread::spawn(move || {
        for i in 0..n {
            let (mut stream, _) = server.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let mut headers = String::new();
            let mut len = 0;
            loop {
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                let line = line.to_ascii_lowercase();
                if let Some(count) = line.strip_prefix("content-length: ") {
                    len = count.trim().parse().unwrap();
                }
                headers.push_str(&line);
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let msg = if len == 0 {
                Value::Null
            } else {
                serde_json::from_slice(&body).unwrap()
            };
            let answer = handler(i, request.trim(), &headers, msg.clone());
            let (status, typ, payload) = if answer.is_null() {
                ("202 Accepted", "application/json", String::new())
            } else if msg["method"] == "resources/read" {
                ("200 OK", "text/event-stream", format!("data: {answer}\n\n"))
            } else {
                ("200 OK", "application/json", answer.to_string())
            };
            let session = if msg["method"] == "initialize" {
                "Mcp-Session-Id: test-session\r\n"
            } else {
                ""
            };
            write!(stream,"HTTP/1.1 {status}\r\n{session}Content-Type: {typ}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",payload.len()).unwrap();
        }
    });
    Ok((base, task))
}

#[test]
fn router_status_model_access_and_chat_protocol() -> Result<()> {
    let (base, task) = fixture(5, |i, line, headers, msg| {
        if matches!(i, 1 | 2) {
            assert!(headers.contains("authorization: bearer fixture-key\r\n"));
        }
        match i {
            0 => {
                assert_eq!(line, "POST /api/client/status HTTP/1.1");
                assert_eq!(msg, json!({"key":"fixture-key"}));
                json!({"valid":true,"tier":"Demo","status":"active","key":"fixture-key","token_quota":500,"tokens_used":128,"total_requests":2,"allowed_models":["two"],"expires_at":"2030-01-01"})
            }
            1 => {
                assert_eq!(line, "GET /v1/limits HTTP/1.1");
                json!({"rpm_limit":30,"max_concurrent_requests":null,"active_sessions":1})
            }
            2 => {
                assert_eq!(line, "GET /v1/models HTTP/1.1");
                json!({"data":[{"id":"two"},{"id":"one"},{"id":"two"}]})
            }
            3 => {
                assert_eq!(line, "POST /v1/chat/completions HTTP/1.1");
                assert_eq!(msg["model"], "two");
                assert!(
                    msg["messages"][0]["content"]
                        .as_str()
                        .unwrap()
                        .contains("MahiStudio Agent")
                );
                assert_eq!(msg["messages"][1]["content"], "Hello");
                json!({"choices":[{"message":{"content":"OK"}}]})
            }
            _ => json!({"valid":false}),
        }
    })?;
    let endpoint = normalized_endpoint(&base)?;
    let status = subscription(&endpoint, "fixture-key", false)?;
    assert_eq!(status.token_quota.unwrap() - status.tokens_used, 372);
    assert_eq!(status.rpm, Some(30));
    assert!(!format!("{status:?}").contains("fixture-key"));
    let mut names = directory(&endpoint, &[], Some("fixture-key"))?;
    assert_eq!(names, ["one", "two"]);
    status.restrict(&mut names);
    assert_eq!(names, ["two"]);
    let d = tempfile::tempdir()?;
    let v = Vault::open_with_key(&d.path().join("db"), &[7; 32])?;
    let model = Model {
        endpoint,
        id: names.remove(0),
        key: None,
    };
    assert_eq!(
        model.ask(
            &v,
            false,
            "Test",
            &[json!({"role":"user","content":"Hello"})],
            32
        )?,
        "OK"
    );
    assert!(subscription(&model.endpoint, "fixture-key", false).is_err());
    task.join().unwrap();
    Ok(())
}

#[test]
fn mcp_session_lifecycle_list_read_and_call() -> Result<()> {
    let (base, task) = fixture(13, |_, line, headers, msg| {
        if msg["method"] != "initialize" {
            assert!(headers.contains("mcp-session-id: test-session"));
            assert!(headers.contains("mcp-protocol-version: 2025-03-26"));
        }
        if line == "DELETE /mcp HTTP/1.1" {
            return Value::Null;
        }
        assert_eq!(line, "POST /mcp HTTP/1.1");
        let value = match msg["method"].as_str().unwrap() {
            "initialize" => {
                json!({"protocolVersion":"2025-03-26","capabilities":{"resources":{},"tools":{}}})
            }
            "notifications/initialized" => {
                assert!(msg.get("id").is_none());
                return Value::Null;
            }
            "resources/list" => json!({"resources":[{"uri":"notes://a"}]}),
            "tools/list" => json!({"tools":[{"name":"sum"}]}),
            "resources/read" => {
                assert_eq!(msg["params"]["uri"], "notes://a");
                json!({"contents":[{"text":"Note"}]})
            }
            "tools/call" => {
                assert_eq!(
                    msg["params"],
                    json!({"name":"sum","arguments":{"values":[1,2]}})
                );
                json!({"content":[{"text":"3"}]})
            }
            _ => panic!("unexpected method"),
        };
        json!({"jsonrpc":"2.0","id":msg["id"],"result":value})
    })?;
    let endpoint = format!("{base}/mcp");
    let ResultData::Catalog(c) = mcp(&endpoint, Operation::List)? else {
        panic!()
    };
    assert_eq!(c.tools, ["sum"]);
    assert_eq!(c.resources, ["notes://a"]);
    let ResultData::Text(note) = mcp(&endpoint, Operation::Read(c.resources[0].clone()))? else {
        panic!()
    };
    assert_eq!(note, "Note");
    let ResultData::Text(answer) = mcp(
        &endpoint,
        Operation::Call(c.tools[0].clone(), json!({"values":[1,2]})),
    )?
    else {
        panic!()
    };
    assert_eq!(answer, "3");
    task.join().unwrap();
    Ok(())
}
