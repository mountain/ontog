$c wff A $.
$v x $.
fx $f wff x $.
a $a wff A $.
dup $a wff x x $.
${
  hx $e wff x $.
  drop $a wff A $.
$}
test  $p wff A $= ( a dup drop ) ABBBZDC $.
again $p wff A $= ( a dup drop ) ABBBABBBC $.
