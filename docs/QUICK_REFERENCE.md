# WClang Quick Reference

> **Phiên bản:** WClang v0.5.0 | Cheatsheet ngắn gọn cho lập trình viên WClang. Mọi thứ bạn cần trong một trang.

---

## Variables & Types

```wclang
let x = 10;            // immutable
var y = 20;            // mutable
const PI = 3.14159;    // constant

let name: string = "WClang";
let items: [int] = [1, 2, 3];
let ptr: *int = @value;
let opt: int? = null;
```

### Primitive Types
```
int, float, string, bool, char, null, void, any
```

---

## Functions

```wclang
fn add(a: int, b: int) -> int { a + b }

fn greet(name: string) {
    print("Hello, " + name + "!");
}

fn swap<T>(a: T, b: T) -> (T, T) { (b, a) }

// Lambda / Closure
let double = |x| x * 2;
let add = |a, b| a + b;
```

---

## Classes

```wclang
class Point {
    let x: float;
    let y: float;
    let mut label: string;

    init(x: float, y: float) {
        self.x = x;
        self.y = y;
        self.label = "origin";
    }

    fn distance_to(self, other: Point) -> float {
        math_sqrt((self.x - other.x) ** 2 + (self.y - other.y) ** 2)
    }
}

let p = Point(3.0, 4.0);
p.label = "A";
print(p.distance_to(Point(0.0, 0.0)));
```

### Inheritance
```wclang
class Dog < Animal {
    init(name: string) { super.init(name); }
    override fn speak(self) { print(self.name + " says Woof!"); }
    fn fetch(self) { self.energy -= 10; }
}
```

---

## Enum & Pattern Matching

```wclang
enum Message {
    Quit,
    Move { x: int, y: int },
    Write(string),
}

fn handle(msg: Message) {
    match msg {
        Quit => print("Quit"),
        Move { x, y } => print("Move to (" + x + ", " + y + ")"),
        Write(text) => print("Write: " + text),
        _ => print("Unknown"),
    };
}
```

---

## Traits & Generics

```wclang
trait Drawable {
    fn draw(self);
    fn get_area(self) -> float;
}

impl Drawable for Circle {
    fn draw(self) { print("Circle"); }
    fn get_area(self) -> float { math_pi() * self.radius ** 2; }
}

class Box<T> {
    let value: T;
    init(value: T) { self.value = value; }
    fn get(self) -> T { self.value; }
}
```

---

## Control Flow

```wclang
if x > 0 { print("positive") }
else if x < 0 { print("negative") }
else { print("zero") }

while i < 10 {
    i += 1;
    if i == 5 { continue; }
    if i == 8 { break; }
}

for item in [1, 2, 3] { print(item); }
for i in 0..100 step 5 { print(i); }
for i, val in items { print(i + ": " + val); }
```

---

## Error Handling

```wclang
try {
    let data = json_parse(input);
} catch e {
    print("Error: " + to_string(e));
} finally {
    cleanup();
}

throw "custom error";
panic("Division by zero!");
```

---

## Memory Safety

```wclang
let s1 = "hello";
let s2 = s1;       // move — s1 không dùng được
// print(s1);       // ❌ lỗi

let ref = &data;   // immutable borrow
let mut_ref = &mut data;  // mutable borrow

defer { cleanup(); }
drop(value);
unsafe { raw_pointer_access(); }
```

---

## Async / Concurrency

```wclang
async fn fetch(url: string) -> string {
    let resp = await http_get(url);
    return resp["body"];
}

spawn fetch("https://api.example.com");

let ch = async.create_channel("data", 10);
async.send(ch, "msg");
let msg = await async.recv(ch);
```

---

## Tensor & ML

```wclang
let t = tensor[[1.0, 2.0], [3.0, 4.0]];
let zeros = tensor_zeros([3, 3]);
let random = tensor_rand([100, 100]);

let c = a @ b;                    // matrix multiply
let relu = tensor_relu(t);
let softmaxed = tensor_softmax(t);

class NeuralLayer {
    init(input: int, output: int) { ... }
    fn forward(self, input: tensor) -> tensor { ... }
}
```

---

## Computer Vision

```wclang
let img = img_read("photo.jpg");
let gray = img_grayscale(img);
let edges = img_edge_detect(gray);
let blurred = img_blur(img, 5);
let resized = img_resize(img, 640, 480);
let rotated = img_rotate(img, 90);
let flipped = img_flip(img, "h");
img_write(annotated, "output.png");

let faces = detect_faces(img);

let frame = webcam_read(0);
webcam_stream(0, 8080);  // MJPEG stream
```

---

## Web Server

```wclang
server MyServer {
    route "GET" "/health" {
        return "OK";
    }
    route "POST" "/api/data" {
        let body = request.body;
        return json_stringify({ "received": body });
    }
}
start_server(8080);
```

---

## Pipe Operator

```wclang
let result = [1, 2, 3, 4, 5]
    |> filter(|x| x % 2 == 0)
    |> map(|x| x * x)
    |> math_sum;
// result = 20

5 |> double |> add_ten  // = 20
```

---

## String Operations

```wclang
let s = "  Hello, World!  ";
len(s);                  // 17
trim(s);                 // "Hello, World!"
split("a,b,c", ",");   // ["a", "b", "c"]
join(["a","b"], ", ");  // "a, b"
substring("Hello", 0, 5);  // "Hello"
replace("hello", "l", "L");  // "heLLo"
contains("hello", "ell");   // true
index_of("hello", "l");    // 2
to_upper(s); to_lower(s);
```

---

## Array Operations

```wclang
let arr = [3, 1, 4, 1, 5];
push(arr, 9);              // thêm
let last = pop(arr);         // lấy cuối
insert(arr, 2, 99);         // chèn
remove(arr, 2);              // xóa
sort(arr);                   // sắp xếp
find(arr, 4);               // vị trí
contains(arr, 3);          // true/false
array_reverse(arr);
array_map(arr, |x| x * 2);
array_filter(arr, |x| x > 2);
array_reduce(arr, |a, b| a + b, 0);
```

---

## Map/Object

```wclang
let m = { "name": "Alice", "age": 30 };
m["name"];                   // "Alice"
m["age"] = 31;
map_keys(m);                 // ["name", "age"]
map_has(m, "email");         // false
map_merge(a, b);
```

---

## JSON & CSV

```wclang
let obj = json_parse('{"name": "Alice"}');
let json = json_stringify(obj);
json_read("config.json");
json_write(data, "out.json");

let data = csv_read("sales.csv");
let filtered = df_filter(data, "price", ">", 100);
let sorted = df_sort(data, "date", true);
let grouped = df_group(data, "category");
let stats = df_describe(data);
```

---

## Math

```wclang
math_sqrt(16.0);       // 4.0
math_pow(2.0, 10.0);   // 1024.0
math_abs(-5);
math_sin(math_pi() / 2.0);  // 1.0
math_sum([1.0, 2.0]);
math_mean([1.0, 2.0]);
math_std([1.0, 2.0, 3.0]);
math_random();           // [0, 1)
math_linspace(0.0, 1.0, 5);  // [0.0, 0.25, 0.5, 0.75, 1.0]
math_random_int(1, 6);   // xúc xắc
```

---

## Performance Attributes

```wclang
@inline fn fast_add(a, b) { a + b }
@noalloc fn stack_only(x) { x * 2 }
@pure fn pure_fn(x) { x * x + 1.0 }
const SIZE = comptime { 1024 * 64 };
```

---

## Testing

```wclang
test.run("Math", || {
    test.assert_eq(add(2, 3), 5);
    test.assert_true(x > 0);
    test.assert_contains("hello", "ell");
});
test.bench("sort", || { sort_large_array(); });
```

---

## Redis Cache

```wclang
let redis = cache.connect("redis://localhost:6379");
cache.set("key", { "name": "Alice" });
let val = cache.get("key");
cache.delete("key");
cache.expire("token", 3600);
cache.lpush("queue", "item");
cache.publish("channel", "message");
```

---

## Logging

```wclang
log_info("User logged in", { "user_id": 123 });
log_warn("Rate limited");
log_error("Connection failed");
log.set_level("info");
log.set_format("json");
```

---

## Import / Module

```wclang
import "utils";
from "math" import { add, subtract };
from "utils" import { fn as alias };
use module::submodule;
export { add, multiply };
```

---

## CLI Reference

```bash
wclang run hello.wc           # Run program
wclang check hello.wc          # Type check
wclang check hello.wc --explain   # Safety certificate
wclang fix hello.wc           # Auto-fix errors
wclang lower hello.wc         # Export IR (JSON)
wclang compile-jvm hello.wc    # → JVM bytecode
wclang compile-c hello.wc     # → C code
```

---

## Operators Quick Lookup

| Toán tử | Mô tả |
|----------|--------|
| `== != < <= > >=` | So sánh |
| `&& \|\| !` | Logic |
| `+ - * / %` | Số học |
| `+= -= *= /=` | Gán augmented |
| `& \| ^ ~ << >>` | Bitwise |
| `@` | Matrix multiply |
| `\|>` | Pipe |
| `..` `...` | Range |
| `?:` | Ternary / Elvis |
| `?.` | Optional chaining |
| `->` `=>` | Arrow / Match arm |
| `&` `&mut` | Borrow |
| `::` | Namespace |
| `as` | Cast |
