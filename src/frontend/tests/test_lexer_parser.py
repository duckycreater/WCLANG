import os
import sys
import unittest

BASE = os.path.dirname(os.path.dirname(__file__))
LEXER_DIR = os.path.join(BASE, "lexer")
PARSER_DIR = os.path.join(BASE, "parser")
sys.path.append(LEXER_DIR)
sys.path.append(PARSER_DIR)

from lexer import Lexer
import parser as p


class FrontendTests(unittest.TestCase):
    def test_lexer_tokens_basic(self):
        code = 'func main() -> int { return 2 + 3 }'
        tokens = Lexer(code).tokenize()
        self.assertGreater(len(tokens), 0)
        self.assertEqual(tokens[-1].type.name, "EOF")

    def test_parser_parse_add_wc(self):
        project_root = os.path.dirname(os.path.dirname(BASE))
        example = os.path.join(project_root, "examples", "add.wc")
        with open(example, "r", encoding="utf-8") as f:
            code = f.read()
        tokens = Lexer(code).tokenize()
        parser = p.Parser(tokens)
        prog = parser.parse()
        self.assertIsInstance(prog, p.Program)
        self.assertGreater(len(prog.statements), 0)
        f = next(s for s in prog.statements if isinstance(s, p.FuncDecl))
        self.assertEqual(f.name, "main")


if __name__ == "__main__":
    unittest.main()
