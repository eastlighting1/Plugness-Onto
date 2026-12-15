# 本体前端用户指南

> 语言: [English](../en/guide.md) | [한국어](../ko/guide.md) | **简体中文**

本体前端（`plugness-frontend-onto`）在离线状态下读取项目本地的 Turtle 文件。入口文件为 `plugness.onto.ttl`，其他 Turtle 文件位于 `.plugness/onto/` 目录下。

## 层级 0 — 从预设或经校验的转换开始

```powershell
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

也可以在已通过校验的 YAML 项目中执行 `plugness convert --to onto --out ontology-copy` 生成初始本体项目。

最小声明示例：

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/project#> .

ex:default a plg:Domain .
ex:demo a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:hasDomain ex:default .
```

资源名称取自 IRI 本地名并遵循小写 `Name` 规则；标准宿主工具来自内置模块 `https://plugness.dev/onto/plg-tools`。

## 层级 1 — 具体 Policy 与有序列表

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

- 有序集合使用 RDF 列表 `( ... )`；无序集合使用重复谓词（如 Blueprint 上的重复 `plg:uses`）。
- 类级规则仅按 Blueprint 实际使用的工具确定性展开，绝不授予新工具。

## 层级 2 — 本地导入与不变量

在 `.plugness/onto/catalog.xml` 中登记本地 Turtle 导入：

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

目标必须位于项目根目录内；未映射导入、远程目标、XML 实体与 DOCTYPE 均会被拒绝。通过 `Project` 上的 `plg:enableInvariant` 显式启用内置不变量（例如 `https://plugness.dev/onto/invariant/secret-no-web`）。

## 层级 3 — Connector、冻结与互转

Connector 工具声明为 `plg:ConnectorTool`，经由 `plg:hasTool` 挂载并由 `plg:uses` 引用，在 IR 中投影为 `<connector>.<tool>`。

```powershell
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

另请参阅：[只读审计查询](audit-queries.md) · [语法等价性与 IR 效果](parity.md)。
