# ブロック線図から求めた伝達関数（分子・分母）を、SymPy で s の有理関数に整理する。
# 入出力は JSON。式は構文木で受け取り、記号は内部 ID の Symbol として組み立てる（文字列を eval しない）。
# 表示用の TeX は symbol_names で元の記号の TeX に置き換える。

import json

from sympy import Add, Mul, Poly, Pow, Rational, Symbol, cancel, expand, factor_list, fraction, latex


def _build(node, symbols):
    kind = node["type"]
    if kind == "num":
        return Rational(node["value"])
    if kind == "sym":
        return symbols[node["id"]]
    if kind == "add":
        return Add(*[_build(arg, symbols) for arg in node["args"]])
    if kind == "mul":
        return Mul(*[_build(arg, symbols) for arg in node["args"]])
    if kind == "div":
        return _build(node["num"], symbols) / _build(node["den"], symbols)
    if kind == "pow":
        return Pow(_build(node["base"], symbols), _build(node["exp"], symbols))
    if kind == "neg":
        return -_build(node["arg"], symbols)
    raise ValueError(f"unknown node type: {kind}")


# s の降べきに並べた TeX。係数が和なら括弧で囲む（例: \left(T_{1} + T_{2}\right) s）
def _poly_tex(expr, s, names):
    expr = expand(expr)
    if s is None or not expr.has(s):
        return latex(expr, symbol_names=names)
    parts = []
    for (k,), coef in Poly(expr, s).terms():
        power = "" if k == 0 else ("s" if k == 1 else f"s^{{{k}}}")
        negative = coef.could_extract_minus_sign()
        magnitude = -coef if negative else coef
        if k == 0:
            body = latex(magnitude, symbol_names=names)
        elif magnitude == 1:
            body = power
        elif isinstance(magnitude, Add):
            body = f"\\left({latex(magnitude, symbol_names=names)}\\right) {power}"
        else:
            body = f"{latex(magnitude, symbol_names=names)} {power}"
        parts.append((negative, body))
    tex = ("-" if parts[0][0] else "") + parts[0][1]
    for negative, body in parts[1:]:
        tex += (" - " if negative else " + ") + body
    return tex


def _fraction_tex(num_tex, den, den_tex):
    return num_tex if den == 1 else f"\\frac{{{num_tex}}}{{{den_tex}}}"


def _is_sum(expr):
    return isinstance(expand(expr), Add)


# 因数に分けたときに、展開形とは違う形になるか（和の因数が 2 つ以上ある、累乗がある、係数がくくり出せる など）
def _has_factors(expr):
    coef, factors = factor_list(expr)
    return any(_is_sum(f) for f, _ in factors) and (len(factors) > 1 or any(m > 1 for _, m in factors) or abs(coef) != 1)


# 因数ごとに s の降べきで並べた TeX
def _factored_tex(expr, s, names):
    coef, factors = factor_list(expr)
    parts = []
    for f, m in factors:
        body = _poly_tex(f, s, names)
        if _is_sum(f) and (len(factors) > 1 or m > 1 or coef != 1):
            body = f"\\left({body}\\right)"
        parts.append(body if m == 1 else f"{{{body}}}^{{{m}}}")
    if not parts:
        return latex(coef)
    prefix = "" if coef == 1 else "-" if coef == -1 else f"{latex(coef)} "
    return prefix + " ".join(parts)


def simplify_tf(request_json):
    request = json.loads(request_json)
    symbols = {item["id"]: Symbol(item["id"]) for item in request["symbols"]}
    names = {symbols[item["id"]]: item["tex"] for item in request["symbols"]}
    s = symbols.get(request.get("s"))

    tf = cancel(_build(request["numerator"], symbols) / _build(request["denominator"], symbols))
    num, den = fraction(tf)
    # 分母の最高次の係数を正にそろえる
    leading = Poly(den, s).LC() if s is not None and den.has(s) else den
    if leading.could_extract_minus_sign():
        num, den = -num, -den

    factored = None
    if _has_factors(num) or _has_factors(den):
        factored = _fraction_tex(_factored_tex(num, s, names), den, _factored_tex(den, s, names))
    return json.dumps(
        {
            "expanded": _fraction_tex(_poly_tex(num, s, names), den, _poly_tex(den, s, names)),
            "factored": factored,
        }
    )
