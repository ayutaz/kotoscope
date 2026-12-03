from typing import ClassVar

from kotoscope_tools.bench_data.morph import Token
from kotoscope_tools.bench_data.phrases import Window, phrase_window
from kotoscope_tools.bench_data.terms import Occurrence
from kotoscope_tools.bench_data.text import Sentence


class _Seg:
    """Splits text into tokens at the given surfaces (test double)."""

    def __init__(self, words: list[str]) -> None:
        self.words = words

    def tokens(self, text: str) -> list[Token]:
        out: list[Token] = []
        i = 0
        while i < len(text):
            for w in self.words:
                if text.startswith(w, i):
                    out.append(Token(w, ""))
                    i += len(w)
                    break
            else:
                out.append(Token(text[i], ""))
                i += 1
        return out


class _Reader:
    table: ClassVar[dict[str, str]] = {
        "": "",
        "まず": "まず",
        "の設定を": "のせっていを",
        "の設定": "のせってい",
    }

    def reading(self, text: str) -> str | None:
        return self.table.get(text)


SEG = _Seg(["まず", "Pod", "の", "設定", "を", "変更", "する", "、"])


def _occ(text: str, surface: str) -> Occurrence:
    s = Sentence("a.md", 4, text, ())
    i = text.index(surface)
    return Occurrence(surface, "latin", i, i + len(surface), s)


def test_phrase_window_takes_japanese_tokens_around_term() -> None:
    w = phrase_window(_occ("まず、Podの設定を変更する。", "Pod"), SEG, _Reader(), "ぽっど")
    assert w == Window(expected="Podの設定を", input="ぽっどのせっていを", left_context="まず、")


def test_phrase_window_requires_agreed_reading() -> None:
    class _No:
        def reading(self, text: str) -> str | None:
            return None

    assert phrase_window(_occ("Podの設定を変更する。", "Pod"), SEG, _No(), "ぽっど") is None


def test_phrase_window_needs_japanese_on_the_right() -> None:
    assert phrase_window(_occ("まずPod。", "Pod"), SEG, _Reader(), "ぽっど") is None
