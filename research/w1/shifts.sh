#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
target/release/examples/shifts zh '小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。' \
    examples/scope-edits.relation day-1 night-1 day-2 night-2 day-3 night-3 other-day
