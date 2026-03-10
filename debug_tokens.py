
import sys
import os
sys.path.append(os.path.abspath(os.path.join(os.path.dirname(__file__), 'src')))

from src.frontend.lexer.lexer import Lexer
from src.frontend.lexer.tokens import TokenType

def dump_tokens(file_path):
    with open(file_path, 'r') as f:
        code = f.read()
    
    lexer = Lexer(code)
    tokens = lexer.tokenize()
    for t in tokens:
        print(f"{t.line}:{t.column} {t.type} {repr(t.value)}")

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: python debug_tokens.py <file>")
    else:
        dump_tokens(sys.argv[1])
