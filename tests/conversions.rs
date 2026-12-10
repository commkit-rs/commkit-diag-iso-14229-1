use commkit_diag_iso_14229_1::services::*;
use commkit_diag_iso_14229_1::{Encoded, UdsNrc, UdsService};

#[test]
fn conversion_borrows_only_destination_and_reuses_its_storage() {
    let mut output = [0xaa; 4];
    let address = output.as_ptr();
    let encoded: Encoded<'_> = {
        let request = x3E_TesterPresentRequest::new(true);
        (&request, &mut output[..]).try_into().unwrap()
    };
    assert_eq!(encoded.as_bytes(), &[0x80]);
    assert_eq!(encoded.as_bytes().as_ptr(), address);
    assert_eq!(output, [0x80, 0xaa, 0xaa, 0xaa]);
}

#[test]
fn borrowed_variable_payload_uses_standard_conversion_and_preserves_wire_bytes() {
    let data = [0, 0x55, 0xff];
    let request = x36_TransferDataRequest {
        block_sequence_counter: 7,
        transfer_request_parameter_record: &data,
    };
    let mut output = [0xaa; 8];
    let encoded = Encoded::try_from((&request, &mut output[..])).unwrap();
    assert_eq!(encoded.as_bytes(), &[7, 0, 0x55, 0xff]);
    let pdu_len = x36_TransferData::request_to(&request, &mut output).unwrap();
    assert_eq!(&output[..pdu_len], &[0x36, 7, 0, 0x55, 0xff]);
    assert_eq!(
        x36_TransferData::request_from(&output[..pdu_len]).unwrap(),
        request
    );

    let mut short = [0xaa; 3];
    assert_eq!(
        Encoded::try_from((&request, &mut short[..])),
        Err(UdsNrc::RESPONSE_TOO_LONG)
    );
    assert_eq!(short, [0xaa; 3]);
}

#[test]
fn empty_response_and_negative_response_convert_without_special_traits() {
    let mut empty = [];
    let encoded: Encoded<'_> = (&x14_ClearDiagnosticInformationResponse, &mut empty[..])
        .try_into()
        .unwrap();
    assert!(encoded.is_empty());
    let mut output = [0xaa; 4];
    assert_eq!(
        x14_ClearDiagnosticInformation::response_to(
            &x14_ClearDiagnosticInformationResponse,
            &mut output
        ),
        Ok(1)
    );
    assert_eq!(output[0], 0x54);

    let negative = x7F_NegativeResponse::new(0x22, UdsNrc::REQUEST_OUT_OF_RANGE);
    let encoded: Encoded<'_> = (&negative, &mut output[..]).try_into().unwrap();
    assert_eq!(encoded.as_bytes(), &[0x22, 0x31]);
    assert_eq!(
        Encoded::try_from((&negative, &mut empty[..])),
        Err(UdsNrc::RESPONSE_TOO_LONG)
    );
}

#[test]
fn invalid_payload_keeps_its_original_protocol_error() {
    let request = x14_ClearDiagnosticInformationRequest {
        group_of_dtc: 0x0100_0000,
    };
    let mut output = [0xaa; 4];
    assert_eq!(
        Encoded::try_from((&request, &mut output[..])),
        Err(UdsNrc::REQUEST_OUT_OF_RANGE)
    );
    assert_eq!(output, [0xaa; 4]);
}
