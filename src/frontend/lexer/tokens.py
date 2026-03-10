from enum import Enum, auto

class TokenType(Enum):
    # === Basic Declarations ===
    LET = auto()
    VAR = auto()
    CONST = auto()
    FUNC = auto()
    RETURN = auto()
    IF = auto()
    ELSE = auto()
    FOR = auto()
    IN = auto()
    WHILE = auto()
    CLASS = auto()
    STRUCT = auto()
    EXTENDS = auto()
    OVERRIDE = auto()
    THIS = auto()
    SUPER = auto()
    TRY = auto()
    CATCH = auto()
    THROW = auto()
    FINALLY = auto()
    IMPORT = auto()
    FROM = auto()
    AS = auto()
    EXPORT = auto()
    TRUE = auto()
    FALSE = auto()
    NULL = auto()
    NEW = auto()
    
    # === Memory & Safety ===
    UNSAFE = auto()      # unsafe blocks
    OWNED = auto()       # ownership marker
    BORROW = auto()      # &x borrowing
    MUT = auto()         # mutable borrow &mut
    MOVE = auto()        # explicit move
    DEFER = auto()       # RAII / defer cleanup
    DROP = auto()        # explicit destructor call
    
    # === Performance ===
    INLINE = auto()      # @inline
    NOINLINE = auto()    # @noinline
    COMPTIME = auto()    # compile-time evaluation
    NOALLOC = auto()     # @no_alloc
    PURE = auto()        # pure function (no side effects)
    
    # === Type System ===
    ENUM = auto()        # Algebraic Data Types
    MATCH = auto()       # Pattern matching
    CASE = auto()        # Match case
    TYPE = auto()        # Type alias
    DYNAMIC = auto()     # dynamic typing
    ANY = auto()         # any type
    WHERE = auto()       # Generic constraints
    IS = auto()          # Type checking
    TYPEOF = auto()      # Runtime type info
    
    # === Metaprogramming ===
    MACRO = auto()       # macro definition
    
    # === Traits ===
    TRAIT = auto()
    IMPL = auto()
    DERIVE = auto()      # @derive
    ATTRIBUTE = auto()   # @ prefix
    
    # === Web & Reactive ===
    TENSOR = auto()
    SERVER = auto()
    HTML = auto()
    COMPONENT = auto()
    ROUTE = auto()
    SIGNAL = auto()      # Reactive signal
    EFFECT = auto()      # Reactive effect
    ASYNC = auto()       # async function
    AWAIT = auto()       # await expression
    SPAWN = auto()       # spawn task
    
    # === Security ===
    SANDBOX = auto()     # sandboxed execution
    CAPABILITY = auto()  # capability-based access
    
    # === Operators ===
    AT = auto()          # @ for matrix mul / attributes
    PIPE = auto()        # |> pipe operator
    AMPERSAND = auto()   # & borrow
    
    # === Identifiers & Literals ===
    IDENT = auto()
    INT = auto()
    FLOAT = auto()
    STRING = auto()
    
    # === Arithmetic ===
    PLUS = auto()
    MINUS = auto()
    MUL = auto()
    DIV = auto()
    MOD = auto()
    PLUS_ASSIGN = auto()
    MINUS_ASSIGN = auto()
    MUL_ASSIGN = auto()
    DIV_ASSIGN = auto()
    
    # === Comparison ===
    EQ = auto()
    NEQ = auto()
    LT = auto()
    LTE = auto()
    GT = auto()
    GTE = auto()
    
    # === Logic ===
    AND = auto()
    OR = auto()
    NOT = auto()
    
    # === Arrows ===
    ARROW = auto()       # ->
    FAT_ARROW = auto()   # =>
    
    # === Assignment & Misc ===
    ASSIGN = auto()
    TERNARY = auto()
    COLON = auto()
    OPTIONAL = auto()    # ?
    ELVIS = auto()       # ?:
    RANGE = auto()       # ..
    DOUBLE_COLON = auto() # :: for module paths
    
    # === Module System ===
    MODULE = auto()
    USE = auto()
    
    # === Delimiters ===
    
    # === Delimiters ===
    LPAREN = auto()
    RPAREN = auto()
    LBRACE = auto()
    RBRACE = auto()
    LBRACKET = auto()
    RBRACKET = auto()
    COMMA = auto()
    DOT = auto()
    SEMICOLON = auto()
    EOF = auto()

class Token:
    def __init__(self, type_, value=None, line=1, column=1):
        self.type = type_
        self.value = value
        self.line = line
        self.column = column

    def __repr__(self):
        if self.value is None:
            return f"Token({self.type.name}, line={self.line}, col={self.column})"
        return f"Token({self.type.name}, {self.value!r}, line={self.line}, col={self.column})"
