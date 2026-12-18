//! `lunarclient.apollo.paynow.v1` — PayNow embedded checkout.
//!
//! `OpenPayNowEmbeddedCheckoutMessage`: 1 `checkout_token`.

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{expect_wire, put_string, ApolloError, Reader};

pub const OPEN_PAY_NOW_EMBEDDED_CHECKOUT_TYPE: &str =
    "lunarclient.apollo.paynow.v1.OpenPayNowEmbeddedCheckoutMessage";

/// `lunarclient.apollo.paynow.v1.OpenPayNowEmbeddedCheckoutMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OpenPayNowEmbeddedCheckout {
    pub checkout_token: String,
}

pub fn decode_open_pay_now_embedded_checkout(
    bytes: &[u8],
) -> Result<OpenPayNowEmbeddedCheckout, ApolloError> {
    guard_len(bytes)?;
    let mut out = OpenPayNowEmbeddedCheckout::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.checkout_token = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_open_pay_now_embedded_checkout(msg: &OpenPayNowEmbeddedCheckout) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.checkout_token);
    out
}

/// Decoded `lunarclient.apollo.paynow.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PayNowMessage {
    Open(OpenPayNowEmbeddedCheckout),
}

pub fn type_name(msg: &PayNowMessage) -> &'static str {
    match msg {
        PayNowMessage::Open(_) => OPEN_PAY_NOW_EMBEDDED_CHECKOUT_TYPE,
    }
}

pub fn summary(msg: &PayNowMessage) -> String {
    match msg {
        PayNowMessage::Open(m) => format!("paynow open checkout token_len={}", m.checkout_token.len()),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<PayNowMessage>, ApolloError> {
    let msg = match name {
        OPEN_PAY_NOW_EMBEDDED_CHECKOUT_TYPE => {
            PayNowMessage::Open(decode_open_pay_now_embedded_checkout(body)?)
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &PayNowMessage) -> (&'static str, Vec<u8>) {
    match msg {
        PayNowMessage::Open(m) => (
            OPEN_PAY_NOW_EMBEDDED_CHECKOUT_TYPE,
            encode_open_pay_now_embedded_checkout(m),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paynow_round_trips() {
        let msg = OpenPayNowEmbeddedCheckout {
            checkout_token: "tok".to_string(),
        };
        let bytes = encode_open_pay_now_embedded_checkout(&msg);
        assert_eq!(decode_open_pay_now_embedded_checkout(&bytes).unwrap(), msg);
        assert_eq!(
            decode_body(OPEN_PAY_NOW_EMBEDDED_CHECKOUT_TYPE, &bytes).unwrap(),
            Some(PayNowMessage::Open(msg))
        );
    }

    #[test]
    fn paynow_matches_golden_bytes() {
        let msg = OpenPayNowEmbeddedCheckout {
            checkout_token: "ab".to_string(),
        };
        assert_eq!(encode_open_pay_now_embedded_checkout(&msg), vec![0x0a, 0x02, b'a', b'b']);
    }

    #[test]
    fn paynow_empty_message_uses_defaults() {
        assert_eq!(
            decode_open_pay_now_embedded_checkout(&[]).unwrap(),
            OpenPayNowEmbeddedCheckout::default()
        );
        assert!(encode_open_pay_now_embedded_checkout(&OpenPayNowEmbeddedCheckout::default()).is_empty());
    }

    #[test]
    fn paynow_rejects_malformed_input() {
        assert_eq!(
            decode_open_pay_now_embedded_checkout(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_open_pay_now_embedded_checkout(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
