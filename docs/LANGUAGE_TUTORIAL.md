# WClang Language Tutorial — Hướng dẫn sử dụng

> **Cấp độ:** Từ beginner đến intermediate | **Thời gian đọc:** 60 phút
> **Phiên bản:** WClang v4.0 | **Cập nhật:** May 2026

---

## Mục lục

1. [Bắt đầu](#1-bắt-đầu)
2. [Cú pháp cơ bản](#2-cú-pháp-cơ-bản)
3. [Hàm và Closures](#3-hàm-và-closures)
4. [Lớp và Đối tượng](#4-lớp-và-đối-tượng)
5. [Enum và Pattern Matching](#5-enum-và-pattern-matching)
6. [Trait và Generics](#6-trait-và-generics)
7. [Xử lý lỗi](#7-xử-lý-lỗi)
8. [Quản lý bộ nhớ](#8-quản-lý-bộ-nhớ)
9. [Lập trình bất đồng bộ](#9-lập-trình-bất-đồng-bộ)
10. [Tensor và AI](#10-tensor-và-ai)
11. [Thị giác máy tính](#11-thị-giác-máy-tính)
12. [Web Server](#12-web-server)
13. [Best Practices](#13-best-practices)

---

## 1. Bắt đầu

### Cài đặt

```bash
# Clone repository
git clone https://github.com/duckycreater/WCLANG.git
cd WClang

# Build compiler
cargo build --release

# Binary nằm ở: target/release/wclang.exe
```

### Chương trình đầu tiên

Tạo file `hello.wc`:

```wclang
fn main() {
    println("Hello, WClang!");
}
```

Chạy:

```bash
wclang run hello.wc
```

Output:

```
Hello, WClang!
```

### Sử dụng print

```wclang
fn main() {
    // In ra stdout
    print("Hello");
    println(" World!");     // Tự động thêm newline
    println(42);
    println([1, 2, 3]);
    println({ "name": "WClang" });

    // Format string
    let name = "Alice";
    let age = 30;
    println(format("Name: {}, Age: {}", [name, age]));
}
```

### CLI Commands

```bash
wclang run hello.wc          # Chạy chương trình
wclang check hello.wc         # Kiểm tra cú pháp
wclang check hello.wc --explain   # Kiểm tra + safety certificate
wclang fix hello.wc           # Auto-fix lỗi
wclang lower hello.wc         # Xuất IR
wclang compile-jvm hello.wc  # Compile sang JVM
wclang compile-c hello.wc     # Compile sang C
```

---

## 2. Cú pháp cơ bản

### 2.1 Biến

```wclang
fn main() {
    // Immutable — không thể gán lại
    let x = 10;
    let name = "WClang";
    let pi = 3.14159;

    // Mutable — có thể gán lại
    var counter = 0;
    counter = counter + 1;

    // Type annotation (tùy chọn)
    let count: int = 42;
    let name2: string = "WClang";
    let items: [int] = [1, 2, 3];

    // Hằng số (compile-time)
    const MAX_SIZE = 1024;
    const PI = 3.14159265359;
}
```

### 2.2 Kiểu dữ liệu nguyên thủy

```wclang
fn main() {
    // Integer
    let a: int = 42;
    let b: int = -17;

    // Float
    let c: float = 3.14;
    let d: float = -0.5;

    // String
    let e: string = "Hello, World!";

    // Boolean
    let f: bool = true;
    let g: bool = false;

    // Null
    let h: null = null;
}
```

### 2.3 Toán tử số học

```wclang
fn main() {
    let a = 10 + 5;    // 15
    let b = 10 - 3;    // 7
    let c = 4 * 2;     // 8
    let d = 15 / 3;    // 5
    let e = 17 % 5;    // 2

    // Augmented assignment
    var x = 10;
    x += 5;            // x = 15
    x -= 3;            // x = 12
    x *= 2;            // x = 24
    x /= 4;            // x = 6
}
```

### 2.4 Toán tử so sánh

```wclang
fn main() {
    println(10 == 10);     // true
    println(10 != 5);       // true
    println(10 > 5);       // true
    println(10 < 20);      // true
    println(10 >= 10);     // true
    println(5 <= 10);      // true
}
```

### 2.5 Toán tử logic

```wclang
fn main() {
    println(true && false);   // false (AND)
    println(true || false);   // true (OR)
    println(!true);           // false (NOT)

    // Short-circuit
    let x = 10;
    if x > 0 && x < 100 {
        println("x trong khoảng (0, 100)");
    }
}
```

### 2.6 Cấu trúc điều khiển

**If/Else:**

```wclang
fn classify(score: int) -> string {
    if score >= 90 {
        return "A — Xuất sắc";
    } else if score >= 80 {
        return "B — Giỏi";
    } else if score >= 70 {
        return "C — Khá";
    } else {
        return "D — Trung bình";
    }
}

fn main() {
    let result = classify(85);
    println(result);
}
```

**Match expression:**

```wclang
fn describe_day(day: int) -> string {
    return match day {
        1 => "Thứ Hai",
        2 => "Thứ Ba",
        3 => "Thứ Tư",
        4 => "Thứ Năm",
        5 => "Thứ Sáu",
        6 => "Thứ Bảy",
        7 => "Chủ Nhật",
        _ => "Không hợp lệ",
    };
}

fn main() {
    println(describe_day(3));  // Thứ Tư
}
```

**While loop:**

```wclang
fn main() {
    var i = 0;
    while i < 5 {
        println(i);
        i = i + 1;
    }
}
```

**For-in loop:**

```wclang
fn main() {
    // Loop qua mảng
    let fruits = ["apple", "banana", "orange"];
    for fruit in fruits {
        println(fruit);
    }

    // Loop với range
    for i in 0..10 {
        println(i);  // 0 đến 9
    }

    // Loop với step
    for i in 0..100 step 5 {
        println(i);  // 0, 5, 10, ..., 95
    }

    // Loop với chỉ mục
    for i, fruit in fruits {
        println(i + ": " + fruit);
    }
}
```

**Break và Continue:**

```wclang
fn main() {
    var sum = 0;
    for i in 0..100 {
        if i == 50 {
            break;  // Thoát loop
        }
        if i % 2 == 0 {
            continue;  // Bỏ qua số chẵn
        }
        sum = sum + i;
    }
    println(sum);
}
```

### 2.7 Arrays

```wclang
fn main() {
    // Tạo array
    let numbers = [1, 2, 3, 4, 5];

    // Truy cập phần tử
    let first = numbers[0];    // 1
    let last = numbers[4];      // 5

    // Slice
    let sliced = numbers[1:3];  // [2, 3]

    // Cập nhật (cần mutable)
    var nums = [1, 2, 3];
    nums[0] = 10;              // [10, 2, 3]

    // Array operations
    let len = len(numbers);     // 5
    push(nums, 4);             // Thêm phần tử
    let popped = pop(nums);     // Lấy và xóa phần tử cuối
}
```

### 2.8 Maps (Objects)

```wclang
fn main() {
    // Tạo map
    let person = {
        "name": "Alice",
        "age": 30,
        "city": "Hanoi"
    };

    // Truy cập
    let name = person["name"];  // "Alice"

    // Cập nhật
    person["age"] = 31;

    // Kiểm tra key
    let has_email = person["email"] != null;  // false
}
```

### 2.9 String

```wclang
fn main() {
    let text = "  Hello, WClang!  ";

    // String methods
    println(len(text));            // 21
    println(trim(text));           // "Hello, WClang!"
    println(to_upper(text));       // "  HELLO, WCLANG!  "
    println(to_lower(text));       // "  hello, wclang!  "

    // Tìm kiếm
    println(contains(text, "WClang"));     // true
    println(index_of(text, "World"));      // -1 (không tìm thấy)

    // Split và join
    let words = split("a,b,c", ",");     // ["a", "b", "c"]
    let joined = join(words, "-");        // "a-b-c"

    // Substring
    let sub = substring("Hello", 0, 5);    // "Hello"

    // Replace
    let replaced = replace("hello world", "world", "WClang");
    // "hello WClang"
}
```

### 2.10 Pipe Operator (`|>`)

```wclang
fn main() {
    let result = [1, 2, 3, 4, 5]
        |> filter(|x| x % 2 == 0)  // [2, 4]
        |> map(|x| x * x)            // [4, 16]
        |> math_sum;                 // 20

    println(result);

    // Tương đương:
    let filtered = filter([1, 2, 3, 4, 5], |x| x % 2 == 0);
    let mapped = map(filtered, |x| x * x);
    let result2 = math_sum(mapped);
    println(result2);
}
```

---

## 3. Hàm và Closures

### 3.1 Khai báo hàm

```wclang
// Hàm không có return
fn greet(name: string) {
    println("Hello, " + name + "!");
}

// Hàm có return type
fn add(a: int, b: int) -> int {
    return a + b;
}

// Hàm với implicit return
fn square(x: int) -> int {
    x * x
}

// Hàm với tham số mặc định
fn connect(url: string, timeout: int = 5000) {
    println("Connecting to " + url + " with timeout " + timeout);
}

fn main() {
    greet("WClang");
    let result = add(3, 4);
    println(square(5));
    connect("localhost");
    connect("api.example.com", 10000);
}
```

### 3.2 Closures

```wclang
fn main() {
    // Closure đơn giản
    let double = |x: int| x * 2;
    println(double(5));  // 10

    // Closure nhiều tham số
    let add = |a: int, b: int| a + b;
    println(add(3, 4));  // 7

    // Closure với body nhiều dòng
    let process = |x: int| -> int {
        let doubled = x * 2;
        let tripled = doubled * 3;
        tripled
    };

    // Closure không tham số
    let get_random = || math_random();
    println(get_random());

    // Closure dùng trong higher-order function
    let numbers = [1, 2, 3, 4, 5];
    let doubled = map(numbers, |x| x * 2);
    println(doubled);  // [2, 4, 6, 8, 10]
}
```

### 3.3 Higher-order Functions

```wclang
fn apply_twice(f: fn(int) -> int, x: int) -> int {
    return f(f(x));
}

fn main() {
    let result = apply_twice(|x| x + 1, 5);  // 7
    println(result);
}

// Function trả về closure
fn multiplier(n: int) -> fn(int) -> int {
    return |m: int| n * m;
}

fn main2() {
    let triple = multiplier(3);
    let double = multiplier(2);
    println(triple(5));   // 15
    println(double(5));  // 10
}
```

### 3.4 Recursion

```wclang
// Factorial
fn factorial(n: int) -> int {
    if n <= 1 {
        return 1;
    }
    return n * factorial(n - 1);
}

// Fibonacci
fn fibonacci(n: int) -> int {
    if n <= 1 {
        return n;
    }
    return fibonacci(n - 1) + fibonacci(n - 2);
}

fn main() {
    println(factorial(5));    // 120
    println(fibonacci(10));   // 55

    // Fibonacci với memoization
    var memo: [int] = [];
    fn fib_memo(n: int) -> int {
        if n <= 1 {
            return n;
        }
        if n < len(memo) && memo[n] != 0 {
            return memo[n];
        }
        let result = fib_memo(n - 1) + fib_memo(n - 2);
        if n >= len(memo) {
            push(memo, 0);
        }
        memo[n] = result;
        return result;
    }
    println(fib_memo(40));
}
```

### 3.5 Variadic Arguments

```wclang
fn sum(...nums: [int]) -> int {
    let total = 0;
    for n in nums {
        total = total + n;
    }
    return total;
}

fn print_all(...args: [any]) {
    for arg in args {
        print(arg);
    }
}

fn main() {
    println(sum(1, 2, 3, 4, 5));     // 15
    println(sum(10, 20));              // 30
    print_all("Hello", 42, true);     // "Hello", 42, true
}
```

### 3.6 Defer

```wclang
fn read_and_process(path: string) {
    println("Opening file...");
    // Simulate file handle
    var file_handle = path;

    defer {
        println("Cleanup: closing " + file_handle);
        println("Cleanup: releasing resources");
    }

    println("Processing " + file_handle + "...");

    if path == "" {
        return;  // defer vẫn chạy!
    }

    println("Final processing...");
}

fn main() {
    read_and_process("data.txt");
    println("---");
    read_and_process("");  // return sớm, defer vẫn chạy
}
```

---

## 4. Lớp và Đối tượng

### 4.1 Định nghĩa lớp

```wclang
class BankAccount {
    let account_id: string;
    let owner: string;
    let mut balance: float;

    init(account_id: string, owner: string, initial_balance: float = 0.0) {
        self.account_id = account_id;
        self.owner = owner;
        self.balance = initial_balance;
    }

    fn deposit(self, amount: float) {
        if amount > 0.0 {
            self.balance = self.balance + amount;
            println("Deposited: " + amount);
        }
    }

    fn withdraw(self, amount: float) -> bool {
        if amount <= self.balance {
            self.balance = self.balance - amount;
            println("Withdrawn: " + amount);
            return true;
        }
        println("Insufficient funds");
        return false;
    }

    fn get_balance(self) -> float {
        return self.balance;
    }

    fn to_string(self) -> string {
        return self.account_id + " - " + self.owner + ": $" + self.balance;
    }
}

fn main() {
    let account = BankAccount("ACC001", "Alice", 1000.0);
    println(account.to_string());

    account.deposit(500.0);
    account.withdraw(200.0);
    println("Balance: $" + account.get_balance());
}
```

### 4.2 Kế thừa

```wclang
class Animal {
    let name: string;
    let mut energy: int;

    init(name: string) {
        self.name = name;
        self.energy = 100;
    }

    fn speak(self) {
        println(self.name + " makes a sound");
    }

    fn feed(self, amount: int) {
        self.energy = self.energy + amount;
        println(self.name + " is fed. Energy: " + self.energy);
    }
}

class Dog < Animal {
    let breed: string;

    init(name: string, breed: string) {
        super.init(name);  // Gọi constructor của cha
        self.breed = breed;
    }

    override fn speak(self) {
        println(self.name + " says: Woof! Woof!");
    }

    fn fetch(self) {
        println(self.name + " fetches the ball");
        self.energy = self.energy - 10;
    }
}

class Cat < Animal {
    init(name: string) {
        super.init(name);
    }

    override fn speak(self) {
        println(self.name + " says: Meow!");
    }
}

fn main() {
    let dog = Dog("Buddy", "Golden Retriever");
    let cat = Cat("Whiskers");

    dog.speak();   // Buddy says: Woof! Woof!
    cat.speak();   // Whiskers says: Meow!

    dog.fetch();
    dog.feed(20);
    cat.feed(15);

    // Polymorphism
    let animals: [Animal] = [dog, cat];
    for animal in animals {
        animal.speak();
    }
}
```

### 4.3 Static Methods

```wclang
class MathUtils {
    static fn add(a: int, b: int) -> int {
        return a + b;
    }

    static fn multiply(a: int, b: int) -> int {
        return a * b;
    }

    static const PI = 3.14159;
}

fn main() {
    println(MathUtils::add(3, 4));      // 7
    println(MathUtils::multiply(3, 4)); // 12
    println(MathUtils::PI);              // 3.14159
}
```

---

## 5. Enum và Pattern Matching

### 5.1 Enum cơ bản

```wclang
enum Color {
    Red,
    Green,
    Blue,
    Yellow,
}

fn get_hex(color: Color) -> string {
    return match color {
        Red   => "#FF0000",
        Green => "#00FF00",
        Blue  => "#0000FF",
        Yellow => "#FFFF00",
    };
}

fn main() {
    let c = Red;
    println(get_hex(c));  // #FF0000
}
```

### 5.2 Enum có dữ liệu

```wclang
enum Message {
    Quit,                          // Unit variant
    Move { x: int, y: int },       // Struct-like
    Write(string),                   // Tuple-like
    ChangeColor(int, int, int),      // Tuple nhiều giá trị
}

fn handle(msg: Message) {
    match msg {
        Quit => {
            println("Quitting...");
        },
        Move { x, y } => {
            println("Move to (" + x + ", " + y + ")");
        },
        Write(text) => {
            println("Write: " + text);
        },
        ChangeColor(r, g, b) => {
            println("Color: RGB(" + r + ", " + g + ", " + b + ")");
        },
    };
}

fn main() {
    handle(Quit);
    handle(Move { x: 10, y: 20 });
    handle(Write("Hello!"));
    handle(ChangeColor(255, 128, 0));
}
```

### 5.3 Enum với Result/Optional

```wclang
// Result type
enum Result<T, E> {
    Ok(T),
    Err(E),
}

enum Optional<T> {
    Some(T),
    None,
}

fn safe_divide(a: int, b: int) -> int? {
    if b == 0 {
        return null;
    }
    return a / b;
}

fn find_in_array(arr: [int], target: int) -> int? {
    for i, val in arr {
        if val == target {
            return i;
        }
    }
    return null;
}

fn main() {
    let result = safe_divide(10, 2);
    if result != null {
        println("Result: " + result);
    } else {
        println("Division by zero");
    }

    let idx = find_in_array([1, 2, 3, 4, 5], 3);
    if idx != null {
        println("Found at index: " + idx);
    }
}
```

### 5.4 Pattern matching với Guards

```wclang
fn classify(n: int) -> string {
    return match n {
        x if x > 0 && x < 10  => "Small positive",
        x if x >= 10 && x < 100 => "Medium",
        x if x >= 100           => "Large",
        0                        => "Zero",
        _                        => "Negative or invalid",
    };
}

fn main() {
    println(classify(5));    // Small positive
    println(classify(50));   // Medium
    println(classify(100));   // Large
    println(classify(0));    // Zero
    println(classify(-5));    // Negative or invalid
}
```

### 5.5 Recursive Enum — Linked List

```wclang
enum List<T> {
    Cons(T, Box<List<T>>),
    Nil,
}

fn sum_list(list: List<int>) -> int {
    return match list {
        Cons(head, tail) => head + sum_list(*tail),
        Nil => 0,
    };
}

fn length_list(list: List<int>) -> int {
    return match list {
        Cons(_, tail) => 1 + length_list(*tail),
        Nil => 0,
    };
}

fn main() {
    // Tạo linked list: [1, 2, 3]
    let list = Cons(1, Box(Cons(2, Box(Cons(3, Box(Nil))))));
    println(sum_list(list));     // 6
    println(length_list(list)); // 3
}
```

---

## 6. Trait và Generics

### 6.1 Trait cơ bản

```wclang
trait Drawable {
    fn draw(self);
    fn get_area(self) -> float;
}

trait Serializable {
    fn serialize(self) -> string;
}

class Circle {
    let radius: float;

    init(radius: float) {
        self.radius = radius;
    }
}

impl Drawable for Circle {
    fn draw(self) {
        println("Drawing circle with radius " + self.radius);
    }

    fn get_area(self) -> float {
        return math_pi() * self.radius * self.radius;
    }
}

impl Serializable for Circle {
    fn serialize(self) -> string {
        return json_stringify({ "type": "Circle", "radius": self.radius });
    }
}

fn main() {
    let c = Circle(5.0);
    c.draw();
    println("Area: " + c.get_area());
    println(c.serialize());
}
```

### 6.2 Generic Functions

```wclang
fn swap<T>(a: T, b: T) -> (T, T) {
    return (b, a);
}

fn identity<T>(x: T) -> T {
    return x;
}

fn first<T, U>(pair: (T, U)) -> T {
    return pair[0];
}

fn second<T, U>(pair: (T, U)) -> U {
    return pair[1];
}

fn main() {
    let (x, y) = swap(1, 2);          // x=2, y=1
    println(x);
    println(y);

    let (a, b) = swap("hello", "world");
    println(a);  // world
    println(b);  // hello

    println(identity(42));
    println(identity("test"));
}
```

### 6.3 Generic Class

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

class Pair<T, U> {
    let first: T;
    let second: U;

    init(first: T, second: U) {
        self.first = first;
        self.second = second;
    }
}

fn main() {
    let int_box = Box(42);
    let string_box = Box("Hello");
    let tensor_box = Box(tensor_zeros([3, 3]));

    println(int_box.get());
    println(string_box.get());

    let pair = Pair("key", 42);
    println(pair.first);
    println(pair.second);
}
```

### 6.4 Generic Constraints

```wclang
trait Comparable<T> {
    fn compare_to(self, other: T) -> int;  // -1, 0, 1
}

fn max<T: Comparable<T>>(a: T, b: T) -> T {
    if a.compare_to(b) > 0 {
        return a;
    }
    return b;
}

fn min<T: Comparable<T>>(a: T, b: T) -> T {
    if a.compare_to(b) < 0 {
        return a;
    }
    return b;
}

// Multiple constraints
fn print_debug<T: Drawable, Serializable>(item: T) {
    item.draw();
    println("Serialized: " + item.serialize());
}
```

---

## 7. Xử lý lỗi

### 7.1 Panic và Throw

```wclang
fn divide(a: int, b: int) -> int {
    if b == 0 {
        panic("Division by zero!");
    }
    return a / b;
}

fn access(arr: [int], index: int) -> int {
    if index < 0 || index >= len(arr) {
        throw "Index out of bounds: " + index;
    }
    return arr[index];
}

fn main() {
    try {
        let result = divide(10, 0);
    } catch e {
        println("Caught error: " + to_string(e));
    }

    try {
        let value = access([1, 2, 3], 10);
    } catch err {
        println("Caught: " + err);
    }
}
```

### 7.2 Try/Catch/Finally

```wclang
fn process_file(path: string) {
    var connection = null;

    try {
        println("Opening connection...");
        let data = file_read(path);
        let parsed = json_parse(data);
        println("Processed: " + to_string(parsed));
    } catch e {
        println("Error: " + to_string(e));
    } finally {
        println("Cleanup: closing connection");
    }

    println("Done");
}

fn main() {
    process_file("data.json");
    println("---");
    process_file("nonexistent.json");
}
```

### 7.3 Custom Error Type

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
    if data["age"] > 150 {
        throw ValidationError("age", "Age is unrealistic");
    }
    if data["email"] == "" {
        throw ValidationError("email", "Email is required");
    }
    println("Validation passed!");
}

fn main() {
    try {
        validate_user({ "name": "John", "age": -5, "email": "john@example.com" });
    } catch e is ValidationError {
        println("Field: " + e.field + ", Error: " + e.message);
    } catch e {
        println("Unknown error: " + to_string(e));
    }
}
```

---

## 8. Quản lý bộ nhớ

### 8.1 Ownership cơ bản

```wclang
fn main() {
    let s1 = "hello";
    let s2 = s1;         // Ownership chuyển từ s1 sang s2
    println(s2);          // ✅ s2 là owner
    // println(s1);       // ❌ LỖI: s1 không còn owner
}
```

### 8.2 Borrowing

```wclang
fn print_length(s: string) {
    println(len(s));  // Borrow read-only
}

fn main() {
    let text = "Hello, World!";
    print_length(text);  // Borrow text
    println(text);        // text vẫn dùng được
}
```

### 8.3 Borrow Checker

```wclang
// ❌ SAI
fn invalid_borrow() {
    let mut data = [1, 2, 3];
    let first = &data[0];  // Immutable borrow
    data.push(4);          // ❌ Mutable borrow conflict!
    println(first);
}

// ✅ ĐÚNG
fn valid_borrow() {
    let mut data = [1, 2, 3];
    {
        let first = &data[0];  // Borrow trong block
        println(first);
    }  // first borrow kết thúc
    data.push(4);  // ✅ Giờ mới mutable
}
```

### 8.4 Move semantics

```wclang
fn consume(value: string) {
    println("Consumed: " + value);
}

fn main() {
    let s = "hello";
    consume(s);  // s được move vào consume
    // println(s);  // ❌ s đã bị move
}
```

---

## 9. Lập trình bất đồng bộ

### 9.1 Async Functions

```wclang
async fn fetch_data(url: string) -> string {
    let response = await http_get(url);
    return response["body"];
}

async fn process() {
    let data = await fetch_data("https://api.example.com/data");
    println("Data length: " + len(data));
}
```

### 9.2 Awaiting Multiple Futures

```wclang
async fn fetch_all() {
    // Parallel execution
    let results = await [
        fetch_data("https://api.example.com/1"),
        fetch_data("https://api.example.com/2"),
        fetch_data("https://api.example.com/3"),
    ];
    println("Fetched " + len(results) + " responses");
}
```

### 9.3 Spawning Tasks

```wclang
async fn background_task(id: int) {
    await sleep(100);
    println("Task " + id + " completed");
}

async fn main() {
    spawn background_task(1);
    spawn background_task(2);
    spawn background_task(3);
    await sleep(500);
    println("All spawned!");
}
```

### 9.4 Channels

```wclang
async fn producer(ch: Channel<string>) {
    for i in 0..5 {
        await ch.send("Message " + i);
        await sleep(50);
    }
    await ch.close();
}

async fn consumer(ch: Channel<string>) {
    loop {
        match await ch.recv() {
            Some(msg) => println("Received: " + msg),
            None      => break,
        }
    }
}

async fn main() {
    let ch = async.create_channel("demo", 10);
    spawn producer(ch);
    spawn consumer(ch);
    await sleep(1000);
}
```

### 9.5 Async File I/O

```wclang
async fn async_file_demo() {
    // Write
    await async.write_file("test.txt", "Hello, async world!");

    // Read
    let content = await async.read_file("test.txt");
    println(content);

    // Chunked read cho file lớn
    let chunks = await async.read_file_chunked("large.bin", 1024);
    println("Read " + len(chunks) + " chunks");
}
```

### 9.6 Async HTTP Client

```wclang
async fn http_demo() {
    let response = await http_get("https://api.example.com/data");
    println("Status: " + response["status"]);
    println("Body: " + response["body"]);

    let post_data = { "name": "WClang", "version": "4.0" };
    let post_response = await http_post("https://api.example.com/submit", post_data);
    println("Post status: " + post_response["status"]);
}
```

---

## 10. Tensor và AI

### 10.1 Tạo Tensor

```wclang
fn main() {
    // Tensor zeros/ones/rand
    let zeros = tensor_zeros([3, 3]);
    let ones = tensor_ones([2, 3, 4]);
    let random = tensor_rand([100, 100]);

    // Tensor literal
    let matrix = tensor[[1.0, 2.0], [3.0, 4.0]];
    let vector = tensor[[1.0, 2.0, 3.0]];

    // Tensor from array
    let from_arr = tensor_from([1.0, 2.0, 3.0]);

    println("Matrix shape: " + tensor_shape(matrix));
}
```

### 10.2 Matrix Multiplication

```wclang
fn main() {
    let a = tensor[[1.0, 2.0], [3.0, 4.0]];
    let b = tensor[[5.0, 6.0], [7.0, 8.0]];

    // Matrix multiply
    let c = a @ b;
    println("Result shape: " + tensor_shape(c));

    // Element-wise
    let sum = a + b;
    let scaled = a * 2.0;
}
```

### 10.3 Neural Network Layer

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
    println("Output shape: " + tensor_shape(output));
}
```

### 10.4 Activation Functions

```wclang
fn main() {
    let x = tensor[[-1.0, 0.0, 1.0], [2.0, -2.0, 0.5]];

    let relued = tensor_relu(x);
    let sigm = tensor_sigmoid(x);
    let tanh = tensor_tanh(x);
    let softmaxed = tensor_softmax(x);
    let gelued = tensor_gelu(x);
    let silued = tensor_silu(x);
}
```

### 10.5 Convolution

```wclang
fn main() {
    // Image: batch=1, channels=3, height=32, width=32
    let image = tensor_rand([1, 3, 32, 32]);

    // Conv kernel: out_channels=16, in_channels=3, kernel=3x3
    let kernel = tensor_rand([16, 3, 3, 3]);

    // 2D Convolution
    let conv_out = conv2d(image, kernel, stride=1, padding=1);
    println("Conv output shape: " + tensor_shape(conv_out));

    // Max pooling
    let pooled = max_pool2d(conv_out, kernel_size=2, stride=2);
    println("Pooled shape: " + tensor_shape(pooled));
}
```

### 10.6 Auto-grad

```wclang
fn main() {
    let x = tensor[[1.0, 2.0], [3.0, 4.0]];
    x.requires_grad = true;

    let y = x @ tensor[[1.0, 0.0], [0.0, 1.0]];
    let loss = tensor_sum(y);

    loss.backward();
    println("Gradient shape: " + tensor_shape(x.grad));
    println("Gradient:\n" + x.grad);
}
```

---

## 11. Thị giác máy tính

### 11.1 Đọc và xử lý ảnh

```wclang
fn main() {
    // Đọc ảnh
    let img = img_read("photo.jpg");
    println("Original shape: " + tensor_shape(img));

    // Resize
    let resized = img_resize(img, 640, 480);
    println("Resized shape: " + tensor_shape(resized));

    // Grayscale
    let gray = img_grayscale(resized);

    // Blur
    let blurred = img_blur(gray, 5);

    // Threshold
    let binary = img_threshold(blurred, 128);

    // Edge detection
    let edges = img_edge_detect(blurred);

    // Lưu kết quả
    img_write(blurred, "output_blurred.png");
    img_write(edges, "output_edges.png");
}
```

### 11.2 Face Detection

```wclang
fn main() {
    let img = img_read("photo.jpg");

    // Face detection (Haar cascade)
    let faces = detect_faces(img);
    println("Found " + len(faces) + " faces");

    // Vẽ bounding boxes
    var annotated = img;
    for face in faces {
        let [x, y, w, h] = face;
        annotated = img_draw_rect(annotated, x, y, w, h, [255, 0, 0]);
    }

    img_write(annotated, "faces_annotated.png");
}
```

### 11.3 Webcam và Streaming

```wclang
fn main() {
    // Liệt kê webcam
    let cameras = webcam_list();
    println("Available cameras: " + to_string(cameras));

    // Đọc 1 frame
    let frame = webcam_read(0);
    img_write(frame, "snapshot.png");
    println("Snapshot saved!");

    // MJPEG HTTP stream (~30 FPS)
    println("Starting MJPEG stream at http://localhost:8080");
    webcam_stream(0, 8080);
}
```

### 11.4 Full CV Pipeline

```wclang
fn process_photo(input_path: string, output_path: string) {
    // 1. Đọc
    let img = img_read(input_path);

    // 2. Resize
    let resized = img_resize(img, 640, 480);

    // 3. Grayscale
    let gray = img_grayscale(resized);

    // 4. Blur
    let blurred = img_blur(gray, 5);

    // 5. Edge detection
    let edges = img_edge_detect(blurred);

    // 6. Threshold
    let binary = img_threshold(edges, 128);

    // 7. Annotate faces
    let faces = detect_faces(resized);
    var result = resized;
    for face in faces {
        let [x, y, w, h] = face;
        result = img_draw_rect(result, x, y, w, h, [255, 0, 0]);
    }

    // 8. Lưu
    img_write(result, output_path);
    println("Done: " + output_path);
}
```

---

## 12. Web Server

### 12.1 HTTP Server DSL

```wclang
server MyServer {
    route "GET" "/health" {
        return "OK";
    }

    route "GET" "/api/info" {
        return json_stringify({
            "name": "WClang Server",
            "version": "4.0",
            "status": "running",
        });
    }

    route "GET" "/api/echo" {
        let message = request.query["message"] ?: "Hello";
        return json_stringify({ "echo": message });
    }

    route "POST" "/api/submit" {
        let body = request.body;
        let parsed = json_parse(body);
        println("Received: " + to_string(parsed));
        return json_stringify({ "status": "received" });
    }
}

fn main() {
    println("Starting server at http://localhost:8080");
    start_server(8080);
}
```

### 12.2 REST API với ML

```wclang
class MLModel {
    let name: string;

    init(name: string) {
        self.name = name;
    }

    fn predict(self, input: tensor) -> tensor {
        // Simplified inference
        let weights = tensor_rand([784, 10]);
        return input @ weights;
    }
}

let model = MLModel("MNIST_Classifier");

server MLServer {
    route "GET" "/" {
        return json_stringify({
            "model": model.name,
            "status": "ready",
        });
    }

    route "POST" "/predict" {
        let body = request.body;
        let data = json_parse(body);
        let input = tensor_from(data["input"]);

        let prediction = model.predict(input);

        return json_stringify({
            "prediction": tensor_to_array(prediction),
            "model": model.name,
        });
    }
}

fn main() {
    println("ML Server at http://localhost:9000");
    start_server(9000);
}
```

### 12.3 WebSocket Chat

```wclang
server ChatServer {
    route "WS" "/chat" {
        let ws = websocket.accept();

        websocket.on("message", |data| {
            println("Message: " + data);
            ws.send("Echo: " + data);
        });

        websocket.on("close", || {
            println("Client left");
        });
    }
}

fn main() {
    println("Chat server at ws://localhost:8080/chat");
    start_server(8080);
}
```

---

## 13. Best Practices

### 13.1 Code Organization

```wclang
// Tổ chức bằng module
// Trong file math_utils.wc
pub fn calculate_stats(data: [float]) -> Map {
    return {
        "sum": math_sum(data),
        "mean": math_mean(data),
        "std": math_std(data),
        "min": math_min(data),
        "max": math_max(data),
    };
}

// Trong main.wc
from "math_utils" import { calculate_stats };

fn main() {
    let data = [1.0, 2.0, 3.0, 4.0, 5.0];
    let stats = calculate_stats(data);
    println(stats);
}
```

### 13.2 Error Handling

```wclang
// ✅ ĐÚNG: Handle lỗi rõ ràng
fn read_config(path: string) -> Map? {
    if !file_exists(path) {
        println("Config not found: " + path);
        return null;
    }
    let content = file_read(path);
    let data = json_parse(content);
    return data;
}

fn main() {
    let config = read_config("config.json");
    if config != null {
        println("Loaded: " + to_string(config));
    } else {
        println("Using default config");
    }
}

// ❌ SAI: Ignore lỗi
fn bad_read() {
    let data = json_parse(invalid_json);  // Không handle lỗi!
}
```

### 13.3 Memory Efficiency

```wclang
// ✅ ĐÚNG: Reuse buffer
fn efficient_concat(items: [string]) -> string {
    let results: [string] = [];
    for item in items {
        push(results, item);
    }
    return join(results, ", ");
}

// ❌ SAI: String concatenation trong loop
fn bad_concat(items: [string]) -> string {
    let result = "";
    for item in items {
        result = result + item + ", ";  // Tạo string mới mỗi lần!
    }
    return result;
}

// ✅ ĐÚNG: Pre-allocate khi biết size
fn preallocate() {
    let size = 1000;
    let arr: [int] = [];
    // Hoặc dùng array_fill
    // let arr = array_fill(size, 0);
    for i in 0..size {
        push(arr, compute(i));
    }
}
```

### 13.4 Async Best Practices

```wclang
// ✅ ĐÚNG: Parallel execution
async fn fetch_all_parallel(urls: [string]) {
    let results = await urls |> map(|url| fetch_data(url));
    println("All " + len(results) + " done!");
}

// ❌ SAI: Sequential khi không cần
async fn bad_fetch_all(urls: [string]) {
    for url in urls {
        let result = await fetch_data(url);  // Chậm!
        println(result);
    }
}

// ✅ ĐÚNG: Use channels cho producer-consumer
async fn pipeline_demo() {
    let ch = async.create_channel("pipeline", 100);

    spawn || {
        for i in 0..1000 {
            await ch.send(i);
        }
        ch.close();
    };

    let sum = 0;
    for val in ch {
        sum = sum + val;
    }
    println("Sum: " + sum);
}
```

### 13.5 Naming Conventions

```wclang
// Variables: camelCase
let userName = "Alice";
let maxRetries = 3;
let isActive = true;

// Constants: SCREAMING_SNAKE_CASE
const MAX_BUFFER_SIZE = 1024;
const DEFAULT_TIMEOUT_MS = 5000;
const API_BASE_URL = "https://api.example.com";

// Functions: snake_case
fn calculate_total() -> int { }
fn process_batch() { }
fn validate_email() -> bool { }

// Classes: PascalCase
class UserAccount { }
class DataProcessor { }
class NeuralNetwork { }

// Traits: PascalCase
trait Serializable { }
trait Drawable { }
```

### 13.6 Performance Tips

```wclang
// ✅ Dùng vectorized operations
fn bad_sum(data: [float]) -> float {
    let sum = 0.0;
    for val in data {
        sum = sum + math_sqrt(val);  // Chậm
    }
    return sum;
}

fn good_sum(data: [float]) -> float {
    // Dùng pipe với map
    return data
        |> map(|x| math_sqrt(x))
        |> math_sum;
}

// ✅ Dùng tensor cho numerical computation
fn bad_matrix_mult(a: [float], b: [float], n: int) -> [float] {
    // Manual triple loop — rất chậm
    let result: [float] = [];
    for i in 0..n {
        for j in 0..n {
            var sum = 0.0;
            for k in 0..n {
                sum = sum + a[i * n + k] * b[k * n + j];
            }
            push(result, sum);
        }
    }
    return result;
}

fn good_matrix_mult(a: tensor, b: tensor) -> tensor {
    return a @ b;  // BLAS optimized
}
```

---

## Next Steps

- [Standard Library Reference](STDLIB_REFERENCE.md) — Danh sách đầy đủ 150+ built-in functions
- [Compiler Internals](COMPILER_INTERNALS.md) — Cách WClang hoạt động bên trong
- [Performance Guide](PERFORMANCE.md) — Hướng dẫn tối ưu hiệu năng
- [Examples Directory](../examples/) — Ví dụ minh họa đầy đủ
