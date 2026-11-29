use fe_reader_core::{DocumentFingerprint, WriteMode};
use fe_reader_pdf_model::{
    MetadataApplyRequest, apply_metadata_update_bytes, extract_text_spans_bytes, sniff_pdf_bytes,
};
use std::fs;

#[test]
fn metamorphic_metadata_updates_preserve_page_count_and_extracted_text() {
    let base_bytes = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/corpus/basic/text-search-fixture.pdf"
    ))
    .unwrap();
    let base_summary = sniff_pdf_bytes(&base_bytes).unwrap();
    let base_text = extract_text_spans_bytes(&base_bytes).unwrap();
    let base_fp = DocumentFingerprint::from_bytes(&base_bytes);

    for mode in [WriteMode::IncrementalAppend, WriteMode::SanitizingRewrite] {
        let updated = apply_metadata_update_bytes(
            &base_bytes,
            &MetadataApplyRequest {
                expected_fingerprint: base_fp.clone(),
                key: "Author".into(),
                value: format!("Metamorphic-{mode:?}"),
                write_mode: mode,
            },
        )
        .unwrap();
        let updated_summary = sniff_pdf_bytes(&updated.output_bytes).unwrap();
        let updated_text = extract_text_spans_bytes(&updated.output_bytes).unwrap();

        assert_eq!(
            updated_summary.parser.page_count,
            base_summary.parser.page_count
        );
        assert_eq!(updated_text.spans.len(), base_text.spans.len());
        for (a, b) in base_text.spans.iter().zip(updated_text.spans.iter()) {
            assert_eq!(a.text, b.text);
        }
    }
}
