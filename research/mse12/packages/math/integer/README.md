# math/integer

[简体中文](README.zh-CN.md) · [Source](sources/NOTICE) · [Tests](../../../tests/lexicon.rs)

The [integer vocabulary](data/integer.vocabulary) describes the 19,999 canonical decimal numerals from −9,999 to 9,999. Zero has one spelling, `0`. Positive numbers use digits alone. Negative numbers have a single leading minus sign. The first digit of a nonzero magnitude is nonzero. The [opposite vocabulary](data/opposite.vocabulary) pairs each numeral with its additive inverse.

The fourth row of [magnitude](data/magnitude.vocabulary) extends the domain using ordinary anonymous slots.

~~~text
{leading}{digit}{digit}{digit}
{leading}{digit}{digit}{digit}
~~~

The two lines are the two language columns of one template. Each position draws independently. Anonymous slots also allow two integers in the same question to use different digits.

## Sampling

First choose one of zero, a positive magnitude or a negative magnitude with equal probability. For a nonzero number, choose a length from 1 through 4 with equal probability, a leading digit from 1 through 9, then each remaining digit from 0 through 9.

| Example | Probability of that exact numeral |
|---|---:|
| `0` | 1/3 |
| `1` | 1/108 |
| `-13` | 1/1,080 |
| `233` | 1/10,800 |
| `4181` | 1/108,000 |

Adding a fourth length changes the probabilities of shorter nonzero numerals and can change seeded traces. Use the trial 5 deployment to reproduce the earlier three-digit distribution. This vocabulary bounds text recognition and generation. Individual arithmetic relations can impose their own domains.

From the project root, run `cargo test --release --locked --offline --test lexicon` to check the full domain, probabilities, inverse paths, invalid spellings and 1,000 consecutive draws against a separate sequence of row choices. The package has no dependencies.
