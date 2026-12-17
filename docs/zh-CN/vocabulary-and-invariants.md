# 词汇模块、推理规则与内置不变量

> 语言: [English](../en/vocabulary-and-invariants.md) | [한국어](../ko/vocabulary-and-invariants.md) | **简体中文**

`plugness-onto` 内置 5 个 RDF/OWL 词汇模块、SHACL 结构形状、27 条固定推理规则以及 13 个可选项目不变量，全程离线运行，不发起网络请求。

## 1. 内置词汇模块 (`spec/onto/vocabulary/`)

| 模块文件 | 覆盖范围 |
| --- | --- |
| `plg-core.ttl` | 核心命名空间（`https://plugness.dev/onto/core#`）、`Project`、`Domain`、`Blueprint`、`Brief`、`Class`、`Connector`、`Extension`、`Knowledge`、`Cache` |
| `plg-policy.ttl` | `Policy`、`Rule`、匹配条件（`argv`、`path`、`url`、`arg`、`all`、`any`、`not`）、`Shield`、`Check` 与裁决 |
| `plg-capability.ttl` | 标准工具分类体系（`Tool`、`ReadTool`、`WriteTool`、`ShellTool`、`NetworkTool`、`ConnectorTool`）与效应 |
| `plg-enforcement.ttl` | 强制级别（`L0`–`L3`）、`plg:levelBelow` 偏序、Fence、`Egress`、`requires` 属性 |
| `plg-ops.ttl` | 运维资源：`Budget`、`Routes`、`Operations`、`Watch`、扩缩容与委派链接 |

标准宿主工具个体通过 `owl:imports <https://plugness.dev/onto/plg-tools>` 显式导入，并直接解析到内置模块。

## 2. 固定推理规则 (`plugness-onto/rules/plugness-rules.json`)

- 包含 **27 条固定规则**（`R1`–`R22b`），项目不可修改或关闭。
- 涵盖子类/子属性闭包、工具类成员传播、沿 `plg:levelBelow` 增强强制级别，以及针对 Blueprint 实际使用工具的类级 Policy 规则展开（grounding）。
- 每条推导三元组均记录规则 ID 与前提证据，可通过 `plugness-onto explain` 追溯。

## 3. 可选内置不变量 (`plugness-onto/invariants/builtin.ttl`)

在 `Project` 上通过 `plg:enableInvariant <IRI>` 显式启用（前缀 `inv: <https://plugness.dev/onto/invariant/>`）。未启用的不变量不会执行；已启用的不变量仅加强编译期诊断，不授予任何权限。

| 不变量 IRI | 检查内容 |
| --- | --- |
| `inv:secret-no-web` | 持有密钥的 Blueprint 禁止启用 `web: on` |
| `inv:secret-no-network-tool` | 持有密钥的 Blueprint 禁止使用网络类工具 |
| `inv:no-broad-egress` | 禁止过宽泛的通配符 Egress 目标 |
| `inv:egress-requires-l2` | 使用 Egress 的 Blueprint 至少要求 `L2` 强制级别 |
| `inv:blueprint-has-budget` | 每个 Blueprint 必须绑定 `Budget` 资源 |
| `inv:blueprint-has-check` | 每个 Blueprint 必须绑定 Output `Check` 资源 |
| `inv:no-unconditional-shell-allow` | 禁止无条件放行 Shell 工具 |
| `inv:shield-has-pii` | 启用的 Shield 必须包含 PII 防护 |
| `inv:class-turn-cap` | Agent Class 必须声明 `max_turns` 上限 |
| `inv:connector-write-idempotent` | 写入类 Connector 工具必须声明幂等配置 |
| `inv:tool-classified` | 自定义工具必须归入标准工具分类体系 |
| `inv:handle-needs-domain` | 绑定固定 Handle 的 Blueprint 必须显式声明 Domain |
| `inv:knowledge-no-global-glob` | 禁止 Knowledge 源使用过宽的全局 glob 模式 |
