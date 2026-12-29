use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub struct Tiyn(i64);

impl Tiyn {
    pub fn new(value: i64) -> Result<Self, &'static str> {
        if value < 0 {
            Err("tiyn cannot be negative")
        } else {
            Ok(Self(value))
        }
    }

    pub fn get(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        self.0.checked_add(rhs.0).and_then(|v| Self::new(v).ok())
    }

    pub fn checked_mul(self, rhs: i64) -> Option<Self> {
        self.0.checked_mul(rhs).and_then(|v| Self::new(v).ok())
    }
}

impl fmt::Display for Tiyn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_negative() {
        assert!(Tiyn::new(-1).is_err());
    }

    #[test]
    fn detects_overflow() {
        let a = Tiyn::new(i64::MAX).unwrap();
        assert_eq!(a.checked_add(Tiyn::new(1).unwrap()), None);
        assert_eq!(a.checked_mul(2), None);
    }
}
