$c wff A B $.
$v x $.
fx $f wff x $.
a $a wff A $.
dup $a wff x x $.
tail $a wff x B $.
middle $a wff x B x $.
${
  hx $e wff x $.
  drop $a wff A $.
$}
$( P = A A. Compare (P B) (P B) to (P (B P)) B. $)
tiny $p wff A $= ( a dup tail middle drop ) ABZCBFDCE $.
$( P has 256 A tokens. Compare two derivations of (P B)^256. $)
test $p wff A $= ( a dup tail middle drop ) ABBBBBBBBZCBBBBBBBBFDCBBBBBBBE $.
