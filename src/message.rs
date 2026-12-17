use commkit::{Message, MessageBuffer};

use crate::nrc::UdsNrc;
use crate::services::x7F_NegativeResponse;

pub type ResponseEnvelope<'a> = commkit_diag::ResponseEnvelope<'a, UdsNrc>;

/// Classify a reply before checking service-specific positive-response echoes.
pub fn classify_response(sid: u8, pdu: &[u8]) -> ResponseEnvelope<'_> {
    commkit_diag::classify_response(sid, None, pdu, |payload| {
        let n = x7F_NegativeResponse::try_from(payload).ok()?;
        Some((None, n.nrc))
    })
}

pub struct UdsMessage<M: Message> {
    inner: M,
}

impl<M: Message> UdsMessage<M> {
    pub fn parse(inner: M) -> Result<Self, UdsNrc> {
        if inner.as_bytes().is_empty() {
            return Err(UdsNrc::INCORRECT_MESSAGE_LENGTH_OR_INVALID_FORMAT);
        }
        Ok(Self { inner })
    }

    /// Builds directly in owned or borrowed message storage. Capacity errors leave
    /// the existing payload intact; no scratch message or implicit truncation.
    pub fn build(mut inner: M, sid: u8, payload: &[u8]) -> Result<Self, UdsNrc>
    where
        M: MessageBuffer,
    {
        commkit_diag::write_message(&mut inner, sid, payload).ok_or(UdsNrc::RESPONSE_TOO_LONG)?;
        Ok(Self { inner })
    }

    pub fn service_id(&self) -> u8 {
        self.inner.as_bytes()[0]
    }

    /// The bytes after the SID.
    pub fn payload(&self) -> &[u8] {
        &self.inner.as_bytes()[1..]
    }

    pub fn into_inner(self) -> M {
        self.inner
    }
}
