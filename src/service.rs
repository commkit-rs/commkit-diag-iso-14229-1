use commkit::TryTo;

use crate::nrc::UdsNrc;
use crate::subfunction::UdsSubfunction;

/// Static representation of a UDS service and it's requests/responses
pub trait UdsService {
    const SID: u8;

    type Request<'a>: UdsServiceRequest<'a>;
    type Response<'a>: UdsServiceResponse<'a>;

    fn request_from(pdu: &[u8]) -> Result<Self::Request<'_>, UdsNrc> {
        Self::Request::try_from(payload(pdu, Self::SID)?)
    }

    fn request_to(request: &Self::Request<'_>, out: &mut [u8]) -> Result<usize, UdsNrc> {
        encode(Self::SID, request, out)
    }

    fn response_from(pdu: &[u8]) -> Result<Self::Response<'_>, UdsNrc> {
        Self::Response::try_from(payload(pdu, crate::positive_response_sid(Self::SID))?)
    }

    fn response_to(response: &Self::Response<'_>, out: &mut [u8]) -> Result<usize, UdsNrc> {
        encode(crate::positive_response_sid(Self::SID), response, out)
    }

    /// Checks request-specific echoes. Each service must explicitly declare its
    /// matching behavior, including services without standardized echo fields.
    fn matches_response(request: &Self::Request<'_>, response: &Self::Response<'_>) -> bool;
}

pub(crate) fn encode(
    sid: u8,
    payload: &dyn TryTo<Error = UdsNrc>,
    out: &mut [u8],
) -> Result<usize, UdsNrc> {
    let (header, body) = out.split_first_mut().ok_or(UdsNrc::RESPONSE_TOO_LONG)?;
    let len = payload.try_to(body)?;
    if len > body.len() {
        return Err(UdsNrc::RESPONSE_TOO_LONG);
    }
    *header = sid;
    Ok(len + 1)
}

fn payload(pdu: &[u8], expected_sid: u8) -> Result<&[u8], UdsNrc> {
    match pdu.split_first() {
        Some((&sid, body)) if sid == expected_sid => Ok(body),
        _ => Err(UdsNrc::INCORRECT_MESSAGE_LENGTH_OR_INVALID_FORMAT),
    }
}

/// A UDS service request payload (everything after the SID)
pub trait UdsServiceRequest<'a>: TryFrom<&'a [u8], Error = UdsNrc> + TryTo<Error = UdsNrc> {
    fn get_subfunction(&self) -> Option<UdsSubfunction>;
}

/// A UDS service positive response payload (everything after the response SID)
pub trait UdsServiceResponse<'a>:
    TryFrom<&'a [u8], Error = UdsNrc> + TryTo<Error = UdsNrc>
{
}
