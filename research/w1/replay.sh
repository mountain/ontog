#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
target/release/ontog-w1 ward zh '小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。' \
  examples/revisions.relation worlds survivors scores exceptions violations justification explain
