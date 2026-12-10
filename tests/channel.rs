use commkit::Instant;
use commkit_diag::{DiagnosticChannel, ExchangeError, Received};
use commkit_diag_iso_14229_1::services::{
    x3E_TesterPresent, x3E_TesterPresentRequest, x3E_TesterPresentResponse,
};
use commkit_diag_iso_14229_1::{
    HandlerResult, UdsClient, UdsExchangeEvent, UdsIoError, UdsNrc, UdsRequestContext,
    UdsRequestHandler, UdsResponse, UdsServerChannel, UdsServerOutcome,
};

#[derive(Default)]
struct Channel {
    incoming: Option<(u8, &'static [u8])>,
    sent: Vec<(u8, Vec<u8>)>,
    reject_send: bool,
    tx_pending: bool,
    tx_failed: bool,
    completed_at: u64,
}

impl DiagnosticChannel for Channel {
    type RxMetadata = u8;
    type TxMetadata = u8;
    type Error = ();

    fn poll_receive(&mut self, buffer: &mut [u8]) -> Result<Option<Received<u8>>, ()> {
        let Some((metadata, pdu)) = self.incoming.take() else {
            return Ok(None);
        };
        buffer.get_mut(..pdu.len()).ok_or(())?.copy_from_slice(pdu);
        Ok(Some(Received {
            metadata,
            len: pdu.len(),
        }))
    }

    fn poll_transmit(&mut self, _: Instant) -> Result<Option<Instant>, ()> {
        if self.tx_failed {
            return Err(());
        }
        Ok((!self.tx_pending).then(|| Instant::from_ticks(self.completed_at)))
    }

    fn send(&mut self, metadata: &u8, payload: &[u8]) -> Result<(), ()> {
        if self.reject_send {
            return Err(());
        }
        self.sent.push((*metadata, payload.to_vec()));
        Ok(())
    }
}

#[test]
fn client_routes_only_matching_messages_and_waits_after_pending() {
    let mut client = UdsClient::new(Default::default());
    let mut channel = Channel::default();
    let mut rx = [0; 8];
    let mut tx = [0; 8];
    let mut exchange = client
        .start::<x3E_TesterPresent, _>(
            Instant::from_ticks(0),
            x3E_TesterPresentRequest::new(false),
            &mut channel,
            &1,
            2,
            &mut tx,
        )
        .unwrap();
    assert_eq!(channel.sent, [(1, vec![0x3E, 0])]);

    channel.incoming = Some((3, &[0x7E, 0]));
    assert_eq!(
        exchange.poll(Instant::from_ticks(1), &mut channel, &mut rx),
        Some(UdsExchangeEvent::Unmatched {
            metadata: 3,
            payload: &[0x7E, 0]
        }),
    );
    channel.incoming = Some((2, &[0x7F, 0x3E, 0x78]));
    assert_eq!(
        exchange.poll(Instant::from_ticks(2), &mut channel, &mut rx),
        Some(UdsExchangeEvent::ResponsePending),
    );
    channel.incoming = Some((2, &[0x7F, 0x3E, 0x22]));
    assert_eq!(
        exchange.poll(Instant::from_ticks(150_001), &mut channel, &mut rx),
        Some(UdsExchangeEvent::Complete(Ok(UdsResponse::Negative(
            UdsNrc::CONDITIONS_NOT_CORRECT
        )))),
    );
    assert_eq!(
        exchange.poll(Instant::from_ticks(150_002), &mut channel, &mut rx),
        None
    );
}

#[test]
fn client_distinguishes_suppressed_reply_from_timeout() {
    for suppress in [false, true] {
        let mut client = UdsClient::new(Default::default());
        let mut channel = Channel::default();
        let mut exchange = client
            .start::<x3E_TesterPresent, _>(
                Instant::from_ticks(0),
                x3E_TesterPresentRequest::new(suppress),
                &mut channel,
                &1,
                2,
                &mut [0; 8],
            )
            .unwrap();
        assert_eq!(
            exchange.poll(Instant::from_ticks(150_000), &mut channel, &mut [0; 8]),
            Some(UdsExchangeEvent::Complete(if suppress {
                Ok(UdsResponse::NoResponseExpected)
            } else {
                Err(ExchangeError::TimedOut)
            })),
        );
    }
}

struct ApplicationHandler;
impl UdsRequestHandler<Vec<u8>, u8> for ApplicationHandler {
    type Service = x3E_TesterPresent;
    fn request_handle<'c>(
        &self,
        ctx: &'c mut Vec<u8>,
        source: &UdsRequestContext<'_, u8>,
        _: x3E_TesterPresentRequest,
    ) -> HandlerResult<x3E_TesterPresentResponse> {
        ctx.push(*source.caller);
        match source.caller {
            1 => HandlerResult::NoResponse,
            2 => HandlerResult::Negative(UdsNrc::REQUEST_CORRECTLY_RECEIVED_RESPONSE_PENDING),
            _ => HandlerResult::Positive(x3E_TesterPresentResponse::new()),
        }
    }
}
#[test]
fn server_dispatch_has_no_pending_state_and_application_owns_78_and_3e() {
    let table =
        [&ApplicationHandler
            as &(dyn commkit_diag_iso_14229_1::UdsServerEntry<Vec<u8>, u8> + Sync)];
    let servers = [
        UdsServerChannel::new(&table, 1),
        UdsServerChannel::new(&table, 2),
        UdsServerChannel::new(&table, 3),
    ];
    let mut channel = Channel::default();
    let mut ctx = vec![];
    let mut rx = [0; 8];
    let mut tx = [0; 8];
    for (index, outcome) in [
        UdsServerOutcome::NoResponse,
        UdsServerOutcome::NegativeSent(UdsNrc::REQUEST_CORRECTLY_RECEIVED_RESPONSE_PENDING),
        UdsServerOutcome::PositiveSent,
    ]
    .into_iter()
    .enumerate()
    {
        channel.incoming = Some((9, &[0x3e, 0]));
        assert_eq!(
            servers[index].poll(&mut ctx, &mut channel, &mut rx, &mut tx, |route| Some((
                route, false
            ))),
            Ok(Some(outcome))
        );
        assert_eq!(
            servers[index].poll(&mut ctx, &mut channel, &mut rx, &mut tx, |route| Some((
                route, false
            ))),
            Ok(None)
        );
    }
    // Sending 0x78 did not reserve this dispatcher or trigger any periodic transmission.
    channel.incoming = Some((8, &[0x3e, 0]));
    servers[1]
        .poll(&mut ctx, &mut channel, &mut rx, &mut tx, |route| {
            Some((route, false))
        })
        .unwrap();
    assert_eq!(ctx, vec![1, 2, 3, 2]);
    assert_eq!(
        channel.sent,
        vec![
            (9, vec![0x7f, 0x3e, 0x78]),
            (9, vec![0x7e, 0]),
            (8, vec![0x7f, 0x3e, 0x78])
        ]
    );
}
#[test]
fn failed_server_send_is_reported_and_does_not_create_hidden_operation_state() {
    let table =
        [&ApplicationHandler
            as &(dyn commkit_diag_iso_14229_1::UdsServerEntry<Vec<u8>, u8> + Sync)];
    let server = UdsServerChannel::new(&table, 2);
    let mut channel = Channel {
        reject_send: true,
        incoming: Some((1, &[0x3e, 0])),
        ..Default::default()
    };
    let mut ctx = vec![];
    assert_eq!(
        server.poll(&mut ctx, &mut channel, &mut [0; 8], &mut [0; 8], |r| Some(
            (r, false)
        )),
        Err(UdsIoError::Transport(()))
    );
    assert_eq!(ctx, vec![2]); // Application side effect is visible; no implicit retry.
    channel.reject_send = false;
    channel.send(&1, &[0x7f, 0x3e, 0x78]).unwrap(); // Application chooses its retry.
    assert_eq!(
        server.poll(&mut ctx, &mut channel, &mut [0; 8], &mut [0; 8], |r| Some(
            (r, false)
        )),
        Ok(None)
    );
    assert_eq!(ctx, vec![2]);
}
#[test]
fn typed_client_waits_for_tx_then_uses_completion_timestamp_and_reports_failure() {
    let mut client = UdsClient::new(Default::default());
    let mut channel = Channel {
        tx_pending: true,
        ..Default::default()
    };
    let mut exchange = client
        .start::<x3E_TesterPresent, _>(
            Instant::from_ticks(0),
            x3E_TesterPresentRequest::new(false),
            &mut channel,
            &1,
            2,
            &mut [0; 8],
        )
        .unwrap();
    assert_eq!(
        exchange.poll(Instant::from_ticks(200_000), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Waiting)
    );
    channel.tx_pending = false;
    channel.completed_at = 200_000;
    assert_eq!(
        exchange.poll(Instant::from_ticks(349_999), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Waiting)
    );
    assert_eq!(
        exchange.poll(Instant::from_ticks(350_000), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Complete(Err(ExchangeError::TimedOut)))
    );
    drop(exchange);
    channel.tx_failed = true;
    let mut exchange = client
        .start::<x3E_TesterPresent, _>(
            Instant::from_ticks(400_000),
            x3E_TesterPresentRequest::new(false),
            &mut channel,
            &1,
            2,
            &mut [0; 8],
        )
        .unwrap();
    assert_eq!(
        exchange.poll(Instant::from_ticks(400_001), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Complete(Err(
            ExchangeError::Transport(())
        )))
    );
}
#[test]
fn tx_timeout_is_not_suppressed_response_success() {
    let mut client = UdsClient::new(Default::default());
    let mut channel = Channel {
        tx_pending: true,
        ..Default::default()
    };
    let mut exchange = client
        .start::<x3E_TesterPresent, _>(
            Instant::from_ticks(0),
            x3E_TesterPresentRequest::new(true),
            &mut channel,
            &1,
            2,
            &mut [0; 8],
        )
        .unwrap();
    assert_eq!(
        exchange.poll(Instant::from_ticks(30_000_000), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Complete(Err(ExchangeError::TimedOut)))
    );
}
#[test]
fn raw_and_typed_clients_keep_suppressed_requests_open_for_negative_responses() {
    use commkit_diag_iso_14229_1::UdsClientEvent;
    let mut raw = UdsClient::new(Default::default());
    raw.send_request::<x3E_TesterPresent, _>(
        Instant::from_ticks(0),
        &x3E_TesterPresentRequest::new(true),
        &mut |_| Ok(()),
    )
    .unwrap();
    assert!(raw.is_busy());
    raw.request_tx_done(Instant::from_ticks(0));
    assert_eq!(
        raw.handle_response(Instant::from_ticks(1), &[0x7f, 0x3e, 0x22]),
        UdsClientEvent::Negative {
            request_sid: 0x3e,
            nrc: UdsNrc::CONDITIONS_NOT_CORRECT
        }
    );
    raw.send_request::<x3E_TesterPresent, _>(
        Instant::from_ticks(2),
        &x3E_TesterPresentRequest::new(true),
        &mut |_| Ok(()),
    )
    .unwrap();
    raw.request_tx_done(Instant::from_ticks(2));
    assert_eq!(
        raw.handle_response(Instant::from_ticks(3), &[0x7f, 0x3e, 0x78]),
        UdsClientEvent::ResponsePending { request_sid: 0x3e }
    );
    assert_eq!(
        raw.poll(Instant::from_ticks(5_500_003), &mut |_| Ok(()))
            .unwrap(),
        Some(UdsClientEvent::Timeout { request_sid: 0x3e })
    );
    raw.send_request::<x3E_TesterPresent, _>(
        Instant::from_ticks(6_000_000),
        &x3E_TesterPresentRequest::new(true),
        &mut |_| Ok(()),
    )
    .unwrap();
    raw.request_tx_done(Instant::from_ticks(6_000_000));
    assert_eq!(
        raw.poll(Instant::from_ticks(6_150_000), &mut |_| Ok(()))
            .unwrap(),
        Some(UdsClientEvent::NoResponseExpected { request_sid: 0x3e })
    );
}
#[test]
fn malformed_matching_reply_is_terminal_in_both_apis() {
    use commkit_diag_iso_14229_1::UdsClientEvent;
    let mut raw = UdsClient::new(Default::default());
    raw.send_request::<x3E_TesterPresent, _>(
        Instant::from_ticks(0),
        &x3E_TesterPresentRequest::new(false),
        &mut |_| Ok(()),
    )
    .unwrap();
    raw.request_tx_done(Instant::from_ticks(0));
    assert_eq!(
        raw.handle_response(Instant::from_ticks(1), &[0x7f, 0x3e]),
        UdsClientEvent::InvalidResponse { request_sid: 0x3e }
    );
    let mut channel = Channel {
        incoming: Some((2, &[0x7f, 0x3e])),
        ..Default::default()
    };
    let mut exchange = raw
        .start::<x3E_TesterPresent, _>(
            Instant::from_ticks(0),
            x3E_TesterPresentRequest::new(false),
            &mut channel,
            &1,
            2,
            &mut [0; 8],
        )
        .unwrap();
    assert_eq!(
        exchange.poll(Instant::from_ticks(1), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Complete(Err(
            ExchangeError::InvalidResponse
        )))
    );
}
#[test]
fn wrong_transfer_data_echo_is_not_accepted_as_success() {
    use commkit_diag_iso_14229_1::services::{x36_TransferData, x36_TransferDataRequest};
    let mut client = UdsClient::new(Default::default());
    let mut channel = Channel {
        incoming: Some((2, &[0x76, 2])),
        ..Default::default()
    };
    let request = x36_TransferDataRequest::try_from(&[1, 0xab][..]).unwrap();
    let mut exchange = client
        .start::<x36_TransferData, _>(
            Instant::from_ticks(0),
            request,
            &mut channel,
            &1,
            2,
            &mut [0; 8],
        )
        .unwrap();
    assert_eq!(
        exchange.poll(Instant::from_ticks(1), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Complete(Err(
            ExchangeError::InvalidResponse
        )))
    );
}

#[test]
fn channel_keep_alive_is_a_normal_exchange_with_tx_completion_and_negative_replies() {
    let mut client = UdsClient::new(Default::default());
    client.set_keep_alive(Instant::from_ticks(0), true);
    let mut channel = Channel::default();
    assert!(
        client
            .poll_keep_alive(Instant::from_ticks(1), &mut channel, &1, 2, &mut [0; 8])
            .unwrap()
            .is_none()
    );
    channel.completed_at = 2_000_000;
    channel.incoming = Some((2, &[0x7f, 0x3e, 0x22]));
    let mut exchange = client
        .poll_keep_alive(
            Instant::from_ticks(2_000_000),
            &mut channel,
            &1,
            2,
            &mut [0; 8],
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        exchange.poll(Instant::from_ticks(2_000_001), &mut channel, &mut [0; 8]),
        Some(UdsExchangeEvent::Complete(Ok(UdsResponse::Negative(
            UdsNrc::CONDITIONS_NOT_CORRECT
        ))))
    );
    assert_eq!(channel.sent, vec![(1, vec![0x3e, 0x80])]);
}

#[test]
fn raw_callbacks_write_complete_pdus_into_caller_storage() {
    use commkit_diag_iso_14229_1::{UdsEncodeFn, UdsServer, UdsServerEntry};
    let mut wire = Vec::new();
    let mut send = |encode: &UdsEncodeFn<'_>| {
        let mut buffer = [0; 8];
        let len = encode(&mut buffer)?;
        wire.push(buffer[..len].to_vec());
        Ok(())
    };
    let mut client = UdsClient::new(Default::default());
    client
        .send_request::<x3E_TesterPresent, _>(
            Instant::from_ticks(0),
            &x3E_TesterPresentRequest::new(false),
            &mut send,
        )
        .unwrap();
    let table = [&ApplicationHandler as &(dyn UdsServerEntry<Vec<u8>, u8> + Sync)];
    let server = UdsServer::new(&table);
    let mut context = vec![];
    server
        .handle_request(&mut context, &[0x3e, 0], &3, false, &mut send)
        .unwrap();
    server
        .handle_request(&mut context, &[0x22], &3, false, &mut send)
        .unwrap();
    assert_eq!(wire, [vec![0x3e, 0], vec![0x7e, 0], vec![0x7f, 0x22, 0x11]]);

    let result = server.handle_request(&mut context, &[0x3e, 0], &3, false, &mut |encode| {
        encode(&mut []).map(|_| ())
    });
    assert_eq!(result, Err(UdsNrc::RESPONSE_TOO_LONG));
}
