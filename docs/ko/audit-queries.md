# 읽기 전용 온톨로지 감사 질의

> 언어: [English](../en/audit-queries.md) | **한국어** | [简体中文](../zh-CN/audit-queries.md)

`plugness-onto query --list`로 내장된 12종 감사 질의 목록을 확인할 수 있습니다. `--name`, `--sparql`, `--file` 중 정확히 하나를 지정하세요.

```sh
plugness-onto query --name delegation-reach --format json
plugness-onto query --sparql "SELECT ?b WHERE {?b a plg:Blueprint}" --limit 100
```

## 그래프 범위, 제한 및 안전 보장

- CLI 기본값은 그래프 `both`, 표 출력, 최대 10,000행, 5초 제한입니다.
  - `source`: 작성된 트리플과 로드된 어휘·프로파일 모듈을 포함합니다.
  - `inferred`: 추론으로 새로 파생된 트리플만 포함합니다.
  - `both`: `source`와 `inferred`의 합집합입니다.
- FEP 및 `ir.query`는 `source` 또는 `inferred`(FEP의 `inferred`는 CLI의 `both`에 해당합니다)를 받으며 타입이 지정된 항(term)을 기본 1,000행(최대 10,000행)까지 반환합니다.
- 리소스 상한으로 CLI는 질의 최대 16,384바이트, 결과 100,000행, 최대 60초(감독 워커 제한 시간)를 허용하며 FEP는 질의 최대 65,536바이트를 허용합니다. property-path 평가는 1,000,000단계로 제한됩니다.
- 읽기 전용 보장을 위해 `SELECT`와 `ASK`만 허용합니다. 업데이트, 원격 데이터셋, `GRAPH`/`SERVICE`, 비결정적 함수는 평가 전에 거부하며 네트워크 핸들러를 설치하지 않습니다.
- 감사 질의는 SHACL 형태 검증 직후(사용자 불변식 실행 전)에 수행되므로 불변식을 위반한 그래프도 그대로 감사할 수 있습니다.
- 파라미터는 `--param '?bp=<https://example.org/acme#coder>'` 또는 `--param '?label="text"'`처럼 타입이 있는 RDF 바인딩으로 전달합니다(문자열 보간을 사용하지 않습니다). 결과는 N-Triples 기준의 일정한 tie-break로 정렬되며 `GROUP_CONCAT` 항목도 집계 전에 정렬됩니다.

## YAML 및 정규 IR에서의 동등 질의

코어 `ir.query`는 고정된 `snapshot`의 IR을 조회하며, 전체 리소스 명세가 필요하면 `ir.get`과 함께 사용합니다. 온톨로지 클래스 정보는 IR에 남지 않으므로 일부 감사 질문은 IR만으로는 완전히 표현할 수 없습니다.

| 내장 질의 | IR 표현 및 해석 |
| --- | --- |
| `delegation-reach` | `{"snapshot":"latest","reachable":{"from":{"kind":"Blueprint","name":"lead"},"via":["delegate","links"]}}` 결과를 Blueprint로 필터링하고 시작 노드를 제외합니다. |
| `reach-egress` | 같은 도달성 질의(시작 노드 포함) 후 각 Blueprint의 `web == "on"` 또는 `fence.net == "egress"`를 확인합니다(`NetworkTool` 클래스 정보는 IR에 없습니다). |
| `tools-without-rule` | `{"snapshot":"latest","select":{"kind":"Policy"}}`로 Policy를 조회해 규칙의 도구 이름과 각 Blueprint의 `tools`를 비교합니다. 규칙에 없는 도구는 기본 거부됩니다. |
| `shell-without-guard` | 위와 동일한 Policy 검사에서 호출자가 알고 있는 셸 도구 집합으로 제한해 `ask`/`deny` 규칙이 없는 도구를 보고합니다. |
| `write-with-web` | `{"snapshot":"latest","select":{"kind":"Blueprint","where":[{"path":"web","op":"equals","value":"on"}]}}` 결과의 `tools`를 알려진 쓰기 도구 집합과 교차합니다. |
| `domain-members` | `{"snapshot":"latest","select":{"kind":"Blueprint"}}`로 각 Blueprint의 `domains`를 조회합니다. |
| `secret-tools-by-role`, `unused-classes`, `secret-and-network`, `effects-by-role`, `required-levels`, `reach-secret` | 완전한 IR 동등 질의가 없습니다. IR에서 생략되는 온톨로지 클래스, 효과(effect) 분류, 도구 단위 요구 수준이 필요하므로 온톨로지 질의 인터페이스를 사용하세요. |

내장 질의 파일은 `plugness-onto/queries/`에, 기대 결과 fixture는 `plugness-onto/corpus/queries/<name>/`에 있습니다.
