# WCLANG Diagnostic System
# Rich error messages with source location and suggestions

from dataclasses import dataclass
from typing import Optional, List
from enum import Enum

class DiagnosticSeverity(Enum):
    ERROR = "error"
    WARNING = "warning"
    INFO = "info"
    HINT = "hint"

@dataclass
class SourceLocation:
    line: int
    column: int
    file: str = "<stdin>"
    
    def __str__(self):
        return f"{self.file}:{self.line}:{self.column}"

@dataclass
class Diagnostic:
    severity: DiagnosticSeverity
    message: str
    location: Optional[SourceLocation] = None
    code: Optional[str] = None
    suggestion: Optional[str] = None
    related: List["Diagnostic"] = None
    
    def __post_init__(self):
        if self.related is None:
            self.related = []
    
    def format(self) -> str:
        lines = []
        
        # Location and severity
        loc_str = str(self.location) if self.location else "<unknown>"
        code_str = f"[{self.code}]" if self.code else ""
        lines.append(f"{self.severity.value}{code_str}: {self.message}")
        lines.append(f"  --> {loc_str}")
        
        # Suggestion
        if self.suggestion:
            lines.append(f"help: {self.suggestion}")
        
        # Related notes
        for r in self.related:
            lines.append(f"note: {r.message}")
        
        return "\n".join(lines)

class DiagnosticReporter:
    def __init__(self):
        self.diagnostics: List[Diagnostic] = []
    
    def error(self, message: str, location: SourceLocation = None, 
              code: str = None, suggestion: str = None) -> Diagnostic:
        d = Diagnostic(DiagnosticSeverity.ERROR, message, location, code, suggestion)
        self.diagnostics.append(d)
        return d
    
    def warning(self, message: str, location: SourceLocation = None,
                code: str = None, suggestion: str = None) -> Diagnostic:
        d = Diagnostic(DiagnosticSeverity.WARNING, message, location, code, suggestion)
        self.diagnostics.append(d)
        return d
    
    def has_errors(self) -> bool:
        return any(d.severity == DiagnosticSeverity.ERROR for d in self.diagnostics)
    
    def print_all(self):
        for d in self.diagnostics:
            print(d.format())
            print()
    
    def clear(self):
        self.diagnostics = []

# Convenience function to create location from AST node
def loc_from_node(node, file: str = "<stdin>") -> SourceLocation:
    return SourceLocation(
        line=getattr(node, 'line', 0),
        column=getattr(node, 'column', 0),
        file=file
    )
