"""azooKey の CLI ``anco`` を使った変換評価のアダプタ。

- :mod:`.dictionary`: KotoScope 辞書 (JSONL) → anco の ``user_dictionary``
- :mod:`.cases`: KotoScope-Bench の ``conversion.jsonl`` → ``anco evaluate`` の入力 JSON (条件ごと)
- :mod:`.results`: ``anco evaluate`` の出力 → 正規化した候補リスト JSON

コマンドラインは ``python -m kotoscope_tools.anco --help``。
"""
