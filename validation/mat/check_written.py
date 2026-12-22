"""modelab が書いた MAT ファイルを SciPy で読み、中身が合っているかを確かめる。

  MODELAB_MAT_OUT=/tmp/x cargo test -p modelab-lang --test files -- --ignored writes_mat_for_scipy
  python3 validation/mat/check_written.py /tmp/x/modelab_v5.mat
"""

import sys

import numpy as np
from scipy.io import loadmat

data = loadmat(sys.argv[1])
assert np.array_equal(data["A"], [[1, 2, 3], [4, 5.5, -6]]) and data["A"].dtype == np.float64
assert np.array_equal(data["z"], [[1 + 2j, 3 - 4j]])
assert np.array_equal(data["flags"], [[1, 0, 1]])
assert data["name"][0] == "モデル lab"
assert data["e"].shape == (0, 0)
print("SciPy で読めました:", ", ".join(k for k in data if not k.startswith("__")))
