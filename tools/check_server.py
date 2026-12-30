#!/usr/bin/env python3
"""Independent client and end-to-end tests for the path-based, string-only service."""
import argparse
import io
import json
import select
import socket
import subprocess
import tempfile
from contextlib import contextmanager
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / "target/release/ontog-service"


def uleb(n):
    out = bytearray()
    while n >= 128:
        out.append(n & 127 | 128)
        n >>= 7
    out.append(n)
    return bytes(out)


def net(data):
    return b"%d:" % len(data) + data + b","


def pack(wire, fields):
    fields = [f.encode() if isinstance(f, str) else f for f in fields]
    if wire == "var":
        return uleb(len(fields)) + b"".join(uleb(len(f)) + f for f in fields)
    if wire == "net":
        return net(b"".join(net(f) for f in fields))
    if wire == "resp":
        return b"*%d\r\n" % len(fields) + b"".join(
            b"$%d\r\n" % len(f) + f + b"\r\n" for f in fields)
    raise ValueError(wire)


def expect(value, wanted):
    if value != wanted:
        raise AssertionError(f"received {value!r}, expected {wanted!r}")


def unpack(wire, f):
    def take(n):
        if not 0 <= n <= 32 * 1024**2:
            raise ValueError("invalid length")
        value = f.read(n)
        expect(len(value), n)
        return value

    def var():
        n = 0
        for shift in range(0, 28, 7):
            b = take(1)[0]
            n += (b & 127) << shift
            if b < 128:
                return n
        raise ValueError("unbounded varint")

    def resp(marker):
        expect(take(1), marker)
        line = f.readline(12)
        expect(line[-2:], b"\r\n")
        return int(line[:-2])

    def netstring():
        size = bytearray()
        while len(size) < 10:
            b = take(1)
            if b == b":":
                data = take(int(size))
                expect(take(1), b",")
                return data
            size += b
        raise ValueError("unbounded netstring length")

    if wire == "net":
        body = netstring()
        f = io.BytesIO(body)
        out = []
        while f.tell() < len(body):
            out.append(netstring().decode())
        return out
    count = var() if wire == "var" else resp(b"*")
    if not 0 <= count <= 65536:
        raise ValueError("invalid count")
    out = []
    for _ in range(count):
        out.append(take(var() if wire == "var" else resp(b"$")).decode())
        if wire == "resp":
            expect(take(2), b"\r\n")
    return out


@contextmanager
def server(exe, base, wire=None):
    args = [str(exe), "serve", str(base)]
    if wire:
        args.extend(["127.0.0.1:0", wire])
    with subprocess.Popen(args, stdout=subprocess.PIPE, text=True) as proc:
        try:
            if not select.select([proc.stdout], [], [], 30)[0]:
                raise TimeoutError("startup")
            addr = proc.stdout.readline().strip()
            if not addr.startswith("127.0.0.1:"):
                raise ValueError(f"invalid service address {addr!r}")
            yield ("127.0.0.1", int(addr.split(":")[1]))
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


def write(base, name, *rows):
    (base / (name + ".txt")).write_text(
        "\n\n".join(z + "\n" + e for z, e in rows) + "\n", encoding="utf-8")


def corpus(d):
    write(d, "city", ("杭州", "Hangzhou"), ("宁波", "Ningbo"), ("苏州", "Suzhou"), ("宿州", "Suzhou"))
    write(d, "provence", ("浙江", "Zhejiang"), ("江苏", "Jiangsu"), ("安徽", "Anhui"))
    write(d, "rel-geo", ("{city:row}位于{provence:row}。", "{city:row} is in {provence:row}."))
    write(d, "facts-geo", ("杭州位于浙江。", "Hangzhou is in Zhejiang."),
          ("宁波位于浙江。", "Ningbo is in Zhejiang."),
          ("苏州位于江苏。", "Suzhou is in Jiangsu."),
          ("宿州位于安徽。", "Suzhou is in Anhui."))
    write(d, "home", ("出生于{provence:home}{city:home}。", "Born in {city:home}, {provence:home}."))
    write(d, "university", ("甲校", "School A"), ("乙校", "School B"))
    write(d, "major", ("数学", "Math"), ("物理", "Physics"))
    write(d, "rel-study", ("{university:row}开设{major:row}。", "{university:row} offers {major:row}."))
    write(d, "facts-study", ("甲校开设数学。", "School A offers Math."),
          ("甲校开设物理。", "School A offers Physics."), ("乙校开设物理。", "School B offers Physics."))
    write(d, "degree", ("在{university:edu}主修{major:edu}。", "Studied {major:edu} at {university:edu}."))


def check(exe, d, wire):
    reqs = [
        ["ping"], ["stats"], ["draw", "home", "789"],
        ["reverse", "home", "both", "出生于江苏苏州。", "Born in Suzhou, Jiangsu."],
        ["reverse", "home", "zh", "出生于浙江苏州。"],
        ["reverse", "home", "both", "出生于江苏苏州。", "Born in Suzhou, Anhui."],
        ["reverse", "home", "en", "Born in Suzhou, Anhui."],
        ["related", "city", "zh", "杭州", "provence"],
        ["related", "provence", "en", "Zhejiang", "city"],
        ["neighbors", "city", "en", "Suzhou", "provence"],
        ["related", "city", "both", "宿州", "Suzhou", "provence"],
        ["draw", "degree", "555"],
        ["reverse", "degree", "zh", "在乙校主修数学。"],
        ["reverse", "degree", "en", "Studied Math at School A."],
        ["related", "major", "zh", "物理", "university"],
        ["draw", "no-such-table"], ["draw", "home", "-1"],
        ["bad-request"], ["ping", b"\xff"], ["ping"],
    ]
    with server(exe, d, wire) as addr, socket.create_connection(addr, timeout=10) as sock, sock.makefile("rb") as f:
        data = b"".join(pack(wire, req) for req in reqs)
        sock.sendall(data[:1])
        sock.sendall(data[1:])
        result = [unpack(wire, f) for _ in reqs]
        expect(result[0], ["ok", "pong"])
        expect(result[1][0], "ok")
        expect(result[1][-2:], ["relations", "2"])
        expect(result[2][0], "ok")
        expect(result[3][:5], ["ok", "1", "1/4", "出生于江苏苏州。", "Born in Suzhou, Jiangsu."])
        expect(dict(zip(result[3][5::3], result[3][6::3])), {"city:home": "苏州", "provence:home": "江苏"})
        for i in (4, 5, 12):
            expect(result[i], ["ok", "0", "0"])
        expect(result[6][3], "出生于安徽宿州。")
        expect(result[7], ["ok", "1", "浙江", "Zhejiang"])
        expect(sorted(result[8][2::2]), sorted(["杭州", "宁波"]))
        expect(sorted(result[9][2::2]), sorted(["江苏", "安徽"]))
        expect(result[10], ["ok", "1", "安徽", "Anhui"])
        expect(result[11][0], "ok")
        expect(result[13][3], "在甲校主修数学。")
        expect(sorted(result[14][2::2]), sorted(["甲校", "乙校"]))
        for i in (15, 16, 17, 18):
            expect(result[i][0], "err")
        expect(result[19], ["ok", "pong"])
        for i, table in [(2, "home"), (11, "degree")]:
            sock.sendall(pack(wire, ["reverse", table, "both", *result[i][1:]]))
            rev = unpack(wire, f)
            expect(rev[:2], ["ok", "1"])
            expect(rev[3:5], result[i][1:])
            if Fraction(rev[2]) <= 0:
                raise AssertionError("nonpositive result mass")
        with socket.create_connection(addr, timeout=10) as second, second.makefile("rb") as other:
            second.sendall(pack(wire, reqs[2]))
            expect(unpack(wire, other), result[2])
        # Cross an input buffer boundary without triggering a large reverse query.
        sock.sendall(pack(wire, ["ping", "x"*20000]) + pack(wire, ["ping"]))
        expect(unpack(wire, f)[0], "err")
        expect(unpack(wire, f), ["ok", "pong"])
    return result[2], result[11]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=EXE)
    exe = parser.parse_args().exe.resolve()
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        corpus(d)
        answers = [check(exe, d, wire) for wire in ("var", "resp", "net")]
        expect(answers[1:], [answers[0], answers[0]])
        seed = json.loads(subprocess.check_output([str(exe), "draw", str(d), "home", "789"]))
        expect(seed, answers[0][0])
        # The default protocol is VarInt. No stale state survives a restart.
        for z in ("甲", "乙"):
            write(d, "newtable", (z, "new"))
            with server(exe, d) as addr, socket.create_connection(addr, timeout=10) as sock, sock.makefile("rb") as f:
                sock.sendall(pack("var", ["draw", "newtable"]))
                expect(unpack("var", f), ["ok", z, "new"])
    print("OK: all 3 protocols, mixed pipelines, 2 simultaneous connections, 2 relations, ambiguity, errors, seeded replay and directory refresh.")


if __name__ == "__main__":
    main()
