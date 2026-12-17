# 语法等价性与 IR 效果

> 语言: [English](../en/parity.md) | [한국어](../ko/parity.md) | **简体中文**

`plugness-iac`（YAML）与 `plugness-onto`（Ontology）面向相同的 15 种资源与同一核心 Schema。快照等价性仅比较规范化后的资源语义；前端标识、源文件哈希与来源位置作为独立的溯源元数据保存。

## 编写特性如何投影至规范 IR

所有编写期特性在进入核心前都会折叠为具体的 IR 字段，从而使核心保持简洁且无需运行推理机：

- **组合与分层合并**
  - YAML Pack 与本体 Profile 展开为常规资源规格，其源哈希保留在输入与锁文件记录中。
  - YAML 类型目录、`include`、Turtle `plg:include` 与本地目录导入仅用于加载额外源文档或图，导入组织方式本身不属于 IR 字段。
  - YAML 的 `$append`/`$prepend` 与本体层合并模式在分层合并后均生成有序数组，标量替换与映射合并在两种前端下产出完全一致的资源值。
- **高层抽象展开**
  - YAML `rules:` 简写与显式本体属性直接映射到常规资源的 Fence、强制级别要求、Brief、工具与 Output Check 字段。
  - 本体类与有界推理在投影前归约为显式资源类型、工具归属与属性断言。
  - 类目标 Policy 规则展开为有序的逐工具 Policy 规则并保留推导溯源，类目标本身不会进入核心。
- **诊断、审计与命令行覆盖**
  - 本体不变量与 SHACL 形状仅产生编译期诊断，不会增加隐藏的运行时控制，也不证明宿主强制能力。
  - 本体审计查询仅执行有界只读 `query`/`explain` 检查，不改变任何会话权限。
  - `--set` 是在展开之后施加的类型化覆盖，而 `--golden` 执行会拒绝覆盖以保持冻结配置不可变。

## Export 与双向转换保证

`export` 输出展开后的具体资源，刻意不反向猜测原始 Pack/Profile、类层级与导入结构，但通过来源注释保留归属信息。重新编译导出结果必须得到与原配置完全一致的规范化快照 ID；无法准确表达的文档会直接报错拒绝，而不会静默丢弃字段。

YAML 省略 `default_domain` 会触发单 Domain 编写期默认推导，因此将不含 `default_domain` 的有效 IR 导出为 YAML 时会写入 `default_domain: null`（编译输出 IR 前自动移除），而本体则直接省略 `plg:defaultDomain`。

两个前端均实现 `handshake`、`detect`、`compile`、`init`、`export`、`packs.list`、`packs.show`、`packs.eject`、`schema`、`fmt`、`migrate` 与 `explain`，本体前端还额外支持有界 `query`。
