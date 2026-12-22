//! 한국어 GTO 학습 서비스용 포스트플랍 솔버.
#[cfg(feature = "native")]
pub mod bot;
pub mod cards;
pub mod eval;
#[cfg(feature = "native")]
pub mod holdem;
pub mod range;
pub mod solver;
pub mod tree;
