from kotoscope_tools.bench_data.templates import BIZDEV, MARKETING, TermFill, fill_templates


class _Reader:
    def reading(self, text: str) -> str | None:
        return {"": "", "の導入事例を公開": "のどうにゅうじれいをこうかい"}.get(text)


def test_templates_have_one_slot() -> None:
    for t in MARKETING + BIZDEV:
        assert t.count("{X}") == 1


def test_fill_templates_uses_split_terms_and_marks_synthetic() -> None:
    terms = [TermFill("p1", "Pod", "ぽっど", "t1"), TermFill("p1", "Job", "じょぶ", "t2")]
    cases = fill_templates(
        "marketing", ["{X}の導入事例を公開", "{X}の読めない"], terms, "dev", _Reader(), limit=5
    )
    assert {c["expected"][0] for c in cases} == {"Podの導入事例を公開", "Jobの導入事例を公開"}
    c = next(c for c in cases if c["expected"][0].startswith("Pod"))
    assert c["input"] == "ぽっどのどうにゅうじれいをこうかい"
    assert c["annotation"] == "synthetic-template"
    assert c["split"] == "dev" and c["project"] == "p1" and c["category"] == "marketing"
