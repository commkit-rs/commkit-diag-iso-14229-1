use crate::UdsEncodeFn;
use crate::{UdsNrc, UdsSendFn, UdsServer, UdsServerOutcome, UdsServerTable};
use commkit_diag::DiagnosticChannel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UdsIoError<E> {
    Transport(E),
    LinkControl(commkit::LinkControlError),
    Encode(UdsNrc),
    InvalidMessageLength,
}

/// Stateless I/O adapter. The application retains any deferred reply route and
/// explicitly sends later replies through its channel.
pub struct UdsServerChannel<'t, C, Caller> {
    server: UdsServer<'t, C, Caller>,
    caller: Caller,
}
impl<'t, C, Caller> UdsServerChannel<'t, C, Caller> {
    pub const fn new(table: &'t UdsServerTable<'t, C, Caller>, caller: Caller) -> Self {
        Self {
            server: UdsServer::new(table),
            caller,
        }
    }
    pub fn caller(&self) -> &Caller {
        &self.caller
    }
    pub fn poll<D: DiagnosticChannel>(
        &self,
        ctx: &mut C,
        channel: &mut D,
        rx: &mut [u8],
        tx: &mut [u8],
        route: impl FnOnce(D::RxMetadata) -> Option<(D::TxMetadata, bool)>,
    ) -> Result<Option<UdsServerOutcome>, UdsIoError<D::Error>> {
        let Some(message) = channel.poll_receive(rx).map_err(UdsIoError::Transport)? else {
            return Ok(None);
        };
        let request = rx
            .get(..message.len)
            .ok_or(UdsIoError::InvalidMessageLength)?;
        let Some((destination, functional)) = route(message.metadata) else {
            return Ok(Some(UdsServerOutcome::Ignored));
        };
        let mut send_error = None;
        let mut send = |encode: &UdsEncodeFn<'_>| {
            let len = encode(tx)?;
            let pdu = tx.get(..len).ok_or(UdsNrc::RESPONSE_TOO_LONG)?;
            channel.send(&destination, pdu).map_err(|error| {
                send_error = Some(error);
                UdsNrc::GENERAL_REJECT
            })
        };
        let result = self.server.handle_request(
            ctx,
            request,
            &self.caller,
            functional,
            &mut (&mut send as &mut UdsSendFn<'_>),
        );
        match send_error {
            Some(error) => Err(UdsIoError::Transport(error)),
            None => result.map(Some).map_err(UdsIoError::Encode),
        }
    }
}
