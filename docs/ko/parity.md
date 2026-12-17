# 표기 동등성 및 IR 효과

> 언어: [English](../en/parity.md) | **한국어** | [简体中文](../zh-CN/parity.md)

`plugness-iac`(YAML)과 `plugness-onto`(Ontology)는 동일한 15종 리소스와 코어 스키마를 대상으로 합니다. 스냅샷 동등성은 정규화된 리소스 의미만 비교하며, 프런트엔드 식별자·소스 해시·출처 위치는 별도 provenance로 관리합니다.

| 작성 기능 | 동등한 IR 효과 |
| --- | --- |
| YAML 팩 / 온톨로지 프로파일 | 전개된 리소스 명세로 변환됩니다. 팩과 프로파일 소스 해시는 입력과 lock 기록에 남습니다. |
| YAML kind 폴더·`include` / Turtle `plg:include`·로컬 import | 추가 소스 문서나 그래프로 읽힙니다. import 구조 자체는 IR 필드에 포함되지 않습니다. |
| YAML `$append`·`$prepend` / 온톨로지 레이어 병합 모드 | 계층 병합 후의 순서 있는 배열이 됩니다. 스칼라 교체와 맵 병합도 동일한 리소스 값을 생성합니다. |
| YAML `rules:` 축약 / 명시적 온톨로지 속성 | 일반 리소스의 Fence, 요구 수준, Brief, 도구, Output Check 필드로 매핑됩니다. |
| 온톨로지 클래스와 제한 추론 | 투영 전의 명시적 리소스 타입, 도구 소속, 속성 선언으로 해소됩니다. 코어는 추론기를 실행하지 않습니다. |
| 온톨로지 클래스 대상 Policy 규칙 | 추론 근거가 보존된 도구별 순서 Policy 규칙으로 전개됩니다. 클래스 대상은 코어에 도달하지 않습니다. |
| 온톨로지 불변식과 SHACL 형태 | 컴파일 진단만 생성하며 숨겨진 런타임 집행을 추가하거나 호스트 통제를 증명하지 않습니다. |
| 온톨로지 감사 질의 | 제한된 읽기 전용 `query`/`explain` 검사를 수행하며 세션 권한은 변하지 않습니다. |
| `--set` | 전개 이후 적용되는 타입 지정 오버라이드입니다. Golden 실행에서는 고정 구성을 보존하기 위해 오버라이드를 거부합니다. |

## Export 및 왕복 변환 보장

- `export`는 전개된 구체 리소스를 출력합니다. 주석, 팩·프로파일, 클래스 계층, import 구조는 실행 구조로 복원하지 않으며 출처 주석으로 귀속을 남깁니다.
- export 결과를 다시 컴파일하면 원본과 동일한 정규화 스냅샷 ID가 나와야 합니다. 정확히 표현할 수 없는 문서는 값을 몰래 버리지 않고 오류로 거부합니다.
- YAML에서 `default_domain`을 생략하면 단일 도메인 기본값이 도출되므로, `default_domain`이 없는 유효 IR을 YAML로 export할 때는 `default_domain: null`을 씁니다(컴파일 시 IR 출력 전에 제거됩니다). 온톨로지는 `plg:defaultDomain` 생략으로 같은 의미를 표현합니다.
- 두 프런트엔드 모두 `handshake`/`detect`/`compile` 외에 `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`을 구현하며 온톨로지는 제한 `query`를 추가로 제공합니다.
