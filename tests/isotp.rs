use commkit::{Instant, Transport};
use commkit_diag::TransportChannel;
use commkit_diag_iso_14229_1::services::{
    x36_TransferData, x36_TransferDataRequest, x36_TransferDataResponse,
};
use commkit_diag_iso_14229_1::*;
use commkit_tp_iso_15765_2::IsoTpTransport;
struct Transfer;
impl UdsRequestHandler<usize, ()> for Transfer {
    type Service = x36_TransferData;
    fn request_handle<'c>(
        &self,
        context: &'c mut usize,
        _: &UdsRequestContext<'_, ()>,
        request: x36_TransferDataRequest<'_>,
    ) -> HandlerResult<x36_TransferDataResponse<'c>> {
        *context += request.transfer_request_parameter_record.len();
        HandlerResult::Positive(x36_TransferDataResponse {
            block_sequence_counter: request.block_sequence_counter,
            transfer_response_parameter_record: &[],
        })
    }
}
#[test]
fn uds_exchange_over_segmented_isotp_starts_p2_after_last_packet_completion() {
    let mut tester = IsoTpTransport::<256, 4>::default();
    let mut ecu = IsoTpTransport::<4, 256>::default();
    let mut client = UdsClient::new(Default::default());
    let table = [&Transfer as &(dyn UdsServerEntry<usize, ()> + Sync)];
    let server = UdsServerChannel::new(&table, ());
    let data = [0x55; 160];
    let request = x36_TransferDataRequest {
        block_sequence_counter: 3,
        transfer_request_parameter_record: &data,
    };
    let mut exchange = client
        .start::<x36_TransferData, _>(
            Instant::from_ticks(0),
            request,
            &mut TransportChannel::new(&mut tester),
            &(),
            (),
            &mut [0; 256],
        )
        .unwrap();
    let mut context = 0;
    let mut complete = false;
    for tick in 0..100 {
        let now = Instant::from_ticks(tick * 10_000);
        if let Some(packet) = tester.packet_tx(now) {
            tester.packet_tx_done(packet.token, now).unwrap();
            ecu.packet_rx(packet.packet, now).unwrap();
        }
        if let Some(packet) = ecu.packet_tx(now) {
            ecu.packet_tx_done(packet.token, now).unwrap();
            tester.packet_rx(packet.packet, now).unwrap();
        }
        server
            .poll(
                &mut context,
                &mut TransportChannel::new(&mut ecu),
                &mut [0; 256],
                &mut [0; 8],
                |()| Some(((), false)),
            )
            .unwrap();
        match exchange.poll(now, &mut TransportChannel::new(&mut tester), &mut [0; 8]) {
            Some(UdsExchangeEvent::Waiting) => {}
            Some(UdsExchangeEvent::Complete(Ok(UdsResponse::Positive(response)))) => {
                assert_eq!(response.block_sequence_counter, 3);
                assert!(tick * 10_000 > 150_000);
                complete = true;
                break;
            }
            other => panic!("unexpected exchange result: {other:?}"),
        }
    }
    assert!(complete);
    assert_eq!(context, 160);
}
