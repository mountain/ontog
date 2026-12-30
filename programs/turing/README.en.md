# A decimal tape machine driven by tables

[简体中文](README.md) · [Project home](../../README.en.md) · [Programming guide](../README.en.md)

This Turing machine computes the successor of a nonnegative integer. The head starts on the most significant digit, moves right to the first blank and steps back to the units digit. At a 9 it writes 0 and carries to the left. At a digit from 0 to 8 it writes the successor and halts in place. If the carry runs past the leftmost digit, it writes 1 on the blank cell.

Follow the [build instructions](../README.en.md#run-the-examples), then try three runs from the repository root.

~~~sh
target/release/ontog-service run target/turing 寻找个位 '/123#'
target/release/ontog-service run target/turing 寻找个位 '/199#'
target/release/ontog-service run target/turing 寻找个位 '/999#'
~~~

The initial and final queues use the form `L/R#`. `L` holds the digits left of the head with the nearest digit first. `R` starts at the current cell and proceeds right in the usual order. To reconstruct the tape, reverse L and concatenate R.

| Input | Queue at halt | Final head position | Value | Queue steps |
|---|---|---|---:|---:|
| `/123#` | `21/4#` | Units | 124 | 27 |
| `/199#` | `/200#` | Hundreds | 200 | 47 |
| `/999#` | `/1000#` | New thousands digit | 1,000 | 58 |

## Follow one move to the right

By the time the machine reaches `判断是否读完` (“check for the end”), the queue has rotated to `R#L/` with the current cell at the front. These two [template pairs](tape-patterns.txt) transfer the digit just read to the left side.

~~~text
判断是否读完｜{数转汉:本位}
右移前读到{数转汉:本位}｜

右移前读到{汉转数:本位}｜#
寻找个位｜#{汉转数:本位}
~~~

Start with `/199#` and move `/` to the back of the queue. Reading `1` changes the relation to `右移前读到一` (“read one before moving right”). The relation name remembers the digit. Move both nines to the back one by one. When the machine reads `#` it appends `#1`. Move `/` to the back again to obtain `99#1/`. The next read takes the tens digit.

On a left move, `取左邻数位` (“take the digit on the left”) consumes the first digit of L and writes it back at the start of R upon reaching `/`. If L is empty, a [boundary rule](tape-facts.txt) writes `/_`, where the underscore denotes a blank cell. One tape move can take several queue steps.

## Pause and resume

~~~sh
target/release/ontog-service trace target/turing 寻找个位 '/199#' 6
target/release/ontog-service run target/turing 判断是否读完 '99#1/' 41
~~~

The first command returns `["ok","未完成","判断是否读完","99#1/","6",…]`. Each subsequent group of three strings records the current relation, the character read and the transition result for one step. The second command reuses the returned relation and queue and yields `["ok","结果","/200#","41"]`. Both runs together take 47 steps, the same as an uninterrupted run.

These templates describe one particular tape machine. The [integration tests](../../tests/programs.rs) use an independent array and head model to check the head position and the entire tape at each simulated tape transition.
