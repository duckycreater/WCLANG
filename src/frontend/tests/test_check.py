import os
import sys
import unittest

BASE = os.path.dirname(os.path.dirname(__file__))
LEXER_DIR = os.path.join(BASE, "lexer")
PARSER_DIR = os.path.join(BASE, "parser")
sys.path.append(LEXER_DIR)
sys.path.append(PARSER_DIR)
sys.path.append(os.path.join(BASE, "semantic"))

from lexer import Lexer
import parser as p
from type_checker import TypeChecker
import ast_nodes as d


class CheckTests(unittest.TestCase):
    def to_d(self, prog: p.Program) -> d.Program:
        # Minimal conversion: only FuncDecl + Return of IntLiteral
        def convert_expr(e):
            if isinstance(e, p.Literal) and isinstance(e.value, int):
                return d.IntLiteral(value=e.value)
            if isinstance(e, p.BinaryOp):
                return d.BinaryOp(convert_expr(e.left), e.op, convert_expr(e.right))
            raise RuntimeError("unsupported")
        def convert_stmt(s):
            if isinstance(s, p.ReturnStmt):
                return d.ReturnStmt(value=convert_expr(s.value))
            if isinstance(s, p.FuncDecl):
                return d.FuncDecl(exported=bool(s.exported), name=s.name, params=[], return_type=s.return_type, body=d.Block(statements=[convert_stmt(st) for st in s.body.statements]))
            return d.ExprStmt(expr=d.IntLiteral(0))
        return d.Program(statements=[convert_stmt(s) for s in prog.statements if s is not None])

    def test_check_add_wc(self):
        project_root = os.path.dirname(os.path.dirname(BASE))
        example = os.path.join(project_root, "examples", "add.wc")
        with open(example, "r", encoding="utf-8") as f:
            code = f.read()
        tokens = Lexer(code).tokenize()
        parser = p.Parser(tokens)
        prog = parser.parse()
        dprog = self.to_d(prog)
        checker = TypeChecker()
        checker.check(dprog)


if __name__ == "__main__":
    unittest.main()
