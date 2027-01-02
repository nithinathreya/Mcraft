/**
 * Zero-`eval`, CSP-safe recursive-descent math expression parser and evaluator.
 * Strictly avoids `eval()`, `new Function()`, and prototype/global access so
 * JSXGraph works cleanly under Tauri v2's `script-src 'self'` CSP.
 */

export type CompileMathResult =
  | {
      ok: true;
      fn: (vars: Record<string, number>) => number;
      astVars: string[];
    }
  | {
      ok: false;
      error: string;
    };

const MAX_EXPR_LENGTH = 512;
const MAX_NESTING_DEPTH = 24;

const FORBIDDEN_IDENTIFIERS = new Set([
  "__proto__",
  "constructor",
  "prototype",
  "window",
  "document",
  "global",
  "globalThis",
  "eval",
  "Function",
  "process",
  "require",
  "import",
  "fetch",
]);

const CONSTANTS: Record<string, number> = {
  pi: Math.PI,
  e: Math.E,
  tau: Math.PI * 2,
};

const FUNCTIONS: Record<string, (...args: number[]) => number> = {
  sin: (x) => Math.sin(x),
  cos: (x) => Math.cos(x),
  tan: (x) => Math.tan(x),
  asin: (x) => Math.asin(x),
  acos: (x) => Math.acos(x),
  atan: (x) => Math.atan(x),
  atan2: (y, x) => Math.atan2(y, x),
  sinh: (x) => Math.sinh(x),
  cosh: (x) => Math.cosh(x),
  tanh: (x) => Math.tanh(x),
  sqrt: (x) => Math.sqrt(x),
  cbrt: (x) => Math.cbrt(x),
  abs: (x) => Math.abs(x),
  ln: (x) => Math.log(x),
  log: (x) => Math.log10(x),
  log10: (x) => Math.log10(x),
  log2: (x) => Math.log2(x),
  exp: (x) => Math.exp(x),
  floor: (x) => Math.floor(x),
  ceil: (x) => Math.ceil(x),
  round: (x) => Math.round(x),
  sign: (x) => Math.sign(x),
  min: (...args) => Math.min(...args),
  max: (...args) => Math.max(...args),
  pow: (a, b) => Math.pow(a, b),
};

const FUNCTION_ARITY: Record<string, [number, number]> = {
  sin: [1, 1],
  cos: [1, 1],
  tan: [1, 1],
  asin: [1, 1],
  acos: [1, 1],
  atan: [1, 1],
  atan2: [2, 2],
  sinh: [1, 1],
  cosh: [1, 1],
  tanh: [1, 1],
  sqrt: [1, 1],
  cbrt: [1, 1],
  abs: [1, 1],
  ln: [1, 1],
  log: [1, 1],
  log10: [1, 1],
  log2: [1, 1],
  exp: [1, 1],
  floor: [1, 1],
  ceil: [1, 1],
  round: [1, 1],
  sign: [1, 1],
  min: [1, 16],
  max: [1, 16],
  pow: [2, 2],
};

type Token =
  | { type: "num"; value: number }
  | { type: "ident"; value: string }
  | { type: "op"; value: string }
  | { type: "lparen" }
  | { type: "rparen" }
  | { type: "comma" };

function tokenize(expr: string): { ok: true; tokens: Token[] } | { ok: false; error: string } {
  const rawTokens: Token[] = [];
  let i = 0;

  while (i < expr.length) {
    const ch = expr[i];
    if (ch === " " || ch === "\t" || ch === "\n" || ch === "\r") {
      i += 1;
      continue;
    }

    // Number (integer, decimal, scientific notation e.g. 1e-3, .5)
    if (
      (ch >= "0" && ch <= "9") ||
      (ch === "." && i + 1 < expr.length && expr[i + 1] >= "0" && expr[i + 1] <= "9")
    ) {
      let start = i;
      let hasDot = false;
      while (i < expr.length) {
        const c = expr[i];
        if (c >= "0" && c <= "9") {
          i += 1;
        } else if (c === "." && !hasDot) {
          hasDot = true;
          i += 1;
        } else {
          break;
        }
      }
      if (i < expr.length && (expr[i] === "e" || expr[i] === "E")) {
        const expStart = i;
        i += 1;
        if (i < expr.length && (expr[i] === "+" || expr[i] === "-")) i += 1;
        let hasExpDigit = false;
        while (i < expr.length && expr[i] >= "0" && expr[i] <= "9") {
          hasExpDigit = true;
          i += 1;
        }
        if (!hasExpDigit) {
          i = expStart;
        }
      }
      const numStr = expr.slice(start, i);
      const value = Number(numStr);
      if (!Number.isFinite(value)) {
        return { ok: false, error: `Invalid number: ${numStr}` };
      }
      rawTokens.push({ type: "num", value });
      continue;
    }

    // Identifier (variable, constant, or function name)
    if ((ch >= "a" && ch <= "z") || (ch >= "A" && ch <= "Z") || ch === "_") {
      const start = i;
      while (
        i < expr.length &&
        ((expr[i] >= "a" && expr[i] <= "z") ||
          (expr[i] >= "A" && expr[i] <= "Z") ||
          (expr[i] >= "0" && expr[i] <= "9") ||
          expr[i] === "_")
      ) {
        i += 1;
      }
      const ident = expr.slice(start, i);
      if (FORBIDDEN_IDENTIFIERS.has(ident)) {
        return { ok: false, error: `Forbidden identifier: ${ident}` };
      }
      rawTokens.push({ type: "ident", value: ident });
      continue;
    }

    if (ch === "+" || ch === "-" || ch === "*" || ch === "/" || ch === "^") {
      rawTokens.push({ type: "op", value: ch });
      i += 1;
      continue;
    }
    if (ch === "(") {
      rawTokens.push({ type: "lparen" });
      i += 1;
      continue;
    }
    if (ch === ")") {
      rawTokens.push({ type: "rparen" });
      i += 1;
      continue;
    }
    if (ch === ",") {
      rawTokens.push({ type: "comma" });
      i += 1;
      continue;
    }

    return { ok: false, error: `Unexpected character: "${ch}"` };
  }

  // Insert implicit multiplication tokens (e.g., 2x, 3(x+1), 2sin(x), (a)(b))
  const tokens: Token[] = [];
  for (let idx = 0; idx < rawTokens.length; idx += 1) {
    const cur = rawTokens[idx];
    if (idx > 0) {
      const prev = rawTokens[idx - 1];
      const prevEndsValue =
        prev.type === "num" || prev.type === "rparen" || prev.type === "ident";
      const curStartsValue =
        cur.type === "num" || cur.type === "lparen" || cur.type === "ident";
      const isFunctionCall =
        prev.type === "ident" &&
        cur.type === "lparen" &&
        Object.prototype.hasOwnProperty.call(FUNCTIONS, prev.value.toLowerCase());
      if (prevEndsValue && curStartsValue && !isFunctionCall) {
        tokens.push({ type: "op", value: "*" });
      }
    }
    tokens.push(cur);
  }

  return { ok: true, tokens };
}

type AstNode =
  | { kind: "num"; value: number }
  | { kind: "var"; name: string }
  | { kind: "unary"; op: "+" | "-"; arg: AstNode }
  | { kind: "binary"; op: "+" | "-" | "*" | "/" | "^"; left: AstNode; right: AstNode }
  | { kind: "call"; name: string; args: AstNode[] };

function parseExpression(tokens: Token[]): { ok: true; ast: AstNode; vars: string[] } | { ok: false; error: string } {
  let pos = 0;
  const varSet = new Set<string>();

  const peek = () => tokens[pos];
  const consume = () => tokens[pos++];

  function parseAddSub(depth: number): AstNode {
    if (depth > MAX_NESTING_DEPTH) throw new Error("Expression nesting depth exceeded");
    let left = parseMulDiv(depth);
    while (pos < tokens.length) {
      const tok = peek();
      if (tok.type === "op" && (tok.value === "+" || tok.value === "-")) {
        consume();
        const right = parseMulDiv(depth);
        left = { kind: "binary", op: tok.value, left, right };
      } else {
        break;
      }
    }
    return left;
  }

  function parseMulDiv(depth: number): AstNode {
    let left = parseUnary(depth);
    while (pos < tokens.length) {
      const tok = peek();
      if (tok.type === "op" && (tok.value === "*" || tok.value === "/")) {
        consume();
        const right = parseUnary(depth);
        left = { kind: "binary", op: tok.value, left, right };
      } else {
        break;
      }
    }
    return left;
  }

  function parseUnary(depth: number): AstNode {
    if (depth > MAX_NESTING_DEPTH) throw new Error("Expression nesting depth exceeded");
    const tok = peek();
    if (tok && tok.type === "op" && (tok.value === "+" || tok.value === "-")) {
      consume();
      return { kind: "unary", op: tok.value, arg: parseUnary(depth + 1) };
    }
    return parsePower(depth);
  }

  function parsePower(depth: number): AstNode {
    const base = parsePrimary(depth);
    const tok = peek();
    if (tok && tok.type === "op" && tok.value === "^") {
      consume();
      // Right-associative: 2^3^2 = 2^(3^2); also allows unary sign in exponent: e^-x
      const exp = parseUnary(depth + 1);
      return { kind: "binary", op: "^", left: base, right: exp };
    }
    return base;
  }

  function parsePrimary(depth: number): AstNode {
    if (depth > MAX_NESTING_DEPTH) throw new Error("Expression nesting depth exceeded");
    const tok = peek();
    if (!tok) throw new Error("Unexpected end of expression");

    if (tok.type === "num") {
      consume();
      return { kind: "num", value: tok.value };
    }

    if (tok.type === "lparen") {
      consume();
      const inner = parseAddSub(depth + 1);
      const closing = peek();
      if (!closing || closing.type !== "rparen") {
        throw new Error("Missing closing parenthesis ')'");
      }
      consume();
      return inner;
    }

    if (tok.type === "ident") {
      consume();
      const lower = tok.value.toLowerCase();
      if (peek()?.type === "lparen" && Object.prototype.hasOwnProperty.call(FUNCTIONS, lower)) {
        consume(); // '('
        const args: AstNode[] = [];
        if (peek()?.type !== "rparen") {
          args.push(parseAddSub(depth + 1));
          while (peek()?.type === "comma") {
            consume();
            args.push(parseAddSub(depth + 1));
          }
        }
        const closing = peek();
        if (!closing || closing.type !== "rparen") {
          throw new Error(`Missing closing ')' for function ${tok.value}`);
        }
        consume();
        const [minArgs, maxArgs] = FUNCTION_ARITY[lower];
        if (args.length < minArgs || args.length > maxArgs) {
          throw new Error(
            `Function ${tok.value} expects ${minArgs === maxArgs ? minArgs : `${minArgs}-${maxArgs}`} argument(s), got ${args.length}`
          );
        }
        return { kind: "call", name: lower, args };
      }

      if (Object.prototype.hasOwnProperty.call(CONSTANTS, lower)) {
        return { kind: "num", value: CONSTANTS[lower] };
      }

      varSet.add(tok.value);
      return { kind: "var", name: tok.value };
    }

    throw new Error(`Unexpected token in expression`);
  }

  try {
    if (tokens.length === 0) {
      return { ok: false, error: "Empty expression" };
    }
    const ast = parseAddSub(0);
    if (pos < tokens.length) {
      return { ok: false, error: "Unexpected trailing tokens in expression" };
    }
    return { ok: true, ast, vars: Array.from(varSet) };
  } catch (err) {
    return { ok: false, error: err instanceof Error ? err.message : String(err) };
  }
}

function evalAst(node: AstNode, vars: Record<string, number>): number {
  switch (node.kind) {
    case "num":
      return node.value;
    case "var": {
      if (Object.prototype.hasOwnProperty.call(vars, node.name)) {
        return vars[node.name];
      }
      const lower = node.name.toLowerCase();
      if (Object.prototype.hasOwnProperty.call(vars, lower)) {
        return vars[lower];
      }
      return NaN;
    }
    case "unary": {
      const val = evalAst(node.arg, vars);
      return node.op === "-" ? -val : val;
    }
    case "binary": {
      const l = evalAst(node.left, vars);
      const r = evalAst(node.right, vars);
      switch (node.op) {
        case "+":
          return l + r;
        case "-":
          return l - r;
        case "*":
          return l * r;
        case "/":
          return r === 0 ? NaN : l / r;
        case "^":
          return Math.pow(l, r);
      }
      break;
    }
    case "call": {
      const fn = FUNCTIONS[node.name];
      if (!fn) return NaN;
      const evaluated = node.args.map((a) => evalAst(a, vars));
      return fn(...evaluated);
    }
  }
}

export function compileMathExpr(expr: string): CompileMathResult {
  if (typeof expr !== "string") {
    return { ok: false, error: "Expression must be a string" };
  }
  const trimmed = expr.trim();
  if (!trimmed) {
    return { ok: false, error: "Expression is empty" };
  }
  if (trimmed.length > MAX_EXPR_LENGTH) {
    return { ok: false, error: `Expression exceeds maximum length (${MAX_EXPR_LENGTH})` };
  }
  const tokResult = tokenize(trimmed);
  if (!tokResult.ok) return tokResult;
  const parseResult = parseExpression(tokResult.tokens);
  if (!parseResult.ok) return parseResult;
  const { ast, vars } = parseResult;
  return {
    ok: true,
    astVars: vars,
    fn: (inputVars: Record<string, number>) => {
      try {
        return evalAst(ast, inputVars ?? {});
      } catch {
        return NaN;
      }
    },
  };
}

export function evaluateMathExpr(expr: string, vars: Record<string, number> = {}): number {
  const compiled = compileMathExpr(expr);
  if (!compiled.ok) return NaN;
  return compiled.fn(vars);
}
