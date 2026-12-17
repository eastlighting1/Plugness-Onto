# 어휘 모듈, 추론 규칙 및 내장 불변식

> 언어: [English](../en/vocabulary-and-invariants.md) | **한국어** | [简体中文](../zh-CN/vocabulary-and-invariants.md)

`plugness-onto`는 내장 RDF/OWL 어휘 모듈 5종, SHACL 형태 제약, 고정 추론 규칙 27개, 선택 프로젝트 불변식 13종을 포함합니다. 모두 오프라인으로 동작하며 네트워크 요청을 보내지 않습니다.

```mermaid
flowchart LR
  V["내장 어휘 및 Turtle"] --> S["SHACL 형태 검증"]
  S --> I["고정 추론 (27개 규칙)"]
  I --> G["클래스 Grounding 및 불변식"]
  G --> IR["정규 IR"]
  I --> Q["SPARQL 감사"]
```

## 1. 내장 어휘 모듈 (`spec/onto/vocabulary/`)

온톨로지 어휘는 5개의 내장 모듈로 나뉘어 Plugness의 모든 리소스 종류를 체계적으로 표현합니다. `plg-core.ttl`은 코어 네임스페이스(`https://plugness.dev/onto/core#`)와 `Project`, `Domain`, `Blueprint`, `Brief`, `Class`, `Connector`, `Extension`, `Knowledge`, `Cache` 같은 핵심 리소스를 정의합니다. `plg-policy.ttl`은 `Policy`, `Rule`, 조건(`argv`, `path`, `url`, `arg`, `all`, `any`, `not`), `Shield`, `Check`, 판정 값을 다룹니다.

도구 능력과 강제 수준 의미는 두 전용 모듈에 분리되어 있습니다. `plg-capability.ttl`은 표준 도구 분류 계층(`Tool`, `ReadTool`, `WriteTool`, `ShellTool`, `NetworkTool`, `ConnectorTool`)과 효과(effect)를 정의하고, `plg-enforcement.ttl`은 강제 수준(`L0`–`L3`), `plg:levelBelow` 순서, Fence, `Egress`, `requires` 속성을 제공합니다. 마지막으로 `plg-ops.ttl`은 `Budget`, `Routes`, `Operations`, `Watch`, 스케일링, 위임 링크 같은 운영 리소스를 정의합니다. 표준 호스트 도구 개체는 `owl:imports <https://plugness.dev/onto/plg-tools>`로 명시적으로 가져오며 오프라인 내장 모듈로 해석됩니다.

## 2. 고정 추론 규칙 (`plugness-onto/rules/plugness-rules.json`)

추론 엔진은 **27개의 고정 결정론적 규칙**(`R1`–`R22b`)을 실행하며 프로젝트에서 이를 수정하거나 끌 수 없습니다. 이 규칙들은 하위 클래스·속성 폐포를 계산하고, 도구 계층 소속을 전파하며, `plg:levelBelow` 순서를 따라 강제 수준을 단조 상향하고, Blueprint가 실제로 사용하는 도구에 대해 클래스 수준 Policy 규칙을 결정론적으로 전개(grounding)합니다. 모든 파생 트리플은 규칙 ID와 전제 근거를 기록하므로 `plugness-onto explain`으로 언제든 추적할 수 있습니다.

## 3. 선택 내장 불변식 (`plugness-onto/invariants/builtin.ttl`)

`Project`에 `plg:enableInvariant <IRI>`로 명시적으로 켠 불변식만 실행됩니다(접두사 `inv: <https://plugness.dev/onto/invariant/>`). 켜지 않은 불변식은 실행되지 않으며, 활성화된 불변식은 컴파일 진단을 강화할 뿐 새 권한을 부여하지 않습니다.

**비밀값과 네트워크 격리** 측면에서는 `inv:secret-no-web`이 비밀값을 가진 Blueprint의 `web: on` 설정을 금지하고, `inv:secret-no-network-tool`이 네트워크 도구 사용을 막습니다. 또한 `inv:no-broad-egress`는 지나치게 넓은 와일드카드 Egress 허용을 차단하며, `inv:egress-requires-l2`는 Egress를 사용하는 Blueprint에 최소 `L2` 강제 수준을 요구합니다.

**Blueprint 거버넌스와 실행 가드레일** 측면에서는 `inv:blueprint-has-budget`과 `inv:blueprint-has-check`가 모든 Blueprint에 `Budget`과 Output `Check` 연결을 요구합니다. `inv:no-unconditional-shell-allow`는 조건 가드 없이 셸 도구를 무조건 허용하는 규칙을 금지하고, `inv:shield-has-pii`는 활성 Shield에 PII 보호 포함을 요구하며, `inv:class-turn-cap`은 Agent Class에 상한 `max_turns` 선언을 강제합니다.

**구조와 도구 정합성** 측면에서는 `inv:connector-write-idempotent`가 쓰기 Connector 도구의 idempotency 선언을 확인하고, `inv:tool-classified`가 사용자 정의 도구를 표준 도구 계층 아래에 분류하도록 요구합니다. 아울러 `inv:handle-needs-domain`은 고정 Handle을 가진 Blueprint에 명시적 Domain 선언을 요구하며, `inv:knowledge-no-global-glob`은 Knowledge 소스에서 과도한 전역 glob 패턴 사용을 금지합니다.
