use fe_reader_core::{
    DocumentId, OperationIntent, OperationKind, OperationSource, PatchOperation, PatchPlan,
    TransactionId, TransactionJournalEntry, TransactionPhase,
};
use fe_reader_storage::SqliteJournalStore;

fn lcg_next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state
}

#[test]
fn dst_seeded_crash_points_preserve_recovery_invariants() {
    let mut seed = 0x5EED_C0DE_u64;
    let store = SqliteJournalStore::open_in_memory().unwrap();
    let mut expected_recovery_txs = Vec::new();

    for i in 0..40 {
        let crash_step = (lcg_next(&mut seed) % 5) as usize;
        let intent = OperationIntent::mutation(
            OperationSource::Cli,
            DocumentId(format!("dst-doc-{i}")),
            OperationKind::PlanMutation,
            "dst_sim",
        );
        let plan = PatchPlan::draft(&intent, "dst plan", vec![PatchOperation::Noop]);
        let tx = TransactionId::new();

        let phases = [
            TransactionPhase::PlanGenerated,
            TransactionPhase::Approved,
            TransactionPhase::Applying,
            TransactionPhase::Verifying,
            TransactionPhase::Committed,
        ];

        store
            .append_entry(&TransactionJournalEntry::intent_received(
                &tx, &intent, "start",
            ))
            .unwrap();
        let mut last_phase = TransactionPhase::IntentReceived;
        for (idx, &phase) in phases.iter().enumerate() {
            store
                .append_entry(&TransactionJournalEntry::for_plan(
                    &tx,
                    &intent,
                    &plan,
                    phase,
                    (idx + 1) as u64,
                    "step",
                ))
                .unwrap();
            last_phase = phase;
            if idx == crash_step {
                break;
            }
        }

        if last_phase.requires_recovery() {
            expected_recovery_txs.push(tx.0.clone());
        }
        let exported = store.export_sidecar(&tx.0).unwrap();
        assert_eq!(exported.recovery_required(), last_phase.requires_recovery());
    }

    expected_recovery_txs.sort();
    assert_eq!(
        store.list_recovery_required_transactions().unwrap(),
        expected_recovery_txs
    );
}
