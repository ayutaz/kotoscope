# kotoscope-tools

Python tooling for KotoScope research: dataset construction, evaluation analysis and
(future) model training. The product itself is Rust; nothing here runs while typing.

```bash
cd python
uv sync
uv run pytest
uv run ruff check . && uv run mypy
```
