# ruff: noqa: RUF001
from kotoscope_tools.bench_data.text import BOUNDARY, Sentence, markdown_sentences, plain_inline

DOC = """---
title: Podの概要
weight: 10
---

<!-- overview -->
{{< glossary_tooltip text="Pod" term_id="pod" >}}は、Kubernetesで
作成・管理できる最小の単位です。詳しくは[ドキュメント](/docs/pods/)を参照してください。

```shell
kubectl get pods
```

`kubectl apply`コマンドで**マニフェスト**を適用します！
<Note>
:::tip
これはヒントです
:::
</Note>
| 列 | 説明 |
|---|---|
This is an English sentence without Japanese.
"""


def test_markdown_sentences_strip_markup_and_keep_lines() -> None:
    sents = markdown_sentences(DOC, "pods.md")
    texts = [s.text for s in sents]
    assert "Podは、Kubernetesで作成・管理できる最小の単位です。" in texts
    assert "詳しくはドキュメントを参照してください。" in texts
    assert "kubectl applyコマンドでマニフェストを適用します！" in texts
    assert "これはヒントです" in texts
    assert all("kubectl get pods" not in t for t in texts)
    assert all("English sentence" not in t for t in texts)
    first = next(s for s in sents if s.text.startswith("Podは"))
    assert first.path == "pods.md"
    assert first.line == 7


def test_code_spans_are_recorded() -> None:
    sents = markdown_sentences(DOC, "pods.md")
    s = next(s for s in sents if s.text.startswith("kubectl apply"))
    assert s.code_spans == ((0, len("kubectl apply")),)
    assert s.text[s.code_spans[0][0] : s.code_spans[0][1]] == "kubectl apply"


def test_plain_inline_links_images_urls_and_shortcodes() -> None:
    text, spans = plain_inline("![図](a.png)見る[React](https://react.dev)の{{< note >}}説明")
    assert text == "見るReactの" + BOUNDARY + "説明"
    assert spans == ()
    text, _ = plain_inline("詳細は https://example.com/x を参照")
    assert BOUNDARY in text and "example" not in text


def test_html_comments_and_script_blocks_are_removed() -> None:
    doc = "<!--\nThis is English\n-->\nここは日本語です。\n<script setup>\nconst a = 1\n</script>\n"
    assert [s.text for s in markdown_sentences(doc, "x.md")] == ["ここは日本語です。"]


def test_sentence_split_on_boundary() -> None:
    sents = markdown_sentences("前の文{{< x >}}後ろの文です。\n", "x.md")
    assert [s.text for s in sents] == ["前の文", "後ろの文です。"]


def test_sentence_is_frozen() -> None:
    s = Sentence("a.md", 1, "あ", ())
    assert s.text == "あ"


def test_multiline_jsx_tag_attributes_are_skipped() -> None:
    doc = '<LinkCard\n  title="タイトルです"\n  href="/x"\n/>\n本文です。\n'
    assert [s.text for s in markdown_sentences(doc, "x.mdx")] == ["本文です。"]


def test_callout_marker_is_stripped() -> None:
    doc = "HELPFUL: ここはヒントです。\nIMPORTANT: 重要です。\n"
    assert [s.text for s in markdown_sentences(doc, "x.md")] == ["ここはヒントです。", "重要です。"]
