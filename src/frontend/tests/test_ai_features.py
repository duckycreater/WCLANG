import os
import sys
import unittest

BASE = os.path.dirname(os.path.dirname(__file__))
LEXER_DIR = os.path.join(BASE, "lexer")
PARSER_DIR = os.path.join(BASE, "parser")
sys.path.append(LEXER_DIR)
sys.path.append(PARSER_DIR)

from lexer import Lexer
from tokens import TokenType
import parser as p

class AIFeatureTests(unittest.TestCase):
    def test_lexer_tensor_keywords(self):
        code = 'let t = tensor [1, 2]; let res = A @ B'
        tokens = Lexer(code).tokenize()
        
        # Verify TENSOR keyword
        t_tensor = next((t for t in tokens if t.type == TokenType.TENSOR), None)
        self.assertIsNotNone(t_tensor)
        
        # Verify AT operator
        t_at = next((t for t in tokens if t.type == TokenType.AT), None)
        self.assertIsNotNone(t_at)

    def test_parser_tensor_literal(self):
        code = 'let t = tensor [1.0, 2.0, 3.0]'
        tokens = Lexer(code).tokenize()
        parser = p.Parser(tokens)
        prog = parser.parse()
        
        stmt = prog.statements[0]
        self.assertIsInstance(stmt, p.VarDecl)
        self.assertIsInstance(stmt.value, p.TensorLiteral)
        self.assertIsInstance(stmt.value.value, p.ArrayLiteral)
        self.assertEqual(len(stmt.value.value.elements), 3)

    def test_parser_matrix_mul(self):
        code = 'let res = A @ B'
        tokens = Lexer(code).tokenize()
        parser = p.Parser(tokens)
        prog = parser.parse()
        
        stmt = prog.statements[0]
        self.assertIsInstance(stmt.value, p.BinaryOp)
        self.assertEqual(stmt.value.op, "@")

if __name__ == "__main__":
    unittest.main()
