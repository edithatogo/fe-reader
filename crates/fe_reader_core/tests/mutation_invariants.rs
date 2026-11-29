use fe_reader_core::{
    DocumentFingerprint, DocumentId, OperationIntent, OperationKind, OperationSource,
    PatchOperation, PatchPlan, RiskLevel, TransactionId, TransactionJournalEntry,
    TransactionJournalSidecar, TransactionPhase, WriteMode,
};
use proptest::prelude::*;

fn arb_operation() -> impl Strategy<Value = PatchOperation> {
    prop_oneof![
        Just(PatchOperation::Noop),
        ("[a-z]{1,12}", "[a-z0-9 ]{0,24}")
            .prop_map(|(key, value)| PatchOperation::SetMetadata { key, value }),
        (0u32..500, "[a-z0-9_-]{1,16}").prop_map(|(page_index, stamp_ref)| {
            PatchOperation::PlaceStamp {
                page_index,
                stamp_ref,
            }
        }),
        (0u32..500, "[0-9,]{1,16}")
            .prop_map(|(page_index, region)| PatchOperation::RedactRegion { page_index, region }),
        prop::collection::vec(0u32..50, 1..4)
            .prop_map(|page_indexes| PatchOperation::DeletePages { page_indexes }),
    ]
}

proptest! {
    #[test]
    fn draft_plan_never_auto_approves_and_preserves_ids(
        doc_id in "[a-zA-Z0-9_-]{1,24}",
        ops in prop::collection::vec(arb_operation(), 0..8),
        bytes in prop::collection::vec(any::<u8>(), 0..256),
    ) {
        let fp = DocumentFingerprint::from_bytes(&bytes);
        let intent = OperationIntent::new(
            OperationSource::Cli,
            DocumentId(doc_id.clone()),
            OperationKind::PlanMutation,
            "prop_plan",
            RiskLevel::ReadOnly,
        )
        .with_document_fingerprint(fp.clone());

        let plan = PatchPlan::draft(&intent, "proptest draft", ops.clone());
        prop_assert!(!plan.approved_for_apply);
        prop_assert_eq!(plan.intent_id, intent.intent_id);
        prop_assert_eq!(plan.document_id, DocumentId(doc_id));
        prop_assert_eq!(intent.document_fingerprint, Some(fp));

        let has_mutation = ops.iter().any(PatchOperation::mutates_document);
        if has_mutation {
            prop_assert_ne!(plan.risk_level, RiskLevel::ReadOnly);
        } else {
            prop_assert_eq!(plan.write_mode, WriteMode::NoWrite);
        }
    }

    #[test]
    fn sanitizing_rewrite_dominates_all_other_write_modes(
        prefix in prop::collection::vec(arb_operation(), 0..5),
        suffix in prop::collection::vec(arb_operation(), 0..5),
        page_index in 0u32..1000,
        region in "[0-9,]{1,16}",
    ) {
        let mut ops = prefix;
        ops.push(PatchOperation::RedactRegion { page_index, region });
        ops.extend(suffix);

        let intent = OperationIntent::mutation(
            OperationSource::Cli,
            DocumentId("doc-1".to_string()),
            OperationKind::PlanMutation,
            "prop_redact",
        );
        let plan = PatchPlan::draft(&intent, "redaction dominance", ops);
        prop_assert_eq!(plan.write_mode, WriteMode::SanitizingRewrite);
    }

    #[test]
    fn distinct_bytes_produce_distinct_fingerprints_and_roundtrip_sidecar(
        a in prop::collection::vec(any::<u8>(), 1..128),
        b in prop::collection::vec(any::<u8>(), 1..128),
        note in "[a-zA-Z0-9 _.-]{1,40}",
    ) {
        let fp_a = DocumentFingerprint::from_bytes(&a);
        let fp_b = DocumentFingerprint::from_bytes(&b);
        if a != b {
            prop_assert_ne!(&fp_a, &fp_b);
        } else {
            prop_assert_eq!(&fp_a, &fp_b);
        }

        let intent = OperationIntent::mutation(
            OperationSource::Cli,
            DocumentId("doc-sidecar".to_string()),
            OperationKind::PlanMutation,
            "prop_sidecar",
        )
        .with_document_fingerprint(fp_a);
        let plan = PatchPlan::draft(&intent, "sidecar test", vec![PatchOperation::Noop]);
        let tx = TransactionId::new();
        let mut sidecar = TransactionJournalSidecar::new();
        sidecar
            .append(TransactionJournalEntry::intent_received(&tx, &intent, note.clone()))
            .unwrap();
        sidecar
            .append(TransactionJournalEntry::for_plan(
                &tx,
                &intent,
                &plan,
                TransactionPhase::PlanGenerated,
                1,
                note.clone(),
            ))
            .unwrap();

        let encoded = serde_json::to_string(&sidecar).unwrap();
        let decoded: TransactionJournalSidecar = serde_json::from_str(&encoded).unwrap();
        let latest = decoded.latest().unwrap();
        prop_assert_eq!(&latest.transaction_id, &tx.0);
        prop_assert_eq!(latest.phase, TransactionPhase::PlanGenerated);
        prop_assert_eq!(&latest.note, &note);
    }
}
