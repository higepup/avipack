use super::*;

fn plan() -> Plan {
    let mut p = Plan::default();
    for (i, id) in ["a", "b", "c"].iter().enumerate() {
        let c = p.change(Change::new(ChangeKind::Remove, id, id));
        p.push(c, Op::RemoveComponent { id: (*id).into() });
        p.expect(
            c,
            Expect::Gone {
                component: (*id).into(),
            },
        );
        assert_eq!(c, i);
    }
    p
}

#[test]
fn a_report_says_per_change_what_was_written() {
    let p = plan();
    let outcome = BatchOutcome {
        batch_error: None,
        ops: vec![
            OpOutcome::Done,
            OpOutcome::Failed("Component with ID 'b' not found.".into()),
            OpOutcome::Unknown,
        ],
    };
    // nothing read back yet: the third is not known
    let r = report(&p, &outcome, None);
    assert_eq!(r.statuses[0], ChangeStatus::Written);
    assert!(
        matches!(&r.statuses[1], ChangeStatus::Failed { errors, .. } if errors[0].contains("'b'"))
    );
    assert_eq!(r.statuses[2], ChangeStatus::Unknown);
    assert!(!r.all_written());
    // read back: the third was written after all, the first is still there
    let checked = [
        Checked::Differs {
            expected: "gone".into(),
            found: "there".into(),
        },
        Checked::Ok,
        Checked::Ok,
    ];
    let r = report(&p, &outcome, Some(&checked));
    assert!(
        matches!(&r.statuses[0], ChangeStatus::Failed { mismatches, .. } if mismatches.len() == 1)
    );
    assert_eq!(r.statuses[2], ChangeStatus::Written);
    assert_eq!(r.written(), 1);
    // refused: nothing sent
    let r = Report::refused(&p, vec![]);
    assert!(r.statuses.iter().all(|s| *s == ChangeStatus::NotSent));
}
