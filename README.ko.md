# Plugness 온톨로지 프런트엔드 (`plugness-onto`)

> 언어: [English](README.md) | **한국어** | [简体中文](README.zh-CN.md)

`plugness-onto`는 Plugness용 RDF/OWL 온톨로지 설정 프런트엔드입니다. 프로젝트 내부의 Turtle 파일과 로컬 import 카탈로그를 RDF 그래프로 파싱하고, SHACL 형태 검증과 고정 제한 추론, 클래스 수준 정책 전개(grounding)를 거쳐 `plugness` 코어가 사용하는 공통 정규 IR을 생성합니다.

```mermaid
flowchart LR
  T["Turtle 및 카탈로그"] --> S["SHACL 검증"]
  S --> I["고정 추론"]
  I --> G["클래스 Grounding"]
  G --> IR["정규 IR"]
```

컴파일 중에는 원격 HTTP 요청을 보내지 않으며 모든 표준 어휘 모듈과 프로파일이 바이너리에 내장되어 있습니다.

## 온톨로지 프런트엔드를 선택하는 이유

도구마다 규칙을 일일이 반복해 적는 대신 네트워크 도구나 쓰기 도구 같은 도구 클래스 단위로 정책을 한 번만 선언할 수 있습니다. 컴파일 시 각 Blueprint가 실제로 사용하는 도구에 맞춰 규칙이 자동으로 전개되며 추론 근거(provenance)도 함께 남습니다. 추론으로 도출된 강제 수준이나 규칙은 `plugness-onto explain`으로 원본 트리플과 파일·줄 번호까지 추적할 수 있습니다.

보안·거버넌스 점검이 필요할 때는 설정을 건드리지 않고 내장 12종 SPARQL 감사 질의나 직접 작성한 `SELECT`/`ASK` 질의를 원본 그래프와 추론 그래프에 실행할 수 있습니다.

`plugness-onto`는 `plugness-iac`와 같은 15종 리소스와 동일한 스냅샷 ID를 생성하므로 `plugness convert --to yaml|onto`로 양방향 변환하고 재컴파일 일치 여부까지 검증할 수 있습니다.

## 빠른 시작

Windows x64에서 Python 3.11 이상 또는 Node.js 20 이상으로 설치합니다. 아래 방법 중 하나를 선택하세요.

`uv add "plugness-core[onto]"` · `npm i plugness-core plugness-onto`

독립 명령 `plugness-onto`는 [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)에 포함됩니다. 프로젝트에 로컬로 설치했다면 아래 명령에서 `plugness` 대신 `uv run plugness` 또는 `npx plugness`를 사용하세요.

```sh
# 프리셋으로 온톨로지 프로젝트 초기화
plugness init --frontend onto --preset readonly
plugness pack lock
plugness validate

# 추론 값 설명 및 감사 질의 실행
plugness-onto explain Blueprint/explorer --root .
plugness-onto query --list
plugness-onto query --root . --name reach-egress --json
```

## 문서

프리셋 초기화부터 Connector와 왕복 변환까지 단계별로 익히려면 [사용자 가이드 (수준 0–3)](docs/ko/guide.md)([English](docs/en/guide.md) | [简体中文](docs/zh-CN/guide.md))부터 살펴보세요. 내장 어휘 모듈과 추론 규칙은 [어휘 모듈·추론·불변식](docs/ko/vocabulary-and-invariants.md)([English](docs/en/vocabulary-and-invariants.md) | [简体中文](docs/zh-CN/vocabulary-and-invariants.md))에서, 보안 점검 질의는 [읽기 전용 감사 질의](docs/ko/audit-queries.md)([English](docs/en/audit-queries.md) | [简体中文](docs/zh-CN/audit-queries.md))에서, YAML 프런트엔드와의 동등성 보장은 [표기 동등성 및 IR 효과](docs/ko/parity.md)([English](docs/en/parity.md) | [简体中文](docs/zh-CN/parity.md))에서 확인할 수 있습니다.

## FEP 기능 및 자산

`plugness-onto`는 필수 FEP 메서드(`handshake`, `detect`, `compile`)와 함께 선택 메서드(`init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`, 제한 `query`)를 구현합니다.

내장 자산은 어휘 5개 모듈(`spec/onto/vocabulary/`), SHACL 형태(`spec/onto/shapes/`), 고정 추론 규칙(`plugness-onto/rules/`), 12종 감사 질의(`plugness-onto/queries/`), 선택 불변식(`plugness-onto/invariants/`), 적합성 코퍼스(`plugness-onto/corpus/`, `conformance/onto/`)로 구성됩니다.

## 빌드 및 테스트

프런트엔드 crate(`onto-graph`, `onto-shacl`, `onto-infer`, `onto-ground`, `onto-project`, `onto-query`, `plugness-frontend-onto`)는 `crates/` 아래에 있으며 루트 Cargo workspace에서 빌드합니다.

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
