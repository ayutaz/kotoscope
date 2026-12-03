from kotoscope_tools.bench_data.morph import AgreedReader, Token, segment_reading


def test_segment_reading_uses_surface_for_kana_and_analyzer_for_kanji() -> None:
    toks = [Token("設定", "セッテイ"), Token("を", "ヲ"), Token("コンテナ", "コンテナー")]
    assert segment_reading(toks) == "せっていをこんてな"


def test_segment_reading_rejects_unknown_kanji_reading() -> None:
    assert segment_reading([Token("冪", "冪")]) is None
    assert segment_reading([Token("1つ", "ヒトツ")]) is None


class _Fake:
    def __init__(self, table: dict[str, list[Token]]) -> None:
        self.table = table

    def tokens(self, text: str) -> list[Token]:
        return self.table[text]


def test_agreed_reader_requires_both_analyzers_to_agree() -> None:
    a = _Fake(
        {
            "設定を": [Token("設定", "セッテイ"), Token("を", "ヲ")],
            "行う": [Token("行う", "オコナウ")],
        }
    )
    b = _Fake({"設定を": [Token("設定を", "セッテイヲ")], "行う": [Token("行う", "イウ")]})
    r = AgreedReader(a, b)
    assert r.reading("設定を") == "せっていを"
    assert r.reading("行う") is None
    assert r.reading("") == ""


def test_real_analyzers_agree_on_simple_text() -> None:
    r = AgreedReader.default()
    assert r.reading("の設定を変更する") == "のせっていをへんこうする"
    assert r.reading("冪等性を担保する") == "べきとうせいをたんぽする"
