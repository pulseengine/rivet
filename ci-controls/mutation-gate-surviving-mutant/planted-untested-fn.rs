
/// Planted by the plant control mutation-gate-surviving-mutant
/// (ci-controls.toml): no test calls this, so every mutant of it survives
/// and the diff-scoped mutation gate must go red.
pub fn planted_control_untested(x: u32) -> bool {
    x > 7
}
