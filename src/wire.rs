//! A frame is an ordered array of byte strings. Decoders borrow the payload
//! and stop at the first frame, even if the receive buffer holds more.
#[derive(Clone, Copy, Debug)]
pub enum Wire {
    /// RESP2 array containing only non-null bulk strings.
    Resp,
    /// One outer netstring; its payload is a sequence of netstrings.
    Net,
    /// Canonical unsigned LEB128 for field count and each byte length.
    Var,
}

pub const MAX_FRAME: usize = 32 * 1024 * 1024;
pub const MAX_FIELDS: usize = 65_536;

#[inline]
fn decimal(mut value: usize, out: &mut Vec<u8>) {
    if value < 10 {
        out.push(b'0' + value as u8);
        return;
    }
    let mut buf = [0; 20];
    let mut i = buf.len();
    while value >= 10 {
        i -= 1;
        buf[i] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    i -= 1;
    buf[i] = b'0' + value as u8;
    out.extend_from_slice(&buf[i..]);
}

#[inline]
fn digits(n: usize) -> usize {
    if n < 10 {
        1
    } else {
        n.ilog10() as usize + 1
    }
}

#[inline]
fn varint(mut x: usize, out: &mut Vec<u8>) {
    while x >= 128 {
        out.push(x as u8 | 0x80);
        x >>= 7;
    }
    out.push(x as u8);
}

#[derive(Debug)]
enum Fault {
    Incomplete,
    Invalid(&'static str),
}
type Parse<T> = Result<T, Fault>;
use Fault::{Incomplete, Invalid};

#[inline]
fn expect(src: &[u8], pos: &mut usize, byte: u8) -> Parse<()> {
    if *src.get(*pos).ok_or(Incomplete)? != byte {
        return Err(Invalid("invalid delimiter"));
    }
    *pos += 1;
    Ok(())
}

// Each accumulated value is no larger than 2^25 before the next digit.
#[inline]
fn read_dec(src: &[u8], pos: &mut usize, end: u8, limit: usize) -> Parse<usize> {
    let mut n = src.get(*pos).ok_or(Incomplete)?.wrapping_sub(b'0') as usize;
    if n > 9 {
        return Err(Invalid("expected decimal length"));
    }
    *pos += 1;
    loop {
        let b = *src.get(*pos).ok_or(Incomplete)?;
        *pos += 1;
        if b == end {
            return Ok(n);
        }
        let digit = b.wrapping_sub(b'0');
        if n == 0 || digit > 9 {
            return Err(Invalid("malformed decimal length"));
        }
        n = n * 10 + digit as usize;
        if n > limit {
            return Err(Invalid("decimal length exceeds limit"));
        }
    }
}

#[inline]
fn read_var(src: &[u8], pos: &mut usize, limit: usize) -> Parse<usize> {
    let mut n = 0;
    let mut shift = 0;
    loop {
        let b = *src.get(*pos).ok_or(Incomplete)?;
        *pos += 1;
        n |= ((b & 0x7f) as usize) << shift;
        if n > limit {
            return Err(Invalid("LEB128 length exceeds limit"));
        }
        if b < 128 {
            if b == 0 && shift != 0 {
                return Err(Invalid("non-canonical LEB128"));
            }
            return Ok(n);
        }
        shift += 7;
        // A continuation must add at least 1 << shift. With the configured
        // limits this rejects a fifth byte even on a 32-bit platform.
        if (1usize << shift) > limit {
            return Err(Invalid("overlong LEB128"));
        }
    }
}

#[inline]
fn take<'a>(src: &'a [u8], pos: &mut usize, n: usize, trailer: usize) -> Parse<&'a [u8]> {
    let end = *pos + n;
    if end + trailer > MAX_FRAME {
        return Err(Invalid("frame exceeds 32 MiB"));
    }
    let bytes = src.get(*pos..end).ok_or(Incomplete)?;
    *pos = end;
    Ok(bytes)
}

impl Wire {
    /// Append one frame. Callers must pass a frame within the size limits.
    pub fn encode(self, fields: &[&[u8]], dst: &mut Vec<u8>) {
        assert!(fields.len() <= MAX_FIELDS);
        let start = dst.len();
        match self {
            Self::Resp => {
                dst.push(b'*');
                decimal(fields.len(), dst);
                dst.extend_from_slice(b"\r\n");
                for f in fields {
                    dst.push(b'$');
                    decimal(f.len(), dst);
                    dst.extend_from_slice(b"\r\n");
                    dst.extend_from_slice(f);
                    dst.extend_from_slice(b"\r\n");
                }
            }
            Self::Net => {
                let total: usize = fields.iter().map(|f| digits(f.len()) + 2 + f.len()).sum();
                decimal(total, dst);
                dst.push(b':');
                for f in fields {
                    decimal(f.len(), dst);
                    dst.push(b':');
                    dst.extend_from_slice(f);
                    dst.push(b',');
                }
                dst.push(b',');
            }
            Self::Var => {
                varint(fields.len(), dst);
                for f in fields {
                    varint(f.len(), dst);
                    dst.extend_from_slice(f);
                }
            }
        }
        assert!(dst.len() - start <= MAX_FRAME);
    }

    /// None requests another TCP read. Err means a broken stream; do not
    /// resynchronise. dst is empty unless a complete frame was returned.
    pub fn decode<'a>(
        self,
        src: &'a [u8],
        dst: &mut Vec<&'a [u8]>,
    ) -> Result<Option<usize>, String> {
        dst.clear();
        match self.parse(src, dst) {
            Ok(n) => Ok(Some(n)),
            Err(fault) => {
                dst.clear();
                match fault {
                    Incomplete if src.len() >= MAX_FRAME => Err("frame exceeds 32 MiB".to_owned()),
                    Incomplete => Ok(None),
                    Invalid(s) => Err(s.to_owned()),
                }
            }
        }
    }

    fn parse<'a>(self, src: &'a [u8], dst: &mut Vec<&'a [u8]>) -> Parse<usize> {
        let mut pos = 0;
        match self {
            Self::Resp => {
                expect(src, &mut pos, b'*')?;
                let count = read_dec(src, &mut pos, b'\r', MAX_FIELDS)?;
                expect(src, &mut pos, b'\n')?;
                for _ in 0..count {
                    expect(src, &mut pos, b'$')?;
                    let len = read_dec(src, &mut pos, b'\r', MAX_FRAME)?;
                    expect(src, &mut pos, b'\n')?;
                    let data = take(src, &mut pos, len, 2)?;
                    expect(src, &mut pos, b'\r')?;
                    expect(src, &mut pos, b'\n')?;
                    dst.push(data);
                }
            }
            Self::Net => {
                let size = read_dec(src, &mut pos, b':', MAX_FRAME)?;
                let content = take(src, &mut pos, size, 1)?;
                expect(src, &mut pos, b',')?;
                let mut off = 0;
                while off < content.len() {
                    if dst.len() == MAX_FIELDS {
                        return Err(Invalid("too many fields"));
                    }
                    // The complete outer frame is present. A short inner
                    // field therefore cannot be repaired by reading more.
                    let n = read_dec(content, &mut off, b':', MAX_FRAME)
                        .map_err(|_| Invalid("invalid inner netstring header"))?;
                    let data = take(content, &mut off, n, 1)
                        .map_err(|_| Invalid("inner netstring exceeds outer length"))?;
                    expect(content, &mut off, b',')
                        .map_err(|_| Invalid("missing inner netstring terminator"))?;
                    dst.push(data);
                }
            }
            Self::Var => {
                let count = read_var(src, &mut pos, MAX_FIELDS)?;
                for _ in 0..count {
                    let len = read_var(src, &mut pos, MAX_FRAME)?;
                    dst.push(take(src, &mut pos, len, 0)?);
                }
            }
        }
        Ok(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Wire; 3] = [Wire::Resp, Wire::Net, Wire::Var];

    #[test]
    fn golden_and_all_splits() {
        let fields: &[&[u8]] = &[b"d-get", b"city"];
        let cases: &[(Wire, &[u8], &[u8], &[u8])] = &[
            (
                Wire::Resp,
                b"*2\r\n$5\r\nd-get\r\n$4\r\ncity\r\n",
                b"*0\r\n",
                b"*1\r\n$0\r\n\r\n",
            ),
            (Wire::Net, b"15:5:d-get,4:city,,", b"0:,", b"3:0:,,"),
            (Wire::Var, b"\x02\x05d-get\x04city", b"\x00", b"\x01\x00"),
        ];
        for &(wire, request, miss, hit_empty) in cases {
            let mut buf = Vec::new();
            wire.encode(fields, &mut buf);
            wire.encode(&[], &mut buf);
            wire.encode(&[b""], &mut buf);
            assert_eq!(buf, [request, miss, hit_empty].concat());
            let mut got = vec![b"leftover".as_slice()];
            for i in 0..request.len() {
                assert_eq!(wire.decode(&buf[..i], &mut got), Ok(None));
                assert!(got.is_empty());
            }
            assert_eq!(wire.decode(&buf, &mut got), Ok(Some(request.len())));
            assert_eq!(got, fields);
            let next = &buf[request.len()..];
            assert_eq!(wire.decode(next, &mut got), Ok(Some(miss.len())));
            assert!(got.is_empty());
            assert_eq!(
                wire.decode(&next[miss.len()..], &mut got),
                Ok(Some(hit_empty.len()))
            );
            assert_eq!(got, [b""]);
        }
    }

    #[test]
    fn binary_safe_and_leb128_boundaries() {
        let block = vec![0xff; 16384];
        for w in ALL {
            let fields: &[&[u8]] = &[
                "中文🌧".as_bytes(),
                b"\r\n:,\0",
                b"",
                &block[..127],
                &block[..128],
                &block[..16383],
                &block,
            ];
            let mut buf = vec![];
            w.encode(fields, &mut buf);
            let mut got = Vec::new();
            assert_eq!(w.decode(&buf, &mut got), Ok(Some(buf.len())));
            assert_eq!(fields, got);
            let many = vec![b"".as_slice(); MAX_FIELDS];
            let mut full = vec![];
            w.encode(&many, &mut full);
            assert_eq!(w.decode(&full, &mut got), Ok(Some(full.len())));
            assert_eq!(got.len(), MAX_FIELDS);
        }
    }

    #[test]
    fn reject_invalid_or_oversized() {
        for (w, bytes) in [
            (Wire::Resp, b"*-1\r\n".as_slice()),
            (Wire::Resp, b"*1\r\n$-1\r\n"),
            (Wire::Resp, b"*1\r\n+no\r\n"),
            (Wire::Resp, b"*1\r\n$2\r\n1234"),
            (Wire::Resp, b"*1\r\n$33554432\r\n"),
            (Wire::Resp, b"*65537\r\n"),
            (Wire::Net, b"00:,"),
            (Wire::Net, b"1:x,"),
            (Wire::Net, b"4:2:x,,X"),
            (Wire::Net, b"3:0:!,"),
            (Wire::Net, b"33554432:"),
            (Wire::Var, b"\x80\x00"),
            (Wire::Var, b"\x01\x80\x80\x80\x10"),
            (Wire::Var, b"\x81\x80\x04"),
            (Wire::Var, b"\x01\xff\xff\xff\xff"),
        ] {
            let mut got = Vec::new();
            assert!(
                w.decode(bytes, &mut got).is_err(),
                "accepted {w:?} {bytes:?}"
            );
            assert!(got.is_empty());
        }
    }
}
