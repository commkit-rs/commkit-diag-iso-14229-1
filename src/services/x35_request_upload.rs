use crate::UdsService;

/*
    ISO 14229-1 Section 14.3

    The RequestUpload service is used by the client to initiate a data transfer from the server to the client (upload)

    Supported NRC:
        - IMLOIF
        - CNC
        - ROOR
        - SAD
        - UDNA
*/

#[allow(non_camel_case_types)]
pub struct x35_RequestUpload;

impl UdsService for x35_RequestUpload {
    crate::service::service_conversions!();
    const SID: u8 = 0x35;

    type Request<'a> = x35_RequestUploadRequest;
    type Response<'a> = x35_RequestUploadResponse;
    // This service has no standardized request echo in its positive response.
    fn matches_response(_: &Self::Request<'_>, _: &Self::Response<'_>) -> bool {
        true
    }
}

pub use crate::transfer::{
    TransferRequest as x35_RequestUploadRequest, TransferResponse as x35_RequestUploadResponse,
};
