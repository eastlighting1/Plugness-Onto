# Plugness 온톨로지 프런트엔드 (`plugness-onto`)

> 언어: [English](README.md) | **한국어** | [简体中文](README.zh-CN.md)

**`plugness-onto`**는 Plugness용 RDF/OWL 온톨로지 설정 프런트엔드입니다. 프로젝트 내부의 Turtle 파일과 로컬 import 카탈로그를 실제 RDF 그래프로 파싱하고, SHACL 형태 검증·고정 제한 추론·클래스 수준 정책 grounding을 수행한 뒤 `plugness` 코어가 소비하는 공통 정규 IR을 생성합니다.

컴파일 중 원격 HTTP 가져오기는 수행하지 않으며, 모든 표준 어휘 모듈과 프로파일은 바이너리에 내장되어 있습니다.

## 온톨로지 프런트엔드를 선택하는 이유

- **클래스 수준 정책 규칙**: 도구 계층(예: 네트워크·쓰기 도구 클래스)에 규칙을 한 번 선언하면, 결정론적 grounding이 각 Blueprint의 실제 사용 도구로 전개하고 추론 근거(provenance)를 보존합니다.
- **제한 추론과 설명 가능성**: `plugness-onto explain`으로 추론된 요구 수준이나 규칙이 어떤 원본 트리플·파일·줄에서 도출되었는지 끝까지 추적할 수 있습니다.
- **읽기 전용 SPARQL 감사 질의**: 설정을 변경하지 않고 내장 12종 감사 질의 또는 사용자 `SELECT`/`ASK` 질의를 원본·추론 그래프에 실행할 수 있습니다.
- **YAML과 완전한 IR 동등성**: `plugness-iac`와 동일한 15종 리소스와 스냅샷 ID를 생성하며 `plugness convert --to yaml|onto`로 검증된 왕복 변환을 지원합니다.

## 빠른 시작

Windows x64에서 Python 3.11 이상 또는 Node.js 20 이상으로 설치하세요. 아래 방법 중 하나를 선택하세요.

`uv add "plugness-core[onto]"` · `npm i plugness-core plugness-onto`

독립 명령 `plugness-onto`는 [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)에 포함됩니다.

프로젝트에 설치했다면 아래 `plugness` 대신 `uv run plugness` 또는 `npx plugness`를 사용하세요.

```powershell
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

| 문서 | English | 한국어 | 简体中文 |
| --- | --- | --- | --- |
| 사용자 가이드 (수준 0–3) | [guide.md](docs/en/guide.md) | [guide.md](docs/ko/guide.md) | [guide.md](docs/zh-CN/guide.md) |
| 어휘 모듈·추론·불변식 | [vocabulary-and-invariants.md](docs/en/vocabulary-and-invariants.md) | [vocabulary-and-invariants.md](docs/ko/vocabulary-and-invariants.md) | [vocabulary-and-invariants.md](docs/zh-CN/vocabulary-and-invariants.md) |
| 읽기 전용 감사 질의 | [audit-queries.md](docs/en/audit-queries.md) | [audit-queries.md](docs/ko/audit-queries.md) | [audit-queries.md](docs/zh-CN/audit-queries.md) |
| 표기 동등성 및 IR 효과 | [parity.md](docs/en/parity.md) | [parity.md](docs/ko/parity.md) | [parity.md](docs/zh-CN/parity.md) |

기존 경로 안내: [USER-GUIDE.md](USER-GUIDE.md) · [docs/audit-queries.md](plugness-onto/docs/audit-queries.md) · [docs/parity.md](plugness-onto/docs/parity.md).

## FEP 기능 및 자산

- **필수 FEP 메서드**: `handshake`, `detect`, `compile`
- **선택 FEP 메서드**: `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`, 제한 `query`
- **내장 자산**: 어휘 5개 모듈(`spec/onto/vocabulary/`), SHACL 형태(`spec/onto/shapes/`), 고정 추론 규칙(`plugness-onto/rules/`), 12종 감사 질의(`plugness-onto/queries/`), 선택 불변식(`plugness-onto/invariants/`), 적합성 코퍼스(`plugness-onto/corpus/`, `conformance/onto/`).

## 빌드 및 테스트

프런트엔드 crate(`onto-graph`, `onto-shacl`, `onto-infer`, `onto-ground`, `onto-project`, `onto-query`, `plugness-frontend-onto`)는 `crates/`에 있으며 루트 Cargo workspace에서 빌드합니다.

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
