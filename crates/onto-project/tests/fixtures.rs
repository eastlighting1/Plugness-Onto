use serde_json::{Value, json};
pub fn seeds() -> Value {
    let specs = [
        (
            "Project",
            json!({"domains":[{"id":"main","paths":["."]}],"default_domain":"main","classes":{"standard":{"model":"m","max_turns":20}},"backends":{},"requires":{"hosts":{"claude":{"min":"1.0.0"}}}}),
        ),
        (
            "Blueprint",
            json!({"instructions":"file://literal\nKeep \"quotes\".","tools":["Bash","Read"],"shield":["sample"],"fence":{"fs":"read_only","shell":"off"},"secrets":{},"links":{"allow":[{"to":"sample"}]}}),
        ),
        (
            "Policy",
            json!({"rules":[{"id":"read","tool":"Read","decide":"allow","match":{"all":[{"path":{"glob":["src/**"]}},{"arg":{"pointer":"/x","in":[1,true,"a"]}}]}}]}),
        ),
        (
            "Shield",
            json!({"input":{"patterns":[{"id":"x","regex":"secret","action":"flag"}]}}),
        ),
        (
            "Brief",
            json!({"template":"Do {{goal}}","types":{"goal":"string"}}),
        ),
        (
            "Check",
            json!({"schema":{"type":"object","properties":{"amount":{"type":"integer"}}},"commands":[{"id":"test","run":["cargo","test"],"ok_exit":[0]}]}),
        ),
        (
            "Connector",
            json!({"type":"command","env":{"TOKEN":"secret://token"},"tools":[{"name":"run","description":"fixture","returns":["stdout"],"input":{"type":"object"},"argv":["echo"]}]}),
        ),
        ("Egress", json!({"allow":[],"ports":[]})),
        (
            "Routes",
            json!({"intent":{"task_types":{"review":"sample"}}}),
        ),
        (
            "Budget",
            json!({"limits":{"session_usd":"1"},"pricing":{"version":"v1","models":{"m":{"input_per_mtok":"1","output_per_mtok":"2"}}}}),
        ),
        (
            "Operations",
            json!({"dispatch":{"max_concurrent":2},"scale":{"retries":{"max":3}}}),
        ),
        (
            "Knowledge",
            json!({"sources":[{"id":"files","paths":["**"],"exclude":[]}]}),
        ),
        ("Cache", json!({"task_types":["review"],"ttl":"1h"})),
        ("Watch", json!({"export":{"otlp":{"enabled":false}}})),
        (
            "Extension",
            json!({"type":"rule","run":["worker"],"timeout":"1s","protocol":1}),
        ),
    ];
    json!({"irVersion":"plugness.dev/ir/v1alpha1","frontend":{"name":"yaml","version":"0.1.0","binarySha256":"a".repeat(64)},"inputs":[{"path":"plugness.yaml","sha256":"b".repeat(64)}],"resources":specs.into_iter().map(|(kind,spec)|json!({"kind":kind,"name":"sample","spec":spec,"origin":{"spec":{"layer":"project","source":"plugness.yaml","line":1,"column":1}}})).collect::<Vec<_>>()})
}
