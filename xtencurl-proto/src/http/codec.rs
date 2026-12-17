//! Pluggable JSON codec seam, pagination container, and Extended REST envelope decoders built on
//! `tidecurl_utils`.

#[cfg(feature = "serde")]
use serde::de::DeserializeOwned;
#[cfg(feature = "serde")]
use tidecurl_utils::http::{is_success_status, trim_ascii_whitespace};
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use tidecurl_utils::{DefaultJsonCodec, JsonCodec, SerdeJson};
use vitrina::View;
use xtencurl_types::Pagination;
#[cfg(feature = "serde")]
use xtencurl_types::{ApiResponse, ApiStatus, Empty, EnvelopeError};

#[cfg(feature = "serde")]
use crate::error::{DecodeError, HttpStatusError};

/// Decoded Extended REST response paired with its optional cursor [`Pagination`] metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Paginated<T> {
  /// Decoded response payload (`data`).
  #[view(get(by = ref))]
  data: T,
  /// Optional cursor pagination metadata returned by Extended when paginated.
  pagination: Option<Pagination>,
}

impl<T> Paginated<T> {
  /// Consumes `self` and returns the inner `data` payload.
  #[inline]
  pub fn into_data(self) -> T {
    self.data
  }

  /// Consumes `self` and returns `(data, pagination)`.
  #[inline]
  pub fn into_parts(self) -> (T, Option<Pagination>) {
    (self.data, self.pagination)
  }
}

#[cfg(feature = "serde")]
fn decode_non_2xx_error<C: JsonCodec>(codec: &C, status: u16, body: &[u8]) -> DecodeError {
  // Extended returns 0-byte empty bodies on HTTP 401 and HTML error pages on HTTP 403 when
  // `User-Agent` is omitted. Avoid misreporting those as JSON syntax errors.
  let trimmed = trim_ascii_whitespace(body);
  if trimmed.is_empty() || trimmed[0] != b'{' {
    return DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body));
  }
  if let Ok(envelope) = codec.decode_slice::<ApiResponse<Empty>>(trimmed)
    && let Err(err) = envelope.into_optional_data()
  {
    return DecodeError::Envelope(err);
  }
  DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body))
}

/// Decodes a standard Extended REST response envelope (`{"status":"OK","data":T}`) into `T`.
///
/// Handles Extended's non-2xx error quirks cleanly:
/// - Empty 0-byte bodies (for example, HTTP 401 without `X-Api-Key`) and non-JSON HTML proxy
///   responses (for example, HTTP 403 without `User-Agent`) map directly to
///   [`DecodeError::HttpStatus`].
/// - Non-2xx responses carrying an Extended `{"status":"ERROR","error":{...}}` JSON envelope
///   surface the structured [`DecodeError::Envelope`] (`EnvelopeError::Api`).
/// - 2xx responses with `status: "ERROR"` also return [`DecodeError::Envelope`].
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_extended_response<C: JsonCodec, T: DeserializeOwned>(
  codec: &C,
  status: u16,
  body: &[u8],
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_non_2xx_error(codec, status, body));
  }
  let envelope: ApiResponse<T> = codec.decode_slice(body)?;
  envelope.into_data().map_err(DecodeError::Envelope)
}

/// Decodes a paginated Extended REST response envelope into [`Paginated<T>`].
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_extended_paginated<C: JsonCodec, T: DeserializeOwned>(
  codec: &C,
  status: u16,
  body: &[u8],
) -> Result<Paginated<T>, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_non_2xx_error(codec, status, body));
  }
  let envelope: ApiResponse<T> = codec.decode_slice(body)?;
  let (api_status, data, error, pagination) = envelope.into_parts();
  match api_status {
    ApiStatus::Ok => match data {
      Some(payload) => Ok(Paginated::new(payload, pagination)),
      None => Err(DecodeError::Envelope(EnvelopeError::MissingData)),
    },
    ApiStatus::Error => match error {
      Some(api_err) => Err(DecodeError::Envelope(EnvelopeError::Api(api_err))),
      None => Err(DecodeError::Envelope(EnvelopeError::UnexpectedErrorStatus)),
    },
  }
}

/// Decodes a void Extended REST mutation response (`DELETE /user/order/{id}`,
/// `PATCH /user/leverage`, `POST /user/order/massCancel`, `POST /user/deadmanswitch`, etc.).
///
/// Accepts HTTP 204/200 empty bodies as well as `{"status":"OK"}` with omitted, `null`, or `{}`
/// `data`.
#[cfg(feature = "serde")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_extended_empty<C: JsonCodec>(
  codec: &C,
  status: u16,
  body: &[u8],
) -> Result<Empty, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_non_2xx_error(codec, status, body));
  }
  let trimmed = trim_ascii_whitespace(body);
  if trimmed.is_empty() {
    return Ok(Empty);
  }
  let envelope: ApiResponse<Empty> = codec.decode_slice(trimmed)?;
  let _ = envelope
    .into_optional_data()
    .map_err(DecodeError::Envelope)?;
  Ok(Empty)
}
