use syntax::cycle_walk::{CycleWalk, Visit};

#[test]
fn a_key_on_the_path_gives_the_cycle_from_that_key() {
    let mut walk = CycleWalk::default();
    assert!(matches!(walk.enter("a"), Visit::First));
    assert!(matches!(walk.enter("b"), Visit::First));
    assert!(matches!(walk.enter("c"), Visit::First));
    let Visit::OnPath(cycle) = walk.enter("b") else {
        panic!("`b` is on the path");
    };
    assert_eq!(cycle, ["b", "c"]);
}

#[test]
fn a_left_key_is_done_and_a_backtracked_key_is_new() {
    let mut walk = CycleWalk::default();
    assert!(matches!(walk.enter("a"), Visit::First));
    assert!(matches!(walk.enter("b"), Visit::First));
    walk.leave();
    assert!(matches!(walk.enter("c"), Visit::First));
    walk.backtrack();
    assert!(matches!(walk.enter("b"), Visit::Done));
    assert!(matches!(walk.enter("c"), Visit::First));
    assert_eq!(walk.path(), ["a", "c"]);
}
