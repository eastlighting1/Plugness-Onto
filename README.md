# plugness-onto 0.1.0

Ontology frontend, graph, inference and SHACL. [Windows x64 bundle](https://github.com/eastlighting1/plugness/releases/tag/v0.1.0)

Build in a fresh checkout with Python 3.11+ and Rust 1.85+. The script downloads the other two v0.1.0 repositories and restores the shared workspace. Use this disposable checkout for builds only.

~~~sh
python assemble.py
cargo build --release --locked -p plugness-frontend-onto
~~~

[Frontend details](plugness-onto/README.md)
