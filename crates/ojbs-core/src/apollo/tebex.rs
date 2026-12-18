//! `lunarclient.apollo.tebex.v1` — Tebex embedded checkout.
//!
//! `OpenTebexEmbeddedCheckoutMessage`: 1 `basket_ident`, 2 `locale`.

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{expect_wire, put_string, ApolloError, Reader};

pub const OPEN_TEBEX_EMBEDDED_CHECKOUT_TYPE: &str =
    "lunarclient.apollo.tebex.v1.OpenTebexEmbeddedCheckoutMessage";

/// `lunarclient.apollo.tebex.v1.OpenTebexEmbeddedCheckoutMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OpenTebexEmbeddedCheckout {
    pub basket_ident: String,
    pub locale: String,
}

pub fn decode_open_tebex_embedded_checkout(
    bytes: &[u8],
) -> Result<OpenTebexEmbeddedCheckout, ApolloError> {
    guard_len(bytes)?;
    let mut out = OpenTebexEmbeddedCheckout::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.basket_ident = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.locale = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_open_tebex_embedded_checkout(msg: &OpenTebexEmbeddedCheckout) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.basket_ident);
    put_string(&mut out, 2, &msg.locale);
    out
}

/// Decoded `lunarclient.apollo.tebex.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TebexMessage {
    Open(OpenTebexEmbeddedCheckout),
}

pub fn type_name(msg: &TebexMessage) -> &'static str {
    match msg {
        TebexMessage::Open(_) => OPEN_TEBEX_EMBEDDED_CHECKOUT_TYPE,
    }
}

pub fn summary(msg: &TebexMessage) -> String {
    match msg {
        TebexMessage::Open(m) => format!(
            "tebex open basket=\"{}\" locale=\"{}\"",
            m.basket_ident, m.locale
        ),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<TebexMessage>, ApolloError> {
    let msg = match name {
        OPEN_TEBEX_EMBEDDED_CHECKOUT_TYPE => {
            TebexMessage::Open(decode_open_tebex_embedded_checkout(body)?)
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &TebexMessage) -> (&'static str, Vec<u8>) {
    match msg {
        TebexMessage::Open(m) => (
            OPEN_TEBEX_EMBEDDED_CHECKOUT_TYPE,
            encode_open_tebex_embedded_checkout(m),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tebex_round_trips() {
        let msg = OpenTebexEmbeddedCheckout {
            basket_ident: "basket".to_string(),
            locale: "en".to_string(),
        };
        let bytes = encode_open_tebex_embedded_checkout(&msg);
        assert_eq!(decode_open_tebex_embedded_checkout(&bytes).unwrap(), msg);
        assert_eq!(
            encode_open_tebex_embedded_checkout(&decode_open_tebex_embedded_checkout(&bytes).unwrap()),
            bytes
        );
        assert_eq!(
            decode_body(OPEN_TEBEX_EMBEDDED_CHECKOUT_TYPE, &bytes).unwrap(),
            Some(TebexMessage::Open(msg))
        );
    }

    #[test]
    fn tebex_matches_golden_bytes() {
        let msg = OpenTebexEmbeddedCheckout {
            basket_ident: "b".to_string(),
            locale: "en".to_string(),
        };
        assert_eq!(
            encode_open_tebex_embedded_checkout(&msg),
            vec![0x0a, 0x01, b'b', 0x12, 0x02, b'e', b'n']
        );
    }

    #[test]
    fn tebex_empty_message_uses_defaults() {
        assert_eq!(
            decode_open_tebex_embedded_checkout(&[]).unwrap(),
            OpenTebexEmbeddedCheckout::default()
        );
        assert!(encode_open_tebex_embedded_checkout(&OpenTebexEmbeddedCheckout::default()).is_empty());
    }

    #[test]
    fn tebex_rejects_malformed_input() {
        assert_eq!(
            decode_open_tebex_embedded_checkout(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_open_tebex_embedded_checkout(&[0x12, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
