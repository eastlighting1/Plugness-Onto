# 词汇模块、推理规则与内置不变量

> 语言: [English](../en/vocabulary-and-invariants.md) | [한국어](../ko/vocabulary-and-invariants.md) | **简体中文**

`plugness-onto` 内置 5 个 RDF/OWL 词汇模块、SHACL 结构形状、27 条固定推理规则以及 13 个可选项目不变量，全程离线运行，不发起网络请求。

```mermaid
flowchart LR
  V["内置词汇与 Turtle"] --> S["SHACL 形状校验"]
  S --> I["有界推理 (27 条规则)"]
  I --> G["类级落地与不变量"]
  G --> IR["规范 IR"]
  I --> Q["SPARQL 审计"]
```

## 1. 内置词汇模块 (`spec/onto/vocabulary/`)

本体词汇按职责划分为五个内置模块，完整覆盖 Plugness 的全部资源类型。`plg-core.ttl` 定义核心命名空间（`https://plugness.dev/onto/core#`）及基础资源，包括 `Project`、`Domain`、`Blueprint`、`Brief`、`Class`、`Connector`、`Extension`、`Knowledge` 与 `Cache`。`plg-policy.ttl` 定义 `Policy`、`Rule`、匹配条件（`argv`、`path`、`url`、`arg`、`all`、`any`、`not`）、`Shield`、`Check` 以及裁决类型。

能力分类与强制级别语义由两个独立模块承载：`plg-capability.ttl` 提供标准工具分类体系（`Tool`、`ReadTool`、`WriteTool`、`ShellTool`、`NetworkTool`、`ConnectorTool`）与效应定义，`plg-enforcement.ttl` 定义强制级别（`L0`–`L3`）、`plg:levelBelow` 偏序、Fence、`Egress` 与 `requires` 属性。最后，`plg-ops.ttl` 涵盖 `Budget`、`Routes`、`Operations`、`Watch`、扩缩容与委派链接等运维资源。标准宿主工具个体通过 `owl:imports <https://plugness.dev/onto/plg-tools>` 显式导入，并离线解析至内置模块。

## 2. 固定推理规则 (`plugness-onto/rules/plugness-rules.json`)

推理引擎执行 **27 条固定确定性规则**（`R1`–`R22b`），项目不可修改或关闭。这些规则负责计算子类/子属性闭包、传播工具类成员关系、沿 `plg:levelBelow` 单调增强强制级别，并将类级 Policy 规则确定性地展开（grounding）到每个 Blueprint 实际使用的工具上。每条推导三元组均记录规则 ID 与前提证据，随时可通过 `plugness-onto explain` 追溯。

## 3. 可选内置不变量 (`plugness-onto/invariants/builtin.ttl`)

团队可在 `Project` 上通过 `plg:enableInvariant <IRI>` 按需启用 13 项内置不变量（前缀 `inv: <https://plugness.dev/onto/invariant/>`）。未启用的不变量不会执行；已启用的不变量仅加强编译期诊断，绝不授予任何权限。

在**密钥与网络隔离**方面，`inv:secret-no-web` 确保持有密钥的 Blueprint 禁止启用 `web: on`，`inv:secret-no-network-tool` 禁止其使用网络类工具，`inv:no-broad-egress` 拦截过于宽泛的通配符 Egress 目标，`inv:egress-requires-l2` 要求使用 Egress 的 Blueprint 至少具备 `L2` 强制级别。

在**Blueprint 治理与执行护栏**方面，`inv:blueprint-has-budget` 与 `inv:blueprint-has-check` 检查每个 Blueprint 是否绑定了 `Budget` 与 Output `Check`，`inv:no-unconditional-shell-allow` 禁止无条件放行 Shell 工具，`inv:shield-has-pii` 要求启用的 Shield 包含 PII 防护，`inv:class-turn-cap` 要求 Agent Class 显式声明 `max_turns` 上限。

在**结构与工具规范**方面，`inv:connector-write-idempotent` 要求写入类 Connector 工具声明幂等配置，`inv:tool-classified` 要求自定义工具归入标准工具分类体系，`inv:handle-needs-domain` 要求绑定固定 Handle 的 Blueprint 显式声明 Domain，`inv:knowledge-no-global-glob` 则禁止 Knowledge 源使用过宽的全局 glob 模式。
