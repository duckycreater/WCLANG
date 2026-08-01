# WClang Language Specification v4.0

> **Mục đích:** Tài liệu tham khảo chính thức về ngữ pháp, tính năng, và kiến trúc của ngôn ngữ lập trình WClang.
> **Phiên bản:** 4.0 | **Ngày:** May 2026 | **Tác giả:** Nguyen Minh Duc
> **Version từ Cargo.toml:** 0.5.0

---

## Table of Contents

1. [Triết lý và Mục tiêu](#1-triết-lý-và-mục-tiêu)
2. [Từ vựng và Token](#2-từ-vựng-và-token)
3. [Kiểu dữ liệu](#3-kiểu-dữ-liệu)
4. [Biến và Hằng số](#4-biến-và-hằng-số)
5. [Hàm](#5-hàm)
6. [Lớp và Đối tượng](#6-lớp-và-đối-tượng)
7. [Enum và Pattern Matching](#7-enum-và-pattern-matching)
8. [Trait và Generics](#8-trait-và-generics)
9. [Cấu trúc điều khiển](#9-cấu-trúc-điều-khiển)
10. [Xử lý lỗi](#10-xử-lý-lỗi)
11. [Quản lý bộ nhớ](#11-quản-lý-bộ-nhớ)
12. [Lập trình bất đồng bộ](#12-lập-trình-bất-đồng-bộ)
13. [Toán tử đặc biệt](#13-toán-tử-đặc-biệt)
14. [Tensor và AI](#14-tensor-và-ai)
15. [Thị giác máy tính](#15-thị-giác-máy-tính)
16. [Web Server DSL](#16-web-server-dsl)
17. [Reactive UI](#17-reactive-ui)
18. [Module và Import](#18-module-và-import)
19. [Tính năng nâng cao](#19-tính-năng-nâng-cao)
20. [Bảo mật Sandbox](#20-bảo-mật-sandbox)
21. [Thuộc tính hiệu năng](#21-thuộc-tính-hiệu-năng)

---

## 1. Triết lý và Mục tiêu

WClang là ngôn ngữ lập trình **đa mô hình (multi-paradigm)** được xây dựng hoàn toàn bằng Rust, kết hợp 7 lĩnh vực trong một ngôn ngữ duy nhất. Phiên bản hiện tại: **Cargo.toml v0.5.0** / **Language Spec v4.0**.

```
┌────────────────────────────────────────────────────────────┐
│                  WClang — 7 Trụ cột                        │
├────────────────────────────────────────────────────────────┤
│  1. 🖥️  Systems Programming   (Ownership, Borrowing, Unsafe)│
│  2. 🧠  Tensor Math & AI      (Native tensors, matrix @)   │
│  3. 📷  Computer Vision        (Native image/wecam)          │
│  4. 🌐  Web Server DSL        (HTTP routes in language)    │
│  5. 📊  Data Science          (CSV/DataFrame/JSON)          │
│  6. 🔄  Functional Programming  (Pipe |>, closures, match)  │
│  7. ⚛️  Reactive UI           (Signals, Effects, HTML DSL) │
└────────────────────────────────────────────────────────────┘
```

**Ba nguyên tắc nền tảng:**

1. **An toàn bộ nhớ có thể chứng minh** — Borrow checker phát hiện lỗi tại compile-time, EMSE sinh safety certificate
2. **Zero-dependency standard library** — 150+ built-in functions chạy native trên Rust, không cần Python/OpenCV/NumPy
3. **Polyglot compilation** — Biên dịch sang nhiều target: Interpreter, JVM (Java), C, LLVM (WIP), WASM (WIP)

---

## 2. Từ vựng và Token

### 2.1 Từ khóa

| Nhóm | Từ khóa |
|-------|----------|
| **Biến** | `let`, `var`, `const` |
| **Hàm** | `func`, `fn` |
| **Kiểu dữ liệu** | `int`, `float`, `string`, `bool`, `char`, `void`, `any`, `dynamic`, `type` |
| **OOP** | `class`, `struct`, `extends`, `implements`, `interface`, `override`, `this`, `super`, `new`, `public`, `private`, `protected` |
| **Enum** | `enum`, `match`, `case` |
| **Trait** | `trait`, `impl`, `derive` |
| **Lưu trữ** | `unsafe`, `volatile`, `owned`, `borrow`, `mut`, `move`, `defer`, `drop` |
| **Điều khiển** | `if`, `else`, `while`, `for`, `in`, `break`, `continue`, `return` |
| **Xử lý lỗi** | `try`, `catch`, `throw`, `finally` |
| **Bất đồng bộ** | `async`, `await`, `spawn` |
| **Module** | `import`, `from`, `as`, `use`, `export`, `module` |
| **Meta** | `macro`, `attribute` |
| **Web** | `server`, `route`, `html`, `component` |
| **Reactive** | `signal`, `effect` |
| **Performance** | `inline`, `noinline`, `comptime`, `noalloc`, `pure` |
| **Security** | `sandbox`, `capability` |
| **Special** | `tensor`, `typeof`, `is`, `where`, `as` |
| **Literal** | `true`, `false`, `null` |

### 2.2 Toán tử

| Loại | Toán tử | Mô tả |
|------|----------|--------|
| **Số học** | `+`, `-`, `*`, `/`, `%` | Cộng, trừ, nhân, chia, dư |
| **So sánh** | `==`, `!=`, `<`, `<=`, `>`, `>=` | Bằng, khác, nhỏ hơn, lớn hơn |
| **Logic** | `&&`, `\|\|`, `!` | VÀ, HOẶC, PHỦ ĐỊNH |
| **Gán** | `=`, `+=`, `-=`, `*=`, `/=` | Gán, gán cộng/trừ/nhân/chia |
| **Bitwise** | `&`, `\|`, `^`, `~`, `<<`, `>>` | AND, OR, XOR, NOT, SHIFT |
| **Đặc biệt** | `@` | Nhân ma trận (tensor) |
| **Pipe** | `\|>` | Truyền kết quả sang hàm tiếp theo |
| **Range** | `..`, `...` | Range exclusive/inclusive |
| **Reference** | `&`, `&mut` | Borrow immutable/mutable |
| **Dereference** | `*` | Dereference con trỏ |
| **Optional** | `?.` | Optional chaining |
| **Elvis** | `?:` | Elvis operator |
| **Arrow** | `->`, `=>` | Return type, pattern match arm |
| **Namespace** | `::` | Truy cập namespace |
| **Ternary** | `? :` | Toán tử ba ngôi |
| **Cast** | `as` | Ép kiểu |

### 2.3 Dấu phân cách

| Ký tự | Mô tả |
|--------|--------|
| `( )` | Dấu ngoặc tròn — biểu thức, tham số |
| `{ }` | Dấu ngoặc nhọn — khối code |
| `[ ]` | Dấu ngoặc vuông — mảng, chỉ mục |
| `,` | Phân cách phần tử |
| `.` | Truy cập thuộc tính/phương thức |
| `:` | Type annotation, label |
| `;` | Kết thúc câu lệnh |
| `" "` hoặc `' '` | Chuỗi ký tự |

---

## 3. Kiểu dữ liệu

### 3.1 Kiểu nguyên thủy

```wclang
let a: int   = 42;        // Số nguyên 64-bit có dấu
let b: float = 3.14;      // Số thực 64-bit
let c: string = "WClang"; // Chuỗi UTF-8
let d: bool   = true;      // Boolean
let e: char   = 'A';       // Ký tự Unicode
let f: null   = null;      // Giá trị null
let g: void   = ();        // Kiểu unit/rỗng
let h: never  = !;        // Kiểu never (không bao giờ return)
```

### 3.2 Kiểu tùy chọn (Optional)

```wclang
let opt: int? = null;     // Optional int
let opt2: string? = "hello";

fn find_user(id: int) -> User? {
    // Trả về User hoặc null
}
```

### 3.3 Mảng và Slice

```wclang
let arr: [int; 5]  = [1, 2, 3, 4, 5];  // Mảng cố định 5 phần tử
let dyn: [int]      = [1, 2, 3];         // Mảng động
let slice: [int]    = arr[1:3];           // Slice từ index 1 đến 2
let first: int      = arr[0];             // Truy cập phần tử
```

### 3.4 Tuple

```wclang
let t: (int, string, bool) = (42, "hello", true);
let (x, y, z) = t;             // Destructuring
let first = t[0];               // Truy cập theo chỉ mục
```

### 3.5 Con trỏ và Reference

```wclang
let ptr: *int    = @value;     // Con trỏ raw
let ref: &int    = &value;     // Immutable borrow
let mut_ref: &mut int = &mut value;  // Mutable borrow
```

### 3.6 Hàm (Function Types)

```wclang
let callback: fn(int, int) -> int = |x, y| x + y;
let consumer: fn(string) -> void = |s| print(s);
```

### 3.7 Kiểu Generic

```wclang
let list: Vec<T>      = vec![1, 2, 3];
let dict: Map<K, V>   = {};
let opt: Option<T>    = Some(value);
let result: Result<T, E> = Ok(value);
```

### 3.8 Kiểu động

```wclang
let any_val: any  = 42;        // Bất kỳ giá trị nào
let dyn_val: dynamic = get_value();  // Kiểu động
```

---

## 4. Biến và Hằng số

### 4.1 Khai báo biến

```wclang
// Immutable — không thể gán lại sau khi khởi tạo
let x = 10;
let name = "WClang";
let pi: float = 3.14159;

// Mutable — có thể gán lại
var counter = 0;
counter = counter + 1;

// Với type annotation
let count: int = 42;
let name: string = "WClang";
let items: [int] = [1, 2, 3];

// Multi-binding
let (a, b) = (1, 2);
let [first, ...rest] = [1, 2, 3, 4];  // first=1, rest=[2,3,4]
```

### 4.2 Hằng số (Compile-time)

```wclang
const MAX_SIZE = 1024;
const PI = 3.14159265359;
const VERSION = "4.0";
const CONFIG = { "host": "localhost", "port": 8080 };
```

### 4.3 Quy tắc đặt tên

```wclang
// Variables: camelCase hoặc snake_case
let userName = "Alice";        // ✅
let user_name = "Bob";          // ✅

// Constants: SCREAMING_SNAKE_CASE
const MAX_BUFFER_SIZE = 1024;   // ✅
const API_KEY = "abc123";       // ✅

// Classes: PascalCase
class UserAccount { }           // ✅
class DataProcessor { }         // ✅

// Traits: PascalCase
trait Serializable { }          // ✅
trait Drawable { }              // ✅
```

---

## 5. Hàm

### 5.1 Khai báo hàm

```wclang
// Hàm không có return type (trả về unit)
fn greet(name: string) {
    print("Hello, " + name + "!");
}

// Hàm có return type
fn add(a: int, b: int) -> int {
    return a + b;
}

// Hàm có thể trả về sớm (implicit return)
fn square(x: int) -> int {
    x * x  // implicit return
}

// Hàm không tham số
fn get_value() -> int {
    return 42;
}

// Hàm với tham số mặc định
fn connect(url: string, timeout: int = 5000) {
    // timeout mặc định là 5000ms
}
```

### 5.2 Hàm Generic

```wclang
fn swap<T>(a: T, b: T) -> (T, T) {
    return (b, a);
}

let (x, y) = swap(1, 2);              // x=2, y=1
let (a, b) = swap("hello", "world");  // a="world", b="hello"

// Generic với constraint
fn max<T: Comparable>(a: T, b: T) -> T {
    if a > b { a } else { b }
}

// Multi-generic
fn map<K, V>(dict: Map<K, V>, key: K) -> V? {
    return dict[key];
}
```

### 5.3 Closures (Hàm ẩn danh)

```wclang
// Closure đơn giản
let double = |x: int| x * 2;
print(double(5));  // 10

// Closure nhiều tham số
let add = |a: int, b: int| -> int { a + b };

// Closure không tham số
let get_random = || math_random();

// Closure với closure body
let filter_even = |nums: [int]| -> [int] {
    let result: [int] = [];
    for n in nums {
        if n % 2 == 0 {
            push(result, n);
        }
    }
    result
};

// Higher-order function
fn apply_twice(f: fn(int) -> int, x: int) -> int {
    return f(f(x));
}
let result = apply_twice(|x| x + 1, 5);  // 7
```

### 5.4 Recursion

```wclang
fn factorial(n: int) -> int {
    if n <= 1 {
        return 1;
    }
    return n * factorial(n - 1);
}

fn fibonacci(n: int) -> int {
    if n <= 1 {
        return n;
    }
    return fibonacci(n - 1) + fibonacci(n - 2);
}

fn binary_search(arr: [int], target: int, low: int, high: int) -> int {
    if low > high {
        return -1;
    }
    let mid = (low + high) / 2;
    if arr[mid] == target {
        return mid;
    }
    if arr[mid] > target {
        return binary_search(arr, target, low, mid - 1);
    }
    return binary_search(arr, target, mid + 1, high);
}
```

### 5.5 Variadic Arguments

```wclang
fn sum(...nums: [int]) -> int {
    let total = 0;
    for n in nums {
        total = total + n;
    }
    return total;
}
print(sum(1, 2, 3, 4, 5));  // 15
```

---

## 6. Lớp và Đối tượng

### 6.1 Định nghĩa lớp

```wclang
class Point {
    // Fields — có thể mutable hoặc immutable
    let x: float;
    let y: float;
    let mut label: string;

    // Constructor — dùng init
    init(x: float, y: float, label: string = "origin") {
        self.x = x;
        self.y = y;
        self.label = label;
    }

    // Method — tham số đầu tiên là self
    fn distance_to(self, other: Point) -> float {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        return math_sqrt(dx * dx + dy * dy);
    }

    // Method với return type
    fn to_string(self) -> string {
        return self.label + ": (" + to_string(self.x) + ", " + to_string(self.y) + ")";
    }

    // Static method
    static fn origin() -> Point {
        return Point(0.0, 0.0, "O");
    }
}
```

### 6.2 Tạo đối tượng và sử dụng

```wclang
fn main() {
    let p1 = Point(3.0, 4.0);
    let p2 = Point(0.0, 0.0);

    // Truy cập field
    print(p1.x);  // 3.0
    print(p1.y);  // 4.0

    // Gọi method
    let dist = p1.distance_to(p2);
    print(dist);   // 5.0

    // Gọi static method
    let p3 = Point.origin();

    // Thay đổi mutable field
    p1.label = "A";
}
```

### 6.3 Kế thừa

```wclang
class Animal {
    let name: string;
    let mut energy: int;

    init(name: string) {
        self.name = name;
        self.energy = 100;
    }

    fn speak(self) {
        print(self.name + " makes a sound");
    }

    fn eat(self, amount: int) {
        self.energy = self.energy + amount;
    }
}

class Dog < Animal {
    let breed: string;

    init(name: string, breed: string) {
        super.init(name);           // Gọi constructor của lớp cha
        self.breed = breed;
    }

    // Override method
    override fn speak(self) {
        print(self.name + " says: Woof!");
    }

    fn fetch(self) {
        print(self.name + " fetches the ball");
        self.energy = self.energy - 10;
    }
}

class Cat < Animal {
    init(name: string) {
        super.init(name);
    }

    override fn speak(self) {
        print(self.name + " says: Meow!");
    }
}
```

### 6.4 Sử dụng kế thừa

```wclang
fn main() {
    let dog = Dog("Buddy", "Golden Retriever");
    let cat = Cat("Whiskers");

    dog.speak();    // "Buddy says: Woof!"
    cat.speak();    // "Whiskers says: Meow!"

    dog.fetch();    // Polymorphism
    dog.eat(20);

    // Mảng chứa nhiều loại
    let animals: [Animal] = [dog, cat];
    for animal in animals {
        animal.speak();  // Mỗi con vật nói theo cách của nó
    }
}
```

### 6.5 Visibility modifiers

```wclang
class BankAccount {
    public let account_id: string;
    private let mut balance: float;
    protected let owner: string;

    init(account_id: string, owner: string) {
        self.account_id = account_id;
        self.owner = owner;
        self.balance = 0.0;
    }

    public fn deposit(self, amount: float) {
        if amount > 0.0 {
            self.balance = self.balance + amount;
        }
    }

    public fn withdraw(self, amount: float) -> bool {
        if amount <= self.balance {
            self.balance = self.balance - amount;
            return true;
        }
        return false;
    }

    public fn get_balance(self) -> float {
        return self.balance;
    }
}
```

---

## 7. Enum và Pattern Matching

### 7.1 Định nghĩa Enum

```wclang
// Enum không có dữ liệu
enum Color {
    Red,
    Green,
    Blue,
    Yellow,
}

// Enum có dữ liệu đi kèm
enum Message {
    Quit,                          // Unit variant
    Move { x: int, y: int },      // Struct-like variant
    Write(string),                  // Tuple variant
    ChangeColor(int, int, int),    // Tuple variant với 3 ints
    Custom { name: string, value: int },
}

// Enum generic
enum Result<T, E> {
    Ok(T),
    Err(E),
}

enum Optional<T> {
    Some(T),
    None,
}
```

### 7.2 Pattern Matching cơ bản

```wclang
fn describe_color(color: Color) -> string {
    return match color {
        Red   => "Màu đỏ",
        Green => "Màu xanh lá",
        Blue  => "Màu xanh dương",
        _     => "Màu khác",
    };
}

fn handle_message(msg: Message) {
    match msg {
        Quit => {
            print("Thoát chương trình");
        },
        Move { x, y } => {
            print("Di chuyển đến (" + x + ", " + y + ")");
        },
        Write(text) => {
            print("Viết: " + text);
        },
        ChangeColor(r, g, b) => {
            print("Đổi màu: " + r + ", " + g + ", " + b);
        },
        Custom { name, value } => {
            print(name + " = " + value);
        },
    };
}
```

### 7.3 Pattern Matching với Guards

```wclang
fn classify_score(score: int) -> string {
    return match score {
        n if n >= 90 => "A — Xuất sắc",
        n if n >= 80 => "B — Giỏi",
        n if n >= 70 => "C — Khá",
        n if n >= 60 => "D — Trung bình",
        _            => "F — Yếu",
    };
}

fn process_result(result: Result<int, string>) -> string {
    return match result {
        Ok(n) if n > 0  => "Thành công với giá trị dương",
        Ok(n)           => "Thành công với giá trị: " + n,
        Err(e) if e == "timeout" => "Lỗi timeout",
        Err(e)           => "Lỗi: " + e,
    };
}
```

### 7.4 Destructuring trong Match

```wclang
enum Tree<T> {
    Leaf(T),
    Node { left: Box<Tree<T>>, right: Box<Tree<T>> },
}

fn sum_tree(tree: Tree<int>) -> int {
    return match tree {
        Leaf(value) => value,
        Node { left, right } => sum_tree(*left) + sum_tree(*right),
    };
}

enum Shape {
    Circle { radius: float },
    Rectangle { width: float, height: float },
    Triangle { base: float, height: float },
}

fn area(shape: Shape) -> float {
    return match shape {
        Circle { radius } => math_pi() * radius * radius,
        Rectangle { width, height } => width * height,
        Triangle { base, height } => 0.5 * base * height,
    };
}
```

### 7.5 Exhaustive matching

```wclang
// WClang yêu cầu exhaustiveness — phải xử lý tất cả variants
enum Status {
    Active,
    Paused,
    Deleted,
}

fn status_label(s: Status) -> string {
    // ❌ LỖI: Missing 'Deleted' variant — exhaustiveness check
    return match s {
        Active => "Hoạt động",
        Paused => "Tạm dừng",
        // Deleted bị thiếu → compile error
    };
}
```

---

## 8. Trait và Generics

### 8.1 Định nghĩa Trait

```wclang
trait Drawable {
    fn draw(self);
    fn get_area(self) -> float;
}

trait Serializable {
    fn serialize(self) -> string;
    fn deserialize(data: string) -> bool;
}

trait Comparable<T> {
    fn compare(self, other: T) -> int;  // -1, 0, 1
}
```

### 8.2 Implement Trait

```wclang
class Rectangle {
    let width: float;
    let height: float;

    init(w: float, h: float) {
        self.width = w;
        self.height = h;
    }
}

impl Drawable for Rectangle {
    fn draw(self) {
        print("Vẽ hình chữ nhật " + self.width + "x" + self.height);
    }

    fn get_area(self) -> float {
        return self.width * self.height;
    }
}

impl Serializable for Rectangle {
    fn serialize(self) -> string {
        return json_stringify({
            "width": self.width,
            "height": self.height,
        });
    }

    fn deserialize(self, data: string) -> bool {
        let obj = json_parse(data);
        self.width = obj["width"];
        self.height = obj["height"];
        return true;
    }
}
```

### 8.3 Trait với Default Implementation

```wclang
trait Logger {
    fn log(self, message: string) {
        // Default implementation
        print("[LOG] " + message);
    }

    fn error(self, message: string);
}

class ConsoleLogger { }

impl Logger for ConsoleLogger {
    fn error(self, message: string) {
        print("[ERROR] " + message);
    }
}
```

### 8.4 Generic với Trait Bounds

```wclang
// Single constraint
fn print_debug<T: Drawable>(item: T) {
    item.draw();
    print("Area: " + to_string(item.get_area()));
}

// Multiple constraints
fn save_and_draw<T: Drawable, Serializable>(item: T) {
    item.draw();
    let data = item.serialize();
    print("Serialized: " + data);
}

// Where clause (syntax thay thế)
fn process<T>(item: T)
    where T: Drawable, T: Serializable
{
    item.draw();
    let data = item.serialize();
}
```

### 8.5 Generic Class

```wclang
class Box<T> {
    let value: T;

    init(value: T) {
        self.value = value;
    }

    fn get(self) -> T {
        return self.value;
    }

    fn set(self, value: T) {
        self.value = value;
    }
}

let int_box = Box(42);
let string_box = Box("Hello");
let tensor_box = Box(tensor_zeros([3, 3]));
```

---

## 9. Cấu trúc điều khiển

### 9.1 If/Else

```wclang
fn classify(n: int) -> string {
    if n > 0 {
        return "Dương";
    } else if n < 0 {
        return "Âm";
    } else {
        return "Không";
    }
}

// If là biểu thức (expression)
let label = if score >= 90 {
    "A"
} else if score >= 80 {
    "B"
} else {
    "C"
};
```

### 9.2 Match

```wclang
let day = 3;

let day_name = match day {
    1 => "Thứ Hai",
    2 => "Thứ Ba",
    3 => "Thứ Tư",
    4 => "Thứ Năm",
    5 => "Thứ Sáu",
    6 => "Thứ Bảy",
    7 => "Chủ Nhật",
    _ => "Không hợp lệ",
};
```

### 9.3 While

```wclang
let mut i = 0;
while i < 5 {
    print(i);
    i = i + 1;
}

// Vô hạn loop
while true {
    let input = input("Nhập 'quit' để thoát: ");
    if input == "quit" {
        break;
    }
}
```

### 9.4 For-in Loop

```wclang
// Loop qua mảng
let fruits = ["apple", "banana", "orange"];
for fruit in fruits {
    print(fruit);
}

// Loop với range
for i in 0..10 {           // 0 đến 9
    print(i);
}

for i in 0...10 {          // 0 đến 10 (inclusive)
    print(i);
}

// Loop với step
for i in 0..100 step 5 {   // 0, 5, 10, ..., 95
    print(i);
}

// Loop với index
for i, fruit in fruits {
    print(i + ": " + fruit);
}

// Loop với chỉ mục
for i in 0..len(fruits) {
    print(fruits[i]);
}
```

### 9.5 Break và Continue

```wclang
for n in 1..100 {
    if n == 50 {
        break;   // Thoát vòng loop
    }
    if n % 2 == 0 {
        continue;  // Bỏ qua số chẵn
    }
    print(n);
}
```

### 9.6 Defer

```wclang
fn read_file(filename: string) {
    let file = open(filename);

    defer {
        close(file);
        print("File đã được đóng");
    }

    let content = read(file);
    print("Nội dung: " + content);

    if content == "" {
        return;  // defer vẫn chạy!
    }

    // Xử lý tiếp...
}
```

### 9.7 Match expression

```wclang
let result = match get_status() {
    Ok(data) => data.value,
    Err(e)   => default_value,
};
```

---

## 10. Xử lý lỗi

### 10.1 Panic và Throw

```wclang
fn divide(a: int, b: int) -> int {
    if b == 0 {
        panic("Division by zero!");
    }
    return a / b;
}

fn access_array(arr: [int], index: int) -> int {
    if index < 0 || index >= len(arr) {
        throw "Index out of bounds: " + index;
    }
    return arr[index];
}
```

### 10.2 Try/Catch

```wclang
fn main() {
    try {
        let result = divide(10, 0);
        print("Result: " + to_string(result));
    } catch e {
        print("Error caught: " + to_string(e));
    }

    try {
        let data = json_parse(invalid_json_string);
    } catch err {
        print("JSON parse error: " + to_string(err));
    }

    print("Chương trình tiếp tục...");
}
```

### 10.3 Try/Catch/Finally

```wclang
fn process_data(path: string) {
    let conn = connect_database();

    try {
        let data = read_file(path);
        let parsed = json_parse(data);
        save_to_db(parsed, conn);
    } catch e {
        print("Error: " + to_string(e));
    } finally {
        close_database(conn);
        print("Dọn dẹp hoàn tất");
    }
}
```

### 10.4 Custom Error Type

```wclang
class ValidationError {
    let field: string;
    let message: string;

    init(field: string, message: string) {
        self.field = field;
        self.message = message;
    }
}

fn validate_user(data: Map) {
    if data["age"] < 0 {
        throw ValidationError("age", "Age cannot be negative");
    }
    if data["email"] == "" {
        throw ValidationError("email", "Email is required");
    }
}

fn main() {
    try {
        validate_user({ "age": -5, "email": "test@example.com" });
    } catch e is ValidationError {
        print("Lỗi ở field '" + e.field + "': " + e.message);
    } catch e {
        print("Lỗi không xác định: " + to_string(e));
    }
}
```

### 10.5 Result Type Pattern

```wclang
fn safe_divide(a: int, b: int) -> int? {
    if b == 0 {
        return null;
    }
    return a / b;
}

fn main() {
    let result = safe_divide(10, 0);
    if result != null {
        print("Division succeeded: " + to_string(result));
    } else {
        print("Division failed");
    }
}
```

---

## 11. Quản lý bộ nhớ

### 11.1 Ownership

Mỗi giá trị có **một owner duy nhất**. Khi owner ra khỏi scope, giá trị bị drop.

```wclang
fn main() {
    let s1 = "hello";    // s1 là owner
    let s2 = s1;         // Ownership chuyển sang s2
    // print(s1);        // ❌ LỖI: s1 không còn owner
    print(s2);           // ✅ s2 là owner
}
```

### 11.2 Borrowing

**Immutable borrow** — nhiều reader, không writer:

```wclang
fn print_length(s: string) {
    print(len(s));  // Borrow read-only
}

fn main() {
    let text = "Hello, World!";
    print_length(text);  // Borrow text
    print(text);          // text vẫn dùng được
}
```

**Mutable borrow** — một writer duy nhất:

```wclang
fn append_exclamation(s: string) -> string {
    return s + "!";
}

fn main() {
    let original = "Hello";
    let modified = append_exclamation(original);
    print(original);   // "Hello"
    print(modified);   // "Hello!"
}
```

### 11.3 Borrow Checker Rules

```wclang
// ❌ SAI — Borrow mutable trong khi có immutable borrow active
fn invalid_borrow() {
    let mut data = [1, 2, 3];
    let first = &data[0];     // Immutable borrow
    data.push(4);             // ❌ Mutable borrow conflict!
    print(first);
}

// ✅ ĐÚNG — Giải phóng borrow trước khi mutate
fn valid_borrow() {
    let mut data = [1, 2, 3];
    {
        let first = &data[0];  // Immutable borrow trong block
        print(first);
    }  // first borrow kết thúc
    data.push(4);              // ✅ Giờ mới mutable
}
```

### 11.4 Move semantics

```wclang
fn consume(value: string) {
    print(value);
    // value bị drop khi function kết thúc
}

fn main() {
    let s = "hello";
    consume(s);
    // s đã bị move vào consume, không dùng được nữa
}
```

### 11.5 Drop và Defer

```wclang
fn process() {
    let resource = acquire_resource();

    defer {
        release_resource(resource);
        print("Resource released");
    }

    // Sử dụng resource...
    // defer chạy khi function kết thúc
}
```

### 11.6 Unsafe blocks

```wclang
unsafe fn raw_pointer_access(ptr: *int) -> int {
    return *ptr;  // Bỏ qua borrow checker
}

fn main() {
    let value = 42;
    let ptr = @value;
    let result = unsafe raw_pointer_access(ptr);
    print(result);
}
```

### 11.7 EMSE — Safety Certificate

```bash
$ wclang check memory_safe.wc --explain
✅ Safety Certificate GRANTED for function: main
Rules verified: ["TemporalSafety", "AliasingXOR", "MoveSemantics"]
```

---

## 12. Lập trình bất đồng bộ

### 12.1 Async function

```wclang
async fn fetch_data(url: string) -> string {
    let response = await http_get(url);
    return response["body"];
}

async fn save_data(data: string) {
    await sleep(100);  // Simulate processing
    file_write("output.txt", data);
}
```

### 12.2 Awaiting

```wclang
async fn main() {
    // Sequential execution
    let data1 = await fetch_data("https://api.example.com/1");
    let data2 = await fetch_data("https://api.example.com/2");
    print("Both fetched!");

    // Parallel execution
    let results = await [
        fetch_data("https://api.example.com/1"),
        fetch_data("https://api.example.com/2"),
        fetch_data("https://api.example.com/3"),
    ];
    print("All 3 done: " + len(results));
}
```

### 12.3 Spawning tasks

```wclang
async fn main() {
    // Spawn nhiều task đồng thời
    spawn save_data("batch1");
    spawn save_data("batch2");
    spawn save_data("batch3");

    // Đợi tất cả hoàn thành
    await sleep(2000);
    print("All tasks spawned!");
}
```

### 12.4 Channel Communication

```wclang
async fn producer(ch: Channel<string>) {
    for i in 0..10 {
        await ch.send("Message " + i);
        await sleep(100);
    }
    await ch.close();
}

async fn consumer(ch: Channel<string>) {
    loop {
        match await ch.recv() {
            Some(msg) => print("Received: " + msg),
            None      => break,
        }
    }
}

async fn main() {
    let ch = async.create_channel("data", 10);
    spawn producer(ch);
    spawn consumer(ch);
    await sleep(2000);
}
```

### 12.5 Async sleep

```wclang
fn demo_sleep() {
    print("Starting...");
    sleep(1000);  // Blocking sleep 1000ms
    print("After 1 second");
}

async fn async_sleep_demo() {
    print("Starting async...");
    await sleep(1000);  // Non-blocking
    print("After 1 second async");
}
```

### 12.6 Async file I/O

```wclang
async fn read_large_file(path: string) -> string {
    let content = await async.read_file(path);
    return content;
}

async fn write_and_read() {
    await async.write_file("test.txt", "Hello async!");
    let content = await async.read_file("test.txt");
    print(content);
}
```

---

## 13. Toán tử đặc biệt

### 13.1 Pipe Operator (`|>`)

```wclang
let result = [1, 2, 3, 4, 5]
    |> filter(|x| x % 2 == 0)   // Lọc số chẵn
    |> map(|x| x * x)            // Bình phương
    |> math_sum;                 // Tổng

// Tương đương:
let filtered = filter([1, 2, 3, 4, 5], |x| x % 2 == 0);
let squared = map(filtered, |x| x * x);
let result = math_sum(squared);

// Với function definitions
fn double(x: int) -> int { x * 2 }
fn add_ten(x: int) -> int { x + 10 }
let result = 5 |> double |> add_ten;  // (5 * 2) + 10 = 20
```

### 13.2 Toán tử Elvis (`?:`)

```wclang
let name = maybe_name ?: "Anonymous";    // fallback khi null/undefined
let port = config["port"] ?: 8080;
let value = get_value() ?: compute_default();
```

### 13.3 Optional Chaining (`?.`)

```wclang
let name = user?.profile?.name ?: "Unknown";
let city = company?.address?.city ?: "N/A";
```

### 13.4 Spread Operator

```wclang
let base = [1, 2, 3];
let extended = [...base, 4, 5];  // [1, 2, 3, 4, 5]

let defaults = { "theme": "dark", "lang": "vi" };
let config = { ...defaults, "lang": "en" };  // Override lang
```

### 13.5 Null-safe Access

```wclang
let len = str?.len() ?: 0;  // len = 0 nếu str là null
```

---

## 14. Tensor và AI

### 14.1 Tạo Tensor

```wclang
let zeros = tensor_zeros([3, 3]);      // Tensor 3x3 toàn 0
let ones  = tensor_ones([2, 3, 4]);     // Tensor 2x3x4 toàn 1
let eye   = tensor_eye(4);              // Ma trận đơn vị 4x4
let random = tensor_rand([100, 100]);   // Tensor 100x100 random [0,1)

// Tensor literal
let matrix = tensor[[1.0, 2.0], [3.0, 4.0]];
let vector = tensor[[1.0, 2.0, 3.0]];

// Tensor from array
let from_arr = tensor_from([1.0, 2.0, 3.0]);
```

### 14.2 Tensor Operations

```wclang
let a = tensor[[1.0, 2.0], [3.0, 4.0]];
let b = tensor[[5.0, 6.0], [7.0, 8.0]];

// Matrix multiplication
let c = a @ b;  // Toán tử @

// Element-wise
let sum = a + b;
let diff = a - b;
let prod = a * b;
let scaled = a * 2.0;

// Shape operations
let shape = tensor_shape(a);       // [2, 2]
let transposed = tensor_transpose(a);
let reshaped = tensor_reshape(a, [4, 1]);
let flattened = tensor_flatten(a);
let slice = tensor_slice(a, 0, 1, 0, 2);  // rows 0-1, cols 0-1

// Reduction
let sum_all = tensor_sum(a);
let mean_val = tensor_mean(a);
let max_val = tensor_max(a);
let min_val = tensor_min(a);

// Reshape
let view = tensor_reshape(a, [1, 4]);
let squeezed = tensor_squeeze(a);
let expanded = tensor_expand(a, [3, 2, 2]);
```

### 14.3 Neural Network Layers

```wclang
class NeuralLayer {
    let weights: tensor;
    let biases: tensor;
    let activation: string;

    init(input_size: int, output_size: int, activation: string = "relu") {
        self.weights = tensor_rand([input_size, output_size]) * 0.1;
        self.biases = tensor_zeros([1, output_size]);
        self.activation = activation;
    }

    fn forward(self, input: tensor) -> tensor {
        let z = (input @ self.weights) + self.biases;
        return match self.activation {
            "relu"    => tensor_relu(z),
            "sigmoid" => tensor_sigmoid(z),
            "tanh"    => tensor_tanh(z),
            "softmax" => tensor_softmax(z),
            _         => z,
        };
    }
}

fn main() {
    let layer = NeuralLayer(784, 256, "relu");
    let input = tensor_rand([1, 784]);
    let output = layer.forward(input);
    print("Output shape: " + tensor_shape(output));
}
```

### 14.4 Activation Functions

```wclang
let x = tensor[[-1.0, 0.0, 1.0], [2.0, -2.0, 0.5]];

tensor_relu(x);      // [0, 0, 1, 2, 0, 0.5]
tensor_sigmoid(x);  // Sigmoid activation
tensor_tanh(x);     // Hyperbolic tangent
tensor_softmax(x); // Softmax (sum = 1)
tensor_gelu(x);     // Gaussian Error Linear Unit
tensor_silu(x);     // Sigmoid Linear Unit (Swish)
tensor_mish(x);     // Mish activation
tensor_leaky_relu(x, 0.01);  // Leaky ReLU
tensor_elu(x, 1.0);          // ELU
```

### 14.5 Convolution

```wclang
let image = tensor_rand([1, 3, 32, 32]);  // Batch=1, C=3, H=32, W=32
let kernel = tensor_rand([16, 3, 3, 3]);  // OutC=16, InC=3, K=3, K=3

// 2D convolution
let output = conv2d(image, kernel, stride=1, padding=1);

// Depthwise convolution
let dw_output = depthwise_conv2d(image, kernel, stride=1);

// Max pooling
let pooled = max_pool2d(image, kernel_size=2, stride=2);

// Average pooling
let avg_pooled = avg_pool2d(image, kernel_size=2, stride=2);

// Transposed convolution (deconvolution)
let deconv_output = conv2d_transpose(image, kernel, stride=2, padding=1);
```

### 14.6 Normalization

```wclang
// Batch normalization
let normed = batch_norm(x, mean, variance, gamma, beta, epsilon=1e-5);

// Layer normalization
let layernorm = layer_norm(x, normalized_shape, eps=1e-5);

// Group normalization
let groupnorm = group_norm(x, num_groups=4, eps=1e-5);

// Instance normalization
let instancenorm = instance_norm(x, eps=1e-5);
```

### 14.7 Auto-grad (Autograd Engine)

```wclang
let x = tensor[[1.0, 2.0], [3.0, 4.0]];
x.requires_grad = true;

let y = x @ tensor[[1.0, 0.0], [0.0, 1.0]];  // y = x
let loss = tensor_sum(y);

loss.backward();
print(x.grad);  // Gradient của loss theo x
```

---

## 15. Thị giác máy tính

### 15.1 Đọc và ghi ảnh

```wclang
// Đọc ảnh từ file
let img = img_read("photo.jpg");

// Lưu ảnh
img_write(img, "output.png");

// Đọc ảnh RGB trực tiếp
let rgb = img_read_rgb("photo.jpg");

// Lưu ảnh RGB
img_write_rgb(rgb, "output.jpg");
```

### 15.2 Xử lý ảnh cơ bản

```wclang
let img = img_read("photo.jpg");

// Resize
let resized = img_resize(img, 640, 480);

// Grayscale (ITU-R BT.601)
let gray = img_grayscale(img);

// Threshold
let binary = img_threshold(gray, 128);

// Blur (Box blur)
let blurred = img_blur(img, 5);  // Kernel size 5

// Flip
let flipped_h = img_flip(img, "h");  // Horizontal
let flipped_v = img_flip(img, "v");  // Vertical

// Crop
let cropped = img_crop(img, 100, 100, 200, 200);  // x, y, w, h

// Rotate (90/180/270)
let rotated = img_rotate(img, 90);

// Invert colors
let inverted = img_invert(img);

// Brightness/Contrast
let brighter = img_brightness(img, 30);
let contrasted = img_contrast(img, 1.5);

// Draw rectangle
let annotated = img_draw_rect(img, 10, 10, 100, 100, [255, 0, 0]);  // RGB red

// Edge detection (Sobel)
let edges = img_edge_detect(img);

// Histogram
let hist = img_histogram(gray);
```

### 15.3 Webcam

```wclaw
// Liệt kê webcam
let cameras = webcam_list();
print(cameras);

// Đọc 1 frame
let frame = webcam_read(0);  // Webcam index 0
img_write(frame, "snapshot.png");

// MJPEG HTTP stream (~30 FPS)
webcam_stream(0, 8080);  // Stream at http://localhost:8080
```

### 15.4 Video MJPEG Streaming

```wclang
fn start_video_server() {
    // Tạo MJPEG stream server
    mjpeg_stream(0, 8080, "/video");
    print("Stream available at http://localhost:8080/video");
}
```

### 15.5 Object/Face Detection

```wclang
// Face detection (Haar cascade)
let faces = detect_faces(img);
print("Tìm thấy " + len(faces) + " khuôn mặt");

// Object detection (Template matching)
let matches = template_match(img, template);
print("Tìm thấy " + len(matches) + " đối tượng");
```

### 15.6 Full CV Pipeline

```wclang
fn process_image(input_path: string, output_path: string) {
    // 1. Đọc
    let img = img_read(input_path);

    // 2. Resize về kích thước chuẩn
    let resized = img_resize(img, 640, 480);

    // 3. Grayscale
    let gray = img_grayscale(resized);

    // 4. Blur để giảm noise
    let blurred = img_blur(gray, 5);

    // 5. Edge detection
    let edges = img_edge_detect(blurred);

    // 6. Threshold
    let binary = img_threshold(edges, 128);

    // 7. Vẽ annotations
    let faces = detect_faces(resized);
    for face in faces {
        let [x, y, w, h] = face;
        let annotated = img_draw_rect(resized, x, y, w, h, [255, 0, 0]);
    }

    // 8. Lưu kết quả
    img_write(annotated, output_path);
    print("Xử lý xong!");
}
```

---

## 16. Web Server DSL

### 16.1 HTTP Server cơ bản

```wclang
server MyServer {
    // Route health check
    route "GET" "/health" {
        return "OK";
    }

    // Route với response
    route "GET" "/hello" {
        return "Hello, WClang!";
    }

    // Route với JSON
    route "GET" "/api/users" {
        let users = [
            { "id": 1, "name": "Alice" },
            { "id": 2, "name": "Bob" },
        ];
        return json_stringify(users);
    }

    // POST route
    route "POST" "/api/data" {
        let body = request.body;
        let parsed = json_parse(body);
        print("Received: " + to_string(parsed));
        return json_stringify({ "status": "success" });
    }

    // Route với parameters
    route "GET" "/api/user/{id}" {
        let user_id = request.params["id"];
        let user = get_user_by_id(user_id);
        return json_stringify(user);
    }
}

// Chạy server
start_server(8080);
```

### 16.2 REST API với Tensor

```wclang
server MLServer {
    route "POST" "/predict" {
        let input = json_parse(request.body);
        let tensor_input = tensor_from(input["data"]);

        // Inference
        let result = model.predict(tensor_input);

        return json_stringify({
            "prediction": tensor_to_array(result),
            "confidence": 0.95,
        });
    }

    route "GET" "/model/info" {
        return json_stringify({
            "name": "MNIST_Classifier",
            "version": "1.0",
            "input_shape": [1, 784],
            "output_shape": [1, 10],
        });
    }
}

start_server(9000);
```

### 16.3 WebSocket Server

```wclang
import websocket;

server ChatServer {
    route "WS" "/chat" {
        let ws = websocket.accept();

        websocket.on("message", |data| {
            print("Received: " + data);
            ws.send("Echo: " + data);
        });

        websocket.on("close", || {
            print("Client disconnected");
        });
    }
}

start_server(8080);
```

---

## 17. Reactive UI

### 17.1 Signals

```wclang
signal count = 0;
signal user_name = "Guest";
signal items: [string] = [];

// Computed signal (derived)
let doubled = count * 2;
let greeting = "Hello, " + user_name;
```

### 17.2 Effects

```wclang
effect {
    print("Count changed to: " + count);
    document.title = "Count: " + count;
};

effect {
    if count > 10 {
        print("Count exceeds 10!");
    }
};
```

### 17.3 Components

```wclang
component Counter(initial: int) {
    signal count = initial;

    return html {
        <div class="counter">
            <h1>Count: {count}</h1>
            <button onClick={() => count += 1}>+</button>
            <button onClick={() => count -= 1}>-</button>
        </div>
    };
}

component UserCard(name: string, email: string) {
    return html {
        <div class="card">
            <h2>{name}</h2>
            <p>{email}</p>
        </div>
    };
}

// Sử dụng component
let card = Counter(0);
```

### 17.4 HTML DSL

```wclang
let element = html {
    <div class="container">
        <h1>Welcome to {app_name}</h1>
        <p>Total items: {len(items)}</p>
        <ul>
            {items |> map(|item| html {
                <li>{item}</li>
            })}
        </ul>
        {if show_details {
            html {
                <div class="details">
                    <p>More information here</p>
                </div>
            }
        } else {
            html { <div></div> }
        }}
    </div>
};
```

---

## 18. Module và Import

### 18.1 Import module

```wclang
import "math.wc";           // Import toàn bộ module
import "utils";              // Import không cần .wc

// Selective import
from "utils" import { add, subtract, multiply };

// Import với alias
from "utils" import { add as sum, multiply as mul };

// Re-export
export { add, subtract };
```

### 18.2 Module definition

```wclang
// Trong file math_utils.wc
pub fn add(a: int, b: int) -> int {
    return a + b;
}

pub fn subtract(a: int, b: int) -> int {
    return a - b;
}

const VERSION = "1.0";
```

### 18.3 Namespace

```wclang
namespace Math {
    fn add(a: int, b: int) -> int { a + b }
    fn sub(a: int, b: int) -> int { a - b }
    fn PI = 3.14159;
}

let result = Math::add(1, 2);
print(Math::PI);
```

### 18.4 Type alias

```wclang
type Matrix = tensor;           // Tensor alias
type UserId = int;              // Primitive alias
type UserMap = Map<string, User>;

// Generic alias
type StringList = [string];
type IntMatrix = [[int]];      // 2D array of ints
```

---

## 19. Tính năng nâng cao

### 19.1 Compile-time evaluation

```wclang
const SIZE = comptime { 1024 * 64 };
const FIB_10 = comptime { fibonacci(10) };
const HASH = comptime { hash("constant_string") };

fn fibonacci(n: int) -> int {
    if n <= 1 { return n; }
    return fibonacci(n - 1) + fibonacci(n - 2);
}
```

### 19.2 Macros

```wclang
macro log_debug(msg: string) {
    return html {
        <div class="debug">
            <span class="timestamp">{time_now()}</span>
            <span class="message">{msg}</span>
        </div>
    };
}

// Sử dụng macro
log_debug("Variable x = " + x);
```

### 19.3 Derive

```wclang
#[derive(Debug, Clone, Serialize)]
class Config {
    let host: string;
    let port: int;
    let debug: bool;
}
```

### 19.4 Dynamic types

```wclang
fn process_any(value: any) {
    match typeof(value) {
        "int"    => print("Integer: " + value),
        "float"  => print("Float: " + value),
        "string" => print("String: " + value),
        "array"  => print("Array length: " + len(value)),
        "map"    => print("Map keys: " + len(keys(value))),
        _        => print("Unknown type"),
    }
}

fn type_check() {
    let val: dynamic = get_value();
    if val is int {
        print(val * 2);
    }
    if val is string {
        print(to_upper(val));
    }
}
```

---

## 20. Bảo mật Sandbox

```wclang
// Khai báo capabilities
capability fs, net;

// Chạy code trong sandbox có giới hạn
sandbox [fs] {
    // Chỉ được đọc file
    let content = file_read("data.txt");
    // file_write sẽ bị từ chối
};

sandbox [net] {
    // Chỉ được gọi HTTP
    let response = http_get("https://api.example.com");
};

// Không sandbox — full permissions
unrestricted {
    // Tất cả capabilities được phép
    file_write("output.txt", data);
    http_post("https://api.example.com", payload);
}
```

---

## 21. Thuộc tính hiệu năng

```wclang
// Hàm được inline bởi compiler
@inline
fn fast_add(a: int, b: int) -> int {
    return a + b;
}

// Không inline — giữ nguyên function call
@noinline
fn large_function(x: int) -> int {
    // ... nhiều code
}

// Không phân bổ heap — stack-only
@noalloc
fn stack_only(x: int) -> int {
    return x * 2;
}

// Hàm thuần túy — không có side effects, compiler có thể tự do tối ưu
@pure
fn pure_formula(x: float) -> float {
    return x * x + 1.0;
}

// Compile-time evaluation
@comptime
fn hash_string(s: string) -> int {
    // Được tính tại compile time
    return hash(s);
}
```

---

## Phụ lục A: Standard Library Quick Reference

### Core I/O
```wclang
print(value: any)                    // In ra stdout
println(value: any)                  // In với newline
format(template: string, args: [any]) // Format string
input(prompt?: string) -> string     // Đọc input từ user
```

### Type Conversion
```wclang
to_int(value: any) -> int
to_float(value: any) -> float
to_string(value: any) -> string
typeof(value: any) -> string
size_of(value: any) -> int
bool(value: any) -> bool
clone(value: any) -> any
hash(value: any) -> int
```

### Math
```wclang
abs(x), sqrt(x), pow(base, exp), log(x), log10(x), log2(x)
exp(x)                                 // e^x
sin(x), cos(x), tan(x)
asin(x), acos(x), atan(x), atan2(y, x)
floor(x), ceil(x), round(x)
math_sum(arr), math_mean(arr), math_std(arr)
math_min(arr), math_max(arr)
math_random() -> float                // [0, 1)
math_random_int(min, max) -> int
math_linspace(start, end, n) -> [float]
math_pi() -> float
math_e() -> float
```

### String
```wclang
len(s: string) -> int
trim(s), to_upper(s), to_lower(s)
split(s, sep) -> [string]
join(arr: [string], sep) -> string
substring(s, start, end) -> string
replace(s, from, to) -> string
contains(s, sub) -> bool
index_of(s, sub) -> int               // -1 nếu không tìm thấy
starts_with(s, prefix) -> bool
ends_with(s, suffix) -> bool
string_repeat(s, n) -> string
string_pad_start(s, n, char) -> string
string_pad_end(s, n, char) -> string
```

### Array
```wclang
len(arr) -> int
push(arr, item), pop(arr) -> any
insert(arr, index, item), remove(arr, index) -> any
find(arr, item) -> int               // index hoặc -1
contains(arr, item) -> bool
array_reverse(arr) -> [any]
array_sort(arr) -> void              // sort in-place
array_sort_by(arr, compare_fn) -> void
array_flat(arr, depth?: int) -> [any]
array_map(arr, fn) -> [any]
array_filter(arr, predicate) -> [any]
array_reduce(arr, fn, initial) -> any
array_slice(arr, start?, end?) -> [any]
array_zip(a: [any], b: [any]) -> [[any, any]]
array_concat(a: [any], b: [any]) -> [any]
array_unique(arr) -> [any]
array_fill(n: int, value: any) -> [any]
array_find(arr, predicate) -> any     // Tìm phần tử đầu tiên thỏa mãn
array_contains(arr, item) -> bool
array_any(arr, predicate) -> bool     // Có ít nhất 1 phần tử thỏa mãn
array_all(arr, predicate) -> bool    // Tất cả phần tử thỏa mãn
```

### Map/Object
```wclang
map_get(m: Map, key) -> any?
map_set(m: Map, key, value) -> void
map_has(m: Map, key) -> bool
map_remove(m: Map, key) -> any?
map_keys(m: Map) -> [any]
map_values(m: Map) -> [any]
map_entries(m: Map) -> [[any, any]]
map_merge(a: Map, b: Map) -> Map
map_map(m: Map, fn) -> Map            // Transform values
map_filter(m: Map, predicate) -> Map
```

### File System
```wclang
file_read(path) -> string
file_write(path, content) -> void
file_append(path, content) -> void
file_read_lines(path) -> [string]
file_write_lines(path, lines: [string]) -> void
file_exists(path) -> bool
file_mkdir(path) -> void
file_remove(path) -> void
file_copy(src, dest) -> void
file_list_dir(path) -> [string]
file_is_dir(path) -> bool
file_is_file(path) -> bool
file_size(path) -> int
```

### JSON
```wclang
json_parse(s: string) -> any
json_stringify(value) -> string
json_read(path) -> any
json_write(value, path) -> void
json_pretty(value) -> string          // JSON có indent
```

### CSV
```wclang
csv_read(path) -> [Map]
csv_write(data: [Map], path) -> void
csv_headers(path) -> [string]
```

### DataFrame
```wclang
df_head(data, n) -> [Map]
df_filter(data, col, op, val) -> [Map]  // op: "==", "!=", ">", "<", ">=", "<="
df_sort(data, col, asc) -> [Map]
df_group(data, col) -> Map               // { key: [rows] }
df_select(data, cols: [string]) -> [Map]
df_describe(data) -> Map                 // count, mean, std, min, max
df_join(left, right, on) -> [Map]
df_unique(data, col) -> [any]
df_count(data, col) -> Map               // { value: count }
```

### HTTP
```wclang
http_get(url) -> Map                    // { status, body, headers }
http_post(url, body) -> Map
http_put(url, body) -> Map
http_delete(url) -> Map
http_download(url, path) -> void
request(url, options) -> Map
```

### Tensor
```wclang
tensor_zeros(shape: [int]) -> tensor
tensor_ones(shape: [int]) -> tensor
tensor_rand(shape: [int]) -> tensor     // [0, 1)
tensor_randn(shape: [int]) -> tensor    // Normal distribution
tensor_eye(n: int) -> tensor
tensor_from(arr: [float]) -> tensor
tensor_shape(t) -> [int]
tensor_transpose(t) -> tensor
tensor_reshape(t, shape: [int]) -> tensor
tensor_flatten(t) -> tensor
tensor_slice(t, r1, r2, c1, c2) -> tensor
tensor_sum(t) -> float
tensor_mean(t) -> float
tensor_max(t) -> float
tensor_min(t) -> float
tensor_relu(t) -> tensor
tensor_sigmoid(t) -> tensor
tensor_tanh(t) -> tensor
tensor_softmax(t) -> tensor
tensor_gelu(t) -> tensor
tensor_silu(t) -> tensor
tensor_mish(t) -> tensor
tensor_leaky_relu(t, alpha) -> tensor
tensor_elu(t, alpha) -> tensor
```

### Computer Vision
```wclang
img_read(path) -> tensor
img_write(t, path) -> void
img_read_rgb(path) -> tensor
img_write_rgb(t, path) -> void
img_resize(img, w, h) -> tensor
img_grayscale(img) -> tensor
img_threshold(img, val: int) -> tensor
img_blur(img, k: int) -> tensor
img_flip(img, axis: string) -> tensor   // "h" hoặc "v"
img_crop(img, x, y, w, h) -> tensor
img_rotate(img, deg: int) -> tensor     // 90, 180, 270
img_draw_rect(img, x, y, w, h, color: [int]) -> tensor
img_invert(img) -> tensor
img_brightness(img, delta) -> tensor
img_contrast(img, factor) -> tensor
img_edge_detect(img) -> tensor
img_histogram(img) -> [int]
webcam_list() -> [string]
webcam_read(index: int) -> tensor
webcam_save(frame, path) -> void
webcam_stream(index, port) -> void
mjpeg_stream(index, port, path) -> void
detect_faces(img) -> [[int]]  // [[x, y, w, h], ...]
template_match(img, template) -> [[int]]
```

### Async
```wclang
async fn, await expression
spawn async_function(args)
sleep(ms)
async.create_channel(name, capacity) -> Channel
async.send(ch, value)
async.recv(ch) -> value?
async.try_recv(ch) -> value?
async.timeout(ms, future) -> value?
async.race(futures) -> value
async.all(futures) -> [value]
```

### Logging
```wclang
log(level: string, message: string, fields?: Map)
log_trace(msg, fields?)
log_debug(msg, fields?)
log_info(msg, fields?)
log_warn(msg, fields?)
log_error(msg, fields?)
log.fatal(msg)
log.set_level(level: string)
log.set_format(format: string)  // "json", "colored", "plain"
```

### Testing
```wclang
test.run(name: string, fn: () -> void)
test.assert_true(cond)
test.assert_false(cond)
test.assert_eq(a, b)
test.assert_ne(a, b)
test.assert_contains(s, sub)
test.assert_throws(fn)
test.bench(name, fn)
```

### Redis Cache
```wclang
cache.connect(url) -> Cache
cache.set(key, value, options?)
cache.get(key) -> value?
cache.delete(key) -> bool
cache.exists(key) -> bool
cache.expire(key, seconds) -> bool
cache.lpush(key, value), cache.rpush(key, value)
cache.lpop(key), cache.rpop(key)
cache.lrange(key, start, stop) -> [string]
cache.sadd(key, ...values), cache.smembers(key)
cache.publish(channel, message) -> int
cache.subscribe(channel, handler)
```

### System
```wclang
sys_exit(code: int) -> never
sys_args() -> [string]
sys_exec(cmd: string) -> string
sys_platform() -> string                   // "windows", "linux", "macos"
sys_env_get(name: string) -> string?
env_get(name: string) -> string?
env_set(name: string, value: string) -> void
time_now() -> int                         // Unix timestamp ms
time_elapsed(start: int) -> int           // ms since start
time_format(ts: int, format: string) -> string
parse_time(s: string, format: string) -> int
```

---

## Phụ lục B: CLI Reference

```bash
# Run a WClang program (tree-walking interpreter)
wclang run <file.wc>

# Parse and type-check a file
wclang check <file.wc>

# Compile to JVM bytecode
wclang compile-jvm <file.wc> [-o output_dir] [--java-version N]

# Compile to C source code
wclang compile-c <file.wc> [-o output_dir] [--header] [--main-wrapper]

# List available backends
wclang list-backends

# Version info
wclang --version

# Help
wclang --help

# Note: The following commands are documented but may require additional setup:
#   wclang check <file.wc> --explain  # Safety certificate (EMSE engine)
#   wclang fix <file.wc>             # Auto-fix (rule-based + LLM)
#   wclang lower <file.wc>           # IR export
#   wclang build <file.wc>            # Native build (LLVM, WIP)
```

---

## Phụ lục C: Build Status

| Tính năng | Trạng thái | Ghi chú |
|-----------|------------|---------|
| Tree-walking Interpreter | ✅ Hoạt động | Default execution engine |
| JVM Backend | ✅ Hoạt động | Biên dịch sang Java bytecode |
| C Backend | ✅ Hoạt động | Sinh C source code |
| Borrow Checker | ✅ Hoạt động | Phát hiện 4 loại lỗi bộ nhớ |
| EMSE Proof Engine | ✅ Hoạt động | Sinh safety certificate |
| Auto-Fix (Rule-based) | ✅ Hoạt động | 18+ patterns |
| Auto-Fix (LLM) | ✅ Hoạt động | Groq API integration |
| Type Checker | ✅ Hoạt động | HM algorithm |
| Async Runtime | ✅ Hoạt động | Tokio-based |
| Tensor System | ✅ Hoạt động | 70+ operations |
| Computer Vision | ✅ Hoạt động | Image + Webcam |
| Web Server DSL | ✅ Hoạt động | HTTP routing |
| CSV/DataFrame | ✅ Hoạt động | Pandas-like API |
| Redis Client | ✅ Hoạt động | Full Redis API |
| WebSocket | ✅ Hoạt động | Real-time |
| Structured Logging | ✅ Hoạt động | tracing-based |
| Testing Framework | ✅ Hoạt động | Assertions + benchmarks |
| REPL | ✅ Hoạt động | Interactive REPL |
| Code Formatter | ✅ Hoạt động | Pretty-printer |
| Python Extension | ✅ Hoạt động | PyO3 module |
| PyO3 Python Bridge | ✅ Hoạt động | Python interoperability |
| ML (autograd, ONNX) | ✅ Hoạt động | Substantial implementation |
| Calculus / ECS / Bare-metal | ✅ Hoạt động | Substantial implementation |
| LLVM Backend | ⬜ WIP | Đang phát triển |
| WASM Backend | ⬜ WIP | Đang phát triển |
| .NET CLR Backend | ⬜ WIP | Đang phát triển |
| IR Optimizer | ⬜ WIP | Lowering là placeholder |
| GPU Acceleration | ⬜ WIP | CUDA/ROCm stubs |
| Reactive UI runtime | ⬜ WIP | Parsing hoạt động, runtime chưa |
| Package Manager | ⬜ WIP | Đang phát triển |
| IDE Integration | ⬜ WIP | VSCode extension có sẵn |
