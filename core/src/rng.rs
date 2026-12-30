//! Reproducible integer sampling for the legacy Python template engine.
//! Both the order of the 32-bit words and the rejection steps affect later draws.
use num_bigint::BigUint;
use num_traits::ToPrimitive;

const N: usize = 624;
const M: usize = 397;

#[derive(Clone)]
pub struct PyRandom {
    words: [u32; N],
    pos: usize,
}

impl PyRandom {
    /// Seed in the same way as CPython 3.12 random.Random for integers in 0..=u64::MAX.
    pub fn new(seed: u64) -> Self {
        let key = [seed as u32, (seed >> 32) as u32];
        let len = if key[1] == 0 { 1 } else { 2 };
        let mut w = [0u32; N];
        w[0] = 19_650_218;
        for i in 1..N {
            let x = w[i - 1];
            w[i] = (x ^ (x >> 30))
                .wrapping_mul(1_812_433_253)
                .wrapping_add(i as u32);
        }
        let mut i = 1;
        for k in 0..N {
            let j = k % len;
            let x = w[i - 1];
            w[i] = (w[i] ^ (x ^ (x >> 30)).wrapping_mul(1_664_525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            if i == N {
                w[0] = w[N - 1];
                i = 1;
            }
        }
        for _ in 1..N {
            let x = w[i - 1];
            w[i] = (w[i] ^ (x ^ (x >> 30)).wrapping_mul(1_566_083_941)).wrapping_sub(i as u32);
            i += 1;
            if i == N {
                w[0] = w[N - 1];
                i = 1;
            }
        }
        w[0] = 1 << 31;
        Self { words: w, pos: N }
    }

    /// Corresponds to getstate()[1], split into 624 words and the final index.
    pub fn state(&self) -> (&[u32; N], usize) {
        (&self.words, self.pos)
    }

    #[inline(never)]
    fn refill(&mut self) {
        for i in 0..N {
            let v = (self.words[i] & 0x8000_0000) | (self.words[(i + 1) % N] & 0x7fff_ffff);
            self.words[i] =
                self.words[(i + M) % N] ^ (v >> 1) ^ (0u32.wrapping_sub(v & 1) & 0x9908_b0df);
        }
        self.pos = 0;
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        if self.pos == N {
            self.refill();
        }
        let mut y = self.words[self.pos];
        self.pos += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// Uniform on [0,n). Python uses n.bit_length() even if n is a power of two.
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "empty sample space");
        let bits = usize::BITS - n.leading_zeros();
        loop {
            let x = if bits <= 32 {
                (self.next_u32() >> (32 - bits)) as usize
            } else {
                let low = self.next_u32() as u64;
                let high = (self.next_u32() >> (64 - bits)) as u64;
                (low | (high << 32)) as usize
            };
            if x < n {
                return x;
            }
        }
    }

    /// Rejection sampling for exact integer weights. CPython fills limbs low to high.
    pub fn big_below(&mut self, n: &BigUint) -> BigUint {
        if let Some(small) = n.to_usize() {
            return BigUint::from(self.below(small));
        }
        let bits = n.bits() as usize;
        let full = (bits - 1) / 32;
        let shift = 31 - (bits - 1) % 32;
        loop {
            let mut digits = Vec::with_capacity(full + 1);
            for _ in 0..full {
                digits.push(self.next_u32());
            }
            digits.push(self.next_u32() >> shift);
            let v = BigUint::new(digits);
            if &v < n {
                return v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vectors from CPython 3.12.16. Each row starts with a fresh random.Random(seed).
    #[test]
    fn seeds() {
        for (seed, words) in [
            (0, [3626764237, 1654615998, 3255389356, 3823568514]),
            (1 << 32, [485306839, 1508871100, 1794561286, 4014597330]),
            (u64::MAX, [93740670, 1068495656, 1452108352, 2657516307]),
        ] {
            let mut r = PyRandom::new(seed);
            for w in words {
                assert_eq!(r.next_u32(), w);
            }
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn rejection_and_powers() {
        let mut r = PyRandom::new(20261228);
        let bounds = [
            1usize,
            2,
            3,
            4,
            8,
            16,
            20,
            256,
            1000,
            1 << 30,
            1 << 31,
            1 << 32,
            1 << 33,
            1 << 63,
            usize::MAX,
        ];
        let expected = [
            0,
            1,
            2,
            0,
            7,
            15,
            13,
            71,
            148,
            533682086,
            962686122,
            3227667069,
            930379474,
            4921773938548798066,
            14803046336976833950,
        ];
        assert_eq!(bounds.map(|n| r.below(n)), expected);
        assert_eq!(r.state().1, 27);
    }

    #[test]
    fn arbitrary_precision() {
        let mut r = PyRandom::new(0);
        let pow2 = |k: usize| BigUint::from(1u32) << k;
        let bounds = [
            pow2(0),
            pow2(32),
            pow2(64) - 1u32,
            pow2(64),
            pow2(127),
            pow2(129) + 1u32,
            BigUint::from(10u32).pow(90) + 7u32,
        ];
        let expected = ["0", "1806341205", "17809683713383489082", "8963783824838420066",
            "103211970672516395485990671458243798963", "387674754360988685797761663457119835667",
            "915111428818598651780538155490841922373638678298806786524814899807186969686668572054924065"];
        for (n, x) in bounds.iter().zip(expected) {
            assert_eq!(r.big_below(n).to_string(), x);
        }
        assert_eq!(r.state().1, 45);
    }

    #[test]
    fn long_run() {
        let mut r = PyRandom::new(20261228);
        for _ in 0..10000 {
            r.below(648519);
        }
        let (w, i) = r.state();
        assert_eq!(
            [w[0], w[1], w[2], w[623]],
            [2392936594, 4289298341, 2235762748, 1712675866]
        );
        assert_eq!(i, 551);
    }
}
