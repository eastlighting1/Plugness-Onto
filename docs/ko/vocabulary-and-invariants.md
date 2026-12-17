# 어휘 모듈, 추론 규칙 및 내장 불변식

> 언어: [English](../en/vocabulary-and-invariants.md) | **한국어** | [简体中文](../zh-CN/vocabulary-and-invariants.md)

`plugness-onto`는 내장 RDF/OWL 어휘 모듈 5종, SHACL 형태 제약, 고정 추론 규칙 27개, 선택 프로젝트 불변식 13종을 포함합니다. 모두 오프라인으로 동작하며 네트워크 요청을 보내지 않습니다.

## 1. 내장 어휘 모듈 (`spec/onto/vocabulary/`)

| 모듈 파일 | 범위 |
| --- | --- |
| `plg-core.ttl` | 코어 네임스페이스(`https://plugness.dev/onto/core#`), `Project`, `Domain`, `Blueprint`, `Brief`, `Class`, `Connector`, `Extension`, `Knowledge`, `Cache` |
| `plg-policy.ttl` | `Policy`, `Rule`, 조건(`argv`, `path`, `url`, `arg`, `all`, `any`, `not`), `Shield`, `Check`, 판정 |
| `plg-capability.ttl` | 표준 도구 분류 계층(`Tool`, `ReadTool`, `WriteTool`, `ShellTool`, `NetworkTool`, `ConnectorTool`)과 효과(effect) |
| `plg-enforcement.ttl` | 강제 수준(`L0`–`L3`), `plg:levelBelow` 순서, Fence, `Egress`, `requires` 속성 |
| `plg-ops.ttl` | 운영 리소스: `Budget`, `Routes`, `Operations`, `Watch`, 스케일링 및 위임 링크 |

표준 호스트 도구 개체는 `owl:imports <https://plugness.dev/onto/plg-tools>`로 명시적으로 가져오며 내장 모듈로 해석됩니다.

## 2. 고정 추론 규칙 (`plugness-onto/rules/plugness-rules.json`)

- **27개의 고정 규칙**(`R1`–`R22b`)으로 구성되며 프로젝트에서 수정하거나 끌 수 없습니다.
- 하위 클래스·속성 폐포, 도구 계층 소속 전파, `plg:levelBelow` 기반 강제 수준 상향, Blueprint가 실제로 사용하는 도구에 대한 클래스 수준 Policy 전개(grounding)를 수행합니다.
- 모든 파생 트리플은 규칙 ID와 전제 근거를 기록하며 `plugness-onto explain`으로 조회할 수 있습니다.

## 3. 선택 내장 불변식 (`plugness-onto/invariants/builtin.ttl`)

`Project`에 `plg:enableInvariant <IRI>`로 명시적으로 켠 불변식만 실행됩니다(접두사 `inv: <https://plugness.dev/onto/invariant/>`). 불변식은 컴파일 진단을 강화할 뿐 새 권한을 부여하지 않습니다.

| 불변식 IRI | 검사 내용 |
| --- | --- |
| `inv:secret-no-web` | 비밀값을 가진 Blueprint에서 `web: on` 설정을 금지합니다. |
| `inv:secret-no-network-tool` | 비밀값을 가진 Blueprint의 네트워크 도구 사용을 금지합니다. |
| `inv:no-broad-egress` | 지나치게 넓은 와일드카드 Egress 허용을 금지합니다. |
| `inv:egress-requires-l2` | Egress를 사용하는 Blueprint에 최소 `L2` 강제 수준을 요구합니다. |
| `inv:blueprint-has-budget` | 모든 Blueprint에 `Budget` 리소스 연결을 요구합니다. |
| `inv:blueprint-has-check` | 모든 Blueprint에 Output `Check` 리소스 연결을 요구합니다. |
| `inv:no-unconditional-shell-allow` | 조건 가드 없이 셸 도구를 무조건 허용하는 규칙을 금지합니다. |
| `inv:shield-has-pii` | 활성 Shield에 PII 보호를 포함하도록 요구합니다. |
| `inv:class-turn-cap` | Agent Class에 상한 `max_turns` 선언을 요구합니다. |
| `inv:connector-write-idempotent` | 쓰기 Connector 도구에 idempotency 선언을 요구합니다. |
| `inv:tool-classified` | 사용자 정의 도구를 표준 도구 계층 아래에 분류하도록 요구합니다. |
| `inv:handle-needs-domain` | 고정 Handle을 가진 Blueprint에 명시적 Domain 선언을 요구합니다. |
| `inv:knowledge-no-global-glob` | Knowledge 소스에서 과도한 전역 glob 패턴 사용을 금지합니다. |
