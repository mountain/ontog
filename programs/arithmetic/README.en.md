# From one digit to integer arithmetic

[简体中文](README.md) · [Project home](../../README.en.md) · [Programming guide](../README.en.md)

Follow the [build instructions](../README.en.md#run-the-examples), then try these inputs from the repository root.

~~~sh
target/release/ontog-service run target/arithmetic 求后继 '-1000#'
target/release/ontog-service run target/arithmetic 求和 '-93,15#'
target/release/ontog-service run target/arithmetic 求差 '123,456#'
target/release/ontog-service run target/arithmetic 求积 '-12,-13#'
~~~

Successor, addition, subtraction and multiplication return `-999`, `-78`, `-333` and `156`, respectively. Each entry point reads and writes decimal integers in the usual order. Supply canonical decimal input. Write zero as `0`, omit leading zeros on nonzero numbers and prefix negative numbers with `-`. Separate two operands with an ASCII comma and end the input with `#`.

## Successor

The [successor templates](successor-patterns.txt) include this pair.

~~~text
求本位后继｜{不进位后继:本位}
保留高位｜{不进位后继:本位}
~~~

The [successor table for digits without a carry](不进位后继.txt) maps `0` to `1`, `1` to `2` and so on through `8` to `9`. Since both lines share a slot, reading `1` writes `2` and leaves the higher digits unchanged. The [boundary rules](successor-facts.txt) handle `9` and `#` separately.

~~~text
求本位后继｜9
求本位后继｜0

求本位后继｜#
结果｜1
~~~

Reading `9` writes `0` and passes the carry to the next digit. If the carry reaches `#`, the program writes `1` and halts. The entry point `求本位后继` processes nonnegative integers with the units digit first. The signed entry point `求后继` takes the usual digit order, supplies 1 as a second operand and passes the pair to `求和`.

## Addition

In 17 + 28, the units digits 7 and 8 add to 15. Write 5 and carry 1 to the next column. The [single-digit addition table](一位加法.txt) includes this entry.

~~~text
，左项为七｜8
，带进位｜5
~~~

The [column templates](column-patterns.txt) combine this entry with `本列求和` (“add this column”) from the [addition contexts](加法用途.txt).

~~~text
{加法用途:所求}{一位加法:列}
{加法用途:所求}{一位加法:列}
~~~

The first line expands to `本列求和，左项为七｜8` and the second to `本列求和，带进位｜5`. The tens column then gives 1 + 2 + 1 = 4. Inspect the transition for the units column and the final answer separately.

~~~sh
target/release/ontog-service reverse target/arithmetic dispatch zh '本列求和，左项为七｜8'
target/release/ontog-service run target/arithmetic 求和 '17,28#'
~~~

The [sign rules](sign-facts.txt) choose addition, negation or subtraction. The [alignment templates](align-patterns.txt) take the last digit of each operand in each round, supplying zeros for the shorter operand. The [display templates](display-patterns.txt) restore the most significant digit to the front and remove excess leading zeros and negative zero. The full-width bar `｜` separates a relation from a string. The ASCII bar `|` marks a position inside the queue.

## Multiplication

The [multiplication templates](product-patterns.txt) read the first operand from left to right. For each digit d, they shift the partial product left by one decimal place and add the second operand d times. `累加被乘数` (“accumulate the multiplicand”) and `本列求和` share the single-digit addition table. Here is how 123 × 456 proceeds.

| Digit | Update | Partial product |
|---|---|---:|
| 1 | 0 × 10 + 1 × 456 | 456 |
| 2 | 456 × 10 + 2 × 456 | 5,472 |
| 3 | 5,472 × 10 + 3 × 456 | 56,088 |

Each digit takes at most nine additions. Alignment, shifting and restoring the display order all require repeated scans of the queue. For operands of equal length, the step count for this long multiplication algorithm grows approximately quadratically in the number of digits.
