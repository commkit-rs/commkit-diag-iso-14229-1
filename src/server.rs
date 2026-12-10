use crate::UdsEncodeFn;
use crate::services::x7F_NegativeResponse;
use crate::{UDS_PROTOCOL_POSITIVE_RESPONSE_SID_OFFSET, UdsNrc, UdsService, UdsServiceRequest};

/// Called synchronously with a writer for a complete PDU (including the SID).
/// Invoke that writer on your TX buffer, then enqueue the initialized prefix.
pub type UdsSendFn<'s> = dyn FnMut(&UdsEncodeFn<'_>) -> Result<(), UdsNrc> + 's;
pub type UdsServerTable<'t, C, Caller> = [&'t (dyn UdsServerEntry<C, Caller> + Sync)];

pub struct UdsRequestContext<'a, Caller> {
    pub caller: &'a Caller,
    pub functional: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerResult<R> {
    Positive(R),
    Negative(UdsNrc),
    /// Application owns any later response, timing, and operation state.
    NoResponse,
}
pub trait UdsRequestHandler<C, Caller> {
    type Service: UdsService;
    fn request_precheck(
        &self,
        _ctx: &C,
        _request: &UdsRequestContext<'_, Caller>,
    ) -> Result<(), UdsNrc> {
        Ok(())
    }
    fn request_handle<'c>(
        &self,
        ctx: &'c mut C,
        source: &UdsRequestContext<'_, Caller>,
        request: <Self::Service as UdsService>::Request<'_>,
    ) -> HandlerResult<<Self::Service as UdsService>::Response<'c>>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchResult {
    PositiveSent,
    PositiveSuppressed,
    Negative(UdsNrc),
    NoResponse,
}
pub trait UdsServerEntry<C, Caller> {
    fn sid(&self) -> u8;
    fn precheck(&self, ctx: &C, source: &UdsRequestContext<'_, Caller>) -> Result<(), UdsNrc>;
    fn dispatch(
        &self,
        ctx: &mut C,
        source: &UdsRequestContext<'_, Caller>,
        payload: &[u8],
        send: &mut UdsSendFn<'_>,
    ) -> Result<DispatchResult, UdsNrc>;
}
impl<C, Caller, H: UdsRequestHandler<C, Caller>> UdsServerEntry<C, Caller> for H {
    fn sid(&self) -> u8 {
        H::Service::SID
    }
    fn precheck(&self, ctx: &C, source: &UdsRequestContext<'_, Caller>) -> Result<(), UdsNrc> {
        self.request_precheck(ctx, source)
    }
    fn dispatch(
        &self,
        ctx: &mut C,
        source: &UdsRequestContext<'_, Caller>,
        payload: &[u8],
        send: &mut UdsSendFn<'_>,
    ) -> Result<DispatchResult, UdsNrc> {
        let request = match <H::Service as UdsService>::Request::try_from(payload) {
            Ok(request) => request,
            Err(nrc) => return Ok(DispatchResult::Negative(nrc)),
        };
        let suppress = request
            .get_subfunction()
            .is_some_and(|sf| sf.suppress_pos_rsp_msg_indication_bit());
        match self.request_handle(ctx, source, request) {
            HandlerResult::Positive(response) if !suppress => {
                send(&|out| H::Service::response_to(&response, out))?;
                Ok(DispatchResult::PositiveSent)
            }
            HandlerResult::Positive(_) => Ok(DispatchResult::PositiveSuppressed),
            HandlerResult::Negative(nrc) => Ok(DispatchResult::Negative(nrc)),
            HandlerResult::NoResponse => Ok(DispatchResult::NoResponse),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UdsServerOutcome {
    Ignored,
    PositiveSent,
    PositiveSuppressed,
    NegativeSent(UdsNrc),
    NegativeSuppressed(UdsNrc),
    NoResponse,
}

/// Stateless service dispatch. No session timers, TesterPresent policy, NRC 0x78
/// scheduling, busy gating, retained operations, or retained reply routes.
pub struct UdsServer<'t, C, Caller> {
    table: &'t UdsServerTable<'t, C, Caller>,
}
impl<'t, C, Caller> UdsServer<'t, C, Caller> {
    pub const fn new(table: &'t UdsServerTable<'t, C, Caller>) -> Self {
        Self { table }
    }
    pub fn handle_request<F>(
        &self,
        ctx: &mut C,
        request: &[u8],
        caller: &Caller,
        functional: bool,
        send: &mut F,
    ) -> Result<UdsServerOutcome, UdsNrc>
    where
        F: FnMut(&UdsEncodeFn<'_>) -> Result<(), UdsNrc>,
    {
        let Some((&sid, payload)) = request.split_first() else {
            return Ok(UdsServerOutcome::Ignored);
        };
        let Some(entry) = self.table.iter().find(|entry| entry.sid() == sid) else {
            return finish_negative(sid, UdsNrc::SERVICE_NOT_SUPPORTED, functional, send);
        };
        let source = UdsRequestContext { caller, functional };
        if let Err(nrc) = entry.precheck(ctx, &source) {
            return finish_negative(sid, nrc, functional, send);
        }
        match entry.dispatch(ctx, &source, payload, send)? {
            DispatchResult::PositiveSent => Ok(UdsServerOutcome::PositiveSent),
            DispatchResult::PositiveSuppressed => Ok(UdsServerOutcome::PositiveSuppressed),
            DispatchResult::NoResponse => Ok(UdsServerOutcome::NoResponse),
            DispatchResult::Negative(nrc) => finish_negative(sid, nrc, functional, send),
        }
    }
}
fn finish_negative<F>(
    sid: u8,
    nrc: UdsNrc,
    functional: bool,
    send: &mut F,
) -> Result<UdsServerOutcome, UdsNrc>
where
    F: FnMut(&UdsEncodeFn<'_>) -> Result<(), UdsNrc>,
{
    if functional && matches!(nrc.raw(), 0x11 | 0x12 | 0x31 | 0x7e | 0x7f) {
        return Ok(UdsServerOutcome::NegativeSuppressed(nrc));
    }
    send(&|out| {
        crate::service::encode(
            x7F_NegativeResponse::SID,
            &|body| {
                let payload = x7F_NegativeResponse::new(sid, nrc);
                let encoded: crate::Encoded<'_> = (&payload, body).try_into()?;
                Ok(encoded.len())
            },
            out,
        )
    })?;
    Ok(UdsServerOutcome::NegativeSent(nrc))
}
pub const fn positive_response_sid(request_sid: u8) -> u8 {
    request_sid.wrapping_add(UDS_PROTOCOL_POSITIVE_RESPONSE_SID_OFFSET)
}
