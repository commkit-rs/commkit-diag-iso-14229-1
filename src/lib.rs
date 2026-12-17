#![no_std]

mod channel;
mod client;
mod encoding;
mod exchange;
mod memory;
mod message;
mod nrc;
mod server;
mod service;
mod sid;
mod subfunction;
mod transfer;

pub mod services;

pub use channel::{UdsIoError, UdsServerChannel};
pub use client::{UdsClient, UdsClientConfig, UdsClientError, UdsClientEvent};
pub use encoding::Encoded;
pub use exchange::{
    UdsExchange, UdsExchangeEvent, UdsKeepAlive, UdsOutcome, UdsResponse, UdsStartError,
};
pub use memory::{
    AddressAndLengthFormatIdentifier, DataFormatIdentifier, LengthFormatIdentifier,
    MaxNumberOfBlockLength, MemoryAddressAndSize,
};
pub use message::UdsMessage;
pub use message::{ResponseEnvelope, classify_response};
pub use nrc::UdsNrc;
pub use server::{
    DispatchResult, HandlerResult, UdsRequestContext, UdsRequestHandler, UdsSendFn, UdsServer,
    UdsServerEntry, UdsServerOutcome, UdsServerTable, positive_response_sid,
};
pub use service::{UdsEncodeFn, UdsService, UdsServiceRequest, UdsServiceResponse};
pub use sid::UdsSid;
pub use subfunction::UdsSubfunction;

/// UDS protocol version, packed as `major << 24 | minor << 16 | revision << 8 | b4` as defined in the spec
pub const UDS_PROTOCOL_VERSION: u32 = u32::from_be_bytes([2, 0, 0, 0]);

/// Service byte offset for positive acknowledgement
pub const UDS_PROTOCOL_POSITIVE_RESPONSE_SID_OFFSET: u8 = 0x40;
