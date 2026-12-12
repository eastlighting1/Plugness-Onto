use serde_json::{Value, json};
/// Independently authored full resource specifications, including mutually
/// exclusive forms. They are the oracle for generated field-level fixtures.
pub fn fixtures() -> Vec<(&'static str, &'static str, Value)> {
    let mut fixtures = vec![
        (
            "project",
            "Project",
            json!({"domains":[{"id":"main","paths":["src"]}],"default_domain":"main","workcell":{"root":".plugness/state/workcells","mode":"copy"},"classes":{"standard":{"model":"m","effort":"medium","max_turns":20}},"backends":{"ledger":{"extension":"sample","options":{"mode":"fast","count":2,"enabled":true}}},"requires":{"egress":"L1","fence":"L1","policy":"L1","hosts":{"claude":{"min":"1.0.0","max":"2.0.0"}}},"limits":{"tools":["Read"],"fence":{"fs":"read_only","shell":"off"},"net":{"web":"off","allow":["example.org"],"max_response_bytes":1024},"requires":{"egress":"L1","fence":"L1","policy":"L1"},"budget":{"session_usd":"1","task_usd":"1","domain_usd":"1","day_usd":"1"},"max_turns":20,"link_depth":2,"deny_rules":[{"id":"deny","tool":"Write","decide":"deny"}]},"approvals":{"timeout":"1m","notify":"file","notify_target":"notifications.txt"},"control":{"allow":["stop"],"issuers":["operator"]},"retention":{"trail":"1d","ledger":"1d","sessions":"1d","payload":"redacted"},"hooks":{"timeout":"1s","observe_fail_open":false}}),
        ),
        (
            "blueprint",
            "Blueprint",
            json!({"purpose":"A field coverage resource.","handle":"sample@main","instructions":"Complete {{goal}}.","class":"standard","tools":["Read"],"fence":{"fs":"paths","paths":["src"],"net":"egress","shell":"on"},"policy":["sample"],"shield":["sample"],"check":"sample","budget":"sample","egress":"sample","web":"on","delegate":[{"to":"other","tools":["Read"],"task_types":["review"]}],"links":{"allow":[{"to":"other"}],"max_depth":2},"secrets":{"sample":["secret://token"]},"shared":{"path":"shared","write_subdir":"worker","notes":"status.md"},"knowledge":"sample","cache":"sample","requires":{"egress":"L1","fence":"L1","policy":"L1"},"domains":["main"],"on_unavailable":"warn"}),
        ),
        (
            "policy",
            "Policy",
            json!({"rules":[{"id":"rule","tool":"Read","match":{"argv":["git","status"]},"decide":"allow","reason":"A documented rule."}],"extensions":["sample"]}),
        ),
        (
            "shield",
            "Shield",
            json!({"on_flag":"ask","input":{"patterns":[{"id":"flag","regex":"danger","action":"flag","applies_to":["user"]}],"max_bytes":4096,"allowed_mime":["text/plain"],"classifier":{"flag_threshold":100,"block_threshold":200}},"output":{"pii":{"patterns":[{"id":"pii","regex":"secret","label":"sensitive"}]},"external":false,"allowed_paths":["src/**"]}}),
        ),
        (
            "brief-template",
            "Brief",
            json!({"required":["base_commit","done_criteria","goal","task_id"],"optional":["topic"],"types":{"topic":"string"},"template":"Task {{goal}}.","references":["file://README.md"]}),
        ),
        (
            "brief-instance",
            "Brief",
            json!({"from":"template","values":{"goal":"review","input":"src","constraints":"readonly","done":"report","references":[]}}),
        ),
        (
            "check",
            "Check",
            json!({"schema":{"type":"object"},"commands":[{"id":"test","run":["echo","ok"],"timeout":"1m","cwd":".","ok_exit":[0]}],"no_progress":{"same_call":3,"idle_turns":4},"retries":2,"auto_accept":false,"extensions":["sample"]}),
        ),
        (
            "egress",
            "Egress",
            json!({"allow":["example.org"],"allow_ip":["192.0.2.0/24"],"ports":[443],"max_response_bytes":4096,"max_request_bytes":1024,"requires":"L1"}),
        ),
        (
            "routes",
            "Routes",
            json!({"intent":{"task_types":{"review":"sample"},"keywords":[{"id":"review","any":["review"],"blueprint":"sample"}],"classify":{"enabled":true,"choices":["sample"],"class":"standard"},"on_no_match":"reject"},"hub":{"routes":[{"id":"route","from":"*@*","to":"sample@main","types":["assign"],"cross_domain":false}],"queue_limit":100,"max_payload_bytes":1024}}),
        ),
        (
            "budget",
            "Budget",
            json!({"limits":{"session_usd":"1","task_usd":"1","domain_usd":"1","day_usd":"1"},"pricing":{"version":"v1","models":{"m":{"input_per_mtok":"1","output_per_mtok":"2","cache_read_per_mtok":"0.1","cache_write_per_mtok":"0.2","max_output_tokens":200}}},"on_exhausted":"waiting","waiting_timeout":"1m"}),
        ),
        (
            "operations",
            "Operations",
            json!({"dispatch":{"max_concurrent":2,"lease":"3m","heartbeat":"1m","policies":[{"id":"dispatch","blueprint":"sample","min_queue":2}]},"scale":{"max":4,"k":2,"interval":"30s","idle_timeout":"1m","retries":{"max":2,"backoff_base":"1s","backoff_cap":"1m","jitter_permille":100}}}),
        ),
        (
            "knowledge",
            "Knowledge",
            json!({"sources":[{"id":"files","paths":["src/**"],"exclude":["src/vendor/**"]}],"chunking":{"strategy":"lines","max_lines":40,"overlap_lines":5},"search":{"mode":"keyword","top_k":5,"min_score":100,"snippet_max_chars":800},"pin":{"index_version":1},"max_file_bytes":4096}),
        ),
        (
            "cache",
            "Cache",
            json!({"task_types":["review"],"ttl":"1h","data_version":"v1","max_entries":100}),
        ),
        (
            "watch",
            "Watch",
            json!({"export":{"otlp":{"enabled":true,"endpoint":"https://example.org/otlp","protocol":"http_protobuf","headers":{"Authorization":"secret://token"},"interval":"1m"}},"alarms":[{"id":"slow","metric":"decision_latency_ms","op":"gt","threshold":100,"window":"5m","domain":"main","blueprint":"sample"}]}),
        ),
        (
            "extension",
            "Extension",
            json!({"type":"backend","run":["worker"],"timeout":"1s","protocol":1,"mode":"resident","env":["TOKEN"],"cwd":"plugness_ext/sample","code_sha256":"a".repeat(64),"startup_timeout":"5s"}),
        ),
    ];
    for kind in ["sql", "http", "command", "file", "mcp"] {
        let mut spec = json!({"type":kind,"timeout":"1s","code_sha256":"a".repeat(64)});
        let mut tool = json!({"name":"run","description":"Field coverage tool.","input":{"type":"object","properties":{"request_id":{"type":"string"}}},"returns":["output"],"max_bytes":4096,"write":false});
        match kind {
            "sql" => {
                spec["driver"] = json!("sqlite");
                spec["target"] = json!("secret://db");
                tool["query"] = json!("SELECT 1 AS output");
                tool["max_rows"] = json!(100);
                tool["write"] = json!(true);
                tool["idempotency"] = json!({"key":"request_id"});
                tool["status"] = json!({"query":"SELECT 1 AS output"});
            }
            "http" => {
                spec["base_url"] = json!("https://example.org");
                spec["auth"] =
                    json!({"scheme":"header","header":"X-Token","secret":"secret://token"});
                tool["method"] = json!("POST");
                tool["path"] = json!("/items");
                tool["params"] = json!({"sort":"name"});
                tool["headers"] = json!({"X-Mode":"read"});
                tool["body"] = json!({"mode":"read"});
                tool["write"] = json!(true);
                tool["idempotency"] = json!({"key":"request_id"});
                tool["status"] = json!({"path":"/status","params":{"state":"done"}});
            }
            "command" => {
                spec["cwd"] = json!(".");
                spec["env"] = json!({"TOKEN":"secret://token"});
                tool["argv"] = json!(["echo", "done"]);
                tool["output"] = json!("text");
                tool["ok_exit"] = json!([0]);
            }
            "file" => {
                spec["root"] = json!("src");
                tool["path"] = json!("README.md");
                tool["op"] = json!("read");
            }
            "mcp" => {
                spec["server"] = json!({"run":["mcp-server"],"env":{"TOKEN":"secret://token"}});
                spec["transport"] = json!("stdio");
            }
            _ => unreachable!(),
        };
        spec["tools"] = json!([tool]);
        fixtures.push((kind, "Connector", spec));
    }
    let mut mcp = fixtures.last().unwrap().2.clone();
    mcp["server"].as_object_mut().unwrap().remove("run");
    mcp["server"]["extension"] = json!("sample");
    fixtures.push(("mcp-extension", "Connector", mcp));
    fixtures
}
