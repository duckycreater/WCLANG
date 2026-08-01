# WClang Standard Library Reference

> **Phiên bản:** WClang v0.5.0 | **Cập nhật:** May 2026
> **Tổng số hàm:** 150+ built-in functions

---

## Mục lục

1. [Core I/O](#1-core-io)
2. [Type Conversion](#2-type-conversion)
3. [Math Module](#3-math-module)
4. [String Module](#4-string-module)
5. [Array Module](#5-array-module)
6. [Map/Object Module](#6-mapobject-module)
7. [File System Module](#7-file-system-module)
8. [JSON Module](#8-json-module)
9. [CSV & DataFrame Module](#9-csv--dataframe-module)
10. [Tensor Module](#10-tensor-module)
11. [Computer Vision Module](#11-computer-vision-module)
12. [HTTP Client Module](#12-http-client-module)
13. [Async Runtime Module](#13-async-runtime-module)
14. [Structured Logging Module](#14-structured-logging-module)
15. [Testing Module](#15-testing-module)
16. [Redis Cache Module](#16-redis-cache-module)
17. [WebSocket Module](#17-websocket-module)
18. [Time & System Module](#18-time--system-module)
19. [Error Handling](#19-error-handling)

---

## 1. Core I/O

### `print`

In giá trị ra stdout (không có newline).

```wclang
print(value: any) -> void
```

**Ví dụ:**

```wclang
print("Hello");          // "Hello"
print(42);               // "42"
print([1, 2, 3]);       // "[1, 2, 3]"
print({ "a": 1 });        // {"a": 1}
```

---

### `println`

In giá trị ra stdout với newline.

```wclang
println(value: any) -> void
```

**Ví dụ:**

```wclang
println("Line 1");
println("Line 2");
// Output:
// Line 1
// Line 2
```

---

### `format`

Format string với các giá trị.

```wclang
format(template: string, args: [any]) -> string
```

**Ví dụ:**

```wclang
let name = "Alice";
let age = 30;
let result = format("Name: {}, Age: {}", [name, age]);
// "Name: Alice, Age: 30"

format("{}, {}!", ["Hello", "World"]);    // "Hello, World!"
format("x = {}, y = {}", [1, 2]);       // "x = 1, y = 2"
```

---

### `input`

Đọc input từ user.

```wclang
input() -> string
input(prompt: string) -> string
```

**Ví dụ:**

```wclang
let name = input("Enter your name: ");
println("Hello, " + name + "!");

let age = input();  // Không có prompt
```

---

### `typeof`

Trả về tên kiểu dữ liệu của giá trị.

```wclang
typeof(value: any) -> string
```

**Trả về:** `"int"`, `"float"`, `"string"`, `"bool"`, `"array"`, `"map"`, `"function"`, `"class"`, `"tensor"`, `"null"`

**Ví dụ:**

```wclang
typeof(42);              // "int"
typeof(3.14);           // "float"
typeof("hello");         // "string"
typeof(true);            // "bool"
typeof([1, 2]);          // "array"
typeof({"a": 1});         // "map"
typeof(null);            // "null"
```

---

### `size_of`

Trả về kích thước (bytes) của giá trị.

```wclang
size_of(value: any) -> int
```

**Ví dụ:**

```wclang
size_of(42);           // 8 (int64)
size_of(3.14);         // 8 (float64)
size_of("hello");      // 6 (5 chars + null)
size_of([1, 2, 3]);   // 24 (3 * 8 bytes)
```

---

### `assert`

Kiểm tra điều kiện, panic nếu false.

```wclang
assert(condition: bool) -> void
assert(condition: bool, message: string) -> void
```

**Ví dụ:**

```wclang
assert(x > 0);
assert(len(arr) > 0, "Array must not be empty");
```

---

## 2. Type Conversion

### `to_int`

Chuyển đổi sang số nguyên.

```wclang
to_int(value: string | float | bool) -> int
```

**Ví dụ:**

```wclang
to_int("42");           // 42
to_int(3.14);           // 3 (floor)
to_int("123.45");        // 123
to_int(true);            // 1
to_int(false);          // 0
```

---

### `to_float`

Chuyển đổi sang số thực.

```wclang
to_float(value: string | int) -> float
```

**Ví dụ:**

```wclang
to_float("3.14");       // 3.14
to_float(42);            // 42.0
to_float("123");         // 123.0
```

---

### `to_string`

Chuyển đổi sang chuỗi.

```wclang
to_string(value: any) -> string
```

**Ví dụ:**

```wclang
to_string(42);           // "42"
to_string(3.14);          // "3.14"
to_string([1, 2, 3]);    // "[1, 2, 3]"
to_string(true);          // "true"
```

---

### `bool`

Chuyển đổi sang boolean.

```wclang
bool(value: any) -> bool
```

**Truthy:** Tất cả giá trị khác `null`, `false`, `0`, `""`, `[]`

**Ví dụ:**

```wclang
bool(1);           // true
bool(0);           // false
bool("hello");     // true
bool("");          // false
bool([]);          // false
bool(null);        // false
```

---

### `clone`

Tạo bản sao sâu (deep clone) của giá trị.

```wclang
clone(value: any) -> any
```

**Ví dụ:**

```wclang
let a = [1, 2, 3];
let b = clone(a);
b[0] = 99;
print(a[0]);  // 1 (a không bị ảnh hưởng)
print(b[0]);  // 99
```

---

### `hash`

Tính hash value.

```wclang
hash(value: any) -> int
```

**Ví dụ:**

```wclang
hash("hello");    // 1234... (integer hash)
hash(42);         // 42
hash([1, 2]);     // hash của array
```

---

### `parse_int`

Parse chuỗi thành số nguyên.

```wclang
parse_int(s: string) -> int?
parse_int(s: string, radix: int) -> int?
```

**Ví dụ:**

```wclang
parse_int("42");           // 42
parse_int("1010", 2);      // 10 (binary)
parse_int("FF", 16);       // 255 (hex)
```

---

### `parse_float`

Parse chuỗi thành số thực.

```wclang
parse_float(s: string) -> float?
```

**Ví dụ:**

```wclang
parse_float("3.14");       // 3.14
parse_float("123.45e-2");   // 1.2345
```

---

## 3. Math Module

### `abs`

Giá trị tuyệt đối.

```wclang
abs(x: int | float) -> int | float
```

**Ví dụ:**

```wclang
abs(-5);             // 5
abs(-3.14);          // 3.14
abs(10);             // 10
```

---

### `min`

Giá trị nhỏ nhất của mảng.

```wclang
min(arr: [int | float]) -> int | float
```

**Ví dụ:**

```wclang
min([3, 1, 4, 1, 5]);   // 1
min([-5, 0, 5]);          // -5
```

---

### `max`

Giá trị lớn nhất của mảng.

```wclang
max(arr: [int | float]) -> int | float
```

**Ví dụ:**

```wclang
max([3, 1, 4, 1, 5]);   // 5
max([-5, 0, 5]);          // 5
```

---

### `sqrt`

Căn bậc hai.

```wclang
sqrt(x: float) -> float
```

**Ví dụ:**

```wclang
sqrt(16.0);              // 4.0
sqrt(2.0);               // 1.4142135...
sqrt(100.0);             // 10.0
```

---

### `pow`

Lũy thừa.

```wclang
pow(base: float, exp: float) -> float
```

**Ví dụ:**

```wclang
pow(2.0, 10.0);         // 1024.0
pow(3.0, 0.5);           // 1.732... (sqrt of 3)
pow(2.0, -1.0);         // 0.5
```

---

### `log`

Logarithm tự nhiên (cơ số e).

```wclang
log(x: float) -> float
```

**Ví dụ:**

```wclang
log(math_e());            // 1.0
log(1.0);               // 0.0
log(10.0);              // 2.302...
```

---

### `log10`

Logarithm cơ số 10.

```wclang
log10(x: float) -> float
```

---

### `log2`

Logarithm cơ số 2.

```wclang
log2(x: float) -> float
```

---

### `exp`

e^x.

```wclang
exp(x: float) -> float
```

**Ví dụ:**

```wclang
exp(1.0);               // 2.71828... (math_e())
exp(0.0);               // 1.0
exp(2.0);               // 7.389...
```

---

### `sin` / `cos` / `tan`

Hàm lượng giác (radians).

```wclang
sin(x: float) -> float
cos(x: float) -> float
tan(x: float) -> float
```

**Ví dụ:**

```wclang
sin(math_pi() / 2.0);   // 1.0
cos(0.0);                // 1.0
tan(math_pi() / 4.0);    // 1.0
```

---

### `asin` / `acos` / `atan` / `atan2`

Hàm lượng giác ngược.

```wclang
asin(x: float) -> float
acos(x: float) -> float
atan(x: float) -> float
atan2(y: float, x: float) -> float
```

---

### `floor` / `ceil` / `round`

Hàm làm tròn.

```wclang
floor(x: float) -> float
ceil(x: float) -> float
round(x: float) -> float
```

**Ví dụ:**

```wclang
floor(3.7);              // 3.0
ceil(3.2);               // 4.0
round(3.5);              // 4.0
round(3.4);              // 3.0
```

---

### `math_sum`

Tổng các phần tử mảng.

```wclang
math_sum(arr: [float]) -> float
```

**Ví dụ:**

```wclang
math_sum([1.0, 2.0, 3.0, 4.0, 5.0]);  // 15.0
math_sum([]);                           // 0.0
```

---

### `math_mean`

Trung bình cộng.

```wclang
math_mean(arr: [float]) -> float
```

**Ví dụ:**

```wclang
math_mean([1.0, 2.0, 3.0, 4.0, 5.0]);  // 3.0
```

---

### `math_std`

Độ lệch chuẩn.

```wclang
math_std(arr: [float]) -> float
```

**Ví dụ:**

```wclang
math_std([2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]);  // 2.0
```

---

### `math_random`

Số ngẫu nhiên trong khoảng [0, 1).

```wclang
math_random() -> float
```

**Ví dụ:**

```wclang
math_random();            // 0.5488135...
math_random();            // 0.7151893...
```

---

### `math_random_int`

Số nguyên ngẫu nhiên trong khoảng [min, max].

```wclang
math_random_int(min: int, max: int) -> int
```

**Ví dụ:**

```wclang
math_random_int(1, 6);   // 1-6 (như xúc xắc)
math_random_int(0, 100);  // 0-100
```

---

### `math_linspace`

Tạo mảng các điểm cách đều nhau.

```wclang
math_linspace(start: float, end: float, n: int) -> [float]
```

**Ví dụ:**

```wclang
math_linspace(0.0, 1.0, 5);   // [0.0, 0.25, 0.5, 0.75, 1.0]
math_linspace(1.0, 3.0, 3);    // [1.0, 2.0, 3.0]
math_linspace(0.0, 10.0, 11);   // [0, 1, 2, ..., 10]
```

---

### `math_pi`

Hằng số PI.

```wclang
math_pi() -> float  // 3.14159265359...
```

---

### `math_e`

Hằng số e (Euler).

```wclang
math_e() -> float  // 2.71828182846...
```

---

## 4. String Module

### `len` (string)

Độ dài chuỗi.

```wclang
len(s: string) -> int
```

**Ví dụ:**

```wclang
len("hello");           // 5
len("");                // 0
len("WClang");          // 6
```

---

### `trim`

Loại bỏ khoảng trắng đầu và cuối.

```wclang
trim(s: string) -> string
```

**Ví dụ:**

```wclang
trim("  hello  ");              // "hello"
trim("\t\ntest\t\n");            // "test"
```

---

### `to_upper` / `to_lower`

Chuyển đổi hoa/thường.

```wclang
to_upper(s: string) -> string
to_lower(s: string) -> string
```

**Ví dụ:**

```wclang
to_upper("hello");              // "HELLO"
to_lower("WORLD");              // "world"
```

---

### `split`

Tách chuỗi theo delimiter.

```wclang
split(s: string, delimiter: string) -> [string]
```

**Ví dụ:**

```wclang
split("a,b,c,d", ",");             // ["a", "b", "c", "d"]
split("hello world", " ");          // ["hello", "world"]
split("one|two|three", "|");         // ["one", "two", "three"]
split("hello", "");                  // ["h", "e", "l", "l", "o"]
```

---

### `join`

Nối mảng chuỗi với separator.

```wclang
join(arr: [string], separator: string) -> string
```

**Ví dụ:**

```wclang
join(["a", "b", "c"], ", ");        // "a, b, c"
join(["hello", "world"], "-");        // "hello-world"
join(["x"], ", ");                    // "x"
```

---

### `substring`

Trích xuất chuỗi con.

```wclang
substring(s: string, start: int, end: int) -> string
```

**Ví dụ:**

```wclang
substring("Hello, World!", 0, 5);     // "Hello"
substring("Hello, World!", 7, 12);   // "World"
substring("Hello", 1, 4);            // "ell"
```

---

### `replace`

Thay thế chuỗi con.

```wclang
replace(s: string, from: string, to: string) -> string
```

**Ví dụ:**

```wclang
replace("hello world", "world", "WClang");   // "hello WClang"
replace("aaa", "a", "b");                     // "bbb"
replace("hello", "l", "L");                  // "heLLo" (thay tất cả)
```

---

### `contains`

Kiểm tra chuỗi con có tồn tại không.

```wclang
contains(s: string, substring: string) -> bool
```

**Ví dụ:**

```wclang
contains("hello world", "world");    // true
contains("hello", "xyz");            // false
```

---

### `index_of`

Tìm vị trí chuỗi con. Trả về -1 nếu không tìm thấy.

```wclang
index_of(s: string, substring: string) -> int
```

**Ví dụ:**

```wclang
index_of("hello world", "world");    // 6
index_of("hello", "xyz");            // -1
index_of("hello", "l");             // 2 (vị trí đầu tiên)
```

---

### `starts_with` / `ends_with`

Kiểm tra prefix/suffix.

```wclang
starts_with(s: string, prefix: string) -> bool
ends_with(s: string, suffix: string) -> bool
```

**Ví dụ:**

```wclang
starts_with("Hello", "He");          // true
starts_with("Hello", "he");          // false
ends_with("Hello", "llo");           // true
```

---

### `string_repeat`

Lặp lại chuỗi.

```wclang
string_repeat(s: string, n: int) -> string
```

**Ví dụ:**

```wclang
string_repeat("ab", 3);             // "ababab"
string_repeat("x", 5);              // "xxxxx"
```

---

### `string_pad_start` / `string_pad_end`

Đệm ký tự vào đầu/cuối chuỗi.

```wclang
string_pad_start(s: string, length: int, char: string) -> string
string_pad_end(s: string, length: int, char: string) -> string
```

**Ví dụ:**

```wclang
string_pad_start("42", 6, "0");     // "000042"
string_pad_end("42", 6, "0");       // "420000"
```

---

### `char_at`

Lấy ký tự tại vị trí.

```wclang
char_at(s: string, index: int) -> string
```

**Ví dụ:**

```wclang
char_at("Hello", 0);               // "H"
char_at("Hello", 4);               // "o"
```

---

## 5. Array Module

### `len` (array)

Độ dài mảng.

```wclang
len(arr: [any]) -> int
```

**Ví dụ:**

```wclang
len([1, 2, 3]);               // 3
len([]);                        // 0
```

---

### `push`

Thêm phần tử vào cuối mảng.

```wclang
push(arr: [any], value: any) -> void
```

**Ví dụ:**

```wclang
let mut arr = [1, 2, 3];
push(arr, 4);               // [1, 2, 3, 4]
push(arr, 5);               // [1, 2, 3, 4, 5]
```

---

### `pop`

Lấy và xóa phần tử cuối mảng.

```wclang
pop(arr: [any]) -> any
```

**Ví dụ:**

```wclang
let mut arr = [1, 2, 3];
let last = pop(arr);        // last = 3, arr = [1, 2]
```

---

### `insert` / `remove`

Chèn/xóa tại vị trí chỉ định.

```wclang
insert(arr: [any], index: int, value: any) -> void
remove(arr: [any], index: int) -> any
```

**Ví dụ:**

```wclang
let mut arr = [1, 2, 3];
insert(arr, 1, 99);               // [1, 99, 2, 3]
let removed = remove(arr, 1);       // removed = 99, arr = [1, 2, 3]
```

---

### `find`

Tìm vị trí phần tử. Trả về -1 nếu không tìm thấy.

```wclang
find(arr: [any], value: any) -> int
```

**Ví dụ:**

```wclang
find([1, 2, 3, 4, 5], 3);     // 2
find(["a", "b", "c"], "b");   // 1
find([1, 2, 3], 99);          // -1
```

---

### `contains` (array)

Kiểm tra phần tử có tồn tại không.

```wclang
contains(arr: [any], value: any) -> bool
```

---

### `sort`

Sắp xếp mảng in-place.

```wclang
sort(arr: [any]) -> void
```

**Ví dụ:**

```wclang
let mut arr = [3, 1, 4, 1, 5, 9, 2, 6];
sort(arr);                     // [1, 1, 2, 3, 4, 5, 6, 9]
```

---

### `array_reverse`

Đảo ngược mảng.

```wclang
array_reverse(arr: [any]) -> [any]
```

**Ví dụ:**

```wclang
array_reverse([1, 2, 3]);     // [3, 2, 1]
```

---

### `array_sort_by`

Sắp xếp với hàm so sánh tùy chỉnh.

```wclang
array_sort_by(arr: [any], compare_fn: fn(any, any) -> int) -> void
```

**Ví dụ:**

```wclang
let mut arr = [3, 1, 4, 1, 5];
array_sort_by(arr, |a, b| {
    if a < b { -1 }
    else if a > b { 1 }
    else { 0 }
});  // [1, 1, 3, 4, 5]
```

---

### `array_map`

Áp dụng hàm lên từng phần tử.

```wclang
array_map(arr: [any], fn: fn(any) -> any) -> [any]
```

**Ví dụ:**

```wclang
let doubled = array_map([1, 2, 3], |x| x * 2);  // [2, 4, 6]
let strings = array_map([1, 2, 3], |x| to_string(x));  // ["1", "2", "3"]
```

---

### `array_filter`

Lọc phần tử theo điều kiện.

```wclang
array_filter(arr: [any], predicate: fn(any) -> bool) -> [any]
```

**Ví dụ:**

```wclang
let evens = array_filter([1, 2, 3, 4, 5], |x| x % 2 == 0);  // [2, 4]
let large = array_filter([1, 10, 5, 20], |x| x > 10);         // [20]
```

---

### `array_reduce`

Rút gọn mảng thành một giá trị.

```wclang
array_reduce(arr: [any], fn: fn(any, any) -> any, initial: any) -> any
```

**Ví dụ:**

```wclang
let sum = array_reduce([1, 2, 3, 4, 5], |acc, x| acc + x, 0);  // 15
let product = array_reduce([1, 2, 3, 4], |acc, x| acc * x, 1);   // 24
let max_val = array_reduce([3, 1, 4, 1, 5], |acc, x| x > acc ? x : acc, 0);  // 5
```

---

### `array_slice`

Trích xuất slice của mảng.

```wclang
array_slice(arr: [any], start?: int, end?: int) -> [any]
```

**Ví dụ:**

```wclang
let arr = [0, 1, 2, 3, 4, 5];
array_slice(arr, 1, 4);          // [1, 2, 3]
array_slice(arr, 0, 3);           // [0, 1, 2]
array_slice(arr, 3);              // [3, 4, 5] (từ index 3 đến cuối)
```

---

### `array_concat`

Nối hai mảng.

```wclang
array_concat(a: [any], b: [any]) -> [any]
```

**Ví dụ:**

```wclang
array_concat([1, 2], [3, 4]);  // [1, 2, 3, 4]
```

---

### `array_unique`

Loại bỏ phần tử trùng lặp.

```wclang
array_unique(arr: [any]) -> [any]
```

**Ví dụ:**

```wclang
array_unique([1, 2, 2, 3, 3, 3]);  // [1, 2, 3]
```

---

### `array_flat`

Làm phẳng mảng lồng nhau.

```wclang
array_flat(arr: [any], depth?: int) -> [any]
```

**Ví dụ:**

```wclang
array_flat([1, [2, [3, [4]]]]);       // [1, 2, 3, 4]
array_flat([1, [2, [3, [4]]]], 1);   // [1, 2, [3, [4]]]
```

---

### `array_fill`

Tạo mảng với giá trị khởi tạo.

```wclang
array_fill(n: int, value: any) -> [any]
```

**Ví dụ:**

```wclang
array_fill(5, 0);           // [0, 0, 0, 0, 0]
array_fill(3, "x");          // ["x", "x", "x"]
```

---

### `array_zip`

Nối hai mảng thành mảng cặp.

```wclang
array_zip(a: [any], b: [any]) -> [[any, any]]
```

**Ví dụ:**

```wclang
array_zip([1, 2, 3], ["a", "b", "c"]);  // [[1, "a"], [2, "b"], [3, "c"]]
```

---

### `array_find`

Tìm phần tử đầu tiên thỏa mãn điều kiện.

```wclang
array_find(arr: [any], predicate: fn(any) -> bool) -> any?
```

**Ví dụ:**

```wclang
array_find([1, 2, 3, 4], |x| x > 2);   // 3
array_find([1, 2, 3], |x| x > 100);     // null
```

---

### `array_any` / `array_all`

Kiểm tra có ít nhất một/tất cả phần tử thỏa mãn.

```wclang
array_any(arr: [any], predicate: fn(any) -> bool) -> bool
array_all(arr: [any], predicate: fn(any) -> bool) -> bool
```

**Ví dụ:**

```wclang
array_any([1, 2, 3], |x| x > 2);   // true
array_all([1, 2, 3], |x| x > 0);   // true
array_all([1, 2, 3], |x| x > 1);   // false
```

---

## 6. Map/Object Module

### `map_get`

Lấy giá trị từ map.

```wclang
map_get(m: Map, key: any) -> any?
```

**Ví dụ:**

```wclang
let m = { "name": "Alice", "age": 30 };
map_get(m, "name");              // "Alice"
map_get(m, "email");             // null (không tồn tại)
```

---

### `map_set`

Đặt giá trị trong map.

```wclang
map_set(m: Map, key: any, value: any) -> void
```

---

### `map_has`

Kiểm tra key có tồn tại không.

```wclang
map_has(m: Map, key: any) -> bool
```

---

### `map_remove`

Xóa key khỏi map.

```wclang
map_remove(m: Map, key: any) -> any?
```

---

### `map_keys`

Lấy danh sách keys.

```wclang
map_keys(m: Map) -> [any]
```

**Ví dụ:**

```wclang
map_keys({ "a": 1, "b": 2 });  // ["a", "b"]
```

---

### `map_values`

Lấy danh sách values.

```wclang
map_values(m: Map) -> [any]
```

---

### `map_entries`

Lấy danh sách cặp key-value.

```wclang
map_entries(m: Map) -> [[any, any]]
```

---

### `map_merge`

Gộp hai map.

```wclang
map_merge(a: Map, b: Map) -> Map
```

**Ví dụ:**

```wclang
let a = { "x": 1, "y": 2 };
let b = { "y": 99, "z": 3 };
map_merge(a, b);  // { "x": 1, "y": 99, "z": 3 }
```

---

### `map_map`

Transform values của map.

```wclang
map_map(m: Map, fn: fn(any) -> any) -> Map
```

---

### `map_filter`

Lọc entries của map.

```wclang
map_filter(m: Map, predicate: fn(any, any) -> bool) -> Map
```

---

## 7. File System Module

### `file_read`

Đọc toàn bộ file thành string.

```wclang
file_read(path: string) -> string
```

**Ví dụ:**

```wclang
let content = file_read("data.txt");
println(len(content) + " characters");
```

---

### `file_write`

Ghi string vào file.

```wclang
file_write(path: string, content: string) -> void
```

**Ví dụ:**

```wclang
file_write("output.txt", "Hello, World!");
```

---

### `file_append`

Ghi thêm vào cuối file.

```wclang
file_append(path: string, content: string) -> void
```

---

### `file_read_lines`

Đọc file thành mảng các dòng.

```wclang
file_read_lines(path: string) -> [string]
```

**Ví dụ:**

```wclang
let lines = file_read_lines("data.txt");
for line in lines {
    println(line);
}
```

---

### `file_write_lines`

Ghi mảng dòng vào file.

```wclang
file_write_lines(path: string, lines: [string]) -> void
```

---

### `file_exists`

Kiểm tra file có tồn tại không.

```wclang
file_exists(path: string) -> bool
```

---

### `file_mkdir`

Tạo thư mục.

```wclang
file_mkdir(path: string) -> void
```

---

### `file_remove`

Xóa file.

```wclang
file_remove(path: string) -> void
```

---

### `file_copy`

Sao chép file.

```wclang
file_copy(src: string, dest: string) -> void
```

---

### `file_list_dir`

Liệt kê files trong thư mục.

```wclang
file_list_dir(path: string) -> [string]
```

---

### `file_is_dir` / `file_is_file`

Kiểm tra path là thư mục hay file.

```wclang
file_is_dir(path: string) -> bool
file_is_file(path: string) -> bool
```

---

### `file_size`

Lấy kích thước file (bytes).

```wclang
file_size(path: string) -> int
```

---

## 8. JSON Module

### `json_parse`

Parse chuỗi JSON.

```wclang
json_parse(s: string) -> any
```

**Ví dụ:**

```wclang
let obj = json_parse('{"name": "Alice", "age": 30}');
println(obj["name"]);     // "Alice"
println(obj["age"]);      // 30

let arr = json_parse('[1, 2, 3]');
```

---

### `json_stringify`

Chuyển giá trị thành JSON string.

```wclang
json_stringify(value: any) -> string
```

**Ví dụ:**

```wclang
let obj = { "name": "Bob", "scores": [90, 85, 88] };
let json_str = json_stringify(obj);
// '{"name":"Bob","scores":[90,85,88]}'
```

---

### `json_read`

Đọc file JSON.

```wclang
json_read(path: string) -> any
```

---

### `json_write`

Ghi giá trị vào file JSON.

```wclang
json_write(value: any, path: string) -> void
```

---

### `json_pretty`

Format JSON với indent đẹp.

```wclang
json_pretty(value: any) -> string
```

---

## 9. CSV & DataFrame Module

### `csv_read`

Đọc file CSV thành mảng objects.

```wclang
csv_read(path: string) -> [Map]
```

**Ví dụ:**

```wclang
let data = csv_read("sales.csv");
// [{"name": "A", "sales": 100, "region": "North"}, ...]
println(data[0]["name"]);  // "A"
```

---

### `csv_write`

Ghi array of maps thành CSV.

```wclang
csv_write(data: [Map], path: string) -> void
```

---

### `csv_headers`

Lấy headers của CSV.

```wclang
csv_headers(path: string) -> [string]
```

---

### `df_filter`

Lọc rows theo điều kiện.

```wclang
df_filter(data: [Map], column: string, op: string, value: any) -> [Map]
```

**Operators:** `"=="`, `"!="`, `">"`, `"<"`, `">="`, `"<="`

**Ví dụ:**

```wclang
let filtered = df_filter(data, "price", ">", 100);
let adults = df_filter(data, "age", ">=", 18);
let active = df_filter(data, "status", "==", "active");
```

---

### `df_sort`

Sắp xếp theo column.

```wclang
df_sort(data: [Map], column: string, ascending: bool) -> [Map]
```

**Ví dụ:**

```wclang
let by_name = df_sort(data, "name", true);           // Tăng dần
let by_score_desc = df_sort(data, "score", false);   // Giảm dần
```

---

### `df_group`

Gom nhóm theo column.

```wclang
df_group(data: [Map], column: string) -> Map
```

**Trả về:** `{ key: [rows] }`

**Ví dụ:**

```wclang
let by_category = df_group(data, "category");
// {"electronics": [...], "clothing": [...], ...}
```

---

### `df_select`

Chọn columns cụ thể.

```wclang
df_select(data: [Map], columns: [string]) -> [Map]
```

**Ví dụ:**

```wclang
let names_and_ages = df_select(data, ["name", "age"]);
```

---

### `df_describe`

Thống kê mô tả.

```wclang
df_describe(data: [Map]) -> Map
```

**Trả về:** `{ column: { count, mean, std, min, max }, ... }`

**Ví dụ:**

```wclang
let stats = df_describe(data);
// {"age": {"count": 100, "mean": 35.2, "std": 10.5, "min": 18, "max": 65}, ...}
```

---

### `df_head`

Lấy N rows đầu tiên.

```wclang
df_head(data: [Map], n: int) -> [Map]
```

---

### `df_join`

Join hai DataFrame theo column.

```wclang
df_join(left: [Map], right: [Map], on: string) -> [Map]
```

---

### `df_unique`

Lấy các giá trị unique của column.

```wclang
df_unique(data: [Map], column: string) -> [any]
```

---

### `df_count`

Đếm số lần xuất hiện của mỗi giá trị.

```wclang
df_count(data: [Map], column: string) -> Map
```

**Trả về:** `{ value: count }`

---

## 10. Tensor Module

### 10.1 Tensor Creation

### `tensor_zeros`

Tạo tensor toàn số 0.

```wclang
tensor_zeros(shape: [int]) -> tensor
```

**Ví dụ:**

```wclang
let zeros = tensor_zeros([3, 3]);      // 3x3 matrix of zeros
let vector = tensor_zeros([10]);       // 10-element zero vector
```

---

### `tensor_ones`

Tạo tensor toàn số 1.

```wclang
tensor_ones(shape: [int]) -> tensor
```

---

### `tensor_rand`

Tạo tensor với giá trị ngẫu nhiên [0, 1).

```wclang
tensor_rand(shape: [int]) -> tensor
```

**Ví dụ:**

```wclang
let random = tensor_rand([100, 100]);  // 100x100 random matrix
```

---

### `tensor_randn`

Tạo tensor với phân phối chuẩn (normal distribution).

```wclang
tensor_randn(shape: [int]) -> tensor
```

---

### `tensor_eye`

Tạo ma trận đơn vị.

```wclang
tensor_eye(n: int) -> tensor
```

**Ví dụ:**

```wclang
tensor_eye(4);  // 4x4 identity matrix
```

---

### `tensor_from`

Tạo tensor từ mảng.

```wclang
tensor_from(arr: [float]) -> tensor
```

---

### 10.2 Tensor Shape Operations

### `tensor_shape`

Lấy dimensions của tensor.

```wclang
tensor_shape(t: tensor) -> [int]
```

**Ví dụ:**

```wclang
let t = tensor[[1.0, 2.0], [3.0, 4.0]];
tensor_shape(t);              // [2, 2]
```

---

### `tensor_transpose`

Chuyển vị tensor.

```wclang
tensor_transpose(t: tensor) -> tensor
```

---

### `tensor_reshape`

Reshape tensor.

```wclang
tensor_reshape(t: tensor, shape: [int]) -> tensor
```

**Ví dụ:**

```wclang
let t = tensor[[1.0, 2.0, 3.0, 4.0]];
let reshaped = tensor_reshape(t, [2, 2]);
// [[1.0, 2.0], [3.0, 4.0]]
```

---

### `tensor_flatten`

Làm phẳng thành 1D.

```wclang
tensor_flatten(t: tensor) -> tensor
```

---

### `tensor_slice`

Trích xuất sub-tensor.

```wclang
tensor_slice(t: tensor, r1: int, r2: int, c1: int, c2: int) -> tensor
```

---

### `tensor_squeeze`

Loại bỏ dimensions có size 1.

```wclang
tensor_squeeze(t: tensor) -> tensor
```

---

### `tensor_expand`

Thêm dimension.

```wclang
tensor_expand(t: tensor, shape: [int]) -> tensor
```

---

### 10.3 Tensor Arithmetic

### `@` (Matrix Multiply)

Nhân ma trận.

```wclang
tensor @ tensor -> tensor
```

**Ví dụ:**

```wclang
let a = tensor[[1.0, 2.0], [3.0, 4.0]];
let b = tensor[[5.0, 6.0], [7.0, 8.0]];
let c = a @ b;
// [[19.0, 22.0], [43.0, 50.0]]
```

---

### Element-wise Operations

```wclang
tensor + tensor  // Cộng
tensor - tensor  // Trừ
tensor * tensor  // Nhân element-wise
tensor * scalar  // Nhân với scalar
```

---

### 10.4 Tensor Reduction

### `tensor_sum`

Tổng tất cả phần tử.

```wclang
tensor_sum(t: tensor) -> float
```

---

### `tensor_mean`

Trung bình.

```wclang
tensor_mean(t: tensor) -> float
```

---

### `tensor_max` / `tensor_min`

Giá trị lớn nhất/nhỏ nhất.

```wclang
tensor_max(t: tensor) -> float
tensor_min(t: tensor) -> float
```

---

### 10.5 Activation Functions

```wclang
tensor_relu(t: tensor) -> tensor       // max(0, x)
tensor_sigmoid(t: tensor) -> tensor    // 1/(1+exp(-x))
tensor_tanh(t: tensor) -> tensor       // tanh(x)
tensor_softmax(t: tensor) -> tensor    // exp(x)/sum(exp(x))
tensor_gelu(t: tensor) -> tensor       // Gaussian Error Linear Unit
tensor_silu(t: tensor) -> tensor       // Sigmoid Linear Unit (Swish)
tensor_mish(t: tensor) -> tensor       // x * tanh(softplus(x))
```

---

### 10.6 Convolution

### `conv2d`

2D convolution.

```wclang
conv2d(input: tensor, kernel: tensor, stride?: int, padding?: int) -> tensor
```

**Ví dụ:**

```wclang
let image = tensor_rand([1, 3, 32, 32]);
let kernel = tensor_rand([16, 3, 3, 3]);
let output = conv2d(image, kernel, stride=1, padding=1);
```

---

### `depthwise_conv2d`

Depthwise convolution.

```wclang
depthwise_conv2d(input: tensor, kernel: tensor, stride?: int, padding?: int) -> tensor
```

---

### `conv2d_transpose`

Transposed convolution (deconvolution).

```wclang
conv2d_transpose(input: tensor, kernel: tensor, stride?: int, padding?: int) -> tensor
```

---

### `max_pool2d`

Max pooling.

```wclang
max_pool2d(input: tensor, kernel_size: int, stride?: int) -> tensor
```

---

### `avg_pool2d`

Average pooling.

```wclang
avg_pool2d(input: tensor, kernel_size: int, stride?: int) -> tensor
```

---

### 10.7 Normalization

```wclang
batch_norm(t: tensor, mean: tensor, var: tensor, gamma: tensor, beta: tensor, eps?: float) -> tensor
layer_norm(t: tensor, shape: [int], eps?: float) -> tensor
group_norm(t: tensor, num_groups: int, eps?: float) -> tensor
instance_norm(t: tensor, eps?: float) -> tensor
```

---

### 10.8 Auto-grad

```wclang
// Enable gradient tracking
tensor.requires_grad = true;

// Backward pass
tensor.backward();

// Access gradient
tensor.grad
```

---

## 11. Computer Vision Module

### `img_read`

Đọc ảnh từ file → tensor.

```wclang
img_read(path: string) -> tensor
```

**Returns:** 3D tensor (H, W, 3) RGB format.
**Supported:** PNG, JPEG, BMP, GIF, WebP

---

### `img_write`

Lưu tensor thành ảnh.

```wclang
img_write(t: tensor, path: string) -> void
```

---

### `img_read_rgb`

Đọc ảnh RGB.

```wclang
img_read_rgb(path: string) -> tensor
```

---

### `img_write_rgb`

Lưu ảnh RGB.

```wclang
img_write_rgb(t: tensor, path: string) -> void
```

---

### `img_resize`

Resize ảnh.

```wclang
img_resize(img: tensor, width: int, height: int) -> tensor
```

---

### `img_grayscale`

Chuyển sang grayscale (ITU-R BT.601).

```wclang
img_grayscale(img: tensor) -> tensor
```

---

### `img_threshold`

Threshold nhị phân.

```wclang
img_threshold(img: tensor, value: int) -> tensor
```

**Ví dụ:**

```wclang
let gray = img_grayscale(img);
let binary = img_threshold(gray, 128);
```

---

### `img_blur`

Box blur.

```wclang
img_blur(img: tensor, kernel_size: int) -> tensor
```

**Ví dụ:**

```wclang
let blurred = img_blur(img, 5);  // 5x5 box blur
let blurred_3 = img_blur(img, 3);
```

---

### `img_flip`

Lật ảnh.

```wclang
img_flip(img: tensor, axis: string) -> tensor
```

**Axis:** `"h"` (horizontal), `"v"` (vertical)

---

### `img_crop`

Cắt vùng ảnh.

```wclang
img_crop(img: tensor, x: int, y: int, width: int, height: int) -> tensor
```

---

### `img_rotate`

Xoay ảnh (90/180/270).

```wclang
img_rotate(img: tensor, degrees: int) -> tensor
```

**Ví dụ:**

```wclang
let rotated_90 = img_rotate(img, 90);
let rotated_180 = img_rotate(img, 180);
```

---

### `img_invert`

Đảo màu.

```wclang
img_invert(img: tensor) -> tensor
```

---

### `img_brightness`

Điều chỉnh độ sáng.

```wclang
img_brightness(img: tensor, delta: int) -> tensor
```

---

### `img_contrast`

Điều chỉnh độ tương phản.

```wclang
img_contrast(img: tensor, factor: float) -> tensor
```

---

### `img_draw_rect`

Vẽ hình chữ nhật.

```wclang
img_draw_rect(img: tensor, x: int, y: int, w: int, h: int, color: [int]) -> tensor
```

**Ví dụ:**

```wclang
let annotated = img_draw_rect(img, 10, 10, 100, 100, [255, 0, 0]);  // Red
```

---

### `img_edge_detect`

Edge detection (Sobel).

```wclang
img_edge_detect(img: tensor) -> tensor
```

---

### `img_histogram`

Tính histogram.

```wclang
img_histogram(img: tensor) -> [int]
```

---

### `webcam_list`

Liệt kê webcam có sẵn.

```wclang
webcam_list() -> [string]
```

---

### `webcam_read`

Chụp 1 frame từ webcam.

```wclang
webcam_read(index: int) -> tensor
```

**Ví dụ:**

```wclang
let frame = webcam_read(0);  // Webcam đầu tiên
img_write(frame, "snapshot.png");
```

---

### `webcam_save`

Lưu frame thành file.

```wclang
webcam_save(frame: tensor, path: string) -> void
```

---

### `webcam_stream`

MJPEG HTTP stream (~30 FPS).

```wclang
webcam_stream(index: int, port: int) -> void
```

**Ví dụ:**

```wclang
webcam_stream(0, 8080);  // Stream at http://localhost:8080
```

---

### `mjpeg_stream`

MJPEG stream với path tùy chỉnh.

```wclang
mjpeg_stream(index: int, port: int, path: string) -> void
```

---

### `detect_faces`

Face detection (Haar cascade).

```wclang
detect_faces(img: tensor) -> [[int]]
```

**Returns:** `[[x, y, width, height], ...]`

---

### `template_match`

Template matching.

```wclang
template_match(img: tensor, template: tensor) -> [[int]]
```

---

## 12. HTTP Client Module

### `http_get`

HTTP GET request.

```wclang
http_get(url: string) -> Map
```

**Returns:** `{ status: int, body: string, headers: Map }`

**Ví dụ:**

```wclang
let response = http_get("https://api.example.com/data");
println("Status: " + response["status"]);
println("Body: " + response["body"]);
```

---

### `http_post`

HTTP POST request.

```wclang
http_post(url: string, body: any) -> Map
http_post(url: string, body: any, headers: Map) -> Map
```

**Ví dụ:**

```wclang
let post_data = { "name": "Alice", "age": 30 };
let response = http_post("https://api.example.com/submit", post_data);
```

---

### `http_put`

HTTP PUT request.

```wclang
http_put(url: string, body: any) -> Map
```

---

### `http_delete`

HTTP DELETE request.

```wclang
http_delete(url: string) -> Map
```

---

### `http_download`

Download file.

```wclang
http_download(url: string, path: string) -> void
```

---

### `request`

HTTP request tùy chỉnh.

```wclang
request(url: string, options: Map) -> Map
```

**Options:**

```wclang
request("https://api.example.com", {
    "method": "PATCH",
    "headers": { "Authorization": "Bearer token" },
    "body": { "key": "value" },
    "timeout": 30000,  // ms
});
```

---

## 13. Async Runtime Module

### `async fn` / `await`

Async function và awaiting.

```wclang
async fn fetch(url: string) -> string {
    let response = await http_get(url);
    return response["body"];
}
```

---

### `spawn`

Spawn concurrent task.

```wclang
spawn async_function(args)
```

---

### `sleep`

Blocking sleep.

```wclang
sleep(milliseconds: int) -> void
```

---

### `async.create_channel`

Tạo channel.

```wclang
async.create_channel(name: string, capacity: int) -> Channel
```

---

### `async.send`

Gửi message qua channel.

```wclang
async.send(channel: Channel, value: any) -> void
```

---

### `async.recv`

Nhận message từ channel.

```wclang
async.recv(channel: Channel) -> any?
```

---

### `async.try_recv`

Thử nhận không blocking.

```wclang
async.try_recv(channel: Channel) -> any?
```

---

### `async.timeout`

Await với timeout.

```wclang
async.timeout(milliseconds: int, future: Future) -> any?
```

---

### `async.race`

Đợi future nào hoàn thành trước.

```wclang
async.race(futures: [Future]) -> any
```

---

### `async.all`

Đợi tất cả futures.

```wclang
async.all(futures: [Future]) -> [any]
```

---

### `async.read_file`

Async file read.

```wclang
async.read_file(path: string) -> string
```

---

### `async.write_file`

Async file write.

```wclang
async.write_file(path: string, content: string) -> void
```

---

### `async.read_file_chunked`

Async chunked file read.

```wclang
async.read_file_chunked(path: string, chunk_size: int) -> [string]
```

---

## 14. Structured Logging Module

### `log`

Ghi log với level và fields.

```wclang
log(level: string, message: string, fields?: Map) -> void
```

**Levels:** `"trace"`, `"debug"`, `"info"`, `"warn"`, `"error"`, `"fatal"`

**Ví dụ:**

```wclang
log("info", "User logged in", { "user_id": 123, "ip": "192.168.1.1" });
```

---

### `log_trace` / `log_debug` / `log_info` / `log_warn` / `log_error`

Convenience functions.

```wclang
log_trace(message: string, fields?: Map) -> void
log_debug(message: string, fields?: Map) -> void
log_info(message: string, fields?: Map) -> void
log_warn(message: string, fields?: Map) -> void
log_error(message: string, fields?: Map) -> void
```

---

### `log.set_level`

Đặt log level tối thiểu.

```wclang
log.set_level(level: string) -> void
```

---

### `log.set_format`

Đặt output format.

```wclang
log.set_format(format: string) -> void
```

**Formats:** `"json"`, `"colored"`, `"plain"`

---

### `log.init`

Khởi tạo logger.

```wclang
log.init(options: Map) -> void
```

**Ví dụ:**

```wclang
log.init({ "level": "info", "format": "colored" });
```

---

## 15. Testing Module

### `test.run`

Định nghĩa test case.

```wclang
test.run(name: string, fn: fn() -> void) -> void
```

**Ví dụ:**

```wclang
test.run("Math Operations", || {
    test.assert_eq(add(2, 3), 5);
    test.assert_eq(multiply(2, 3), 6);
});
```

---

### Assertions

```wclang
test.assert_true(cond: bool) -> void
test.assert_false(cond: bool) -> void
test.assert_eq(actual: any, expected: any) -> void
test.assert_ne(actual: any, expected: any) -> void
test.assert_contains(s: string, sub: string) -> void
test.assert_throws(fn: fn() -> void) -> void
test.assert_near(actual: float, expected: float, epsilon: float) -> void
```

---

### `test.bench`

Benchmark test.

```wclang
test.bench(name: string, fn: fn() -> void) -> void
```

---

## 16. Redis Cache Module

### `cache.connect`

Kết nối Redis.

```wclang
cache.connect(url: string) -> Cache
```

**Ví dụ:**

```wclang
let redis = cache.connect("redis://localhost:6379");
```

---

### String Operations

```wclang
cache.set(key: string, value: any, options?: Map) -> void
cache.get(key: string) -> any?
cache.delete(key: string) -> bool
cache.exists(key: string) -> bool
cache.expire(key: string, seconds: int) -> bool
```

**Ví dụ:**

```wclang
cache.set("user:1", { "name": "Alice", "age": 30 });
cache.set("token", "abc123", { "ex": 3600 });  // Expire sau 1 giờ
let user = cache.get("user:1");
let deleted = cache.delete("user:1");
```

---

### List Operations

```wclang
cache.lpush(key: string, value: any) -> int
cache.rpush(key: string, value: any) -> int
cache.lpop(key: string) -> any?
cache.rpop(key: string) -> any?
cache.lrange(key: string, start: int, stop: int) -> [string]
```

---

### Set Operations

```wclang
cache.sadd(key: string, ...values: [any]) -> int
cache.smembers(key: string) -> [any]
cache.sismember(key: string, value: any) -> bool
cache.srem(key: string, ...values: [any]) -> int
```

---

### Hash Operations

```wclang
cache.hset(key: string, field: string, value: any) -> bool
cache.hget(key: string, field: string) -> any?
cache.hgetall(key: string) -> Map
cache.hdel(key: string, ...fields: [string]) -> int
```

---

### Pub/Sub

```wclang
cache.publish(channel: string, message: any) -> int
cache.subscribe(channel: string, handler: fn(any) -> void) -> void
```

---

## 17. WebSocket Module

### `websocket.connect`

Kết nối WebSocket server.

```wclang
websocket.connect(url: string) -> WebSocket
```

---

### `websocket.accept`

Chấp nhận WebSocket connection (server-side).

```wclang
websocket.accept() -> WebSocket
```

---

### WebSocket Methods

```wclang
ws.send(message: string | any) -> void
ws.recv() -> string
ws.close() -> void
```

---

### Event Handlers

```wclang
websocket.on("message", handler: fn(any) -> void) -> void
websocket.on("close", handler: fn() -> void) -> void
websocket.on("error", handler: fn(any) -> void) -> void
```

---

### Broadcast

```wclang
websocket.broadcast(channel: string, message: any) -> void
```

---

## 18. Time & System Module

### `time_now`

Unix timestamp (milliseconds).

```wclang
time_now() -> int
```

---

### `time_elapsed`

Thời gian đã trôi qua.

```wclang
time_elapsed(start: int) -> int
```

**Ví dụ:**

```wclang
let start = time_now();
heavy_computation();
let elapsed = time_elapsed(start);
println("Took " + elapsed + "ms");
```

---

### `time_format`

Format timestamp.

```wclang
time_format(timestamp: int, format: string) -> string
```

**Format specifiers:** `%Y` (year), `%m` (month), `%d` (day), `%H` (hour), `%M` (minute), `%S` (second)

**Ví dụ:**

```wclang
let ts = time_now();
time_format(ts, "%Y-%m-%d %H:%M:%S");  // "2026-05-11 19:30:00"
```

---

### `parse_time`

Parse time string.

```wclang
parse_time(s: string, format: string) -> int
```

---

### `clock`

Wall clock time (seconds).

```wclang
clock() -> float
```

---

### `sys_exit`

Thoát chương trình.

```wclang
sys_exit(code: int) -> never
```

---

### `sys_args`

Command line arguments.

```wclang
sys_args() -> [string]
```

---

### `sys_exec`

Execute shell command.

```wclang
sys_exec(cmd: string) -> string
```

---

### `sys_platform`

Operating system.

```wclang
sys_platform() -> string
```

**Returns:** `"windows"`, `"linux"`, `"macos"`

---

### `env_get` / `env_set`

Environment variables.

```wclang
env_get(name: string) -> string?
env_set(name: string, value: string) -> void
```

---

## 19. Error Handling

### `panic`

Throw error và terminate.

```wclang
panic(message: string) -> never
```

**Ví dụ:**

```wclang
if b == 0 {
    panic("Division by zero!");
}
```

---

### `throw`

Throw error.

```wclang
throw value: any -> never
```

---

### `try` / `catch`

Exception handling.

```wclang
try {
    // code
} catch error {
    // handle
} finally {
    // cleanup (always runs)
}
```

**Ví dụ:**

```wclang
try {
    let data = json_parse(invalid_json);
} catch e {
    println("Error: " + to_string(e));
} finally {
    cleanup();
}
```

---

### `assert` / `assert_eq`

Assertions.

```wclang
assert(condition: bool) -> void
assert(condition: bool, message: string) -> void
assert_eq(actual: any, expected: any) -> void
```

---

## See Also

- [Language Tutorial](LANGUAGE_TUTORIAL.md) — Học WClang từ đầu
- [Compiler Internals](COMPILER_INTERNALS.md) — Cách WClang hoạt động bên trong
- [Performance Guide](PERFORMANCE.md) — Tối ưu hiệu năng
