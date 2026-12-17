# 온톨로지 프런트엔드 사용자 가이드

> 언어: [English](../en/guide.md) | **한국어** | [简体中文](../zh-CN/guide.md)

온톨로지 프런트엔드(`plugness-frontend-onto`)는 네트워크 접근 없이 프로젝트 내부의 Turtle 파일을 읽습니다. 진입 파일은 `plugness.onto.ttl`이며 추가 Turtle 파일은 `.plugness/onto/` 아래에 둡니다.

## 수준 0: 프리셋 또는 검증된 변환으로 시작

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

이미 검증된 YAML 프로젝트에서 `plugness convert --to onto --out ontology-copy`를 실행해 시작할 수도 있습니다.

최소 선언 예시는 다음과 같습니다.

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/project#> .

ex:default a plg:Domain .
ex:demo a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:hasDomain ex:default .
```

리소스 이름은 IRI local name에서 도출되며 소문자 `Name` 규칙을 따릅니다. 표준 호스트 도구는 내장 모듈 `https://plugness.dev/onto/plg-tools`에서 가져옵니다.

## 수준 1: 구체 Policy와 순서 목록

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

Policy 규칙 목록처럼 순서가 있는 컬렉션은 RDF list `( ... )`로 작성하고, 집합은 반복 속성(예: Blueprint의 `plg:uses` 반복)으로 표현합니다. 클래스 수준 규칙을 선언하면 고정 grounding이 Blueprint가 실제로 사용하는 도구에 대해서만 일정한 순서로 규칙을 전개하며 새 도구를 부여하지 않습니다.

## 수준 2: 로컬 import와 불변식

로컬 Turtle import는 `.plugness/onto/catalog.xml`에 등록합니다.

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

대상 파일은 프로젝트 루트 내부에 있어야 하며 미등록 import, 원격 대상, XML entity, DOCTYPE은 거부합니다. 내장 불변식은 `Project`의 `plg:enableInvariant`로 명시적으로 켭니다(예: `https://plugness.dev/onto/invariant/secret-no-web`).

## 수준 3: Connector, 고정 및 변환

Connector 도구는 `plg:ConnectorTool` 타입으로 선언해 `plg:hasTool`로 연결하고 `plg:uses`로 참조하며, IR에서는 `<connector>.<tool>`로 변환됩니다.

```sh
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

관련 문서: [읽기 전용 감사 질의](audit-queries.md) · [표기 동등성 및 IR 효과](parity.md)
