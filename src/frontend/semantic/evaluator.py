# evaluator.py - WC Programming Language v1.0
# Simple AST Interpreter for Compile-time Evaluation (CTFE)

from ..parser.ast_nodes import *

class Evaluator:
    def evaluate(self, node: ASTNode) -> Any:
        method_name = f"eval_{type(node).__name__}"
        method = getattr(self, method_name, self.eval_error)
        return method(node)

    def eval_error(self, node: ASTNode):
        raise ValueError(f"CTFE: Unsupported node type {type(node).__name__}")

    def eval_IntLiteral(self, node: IntLiteral): return node.value
    def eval_FloatLiteral(self, node: FloatLiteral): return node.value
    def eval_StringLiteral(self, node: StringLiteral): return node.value
    def eval_BoolLiteral(self, node: BoolLiteral): return node.value
    def eval_NullLiteral(self, node: NullLiteral): return None

    def eval_BinaryOp(self, node: BinaryOp):
        left = self.evaluate(node.left)
        right = self.evaluate(node.right)
        op = node.op

        if op == "+": return left + right
        if op == "-": return left - right
        if op == "*": return left * right
        if op == "/": return left / right # float div?
        if op == "%": return left % right
        if op == "==": return left == right
        if op == "!=": return left != right
        if op == "<": return left < right
        if op == "<=": return left <= right
        if op == ">": return left > right
        if op == ">=": return left >= right
        if op == "&&": return left and right
        if op == "||": return left or right
        
        raise ValueError(f"CTFE: Unknown binary op {op}")

    def eval_UnaryOp(self, node: UnaryOp):
        val = self.evaluate(node.operand)
        if node.op == "-": return -val
        if node.op == "!": return not val
        raise ValueError(f"CTFE: Unknown unary op {node.op}")

    def eval_Block(self, node: Block):
        last_val = None
        for stmt in node.statements:
            last_val = self.evaluate(stmt)
        return last_val
    
    def eval_ExprStmt(self, node: ExprStmt):
        return self.evaluate(node.expr)

    # TODO: Support variables (local to comptime block)? 
    # For now, only pure expressions.
