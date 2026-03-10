# lexer.py - WC Programming Language v1.0 - Final Version (December 02, 2025)

import re
from src.frontend.lexer.tokens import TokenType, Token

class Lexer:
    KEYWORDS = {
        # Basic declarations
        "let": TokenType.LET, "var": TokenType.VAR, "const": TokenType.CONST,
        "func": TokenType.FUNC, "return": TokenType.RETURN,
        "if": TokenType.IF, "else": TokenType.ELSE,
        "for": TokenType.FOR, "in": TokenType.IN, "while": TokenType.WHILE,
        "class": TokenType.CLASS, "struct": TokenType.STRUCT,
        "extends": TokenType.EXTENDS, "override": TokenType.OVERRIDE,
        "this": TokenType.THIS, "super": TokenType.SUPER,
        "try": TokenType.TRY, "catch": TokenType.CATCH, "throw": TokenType.THROW, "finally": TokenType.FINALLY,
        "import": TokenType.IMPORT, "from": TokenType.FROM,
        "as": TokenType.AS, "export": TokenType.EXPORT,
        "true": TokenType.TRUE, "false": TokenType.FALSE, "null": TokenType.NULL,
        "new": TokenType.NEW,
        
        # Memory & Safety
        "unsafe": TokenType.UNSAFE, "owned": TokenType.OWNED,
        "borrow": TokenType.BORROW, "mut": TokenType.MUT,
        "move": TokenType.MOVE, "defer": TokenType.DEFER, "drop": TokenType.DROP,
        
        # Performance
        "inline": TokenType.INLINE, "noinline": TokenType.NOINLINE,
        "comptime": TokenType.COMPTIME, "noalloc": TokenType.NOALLOC, "pure": TokenType.PURE,
        
        # Type System
        "enum": TokenType.ENUM, "match": TokenType.MATCH, "case": TokenType.CASE,
        "type": TokenType.TYPE, "dynamic": TokenType.DYNAMIC, "any": TokenType.ANY,
        "where": TokenType.WHERE, "is": TokenType.IS, "typeof": TokenType.TYPEOF,
        
        # Metaprogramming
        "macro": TokenType.MACRO, "derive": TokenType.DERIVE,
        "trait": TokenType.TRAIT, "impl": TokenType.IMPL,
        
        # Web & Reactive
        "tensor": TokenType.TENSOR, "server": TokenType.SERVER, "html": TokenType.HTML,
        "component": TokenType.COMPONENT, "route": TokenType.ROUTE,
        "signal": TokenType.SIGNAL, "effect": TokenType.EFFECT,
        "async": TokenType.ASYNC, "await": TokenType.AWAIT, "spawn": TokenType.SPAWN,
        
        # Security
        "sandbox": TokenType.SANDBOX, "capability": TokenType.CAPABILITY,
        
        # Module System
        "module": TokenType.MODULE, "use": TokenType.USE,
        "macro": TokenType.MACRO,
        "capability": TokenType.CAPABILITY,
        "html": TokenType.HTML,
        "typeof": TokenType.TYPEOF,
    }

    TOKEN_SPECIFICATION = [
        ("COMMENT",   r"//.*|#.*"),
        # Full escape support + interpolation \(...\ ) is kept as literal text (parser sẽ handle sau)
        ("STRING",    r'"(?:[^"\\]|\\.)*"'),
        # Float: hỗ trợ 123.456, .456, 123., 1e10, 3.14e-5, 1.2e+10, .5e7
        ("FLOAT",     r"\d*\.\d+(?:[eE][+-]?\d+)?|\d+\.\d*(?:[eE][+-]?\d+)?|\d+[eE][+-]?\d+"),
        # Int: hỗ trợ underscore separator (1_000_000, 10_000)
        ("INT",       r"\d+(?:_\d+)*"),

        # Compound assignments & arrows (phải đứng trước các token đơn lẻ)
        ("PLUS_ASSIGN",   r"\+="),
        ("MINUS_ASSIGN",  r"-="),
        ("MUL_ASSIGN",    r"\*="),
        ("DIV_ASSIGN",    r"/="),
        ("ARROW",         r"->"),
        ("FAT_ARROW",     r"=>"),

        ("EQ",   r"=="), ("NEQ", r"!="), ("LTE", r"<="), ("GTE", r">="),
        ("AND",  r"&&"), ("OR",  r"\|\|"), ("AMPERSAND", r"&"),

        ("OPTIONAL", r"\?\."), ("ELVIS", r"\?:"), ("RANGE", r"\.\."),

        ("PLUS", r"\+"), ("MINUS", r"-"), ("MUL", r"\*"), ("DIV", r"/"), ("MOD", r"%"),
        ("PIPE", r"\|>"),
        ("AT", r"@"),
        ("ASSIGN", r"="), ("LT", r"<"), ("GT", r">"),
        ("NOT", r"!"),           # ! cho cả logical not và force unwrap
        ("TERNARY", r"\?"), ("DOUBLE_COLON", r"::"), ("COLON", r":"),

        ("LPAREN",    r"\("), ("RPAREN",   r"\)"),
        ("LBRACE",    r"\{"),
        ("RBRACE",    r"\}"),
        ("LBRACKET",  r"\["), ("RBRACKET", r"\]"),
        ("COMMA",     r","), ("DOT",      r"\."), ("SEMICOLON", r";"),

        ("IDENT",     r"[A-Za-z_][A-Za-z0-9_]*"),

        ("SKIP",      r"[ \t\r]+"),
        ("NEWLINE",   r"\r?\n|\r"),
    ]

    def __init__(self, code: str):
        self.code = code
        self.line = 1
        self.column = 1
        self.tokens = []
        self.token_regex = [(name, re.compile(pattern)) for name, pattern in self.TOKEN_SPECIFICATION]

    def tokenize(self):
        pos = 0
        while pos < len(self.code):
            match = None
            for tok_type, regex in self.token_regex:
                match = regex.match(self.code, pos)
                if match:
                    text = match.group(0)
                    if tok_type not in ("SKIP", "COMMENT", "NEWLINE"):
                        if tok_type == "IDENT" and text in self.KEYWORDS:
                            token_type = self.KEYWORDS[text]
                        else:
                            token_type = TokenType[tok_type]
                        self.tokens.append(Token(token_type, text, self.line, self.column))

                    # Cập nhật line/column chính xác
                    if tok_type == "NEWLINE":
                        self.line += 1
                        self.column = 1
                    else:
                        self.column += len(text)

                    pos = match.end()
                    break

            if not match:
                raise SyntaxError(
                    f"Illegal character '{self.code[pos]}' at line {self.line}, column {self.column}"
                )

        self.tokens.append(Token(TokenType.EOF, None, self.line, self.column))
        return self.tokens


# ===================================================================
# Test nhanh (chạy file trực tiếp sẽ in ra tokens của một chương trình WC đầy đủ)
# ===================================================================
if __name__ == "__main__":
    test_code = r"""
    import math as m
    from io import print

    const PI = 3.14159_26535

    class Person extends Object {
        name: string
        age: int

        func init(name: string, age: int) {
            this.name = name
            this.age = age
        }

        override func toString() -> string {
            return "Person(\\(this.name), \\(this.age))"
        }
    }

    let user: Person? = Person("Duc", 30)
    print(user?.name ?: "Anonymous")
    print(user!.age)

    let result = try {
        100 / 0
    } catch (e) {
        "Division by zero"
    }

    let numbers = [1, 2, 3, 4, 5]
    for n in numbers {
        if n % 2 == 0 {
            print("\(n) is even")
        }
    }

    let square = (x: int) => x * x
    print(square(8))
    """

    lexer = Lexer(test_code)
    tokens = lexer.tokenize()
    for t in tokens:
        print(t)
