use crate::{
    DataFormatIdentifier, MaxNumberOfBlockLength, MemoryAddressAndSize, UdsNrc, UdsServiceRequest,
    UdsServiceResponse, UdsSubfunction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferRequest {
    pub data_format_identifier: DataFormatIdentifier,
    pub memory: MemoryAddressAndSize,
}

impl TransferRequest {
    pub const MIN_LEN: usize = DataFormatIdentifier::LEN + MemoryAddressAndSize::MIN_LEN;

    pub const fn new(
        data_format_identifier: DataFormatIdentifier,
        memory_address: u64,
        memory_size: u64,
    ) -> Self {
        Self {
            data_format_identifier,
            memory: MemoryAddressAndSize::new(memory_address, memory_size),
        }
    }

    pub const fn encoded_len(&self) -> usize {
        DataFormatIdentifier::LEN + self.memory.encoded_len()
    }
}

impl<'a> TryFrom<&'a [u8]> for TransferRequest {
    type Error = UdsNrc;

    fn try_from(data: &'a [u8]) -> Result<Self, UdsNrc> {
        if data.len() < Self::MIN_LEN {
            return Err(UdsNrc::INCORRECT_MESSAGE_LENGTH_OR_INVALID_FORMAT);
        }
        let (memory, len) = MemoryAddressAndSize::decode(&data[DataFormatIdentifier::LEN..])?;
        if data.len() != DataFormatIdentifier::LEN + len {
            return Err(UdsNrc::INCORRECT_MESSAGE_LENGTH_OR_INVALID_FORMAT);
        }
        Ok(Self {
            data_format_identifier: DataFormatIdentifier::new(data[0]),
            memory,
        })
    }
}

crate::service::impl_payload_conversion!(TransferRequest);

impl TransferRequest {
    fn encode_into(&self, buf: &mut [u8]) -> Result<usize, UdsNrc> {
        let len = self.encoded_len();
        if buf.len() < len {
            return Err(UdsNrc::RESPONSE_TOO_LONG);
        }
        buf[0] = self.data_format_identifier.raw();
        self.memory
            .encode(&mut buf[DataFormatIdentifier::LEN..len])?;
        Ok(len)
    }
}

impl<'a> UdsServiceRequest<'a> for TransferRequest {
    fn get_subfunction(&self) -> Option<UdsSubfunction> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferResponse {
    pub max_number_of_block_length: MaxNumberOfBlockLength,
}

impl TransferResponse {
    pub const MIN_LEN: usize = MaxNumberOfBlockLength::MIN_LEN;

    pub const fn new(max_number_of_block_length: u64) -> Self {
        Self {
            max_number_of_block_length: MaxNumberOfBlockLength::new(max_number_of_block_length),
        }
    }

    pub const fn encoded_len(&self) -> usize {
        self.max_number_of_block_length.encoded_len()
    }
}

impl<'a> TryFrom<&'a [u8]> for TransferResponse {
    type Error = UdsNrc;

    fn try_from(data: &'a [u8]) -> Result<Self, UdsNrc> {
        Ok(Self {
            max_number_of_block_length: MaxNumberOfBlockLength::decode(data)?,
        })
    }
}

crate::service::impl_payload_conversion!(TransferResponse);

impl TransferResponse {
    fn encode_into(&self, buf: &mut [u8]) -> Result<usize, UdsNrc> {
        self.max_number_of_block_length.encode(buf)
    }
}

impl<'a> UdsServiceResponse<'a> for TransferResponse {}
