//! Two f64 lanes in one SSE2 register. Each operation is the packed instruction's: an IEEE double operation a lane with
//! the caller's rounding, so every lane has the bits the scalar operation gives.
use core::arch::x86_64::{
    __m128d, _mm_add_pd, _mm_castpd_si128, _mm_cvtsd_f64, _mm_cvtsi128_si64, _mm_mul_pd, _mm_set_pd, _mm_set1_pd,
    _mm_sub_pd, _mm_unpackhi_pd,
};
use core::ops::{Add, Mul, Sub};

/// Two f64 values side by side.
#[derive(Clone, Copy)]
pub struct Two(__m128d);

impl Two {
    /// `first` in lane 0, `second` in lane 1.
    #[inline(always)]
    pub fn new(first: f64, second: f64) -> Self {
        // SAFETY: SSE2 is part of x86-64; the operation touches registers only.
        Self(unsafe { _mm_set_pd(second, first) })
    }

    /// `value` in both lanes.
    #[inline(always)]
    pub fn both(value: f64) -> Self {
        // SAFETY: as new.
        Self(unsafe { _mm_set1_pd(value) })
    }

    /// Lane 0.
    #[inline(always)]
    pub fn first(self) -> f64 {
        // SAFETY: as new.
        unsafe { _mm_cvtsd_f64(self.0) }
    }

    /// Lane 1.
    #[inline(always)]
    pub fn second(self) -> f64 {
        // SAFETY: as new.
        unsafe { _mm_cvtsd_f64(_mm_unpackhi_pd(self.0, self.0)) }
    }

    /// Both lanes' bits.
    #[inline(always)]
    pub fn bits(self) -> [u64; 2] {
        // SAFETY: as new.
        unsafe {
            [
                _mm_cvtsi128_si64(_mm_castpd_si128(self.0)) as u64,
                _mm_cvtsi128_si64(_mm_castpd_si128(_mm_unpackhi_pd(self.0, self.0))) as u64,
            ]
        }
    }
}

impl Add for Two {
    type Output = Self;
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        // SAFETY: as new.
        Self(unsafe { _mm_add_pd(self.0, other.0) })
    }
}

impl Sub for Two {
    type Output = Self;
    #[inline(always)]
    fn sub(self, other: Self) -> Self {
        // SAFETY: as new.
        Self(unsafe { _mm_sub_pd(self.0, other.0) })
    }
}

impl Mul for Two {
    type Output = Self;
    #[inline(always)]
    fn mul(self, other: Self) -> Self {
        // SAFETY: as new.
        Self(unsafe { _mm_mul_pd(self.0, other.0) })
    }
}
