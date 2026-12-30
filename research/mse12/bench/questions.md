# MSE-12 · Bilingual inputs / 双语题面

Use each sentence verbatim with `ontog-finite ask en` or `ontog-finite ask zh`. The two inputs must return the same ordered relation.

每题的中英文原样输入，必须得到相同的有序关系。点击题号查原始来源，点击查询名看完整输出。

## [P1](https://math.stackexchange.com/questions/2878989) · [prime-digits](../reports/mse/relations/P1.relation)

What is the largest three-digit prime at most 999 whose digits are all prime?

不超过999且每一位都是质数的最大三位质数是多少？

`ontog-finite run prime-digits limit=999`

`n`

## [P2](https://math.stackexchange.com/questions/1672226) · [prime-squares](../reports/mse/relations/P2.relation)

What is the largest prime at most 99 that is a sum of two prime squares?

不超过99且能写成两个质数的平方和的最大质数是多少？

`ontog-finite run prime-squares limit=99`

`n`

## [P3](https://math.stackexchange.com/questions/4673943) · [prime-goldbach](../reports/mse/relations/P3.relation)

Among two-digit integers up to 99, which have the most unordered prime pairs summing to them, and how many?

不超过99的两位数中，哪些写成两个质数之和的无序分法最多？各有几种？

`ontog-finite run prime-goldbach limit=99`

`n · ways`

## [C1](https://math.stackexchange.com/questions/1131049) · [catalan-trees](../reports/mse/relations/C1.relation)

How many binary search trees use each key from 1 through 5 exactly once?

用从1到5的每个整数各作一次键，能构成多少棵二叉搜索树？

`ontog-finite run catalan-trees keys=5`

`ways`

## [C2](https://math.stackexchange.com/questions/2565257) · [catalan-chord](../reports/mse/relations/C2.relation)

Number 24 points consecutively around a circle and join 1 to 10. Starting with the side containing point 2, give the pair counts and noncrossing matching counts on both sides and the total.

圆周上依次编号的24个点，指定1号与10号相连。从含2号点的一侧说起，两侧各有几对、各有几种配法，共有几种不交叉的完全配对？

`ontog-finite run catalan-chord points=24 partner=10`

`left · right · a · b · ways`

## [C3](https://math.stackexchange.com/questions/2135251) · [catalan-gcd](../reports/mse/relations/C3.relation)

For positive indices, which Catalan numbers up to 9999 have a predecessor and successor with a common divisor greater than one?

正下标的卡特兰数中，哪些不超过9999且加一与减一所得两数的最大公约数大于一？

`ontog-finite run catalan-gcd limit=9999`

`i · n`

## [L1](https://math.stackexchange.com/questions/1166269) · [lucas-seats](../reports/mse/relations/L1.relation)

For cycles of at least three chairs with at most 9999 nonadjacent subsets including the empty set, give the size and counts in total, with the first chair and without it.

至少三把椅子围成一圈，选出互不相邻的椅子，允许空选。总数不超过9999时，按圈长列出总数以及首席选与不选的分项。

`ontog-finite run lucas-seats limit=9999`

`i · n · left · right`

## [L2](https://math.stackexchange.com/questions/4247252) · [lucas-shift](../reports/mse/relations/L2.relation)

Which Lucas numbers at most 9999 become prime when decreased by one?

不超过9999的卢卡斯数中，哪些减一后是质数？

`ontog-finite run lucas-shift limit=9999`

`i · n · p`

## [L3](https://math.stackexchange.com/questions/2196760) · [lucas-factor](../reports/mse/relations/L3.relation)

For Lucas numbers up to 9999 at even indices not divisible by three, give the least prime factor congruent to three modulo four.

不超过9999且下标为偶数又不是三的倍数的卢卡斯数，各自模四余三的最小质因子是什么？

`ontog-finite run lucas-factor limit=9999`

`i · n · p`

## [D1](https://math.stackexchange.com/questions/2293589) · [partition-profile](../reports/mse/relations/D1.relation)

Count partitions of 8 with any number, at least three, or at most three positive parts, and with exactly three nonnegative parts.

把8无序分拆，任意个正部件、至少三个正部件、至多三个正部件、恰好三个非负部件各有几种？

`ontog-finite run partition-profile total=8`

`all · atleast · atmost · padded`

## [D2](https://math.stackexchange.com/questions/33300) · [partition-large](../reports/mse/relations/D2.relation)

How many unordered partitions of 13 have every part at least three, allowing a single part?

把13无序分拆为每项至少是三的整数，允许单项，共有几种？

`ontog-finite run partition-large total=13`

`ways`

## [D3](https://math.stackexchange.com/questions/45496) · [partition-primes](../reports/mse/relations/D3.relation)

List every partition of 40 into five distinct primes, writing each in increasing order.

把40写成五个互异质数之和，按递增次序列出所有分拆。

`ontog-finite run partition-primes total=40`

`a · b · c · d · e`
