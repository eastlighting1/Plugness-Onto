# 온톨로지 프런트엔드 사용자 가이드

> 언어 : [English](../en/guide.md) | **한국어** | [简体中文](../zh-CN/guide.md)

온톨로지 프런트엔드(`plugness-frontend-onto`)는 네트워크 접근 없이 프로젝트 내부의 Turtle 파일을 읽습니다. 진입 파일은 프로젝트 루트의 `plugness.onto.ttl`이며, 추가 Turtle 파일은 `.plugness/onto/` 아래에 둡니다.

## 수준 0 : 프리셋 또는 검증된 변환으로 시작하기

가장 빠른 방법은 프리셋으로 프로젝트 뼈대를 생성한 뒤 번들 팩 해시를 고정하고 검증하는 것입니다.

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

이미 검증된 YAML 프로젝트에서 `plugness convert --to onto --out ontology-copy`를 실행해 시작할 수도 있습니다. 직접 최소 파일을 작성한다면 코어 네임스페이스로 Domain과 Project를 선언합니다.

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/project#> .

ex:default a plg:Domain .
ex:demo a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:hasDomain ex:default ;
    plg:use ( <plugness:pack/starter@1> ) .
```

리소스 이름은 IRI 끝부분에서 자동으로 도출되며 YAML과 같은 소문자 `Name` 규칙을 따릅니다. 표준 호스트 도구는 바이너리에 내장된 `https://plugness.dev/onto/plg-tools` 모듈에서 오프라인으로 불러옵니다.

## 수준 1 : 구체 Policy와 목록·집합 표기

Policy 규칙은 선언 순서대로 평가하므로 `plg:rulesOrdered`에 괄호로 감싼 RDF 목록 `( ... )`을 사용합니다. 아래 예시는 `Bash` 도구로 `curl`을 실행하는 호출을 차단하는 정책입니다.

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/project#> .

ex:no-curl a plg:Policy ; plg:rulesOrdered ( ex:block-curl ) .
ex:block-curl a plg:Rule ;
    plg:ruleId "block-curl" ;
    plg:appliesTo plg:Bash ;
    plg:match [ plg:argv ( "curl" "**" ) ] ;
    plg:decide plg:Deny ;
    plg:reason "Network access is not part of this task." .
```

RDF에서는 순서가 중요한 목록과 순서가 무관한 집합을 서로 다르게 표기합니다.

- **순서가 있는 목록** : 괄호로 감싼 `( ... )` 형태를 사용해 작성 순서를 보존합니다. 빈 목록은 `( )`로 표기합니다.
- **순서가 없는 집합** : 같은 속성을 여러 번 반복해 적습니다. 예를 들어 Blueprint가 사용할 도구는 `plg:uses`를 반복해 선언하며, 명시적으로 비어 있는 집합은 `rdf:nil`로 표기합니다.

개별 도구 대신 도구 클래스 단위로 규칙을 선언하면 고정 전개 엔진이 각 Blueprint가 실제로 사용하는 도구에만 일정한 순서로 규칙을 펼치며 새 도구를 임의로 부여하지 않습니다.

## 수준 2 : 로컬 import와 불변식

컴파일 과정에서는 외부 URL로 파일을 내려받지 않습니다. 팀 공통 어휘 파일을 로컬에서 불러오려면 `.plugness/onto/catalog.xml`에 가상 URI와 로컬 경로의 대응표를 등록하세요.

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

카탈로그 대상 파일은 반드시 프로젝트 루트 안에 있어야 하며, 미등록 import, 원격 주소, XML entity, DOCTYPE 선언은 모두 거부합니다. 컴파일 단계에 추가 보안 불변식을 적용하려면 `Project`에 `plg:enableInvariant`로 내장 불변식을 명시적으로 켜세요(예 : `https://plugness.dev/onto/invariant/secret-no-web`).

## 수준 3 : Connector, 고정 및 변환

Connector 도구는 `plg:ConnectorTool` 타입으로 선언해 `plg:hasTool`로 연결하고 `plg:uses`로 참조합니다. 정규 IR에서는 `<connector>.<tool>` 이름으로 투영됩니다.

검증된 설정은 불변 Golden Image로 고정하거나 YAML 프로젝트로 변환할 수 있습니다.

```sh
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

## 다음 단계

- 내장 어휘 5개 모듈, 27개 추론 규칙, 13종 불변식 : [어휘 모듈·추론·불변식](vocabulary-and-invariants.md)
- 내장 SPARQL 거버넌스 점검 : [읽기 전용 감사 질의](audit-queries.md)
- YAML 표기법과의 동등성 보장 : [표기 동등성 및 IR 효과](parity.md)
