<h1 align="center">Plugness Onto</h1>

<p align="center">
  <strong>Plugness를 위한 오프라인 RDF/Turtle 온톨로지 Frontend, 제한 추론, SHACL 검증, SPARQL 감사 질의.</strong>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/releases"><img src="https://img.shields.io/github/v/release/eastlighting1/Plugness-Onto" alt="Release"></a>
  <img src="https://img.shields.io/badge/status-alpha-D97706" alt="alpha">
  <img src="https://img.shields.io/badge/engine-Rust-CE412B" alt="rust-engine">
  <img src="https://img.shields.io/badge/protocol-FEP_JSON--RPC-0F766E" alt="FEP JSON-RPC">
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-MIT_OR_Apache--2.0-4B5563" alt="MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <a href="#왜-plugness-onto인가">왜 Plugness Onto인가</a> |
  <a href="#빠른-시작">빠른 시작</a> |
  <a href="#cli와-감사-질의">CLI와 감사 질의</a> |
  <a href="#아키텍처">아키텍처</a>
</p>

<p align="center">
  <a href="README.md">English</a> | <strong>한국어</strong>
</p>

`Plugness Onto`는 [Plugness](https://github.com/eastlighting1/plugness)의 RDF/Turtle 온톨로지 frontend(`plugness-frontend-onto`)와 읽기 전용 검사 CLI(`plugness-onto`)입니다. YAML을 단순히 RDF 문법으로 감싼 형식이 아니라, **프로젝트 로컬 Turtle을 제한된 RDF 그래프로 읽고, 결정론적 고정 프로필 추론과 SHACL 검증을 거쳐 클래스 수준 정책을 개별 도구의 정규 IR 규칙으로 grounding하며, 오프라인 SPARQL 보안 감사를 지원합니다**.

## 빠른 시작

### 설치

사전 빌드된 `plugness-frontend-onto`와 `plugness-onto` 바이너리는 [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness/releases)의 Windows x64 번들, PyPI wheel, npm 패키지에 코어 CLI와 함께 포함됩니다(`frontends.lock` 해시 고정).

```bash
pip install plugness
```

또는

```bash
npm install -g plugness
```

소스에서 직접 빌드하려면 [소스에서 빌드](#소스에서-빌드)를 참고하세요.

## 30초 퀵스타트

```bash
# 내장 preset으로 온톨로지 프로젝트 생성
plugness init --frontend onto --preset code-worker

# 번들 pack 해시 고정 후 추론·SHACL·IR 투영 검증
plugness pack lock
plugness validate

# 추론된 그래프에서 내장 SPARQL 보안 감사 질의 실행
plugness-onto query --name shell-without-guard --format table
```

또는 두 개의 Turtle 파일로 최소 프로젝트를 직접 작성할 수 있습니다.

`plugness.onto.ttl`

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/guide#> .

ex:guide a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:use ( <plugness:pack/starter@1> ) .
```

`.plugness/onto/blueprints/worker.ttl`

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/guide#> .

ex:worker a plg:Blueprint ;
    plg:use ( <plugness:pack/readonly@1> ) ;
    plg:instructions "Read the project and report findings." .
```

## 시작 문서

- Ontology 작성 가이드 (한국어): [`docs/user/ontology.md`](https://github.com/eastlighting1/plugness/blob/main/docs/user/ontology.md)
- Ontology 추론·감사 질의 가이드 (한국어): [`docs/user/ontology-advanced.md`](https://github.com/eastlighting1/plugness/blob/main/docs/user/ontology-advanced.md)
- Ontology Frontend 사용자 가이드 (영문): [`plugness-onto/USER-GUIDE.md`](plugness-onto/USER-GUIDE.md)
- 기술 개요 (영문): [`plugness-onto/README.md`](plugness-onto/README.md) · [YAML/Ontology 동등성 메모](plugness-onto/docs/parity.md)
- 표준 어휘 및 SHACL Shape: [`spec/onto/vocabulary/`](spec/onto/vocabulary/) · [`spec/onto/shapes/`](spec/onto/shapes/)

## 왜 Plugness Onto인가

Plugness Onto는 에이전트 구성을 정규 IR로 투영하기 전에 타입과 관계가 명시된 RDF 그래프로 검증하고 질의할 수 있게 합니다.

```mermaid
flowchart LR
    A["Turtle (.ttl)<br/>& 로컬 카탈로그"] --> B["onto-graph<br/>제한 RDF 파서"]
    B --> C["onto-infer<br/>고정 프로필 추론"]
    C --> D["onto-shacl<br/>구조·Shape 검증"]
    D --> E["onto-ground<br/>클래스→도구 Policy"]
    E --> F["onto-project<br/>정규 IR & 내보내기"]
    F --> G["Plugness Core<br/>런타임 & Trail"]
    D --> H["onto-query<br/>제한 SPARQL 감사"]
```

- **완전 오프라인 컴파일.** `owl:imports`는 번들 어휘 모듈, 내장 프로필, 프로젝트 내부 카탈로그만 해석하며 HTTP IRI를 네트워크에서 가져오지 않습니다.
- **결정론적 고정 프로필 추론.** 임의 OWL reasoner 대신 고정 규칙 세트(`plugness-rules.json`)로 제한된 전향 연쇄 추론을 수행하며, 최초 유도 경로와 충돌을 결정론적으로 추적합니다.
- **클래스 수준 정책 Grounding.** 셸·쓰기·비밀값 접근 등 도구 계층에 선언한 규칙을 추론된 분류에 따라 개별 도구의 구체적인 IR Policy로 자동 전개합니다.
- **그래프 기반 보안 감사.** 배포 전에 소스 그래프 또는 추론 그래프에 대해 내장·사용자 정의 읽기 전용 SPARQL 질의를 실행해 위험 조합을 점검합니다.
- **공통 IR 기반 무손실 왕복 변환.** 직접 형식 변환 우회 경로 없이 공통 정규 IR을 거쳐 YAML과 양방향 변환(`plugness convert`)을 지원합니다.

## CLI와 감사 질의

### `plugness-onto` (독립 실행형 읽기 전용 검사 CLI)

```bash
# 내장 감사 질의 목록 확인
plugness-onto query --list

# 내장 감사 질의를 표 또는 JSON 형식으로 실행
plugness-onto query --name secret-and-network --format table
plugness-onto query --name write-with-web --json

# 추론된 그래프에 사용자 정의 읽기 전용 SPARQL 실행
plugness-onto query --sparql "SELECT ?bp WHERE { ?bp a <https://plugness.dev/onto/core#Blueprint> }" --graph inferred

# 컴파일된 리소스의 출처와 추론 경로 추적
plugness-onto explain Blueprint/worker --trace
```

### `plugness`를 통한 형식 변환

```bash
# 공통 IR을 통해 온톨로지 프로젝트를 YAML로 변환
plugness convert --to yaml --out converted-yaml
```

### 어휘, Shape 및 내장 감사 질의

| 자산 | 경로 | 내용 |
| --- | --- | --- |
| 표준 어휘 모듈 (5종) | [`spec/onto/vocabulary/`](spec/onto/vocabulary/) | `plg-core.ttl`, `plg-capability.ttl`, `plg-policy.ttl`, `plg-enforcement.ttl`, `plg-ops.ttl` |
| SHACL Shape (3종) | [`spec/onto/shapes/`](spec/onto/shapes/) | `core.shapes.ttl`, `policy.shapes.ttl`, `ops.shapes.ttl` |
| 추론 규칙 프로필 | [`plugness-onto/rules/`](plugness-onto/rules/) | `plugness-rules.json` (고정 프로필 전향 연쇄 추론) |
| 내장 감사 질의 (12종) | [`plugness-onto/queries/`](plugness-onto/queries/) | `delegation-reach`, `domain-members`, `effects-by-role`, `reach-egress`, `reach-secret`, `required-levels`, `secret-and-network`, `secret-tools-by-role`, `shell-without-guard`, `tools-without-rule`, `unused-classes`, `write-with-web` |

## FEP 지원 메서드

`plugness-frontend-onto`는 읽기 전용 JSON-RPC 프로토콜(FEP)로 다음 메서드를 제공합니다.

| 메서드 | 역할 |
| --- | --- |
| `handshake` / `detect` | 지원 기능 협상 및 온톨로지 프로젝트(`plugness.onto.ttl`) 탐지 |
| `compile` | Turtle 로드, 추론, SHACL 검증, 클래스 규칙 grounding 후 정규 IR 반환 |
| `export` | 정규 IR을 결정론적 Turtle 파일 계획으로 역변환 |
| `query` | `source` 또는 `inferred` 그래프에 대한 제한된 읽기 전용 SPARQL 실행 |
| `init` / `packs.*` / `fmt` / `migrate` / `schema` / `explain` | preset 생성, pack 계획, Turtle 포맷, 진단 및 유도 경로 해설 |

## 아키텍처

Plugness Onto는 자체 워크스페이스에 7개 Rust crate와 표준 어휘, SHACL Shape, 추론 규칙, 감사 질의, 적합성 시나리오를 제공합니다.

```text
crates/
  onto-graph/             ← 제한 RDF 그래프 모델, 정규화, 탈설탕화, 오프라인 Turtle 파서
  onto-infer/             ← 결정론적 유도 추적을 갖춘 고정 프로필 제한 전향 연쇄 추론기
  onto-shacl/             ← 구조 Shape 검사 및 프로젝트 불변식용 제한 SHACL 검증기
  onto-ground/            ← 결정론적 클래스→구체 IR Policy grounding 엔진
  onto-project/           ← 순수 그래프→IR 투영기 및 결정론적 IR→Turtle 내보내기
  onto-query/             ← 네트워크·파일시스템 I/O 없는 읽기 전용 제한 SPARQL 평가기
  plugness-frontend-onto/ ← 오프라인 로더, 프로필 확장, FEP 서버 및 `plugness-onto` CLI

plugness-onto/
  rules/                  ← 고정 추론 규칙 프로필 (`plugness-rules.json`)
  queries/                ← 12종 내장 SPARQL 감사 질의 (`.rq`)
  invariants/             ← 내장 온톨로지 불변식 (`builtin.ttl`)
  docs/                   ← YAML/Ontology 동등성 문서
  corpus/, fuzz/, tools/  ← 테스트 코퍼스, 퍼즈 하네스 및 검증 스크립트
  vendor/sparesults/      ← 패치된 질의 결과 직렬화 벤더본

spec/onto/                ← 버전 관리 어휘 모듈, SHACL Shape, 리소스 JSON 스키마
conformance/onto/         ← 필드 단위 적합성 벡터 및 종단간/왕복 변환 시나리오
```

### 컴파일 파이프라인

```text
plugness.onto.ttl + .plugness/onto/*.ttl + 번들 프로필
    │
    ▼
loader::load ──► onto-graph (정규화 및 탈설탕화)
    │
    ▼
onto-infer (사전 추론) ──► onto-shacl (Pre) ──► onto-project::references::resolve
    │
    ▼
onto-infer (전체 추론) ──► provenance::conflicts ──► onto-shacl (PostShapes)
    │                                                       │
    ▼                                                       ▼
onto-ground (클래스 규칙 -> 구체 Policy)               onto-query (SPARQL 감사)
    │
    ▼
onto-project (그래프 -> 정규 IR)
```

### Crate 의존성 그래프

```text
plugness-frontend-onto ──┬──► onto-ground ──┬──► onto-project ──► onto-graph
                         ├──► onto-shacl ───┘         │               ▲
                         ├──► onto-infer ─────────────┼───────────────┘
                         ├──► onto-query ─────────────┘
                         └──► (고정 의존성: plugness-ir, plugness-types, iac-*)
```

## 저장소 구성

| 저장소 | 역할 | 주요 산출물 |
| --- | --- | --- |
| [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness) | 코어 런타임, CLI, IR, Python·Node 바인딩, 문서, 릴리스 패키징 | `plugness`, PyPI `plugness`, npm `plugness`, Windows x64 번들 |
| [`eastlighting1/plugness-iac`](https://github.com/eastlighting1/plugness-iac) | 엄격한 YAML 선언형 frontend, JSON 스키마, Pack 및 Preset | `plugness-frontend-yaml` |
| [`eastlighting1/plugness-onto`](https://github.com/eastlighting1/plugness-onto) | RDF/Turtle 온톨로지 frontend, 어휘, SHACL Shape 및 감사 질의 | `plugness-frontend-onto`, `plugness-onto` |

## 소스에서 빌드

이 저장소는 자체 Cargo 워크스페이스와 릴리스 버전을 관리합니다. `python assemble.py`는 고정된 커밋에서 빌드 의존성을 가져와 `.sdk/`에 준비합니다. 설치 명령은 `uv add "plugness-core[onto]"`. Node.js: `npm i plugness-core plugness-onto`.

**사전 요구 사항:** Python 3.11+, Rust 1.85+ (edition 2024), Git.

일반 코드 변경 시 라이브러리 테스트와 wheel 설치 검사를 실행합니다. 패키징만 변경하면 빌드와 설치를 검사합니다.

```bash
git clone https://github.com/eastlighting1/plugness-onto.git plugness-onto-build
cd plugness-onto-build
python assemble.py

# FEP 서버와 독립 검사 CLI 빌드
cargo build --release --locked -p plugness-frontend-onto --bin plugness-frontend-onto --bin plugness-onto

# Ontology frontend 전체 crate 테스트 실행
cargo test --release --locked --workspace --lib
```

## 비목표 (Non-goals)

- **임의 OWL-DL 추론기 미제공.** 컴파일의 결정론과 감사 가능성을 보장하기 위해 추론은 고정된 제한 규칙 프로필로 한정합니다.
- **원격 온톨로지·어휘 조회 금지.** 모든 import는 번들 모듈 또는 프로젝트 로컬 카탈로그에서만 해석합니다.
- **직접 디스크 변경 금지.** `plugness-frontend-onto`는 JSON-RPC로 파일 계획만 반환하며 실제 파일 쓰기와 백업은 Plugness 코어가 담당합니다.
- **런타임 강제 대체 안 함.** RDF 그래프에서 도구를 분류하는 것은 선언형 정책 정의이며, 실제 실행 시 강제는 Plugness 코어와 측정된 호스트 경계의 책임입니다.

## 기여하기

이슈, PR, 보안 신고는 [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness)의 공통 정책을 따릅니다.

- [기여 안내](https://github.com/eastlighting1/plugness/blob/main/CONTRIBUTING.md)
- [보안 정책](https://github.com/eastlighting1/plugness/blob/main/SECURITY.md)
- [행동 강령](https://github.com/eastlighting1/plugness/blob/main/CODE_OF_CONDUCT.md)

`plugness-onto` 핵심 제약:

1. `onto-graph`, `onto-infer`, `onto-shacl`, `onto-ground`, `onto-project`, `onto-query`는 네트워크·파일시스템 I/O가 전혀 없는 순수 crate로 유지합니다.
2. 추론, SHACL 검증, SPARQL 평가는 항상 유한한 예산 안에서 결정론적으로 동작해야 합니다.
3. 공유 적합성 시나리오를 통해 `plugness-iac`와의 정규 IR 왕복 동등성을 유지합니다.

## 라이선스

[MIT License](LICENSE-MIT) 또는 [Apache License, Version 2.0](LICENSE-APACHE) 중 하나를 선택해 사용할 수 있습니다. 자세한 내용은 [LICENSE.md](LICENSE.md)를 참고하세요.
