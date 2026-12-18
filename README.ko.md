<h1 align="center">Plugness Onto</h1>

<p align="center">
  <strong>Turtle, SHACL 검증, 제한된 추론을 지원하는 Plugness 온톨로지 프런트엔드</strong>
</p>

<p align="center">
  <a href="https://pypi.org/project/plugness-onto/"><img src="https://img.shields.io/pypi/v/plugness-onto" alt="PyPI version"></a>
  <a href="https://www.npmjs.com/package/plugness-onto"><img src="https://img.shields.io/npm/v/plugness-onto" alt="npm version"></a>
  <img src="https://img.shields.io/badge/status-alpha-D97706" alt="Alpha">
  <img src="https://img.shields.io/badge/engine-Rust-CE412B" alt="Rust">
  <img src="https://img.shields.io/badge/focus-RDF_OWL-0F766E" alt="RDF/OWL">
  <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/LICENSE.md"><img src="https://img.shields.io/badge/license-MIT_OR_Apache--2.0-4B5563" alt="MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/actions/workflows/release.yml"><img src="https://github.com/eastlighting1/Plugness-Onto/actions/workflows/release.yml/badge.svg" alt="Test and release"></a>
</p>

<p align="center">
  <a href="#온톨로지-프런트엔드를-선택하는-이유">온톨로지 프런트엔드를 선택하는 이유</a> |
  <a href="#빠른-시작">빠른 시작</a> |
  <a href="#문서-안내">문서 안내</a> |
  <a href="#fep-기능-및-저장소-자산">FEP 기능 및 저장소 자산</a> |
  <a href="#빌드-및-테스트">빌드 및 테스트</a>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/README.md">English</a> · <strong>한국어</strong> · <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/README.zh-CN.md">简体中文</a>
</p>

`plugness-onto`는 Plugness용 RDF/OWL 온톨로지 설정 프런트엔드입니다. 프로젝트 내부의 Turtle 파일과 로컬 import 카탈로그를 RDF 그래프로 파싱하고, SHACL 형태 검증과 고정 제한 추론, 클래스 수준 정책 전개를 거쳐 `plugness` 코어가 사용하는 공통 정규 IR을 생성합니다.

```mermaid
flowchart LR
  T["Turtle 및 카탈로그"] --> S["SHACL 검증"]
  S --> I["고정 추론"]
  I --> G["클래스 규칙 전개"]
  G --> IR["정규 IR"]
```

컴파일 중에는 원격 HTTP 요청을 보내지 않으며 모든 표준 어휘 모듈과 프로파일이 바이너리에 내장되어 있습니다.

## 온톨로지 프런트엔드를 선택하는 이유

- **클래스 단위 정책 작성** : 도구마다 규칙을 반복해 적는 대신 네트워크 도구나 쓰기 도구 같은 도구 클래스 단위로 정책을 한 번만 선언합니다. 컴파일 시 각 Blueprint가 실제로 사용하는 도구에 맞춰 규칙이 자동으로 전개되며 추론 근거도 함께 남습니다.
- **추론 근거 추적** : 추론으로 도출된 강제 수준이나 규칙은 `plugness-onto explain`으로 원본 트리플과 파일·줄 번호까지 추적할 수 있습니다.
- **읽기 전용 거버넌스 감사** : 설정을 변경하지 않고 내장 12종 SPARQL 감사 질의나 직접 작성한 `SELECT`/`ASK` 질의를 원본 그래프와 추론 그래프에 실행할 수 있습니다.
- **YAML과의 손실 없는 동등성** : `plugness-onto`는 `plugness-iac`와 같은 15종 리소스와 동일한 스냅샷 ID를 생성하므로 `plugness convert --to yaml|onto`로 양방향 변환하고 재컴파일 일치 여부까지 검증할 수 있습니다.

## 빠른 시작

사전 빌드된 패키지는 **Windows x64** 환경의 **Python 3.11 이상** 또는 **Node.js 20 이상**을 지원합니다. 용도에 맞는 패키지를 설치하세요.

| 사용 목적 | Python | Node.js |
| --- | --- | --- |
| Turtle + JSON IR | `uv add "plugness-core[onto]"` | `npm i plugness-core plugness-onto` |
| Turtle + YAML + JSON IR (상호 변환 포함) | `uv add plugness` | `npm i plugness` |

프로젝트 로컬로 설치했다면 아래 `plugness` 명령 앞에 `uv run` 또는 `npx`를 붙여 실행하세요. Python·npm 패키지는 `plugness-onto`를 `PATH`에 등록하지 않으므로 `uv run plugness-onto`나 `npx plugness-onto`로는 실행되지 않습니다. [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)을 쓰거나 패키지가 설치한 파일을 직접 실행하세요. Python은 `.venv\Lib\site-packages\plugness\bin\plugness-onto.exe`, npm은 `node_modules\plugness-onto\bin\plugness-onto.exe`에 있습니다.

```sh
# 1. 프리셋으로 온톨로지 프로젝트 초기화 및 팩 해시 고정
plugness init --frontend onto --preset readonly
plugness pack lock
plugness validate

# 2. 추론 근거 추적 및 내장 감사 질의 실행
plugness-onto explain Blueprint/explorer --root .
plugness-onto query --list
plugness-onto query --root . --name reach-egress --json
```

## 문서 안내

사용자 가이드로 기본 흐름을 익힌 뒤 어휘 모듈, 감사 질의, 표기 동등성 문서를 참고하세요.

- [사용자 가이드 (수준 0–3)](docs/ko/guide.md) : 프리셋, 구체 Policy, 로컬 import, Connector, 왕복 변환을 단계별로 안내합니다.
- [어휘 모듈·추론·불변식](docs/ko/vocabulary-and-invariants.md) : 내장 어휘 모듈 5종, 고정 추론 규칙 27개, 선택 불변식 13종을 정리합니다.
- [읽기 전용 감사 질의](docs/ko/audit-queries.md) : 내장 12종 SPARQL 질의, 실행 제한, IR 동등 질의를 설명합니다.
- [표기 동등성 및 IR 효과](docs/ko/parity.md) : YAML과 온톨로지 기능이 동일한 정규 IR로 투영되는 방식을 안내합니다.

## FEP 기능 및 저장소 자산

`plugness-onto`는 `plugness` 코어와 FEP 프로토콜로 통신합니다.

- **FEP 메서드**
  - 필수 메서드 : `handshake`, `detect`, `compile`
  - 선택 작성·설명·질의 메서드 : `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`, 제한 `query`
- **내장 자산**
  - `spec/onto/vocabulary/` : 내장 RDF/OWL 어휘 모듈 5종
  - `spec/onto/shapes/` : SHACL 구조 검증 형태
  - `plugness-onto/rules/` : 고정 결정론적 추론 규칙 27개
  - `plugness-onto/queries/` : 내장 SPARQL 감사 질의 12종
  - `plugness-onto/invariants/` : 선택 프로젝트 불변식 13종
  - `plugness-onto/corpus/`, `conformance/onto/` : 문법·질의·적합성 코퍼스
- **프런트엔드 크레이트 (`crates/`)**
  - `onto-graph`, `onto-shacl` : 오프라인 Turtle·카탈로그 로더 및 SHACL 형태 검증기
  - `onto-infer`, `onto-ground` : 고정 27개 규칙 추론 엔진 및 클래스 규칙 전개기
  - `onto-project`, `onto-query`, `plugness-frontend-onto` : IR 투영기, 제한 SPARQL 감사 엔진, FEP 바이너리

## 빌드 및 테스트

루트 Cargo workspace에서 빌드하고 테스트합니다.

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
