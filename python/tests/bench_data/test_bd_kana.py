# ruff: noqa: RUF001
from kotoscope_tools.bench_data.kana import (
    has_hiragana,
    has_kanji,
    is_katakana_word,
    is_reading,
    kata_to_hira,
    katakana_reading,
    normalize_text,
)


def test_kata_to_hira_keeps_long_vowel_mark() -> None:
    assert kata_to_hira("クバネティス") == "くばねてぃす"
    assert kata_to_hira("サーバー") == "さーばー"
    assert kata_to_hira("ヴィート") == "ゔぃーと"
    assert kata_to_hira("abcの") == "abcの"


def test_katakana_reading_drops_separators() -> None:
    assert katakana_reading("サーバー・コンポーネント") == "さーばーこんぽーねんと"
    assert katakana_reading("ネーム＝スペース") == "ねーむすぺーす"


def test_is_reading_accepts_only_hiragana_and_choonpu() -> None:
    assert is_reading("くばねてぃす")
    assert is_reading("さーばー")
    assert is_reading("ゔぃーと")
    assert not is_reading("")
    assert not is_reading("ー")
    assert not is_reading("クバネティス")
    assert not is_reading("くば ねてぃす")
    assert not is_reading("kube")
    assert not is_reading("冪等")


def test_is_katakana_word() -> None:
    assert is_katakana_word("コンテナ")
    assert is_katakana_word("サーバー・コンポーネント")
    assert not is_katakana_word("ー")
    assert not is_katakana_word("コンテナ化")
    assert not is_katakana_word("")


def test_char_class_helpers() -> None:
    assert has_hiragana("Podの")
    assert not has_hiragana("Pod")
    assert has_kanji("冪等性")
    assert not has_kanji("べきとうせい")


def test_normalize_text_folds_width_case_space_and_punct() -> None:
    assert normalize_text("Ｐｏｄ の 設定。") == normalize_text("podの設定")
    assert normalize_text("「A」、B！") == "ab"
