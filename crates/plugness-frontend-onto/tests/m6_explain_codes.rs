use plugness_frontend_onto::operations::Frontend;
use plugness_frontend_onto::protocol::Operations;
use serde_json::json;
#[test]
fn tc_ont_202_every_declared_frontend_code_has_curated_explanation() {
    let mut frontend = Frontend::new().unwrap();
    assert!(frontend.capabilities().contains(&"explain"));
    let codes = [
        "PLG-1001", "PLG-1002", "PLG-1003", "PLG-1004", "PLG-1005", "PLG-1006", "PLG-1007",
        "PLG-1101", "PLG-1102", "PLG-1103", "PLG-1201", "PLG-1301", "PLG-1401", "PLG-1402",
        "PLG-2006", "PLG-2007", "PLG-2101", "PLG-2102", "PLG-2103", "PLG-2104", "PLG-3101",
        "PLG-3104", "PLG-3105", "PLG-3106", "PLG-3107", "PLG-3108", "PLG-3109", "PLG-3110",
        "PLG-3111", "PLG-3113", "PLG-3114", "PLG-3115", "PLG-3201", "PLG-3202", "PLG-3203",
        "PLG-3204", "PLG-3205", "PLG-3206", "PLG-3207", "PLG-3208", "PLG-3209", "PLG-3210",
        "PLG-3211", "PLG-3212", "PLG-3213", "PLG-3214", "PLG-4001", "PLG-4002", "PLG-4003",
        "PLG-4004", "PLG-5001", "PLG-5201", "PLG-5202", "PLG-5203", "PLG-5204", "PLG-5205",
        "PLG-5206", "PLG-5207", "PLG-5301", "PLG-5302", "PLG-5303",
    ];
    assert_eq!(codes.len(), 61);
    for code in codes {
        let answer = frontend.call("explain", &json!({"code":code})).unwrap();
        assert_eq!(answer["code"], code);
        for field in ["cause", "resolution", "example"] {
            assert!(
                !answer[field].as_str().unwrap().trim().is_empty(),
                "{code} {field}"
            );
        }
    }
    assert!(
        frontend
            .call("explain", &json!({"code":"PLG-6001"}))
            .is_err()
    );
    assert!(
        frontend
            .call("explain", &json!({"code":"PLG-9999"}))
            .is_err()
    );
}
