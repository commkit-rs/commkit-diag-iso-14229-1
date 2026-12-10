use commkit::{ByteTransfer, Bytes};
use commkit_diag_iso_14229_1::services::*;
use commkit_diag_iso_14229_1::{UdsMessage, UdsNrc, UdsService};
#[test]
fn uds_build_checks_real_message_capacity_and_supports_borrowed_storage() {
    let mut b = Bytes::<2>::new(&[9, 9]).unwrap();
    assert!(matches!(
        UdsMessage::build(&mut b, 0x22, &[0xf1, 0x90]),
        Err(UdsNrc::RESPONSE_TOO_LONG)
    ));
    assert_eq!(b.as_bytes(), &[9, 9]);
    let mut b = Bytes::<3>::empty();
    let m = UdsMessage::build(&mut b, 0x22, &[0xf1, 0x90]).unwrap();
    assert_eq!(m.service_id(), 0x22);
    assert_eq!(m.payload(), &[0xf1, 0x90]);
    assert_eq!(m.into_inner().as_bytes(), &[0x22, 0xf1, 0x90]);
    assert!(UdsMessage::build(Bytes::<0>::empty(), 0x3e, &[]).is_err());
}
#[test]
fn echo_fields_are_checked() {
    fn check<S: UdsService>(request: &[u8], good: &[u8], bad: &[u8]) {
        let request = S::request_from(request).unwrap();
        assert!(S::matches_response(
            &request,
            &S::response_from(good).unwrap()
        ));
        assert!(!S::matches_response(
            &request,
            &S::response_from(bad).unwrap()
        ));
    }
    check::<x2E_WriteDataByIdentifier>(
        &[0x2e, 0xf1, 0x90, 0],
        &[0x6e, 0xf1, 0x90],
        &[0x6e, 0xf1, 0x91],
    );
    check::<x31_RoutineControl>(
        &[0x31, 1, 0xff, 0],
        &[0x71, 1, 0xff, 0],
        &[0x71, 1, 0xff, 1],
    );
    check::<x27_SecurityAccess>(&[0x27, 1], &[0x67, 1, 0xab], &[0x67, 3, 0xab]);
    check::<x36_TransferData>(&[0x36, 1, 0xab], &[0x76, 1], &[0x76, 2]);
}
#[test]
fn shared_upload_download_codecs_preserve_wire_formats() {
    let upload = x35_RequestUpload::request_from(&[0x35, 0, 0x11, 0x10, 0x20]).unwrap();
    let download = x34_RequestDownload::request_from(&[0x34, 0, 0x11, 0x10, 0x20]).unwrap();
    assert_eq!(upload, download);
    let mut a = [0; 16];
    let mut b = [0; 16];
    let an = x35_RequestUpload::request_to(&upload, &mut a).unwrap();
    let bn = x34_RequestDownload::request_to(&download, &mut b).unwrap();
    assert_eq!(an, bn);
    assert_eq!(&a[1..an], &b[1..bn]);
    assert_eq!(a[0], 0x35);
    assert_eq!(b[0], 0x34);
}

#[test]
fn multi_did_matching_uses_schema_and_rejects_later_wrong_or_truncated_records() {
    let request = x22_ReadDataByIdentifier::request_from(&[0x22, 0, 1, 0, 2]).unwrap();
    let good = x22_ReadDataByIdentifier::response_from(&[0x62, 0, 1, 0xaa, 0, 2, 0xbb]).unwrap();
    let wrong = x22_ReadDataByIdentifier::response_from(&[0x62, 0, 1, 0xaa, 0, 3, 0xbb]).unwrap();
    let short = x22_ReadDataByIdentifier::response_from(&[0x62, 0, 1, 0xaa, 0, 2]).unwrap();
    assert!(x22_ReadDataByIdentifier::matches_response_with(
        &request,
        &good,
        |_| Some(1)
    ));
    assert!(!x22_ReadDataByIdentifier::matches_response_with(
        &request,
        &wrong,
        |_| Some(1)
    ));
    assert!(!x22_ReadDataByIdentifier::matches_response_with(
        &request,
        &short,
        |_| Some(1)
    ));
}
