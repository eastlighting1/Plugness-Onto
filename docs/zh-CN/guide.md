# 本体前端用户指南

> 语言: [English](../en/guide.md) | [한국어](../ko/guide.md) | **简体中文**

本体前端（`plugness-frontend-onto`）在离线状态下读取项目本地的 Turtle 文件。入口文件为项目根目录的 `plugness.onto.ttl`，其他 Turtle 文件位于 `.plugness/onto/` 目录下。

## 层级 0：从预设或经校验的转换开始

最快的上手方式是通过预设生成项目骨架，锁定内置 Pack 哈希并执行校验：

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

也可以在已通过校验的 YAML 项目中执行 `plugness convert --to onto --out ontology-copy` 生成初始本体项目。若需手动编写最小项目，可使用核心命名空间声明 Domain 与 Project：

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/project#> .

ex:default a plg:Domain .
ex:demo a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:hasDomain ex:default ;
    plg:use ( <plugness:pack/starter@1> ) .
```

资源名称取自 IRI 本地名并遵循与 YAML 相同的小写 `Name` 规则。标准宿主工具从内置模块 `https://plugness.dev/onto/plg-tools` 离线解析。

## 层级 1：具体 Policy 与列表/集合写法

Policy 规则按声明顺序求值，因此 `plg:rulesOrdered` 使用圆括号包裹的 RDF 列表 `( ... )`。以下示例禁止通过 `Bash` 执行 `curl`：

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/project#> .

ex:no-curl a plg:Policy ; plg:rulesOrdered ( ex:block-curl ) .
ex:block-curl a plg:Rule ;
    plg:ruleId "block-curl" ;
    plg:appliesTo plg:Bash ;
    plg:match [ plg:argv ( "curl" "**" ) ] ;
    plg:decide plg:Deny ;
    plg:reason "Network access is not part of this task." .
```

RDF 严格区分有序列表与无序集合：

- **有序列表**：使用圆括号列表 `( ... )` 保留编写顺序，空列表写为 `( )`。
- **无序集合**：通过重复同一谓词表示（例如 Blueprint 上重复声明 `plg:uses`），显式空集合写为 `rdf:nil`。

若按工具类而非单个工具编写策略规则，有界展开引擎会仅针对每个 Blueprint 实际使用的工具确定性展开规则，绝不会授予新工具。

## 层级 2：本地导入与不变量

编译过程绝不访问远程 URL。如需引入团队共享的本地 Turtle 文件，请在 `.plugness/onto/catalog.xml` 中登记逻辑 URI 与本地路径映射：

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

目录目标必须位于项目根目录内；未映射导入、远程目标、XML 实体与 DOCTYPE 声明均会被拒绝。如需额外编译期护栏，请在 `Project` 上通过 `plg:enableInvariant` 显式启用内置不变量（例如 `https://plugness.dev/onto/invariant/secret-no-web`）。

## 层级 3：Connector、冻结与互转

Connector 工具声明为 `plg:ConnectorTool`，经由 `plg:hasTool` 挂载并由 `plg:uses` 引用，在规范 IR 中投影为 `<connector>.<tool>`。

将已校验配置冻结为不可变 Golden Image 或转换为 YAML 项目：

```sh
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

## 下一步

- 内置 5 个词汇模块、27 条推理规则与 13 项不变量：[词汇模块、推理与不变量](vocabulary-and-invariants.md)
- 内置 SPARQL 治理审计：[只读审计查询](audit-queries.md)
- 跨前端等价性保证：[语法等价性与 IR 效果](parity.md)
