# Plugness 本体前端 (`plugness-onto`)

> 语言: [English](README.md) | [한국어](README.ko.md) | **简体中文**

`plugness-onto` 是 Plugness 的 RDF/OWL 本体配置前端。它将项目本地的 Turtle 文件与本地导入目录解析为 RDF 图，执行 SHACL 形状校验、固定有界推理与类级策略展开（grounding），并输出供 `plugness` 核心消费的统一规范中间表示（IR）。

编译阶段绝不发起远程 HTTP 请求，所有标准词汇模块与 Profile 均已内置于二进制中。

## 为何选择本体前端？

无需按单个工具重复编写规则，团队可以面向工具类（例如所有网络工具或写入工具）声明一次策略，再由展开引擎按每个 Blueprint 实际使用的工具生成具体规则，并完整保留推导溯源。对于任意推导出的强制要求或规则，`plugness-onto explain` 都能将其一路回溯至源文件中的断言三元组及行号。

在安全与治理审查场景下，前端内置 12 个只读 SPARQL 审计查询，并支持对源图与推理图运行自定义有界 `SELECT`/`ASK` 查询，全程不修改项目配置。

`plugness-onto` 与 `plugness-iac` 编译为完全相同的 15 种资源和一致的快照 ID，可通过 `plugness convert --to yaml|onto` 在两种格式之间双向转换并校验重编译一致性。

## 快速开始

Windows x64 环境需要 Python 3.11+ 或 Node.js 20+，任选一种方式安装：

`uv add "plugness-core[onto]"` · `npm i plugness-core plugness-onto`

如需独立命令行 `plugness-onto`，请下载 [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)。项目本地安装后，请使用 `uv run plugness` 或 `npx plugness` 运行以下命令。

```sh
# 使用预设初始化本体项目
plugness init --frontend onto --preset readonly
plugness pack lock
plugness validate

# 解释推导值或运行审计查询
plugness-onto explain Blueprint/explorer --root .
plugness-onto query --list
plugness-onto query --root . --name reach-egress --json
```

## 文档

| 文档 | English | 한국어 | 简体中文 |
| --- | --- | --- | --- |
| 用户指南（层级 0–3） | [guide.md](docs/en/guide.md) | [guide.md](docs/ko/guide.md) | [guide.md](docs/zh-CN/guide.md) |
| 词汇模块、推理与不变量 | [vocabulary-and-invariants.md](docs/en/vocabulary-and-invariants.md) | [vocabulary-and-invariants.md](docs/ko/vocabulary-and-invariants.md) | [vocabulary-and-invariants.md](docs/zh-CN/vocabulary-and-invariants.md) |
| 只读审计查询 | [audit-queries.md](docs/en/audit-queries.md) | [audit-queries.md](docs/ko/audit-queries.md) | [audit-queries.md](docs/zh-CN/audit-queries.md) |
| 语法等价性与 IR 效果 | [parity.md](docs/en/parity.md) | [parity.md](docs/ko/parity.md) | [parity.md](docs/zh-CN/parity.md) |

## FEP 能力与内置资产

- 必选 FEP 方法：`handshake`、`detect`、`compile`
- 可选 FEP 方法：`init`、`export`、`packs.list`、`packs.show`、`packs.eject`、`schema`、`fmt`、`migrate`、`explain` 与有界 `query`
- 内置资产包括 5 个词汇模块（`spec/onto/vocabulary/`）、SHACL 形状（`spec/onto/shapes/`）、固定推理规则（`plugness-onto/rules/`）、12 个命名审计查询（`plugness-onto/queries/`）、可选项目不变量（`plugness-onto/invariants/`），以及一致性语料（`plugness-onto/corpus/`、`conformance/onto/`）。

## 构建与测试

前端 crate（`onto-graph`、`onto-shacl`、`onto-infer`、`onto-ground`、`onto-project`、`onto-query`、`plugness-frontend-onto`）位于 `crates/` 目录，通过根 Cargo workspace 构建：

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
