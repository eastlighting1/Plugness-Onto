# 只读本体审计查询

> 语言: [English](../en/audit-queries.md) | [한국어](../ko/audit-queries.md) | **简体中文**

运行 `plugness-onto query --list` 可查看 12 个内置审计问题。执行查询时须在 `--name`、`--sparql`、`--file` 中恰好指定其一：

```sh
plugness-onto query --name delegation-reach --format json
plugness-onto query --sparql "SELECT ?b WHERE {?b a plg:Blueprint}" --limit 100
```

Python 与 npm 包不会把 `plugness-onto` 加入 `PATH`，因此无法通过 `uv run plugness-onto` 或 `npx plugness-onto` 运行。请使用 [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)，或直接运行包内文件：Python 为 `.venv\Lib\site-packages\plugness\bin\plugness-onto.exe`，npm 为 `node_modules\plugness-onto\bin\plugness-onto.exe`。

## 图范围、资源限制与只读安全

审计查询在不修改配置、不访问网络的前提下对项目图进行只读检查：

- **目标图范围**
  - `source`：项目编写的三元组与已加载的词汇和 Profile 模块。
  - `inferred`：仅包含推理引擎新派生的三元组。
  - `both`（CLI 默认值）：`source` 与 `inferred` 的并集。
  - FEP 与 `ir.query` 接受 `source` 或 `inferred`（其中 FEP 的 `inferred` 对应 CLI 的 `both`），返回带类型的 RDF 项，默认上限 1,000 行，最高 10,000 行。
- **资源上限**
  - CLI 默认：表格输出、10,000 行上限与 5 秒超时；最高允许 16,384 字节查询、100,000 结果行与 60 秒隔离工作进程超时。
  - FEP 上限：最多 65,536 字节查询；属性路径求值上限为 1,000,000 步。
- **只读强制与执行阶段**
  - 仅允许 `SELECT` 与 `ASK` 语句；更新操作、远程数据集、`GRAPH`/`SERVICE` 及非确定性函数在求值前即被拒绝，且未安装网络处理器。
  - 审计查询在 SHACL 形状校验之后、用户不变量之前执行，因此即使图违反了已启用的不变量也依然可以审计。

参数通过类型化 RDF 绑定传入，绝不进行字符串拼接：

```sh
plugness-onto query --name delegation-reach --param '?from=<https://example.org/pack#lead>'
plugness-onto query --sparql 'SELECT ?rule ?id WHERE { ?rule plg:ruleId ?id }' --param '?id="block-curl"'
```

变量名必须是查询所选取的变量（`delegation-reach` 为 `?from` 与 `?to`）。资源写成 `<IRI>`，字面量用双引号包裹。

查询结果按 N-Triples 确定性平局规则排序，`GROUP_CONCAT` 成员在聚合前也会先完成排序。

## YAML 与规范 IR 中的等价查询

核心 `ir.query` 作用于固定 `snapshot` 的投影 IR（需要完整规格时配合 `ir.get`）。由于本体类信息不会保留在 IR 中，部分审计问题没有完整的纯 IR 等价形式：

| 内置查询 | IR 形式与说明 |
| --- | --- |
| `delegation-reach` | `{"snapshot":"latest","reachable":{"from":{"kind":"Blueprint","name":"lead"},"via":["delegate","links"]}}`，过滤出到达的 Blueprint（不含起点）。 |
| `reach-egress` | 同上可达性调用（含起点），检查每个 Blueprint 是否满足 `web == "on"` 或 `fence.net == "egress"`（IR 不含 `NetworkTool` 类证据）。 |
| `tools-without-rule` | `{"snapshot":"latest","select":{"kind":"Policy"}}` 检索策略并比对规则工具名与 Blueprint 的 `tools`；未命中的工具默认拒绝。 |
| `shell-without-guard` | 同上策略检查，由调用方限定已知 Shell 工具集合，报告缺少 `ask`/`deny` 规则的工具。 |
| `write-with-web` | `{"snapshot":"latest","select":{"kind":"Blueprint","where":[{"path":"web","op":"equals","value":"on"}]}}`，再与调用方已知写入工具集合求交。 |
| `domain-members` | `{"snapshot":"latest","select":{"kind":"Blueprint"}}`，读取每个 Blueprint 投影后的 `domains`。 |
| `secret-tools-by-role`、`unused-classes`、`secret-and-network`、`effects-by-role`、`required-levels`、`reach-secret` | 无完整 IR 等价形式：依赖 IR 中省略的本体类、效应分类或工具级要求，需使用本体查询接口。 |

内置查询文件位于 `plugness-onto/queries/`，预期结果语料位于 `plugness-onto/corpus/queries/<name>/`。
