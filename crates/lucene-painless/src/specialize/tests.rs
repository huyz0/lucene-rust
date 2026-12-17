#![cfg(test)]
use super::*;
use crate::vm::Catch;

#[test]
fn register_moves_reach_loop_phases_and_exception_handlers() {
    let mut ops = [
        Op::Loop {
            head: Box::new([Op::Move(1, 0)]),
            body: Box::new([Op::Move(2, 0)]),
            after: Box::new([Op::Move(3, 0)]),
        },
        Op::Try {
            body: Box::new([Op::Move(4, 0)]),
            catches: Box::new([Catch {
                class: "java.lang.Exception".into(),
                slot: 7,
                body: Box::new([Op::Move(5, 0)]),
            }]),
        },
    ];
    let mut destinations = Vec::new();
    moves_from(&ops, 0, &mut destinations);
    assert_eq!(destinations, [1, 2, 3, 4, 5]);
    for op in &mut ops {
        for_blocks_mut(op, &mut |block| {
            if let Op::Move(_, source) = &mut block[0] {
                *source = 6;
            }
        });
    }
    destinations.clear();
    moves_from(&ops, 6, &mut destinations);
    assert_eq!(destinations, [1, 2, 3, 4, 5]);
}
