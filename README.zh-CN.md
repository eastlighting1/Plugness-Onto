<h1 align="center">Plugness Onto</h1>

<p align="center">
  <strong>Plugness 本体前端，支持 Turtle、SHACL 验证与有限推理</strong>
</p>

<p align="center">
  <a href="https://pypi.org/project/plugness-onto/"><img src="https://img.shields.io/pypi/v/plugness-onto" alt="PyPI version"></a>
  <a href="https://www.npmjs.com/package/plugness-onto"><img src="https://img.shields.io/npm/v/plugness-onto" alt="npm version"></a>
  <img src="https://img.shields.io/badge/status-alpha-D97706" alt="Alpha">
  <img src="https://img.shields.io/badge/engine-Rust-CE412B" alt="Rust">
  <img src="https://img.shields.io/badge/focus-RDF_OWL-0F766E" alt="RDF/OWL">
  <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/LICENSE.md"><img src="https://img.shields.io/badge/license-MIT_OR_Apache--2.0-4B5563" alt="MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/actions/workflows/release.yml"><img src="https://github.com/eastlighting1/Plugness-Onto/actions/workflows/release.yml/badge.svg" alt="Test and release"></a>
</p>

<p align="center">
  <a href="#为何选择本体前端">为何选择本体前端？</a> |
  <a href="#快速开始">快速开始</a> |
  <a href="#文档导航">文档导航</a> |
  <a href="#fep-能力与仓库资产">FEP 能力与仓库资产</a> |
  <a href="#构建与测试">构建与测试</a>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/README.md">English</a> · <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/README.ko.md">한국어</a> · <strong>简体中文</strong>
</p>

`plugness-onto` 是 Plugness 的 RDF/OWL 本体配置前端。它将项目本地的 Turtle 文件与本地导入目录解析为 RDF 图，执行 SHACL 形状校验、固定有界推理与类级策略展开，并输出供 `plugness` 核心消费的统一规范中间表示（IR）。

```mermaid
flowchart LR
  T["Turtle 与本地目录"] --> S["SHACL 校验"]
  S --> I["有界推理"]
  I --> G["类级规则落地"]
  G --> IR["规范 IR"]
```

编译阶段绝不发起远程 HTTP 请求，所有标准词汇模块与 Profile 均已内置于二进制中。

## 为何选择本体前端？

- **按工具类编写策略**：无需为单个工具重复编写规则，团队可面向工具类（如所有网络工具或写入工具）声明一次策略，再由展开引擎按每个 Blueprint 实际使用的工具生成具体规则，并完整保留推导溯源。
- **全链路推导可解释**：对于任意推导出的强制要求或规则，`plugness-onto explain` 都能将其一路回溯至源文件中的断言三元组及行号。
- **只读治理审计**：内置 12 个只读 SPARQL 审计查询，并支持对源图与推理图运行自定义有界 `SELECT`/`ASK` 查询，全程不修改项目配置。
- **与 YAML 无损等价**：`plugness-onto` 与 `plugness-iac` 编译为完全相同的 15 种资源和一致的快照 ID，可通过 `plugness convert --to yaml|onto` 双向转换并校验重编译一致性。

## 快速开始

预构建包适用于 **Windows x64** 环境的 **Python 3.11+** 或 **Node.js 20+**。请按需选择安装方式：

| 使用场景 | Python | Node.js |
| --- | --- | --- |
| Turtle + JSON IR | `uv add "plugness-core[onto]"` | `npm i plugness-core plugness-onto` |
| Turtle + YAML + JSON IR（支持双向转换） | `uv add plugness` | `npm i plugness` |

项目本地安装后，请在以下 `plugness` 命令前加上 `uv run` 或 `npx`。Python 与 npm 包不会把 `plugness-onto` 加入 `PATH`，因此无法通过 `uv run plugness-onto` 或 `npx plugness-onto` 运行。请使用 [Windows ZIP](https://github.com/eastlighting1/Plugness/releases)，或直接运行包内文件：Python 为 `.venv\Lib\site-packages\plugness\bin\plugness-onto.exe`，npm 为 `node_modules\plugness-onto\bin\plugness-onto.exe`。

```sh
# 1. 使用预设初始化本体项目并锁定 Pack 哈希
plugness init --frontend onto --preset readonly
plugness pack lock
plugness validate

# 2. 解释推导值或运行内置审计查询
plugness-onto explain Blueprint/explorer --root .
plugness-onto query --list
plugness-onto query --root . --name reach-egress --json
```

## 文档导航

建议先通过用户指南掌握编写流程，再查阅词汇模块、审计查询与跨前端等价说明：

- [用户指南（层级 0–3）](docs/zh-CN/guide.md)：涵盖预设、具体策略、本地导入、Connector 与双向转换。
- [词汇模块、推理与不变量](docs/zh-CN/vocabulary-and-invariants.md)：介绍 5 个内置词汇模块、27 条固定推理规则与 13 项可选不变量。
- [只读审计查询](docs/zh-CN/audit-queries.md)：说明 12 个内置 SPARQL 查询、资源限制与 IR 等价形式。
- [语法等价性与 IR 效果](docs/zh-CN/parity.md)：解释 YAML 与本体特性如何投影至同一规范 IR。

## FEP 能力与仓库资产

`plugness-onto` 通过前端执行协议（FEP）与 `plugness` 核心通信。

- **FEP 方法**
  - 必选方法：`handshake`、`detect`、`compile`
  - 可选编写、解释与查询方法：`init`、`export`、`packs.list`、`packs.show`、`packs.eject`、`schema`、`fmt`、`migrate`、`explain`、有界 `query`
- **内置资产**
  - `spec/onto/vocabulary/`：5 个内置 RDF/OWL 词汇模块
  - `spec/onto/shapes/`：SHACL 结构校验形状
  - `plugness-onto/rules/`：27 条固定确定性推理规则
  - `plugness-onto/queries/`：12 个命名 SPARQL 审计查询
  - `plugness-onto/invariants/`：13 项可选项目不变量
  - `plugness-onto/corpus/`、`conformance/onto/`：语法、查询与一致性语料
- **前端 crate（`crates/`）**
  - `onto-graph`、`onto-shacl`：离线 Turtle/目录加载器与 SHACL 形状校验器
  - `onto-infer`、`onto-ground`：固定 27 条规则推理引擎与确定性类级策略展开器
  - `onto-project`、`onto-query`、`plugness-frontend-onto`：IR 投影器、有界 SPARQL 审计引擎与 FEP 二进制

## 构建与测试

在根 Cargo workspace 中构建并运行测试：

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
