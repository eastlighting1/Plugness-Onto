# 읽기 전용 온톨로지 감사 질의

> 언어 : [English](../en/audit-queries.md) | **한국어** | [简体中文](../zh-CN/audit-queries.md)

`plugness-onto query --list`로 내장된 12종 감사 질의 목록을 확인할 수 있습니다. 질의를 실행할 때는 `--name`, `--sparql`, `--file` 중 정확히 하나를 지정하세요.

```sh
plugness-onto query --name delegation-reach --format json
plugness-onto query --sparql "SELECT ?b WHERE {?b a plg:Blueprint}" --limit 100
```

Python·npm 패키지는 `plugness-onto`를 `PATH`에 등록하지 않으므로 `uv run plugness-onto`나 `npx plugness-onto`로는 실행되지 않습니다. [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)을 쓰거나 패키지가 설치한 파일을 직접 실행하세요. Python은 `.venv\Lib\site-packages\plugness\bin\plugness-onto.exe`, npm은 `node_modules\plugness-onto\bin\plugness-onto.exe`에 있습니다.

## 그래프 범위, 제한 및 안전 보장

감사 질의는 설정을 변경하거나 네트워크를 열지 않고 프로젝트 그래프를 읽기 전용으로 검사합니다.

- **대상 그래프**
  - `source` : 작성된 트리플과 로드된 어휘·프로파일 모듈을 포함합니다.
  - `inferred` : 추론 엔진이 새로 파생한 트리플만 담습니다.
  - `both`(CLI 기본값) : `source`와 `inferred`의 합집합입니다.
  - FEP 및 `ir.query`는 `source` 또는 `inferred`(FEP의 `inferred`는 CLI의 `both`에 해당)를 받으며, 타입이 지정된 RDF 항을 기본 1,000행, 최대 10,000행까지 반환합니다.
- **실행 상한**
  - CLI 기본값 : 표 출력, 최대 10,000행, 5초 제한이며, 최대 16,384바이트 질의, 결과 100,000행, 60초 감독 워커 제한 시간까지 허용합니다.
  - FEP 상한 : 질의 최대 65,536바이트이며, property-path 평가는 1,000,000단계로 제한됩니다.
- **읽기 전용 보장 및 실행 시점**
  - `SELECT`와 `ASK`만 허용하며 업데이트, 원격 데이터셋, `GRAPH`/`SERVICE`, 비결정적 함수는 평가 전에 거부하고 네트워크 핸들러도 설치하지 않습니다.
  - 감사 질의는 SHACL 형태 검증 직후이자 사용자 불변식 실행 전에 수행되므로, 불변식을 위반한 그래프도 그대로 감사할 수 있습니다.

파라미터는 문자열 보간 대신 타입이 지정된 RDF 바인딩으로 전달합니다.

```sh
plugness-onto query --name delegation-reach --param '?from=<https://example.org/pack#lead>'
plugness-onto query --sparql 'SELECT ?rule ?id WHERE { ?rule plg:ruleId ?id }' --param '?id="block-curl"'
```

변수 이름은 질의가 조회하는 이름이어야 합니다(`delegation-reach`는 `?from`과 `?to`). 리소스는 `<IRI>`로, 문자열은 큰따옴표로 감싸 넘깁니다.

결과는 N-Triples 기준의 일정한 동률 정렬 규칙으로 정렬되며 `GROUP_CONCAT` 항목도 집계 전에 정렬됩니다.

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
| `secret-tools-by-role`, `unused-classes`, `secret-and-network`, `effects-by-role`, `required-levels`, `reach-secret` | 완전한 IR 동등 질의가 없습니다. IR에서 생략되는 온톨로지 클래스, 도구 효과 분류, 도구 단위 요구 수준이 필요하므로 온톨로지 질의 인터페이스를 사용하세요. |

내장 질의 파일은 `plugness-onto/queries/`에, 기대 결과 fixture는 `plugness-onto/corpus/queries/<name>/`에 있습니다.
