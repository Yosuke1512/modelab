"""MAT ファイルの読み込みを確かめるための資料を、SciPy で作る。

  python3 validation/mat/make_fixtures.py

crates/modelab-lang/tests/fixtures/ に、圧縮しない v5（scipy_v5.mat）と、MATLAB の既定（v7）と同じく
zlib で圧縮した v5（scipy_v5_compressed.mat）を書く。中身は同じで、読めない型（構造体・セル配列）も入れる。
"""

from pathlib import Path

import numpy as np
from scipy.io import savemat

OUT = Path(__file__).resolve().parents[2] / "crates" / "modelab-lang" / "tests" / "fixtures"

variables = {
    "A": np.array([[1.0, 2.0, 3.0], [4.0, 5.5, -6.0]]),
    "z": np.array([[1 + 2j, 3 - 4j]]),
    "flags": np.array([[True, False, True]]),
    "name": "モデル lab",
    "counts": np.array([[1, 2, 300]], dtype=np.int32),
    "small": np.array([[7]], dtype=np.uint8),
    "e": np.zeros((0, 0)),
    "column": np.arange(1.0, 4.0).reshape(3, 1),
    "s": {"a": 1.0, "b": "x"},
    "c": np.array([1.0, "two"], dtype=object),
}

for name, compress in [("scipy_v5.mat", False), ("scipy_v5_compressed.mat", True)]:
    savemat(OUT / name, variables, do_compression=compress, oned_as="row")
    print("wrote", OUT / name)
