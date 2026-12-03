"""需要予測モデル。学習後に ONNX へ書き出す。"""


class DemandForecaster:
    """受注履歴から需要予測を行う。"""

    def train_model(self, data):
        return self

    def export_onnx(self, path):
        # CoreML への変換は別スクリプトで行う
        return path


def test_forecaster_smoke():
    pass
