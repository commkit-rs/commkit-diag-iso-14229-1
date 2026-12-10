use crate::UdsService;

/*
    ISO 14229-1 Section 14.2

    The RequestDownload service is used by the client to initiate a data transfer from the client to the server (download)

    Supported NRC:
        - IMLOIF
        - CNC
        - ROOR
        - SAD
        - UDNA
*/

#[allow(non_camel_case_types)]
pub struct x34_RequestDownload;

impl UdsService for x34_RequestDownload {
    crate::service::service_conversions!();
    const SID: u8 = 0x34;

    type Request<'a> = x34_RequestDownloadRequest;
    type Response<'a> = x34_RequestDownloadResponse;
    // This service has no standardized request echo in its positive response.
    fn matches_response(_: &Self::Request<'_>, _: &Self::Response<'_>) -> bool {
        true
    }
}

pub use crate::transfer::{
    TransferRequest as x34_RequestDownloadRequest, TransferResponse as x34_RequestDownloadResponse,
};
