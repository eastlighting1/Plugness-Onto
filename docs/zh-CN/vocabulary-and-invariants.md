# 词汇模块、推理规则与内置不变量

> 语言: [English](../en/vocabulary-and-invariants.md) | [한국어](../ko/vocabulary-and-invariants.md) | **简体中文**

`plugness-onto` 内置 5 个 RDF/OWL 词汇模块、SHACL 结构形状、27 条固定推理规则以及 13 项可选项目不变量。全程离线运行，不发起网络请求。

```mermaid
flowchart LR
  V["内置词汇与 Turtle"] --> S["SHACL 形状校验"]
  S --> I["有界推理 (27 条规则)"]
  I --> G["类级落地与不变量"]
  G --> IR["规范 IR"]
  I --> Q["SPARQL 审计"]
```

## 1. 内置词汇模块 (`spec/onto/vocabulary/`)

本体词汇按职责划分为 5 个内置模块及 1 个内置宿主工具模块，完整覆盖 Plugness 的全部资源类型：

- **核心与策略**
  - `plg-core.ttl`：核心命名空间（`https://plugness.dev/onto/core#`）及基础资源（`Project`、`Domain`、`Blueprint`、`Brief`、`Class`、`Connector`、`Extension`、`Knowledge`、`Cache`）。
  - `plg-policy.ttl`：`Policy`、`Rule`、匹配条件（`argv`、`path`、`url`、`arg`、`all`、`any`、`not`）、`Shield`、`Check` 及裁决类型。
- **能力分类与强制级别**
  - `plg-capability.ttl`：标准工具分类体系（`Tool`、`ReadTool`、`WriteTool`、`ShellTool`、`NetworkTool`、`ConnectorTool`）与效应定义。
  - `plg-enforcement.ttl`：强制级别（`L0`–`L3`）、`plg:levelBelow` 偏序、Fence、`Egress` 与 `requires` 属性。
- **运维资源与标准宿主工具**
  - `plg-ops.ttl`：运维资源（`Budget`、`Routes`、`Operations`、`Watch`）、扩缩容与委派链接。
  - `https://plugness.dev/onto/plg-tools`：通过 `owl:imports` 显式导入的内置标准宿主工具模块。

## 2. 固定推理规则 (`plugness-onto/rules/plugness-rules.json`)

推理引擎执行 **27 条固定确定性规则**（`R1`–`R22b`），项目不可修改或关闭。这些规则计算子类与子属性闭包、传播工具类成员关系、沿 `plg:levelBelow` 单调增强强制级别，并将类级 Policy 规则确定性地展开到每个 Blueprint 实际使用的工具上。

每条推导三元组均记录规则 ID 与前提证据，随时可通过 `plugness-onto explain` 追溯。

## 3. 可选内置不变量 (`plugness-onto/invariants/builtin.ttl`)

团队可在 `Project` 上通过 `plg:enableInvariant <IRI>` 按需启用 13 项内置不变量（前缀 `inv: <https://plugness.dev/onto/invariant/>`）。未启用的不变量不会执行；已启用的不变量仅加强编译期诊断，绝不授予任何权限。

- **密钥与网络隔离**
  - `inv:secret-no-web`：禁止持有密钥的 Blueprint 启用 `web: on`。
  - `inv:secret-no-network-tool`：禁止持有密钥的 Blueprint 使用网络类工具。
  - `inv:no-broad-egress`：拦截过于宽泛的通配符 Egress 目标。
  - `inv:egress-requires-l2`：要求使用 Egress 的 Blueprint 至少具备 `L2` 强制级别。
- **Blueprint 治理与执行护栏**
  - `inv:blueprint-has-budget`：要求每个 Blueprint 绑定 `Budget`。
  - `inv:blueprint-has-check`：要求每个 Blueprint 绑定 Output `Check`。
  - `inv:no-unconditional-shell-allow`：禁止缺少匹配条件的无条件 Shell 放行规则。
  - `inv:shield-has-pii`：要求启用的 Shield 包含 PII 防护。
  - `inv:class-turn-cap`：要求每个 Agent Class 显式声明 `max_turns` 上限。
- **结构与工具规范**
  - `inv:connector-write-idempotent`：要求写入类 Connector 工具声明幂等配置。
  - `inv:tool-classified`：要求自定义工具归入标准工具分类体系。
  - `inv:handle-needs-domain`：要求绑定固定 Handle 的 Blueprint 显式声明 Domain。
  - `inv:knowledge-no-global-glob`：禁止 Knowledge 源使用过宽的全局 glob 模式。
