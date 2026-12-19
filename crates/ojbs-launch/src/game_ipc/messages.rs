//! Every message from the harvested `lunarclient.gameipc.*` schemas.
//!
//! Grouped the way the proto files are: handshake, protocol envelope, launch,
//! auth, browser, chat, location, paynow, promotion, store, styngr, tebex.
//! Field numbers and names come from
//! `research/data/lunar-protocol-protos/proto/extracted/lunarclient_gameipc_*.proto`.
//!
//! Enum-typed fields are `i32` on the struct (proto3's open enum) with the
//! named values exposed as `#[repr(i32)]` enums beside them. Oneofs are Rust
//! enums; `oneof _field` optionals are `Option<T>`.

use super::common::{
    Duration, InboundLocation, Location, PlayerModpack, Uuid, UuidAndUsername,
};
use super::wire::{expect_wire, message, GameIpcMessage, Reader, WireError, Writer};

// ---------------------------------------------------------------------------
// handshake
// ---------------------------------------------------------------------------

message! {
    /// `lunarclient.gameipc.handshake.v1.Handshake` - the identity the game
    /// presents when it attaches to the launcher socket.
    pub struct Handshake {
        1 => launch_id: String : string,
        2 => process_id: String : string,
        3 => installation_id: String : string,
    }
}

message! {
    /// Reply to the handshake.
    ///
    /// **Not in the harvested schemas.** The dump has no server handshake
    /// message and no version field; this is our transport's negotiation
    /// frame (see [`super::client`]). `protocol_version` is the highest
    /// version the server speaks, `minimum_protocol_version` the lowest.
    pub struct HandshakeResponse {
        1 => protocol_version: u32 : uint32,
        2 => minimum_protocol_version: u32 : uint32,
    }
}

// ---------------------------------------------------------------------------
// protocol envelope
// ---------------------------------------------------------------------------

message! {
    /// `lunarclient.gameipc.protocol.v1.LauncherboundIPCMessage` - game to
    /// launcher (and, in our client, launcher to launcher-host).
    pub struct LauncherboundIpcMessage {
        1 => request_id: Vec<u8> : bytes,
        2 => service: String : string,
        3 => method: String : string,
        4 => input: Vec<u8> : bytes,
        6 => full_method: String : string,
        7 => input_name: String : string,
        8 => input_full_name: String : string,
    }
}

message! {
    /// `google.protobuf.Any`, the payload of a push notification.
    pub struct Any {
        1 => type_url: String : string,
        2 => value: Vec<u8> : bytes,
    }
}

message! {
    /// `lunarclient.gameipc.protocol.v1.IPCRpcResponse`.
    pub struct IpcRpcResponse {
        1 => request_id: Vec<u8> : bytes,
        2 => output: Vec<u8> : bytes,
    }
}

/// `lunarclient.gameipc.protocol.v1.GameboundIPCMessage` - launcher to game:
/// either the reply to an RPC or an unsolicited push.
#[derive(Debug, Clone, PartialEq)]
pub enum GameboundIpcMessage {
    RpcResponse(IpcRpcResponse),
    PushNotification(Any),
}

impl GameIpcMessage for GameboundIpcMessage {
    const NAME: &'static str = "GameboundIPCMessage";

    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let mut out: Option<Self> = None;
        while let Some((field, wire)) = reader.tag()? {
            match field {
                1 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(GameboundIpcMessage::RpcResponse(
                        GameIpcMessage::decode_from(&mut sub)?,
                    ));
                }
                2 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(GameboundIpcMessage::PushNotification(
                        GameIpcMessage::decode_from(&mut sub)?,
                    ));
                }
                _ => reader.skip(wire)?,
            }
        }
        out.ok_or(WireError::Truncated)
    }

    fn encode(&self) -> Vec<u8> {
        let mut writer = Writer::new();
        match self {
            GameboundIpcMessage::RpcResponse(v) => writer.message(1, &v.encode()),
            GameboundIpcMessage::PushNotification(v) => writer.message(2, &v.encode()),
        }
        writer.finish()
    }
}

// ---------------------------------------------------------------------------
// launch
// ---------------------------------------------------------------------------

/// `lunarclient.gameipc.launch.v1.LaunchGameRequest.LaunchSource` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaunchSource {
    Unspecified = 0,
    MainMenuSwitcher = 1,
    ServerKickPrompt = 2,
    ServerModpackRecommendation = 3,
}

impl LaunchSource {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::MainMenuSwitcher),
            2 => Some(Self::ServerKickPrompt),
            3 => Some(Self::ServerModpackRecommendation),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.launch.v1.LaunchGameRequest`.
    pub struct LaunchGameRequest {
        1 => version: String : string,
        2 => module: String : string,
        3 => auto_join_server_ip: String : string,
        4 => launch_source: i32 : enum_i32,
        5 => modpack: Option<PlayerModpack> : message,
    }
}

message! {
    /// `lunarclient.gameipc.launch.v1.LaunchGameResponse`.
    pub struct LaunchGameResponse {}
}

message! {
    /// `lunarclient.gameipc.launch.v1.PlayServerPush`.
    pub struct PlayServerPush {
        1 => auto_join_server_ip: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.launch.v1.ExitGamePush`.
    pub struct ExitGamePush {}
}

// ---------------------------------------------------------------------------
// auth
// ---------------------------------------------------------------------------

/// `lunarclient.gameipc.auth.v1.OpenMicrosoftPopupResponse.Status` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpenMicrosoftPopupStatus {
    Unspecified = 0,
    MatchedTargetUrl = 1,
    ClosedWithNoUrl = 2,
}

impl OpenMicrosoftPopupStatus {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::MatchedTargetUrl),
            2 => Some(Self::ClosedWithNoUrl),
            _ => None,
        }
    }
}

/// `lunarclient.gameipc.auth.v1.RefreshAccountResponse.AccountError` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefreshAccountError {
    Unspecified = 0,
    AccountsFileEmpty = 1,
    NotPurchasedMinecraft = 2,
    MissingRefreshToken = 3,
    AlreadyRefreshing = 4,
}

impl RefreshAccountError {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::AccountsFileEmpty),
            2 => Some(Self::NotPurchasedMinecraft),
            3 => Some(Self::MissingRefreshToken),
            4 => Some(Self::AlreadyRefreshing),
            _ => None,
        }
    }
}

/// `lunarclient.gameipc.auth.v1.AddAccountResponse.AccountError` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddAccountError {
    Unspecified = 0,
    NotPurchasedMinecraft = 1,
}

impl AddAccountError {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::NotPurchasedMinecraft),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.auth.v1.OpenMicrosoftPopupRequest`.
    pub struct OpenMicrosoftPopupRequest {}
}

message! {
    /// `lunarclient.gameipc.auth.v1.OpenMicrosoftPopupResponse`.
    pub struct OpenMicrosoftPopupResponse {
        1 => status: i32 : enum_i32,
        2 => url: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.auth.v1.RefreshAccountRequest`.
    pub struct RefreshAccountRequest {
        1 => uuid: Option<Uuid> : message,
    }
}

message! {
    /// `lunarclient.gameipc.auth.v1.RefreshAccountResponse`.
    pub struct RefreshAccountResponse {
        1 => success: bool : bool,
        2 => error: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.auth.v1.AddAccountRequest`.
    pub struct AddAccountRequest {}
}

message! {
    /// `lunarclient.gameipc.auth.v1.AddAccountResponse`.
    pub struct AddAccountResponse {
        1 => success: bool : bool,
        2 => error: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.auth.v1.NotifySwitchAccountRequest` (no RPC in the
    /// harvested service, but the message exists).
    pub struct NotifySwitchAccountRequest {
        1 => uuid: Option<Uuid> : message,
    }
}

message! {
    /// `lunarclient.gameipc.auth.v1.NotifySwitchAccountResponse`.
    pub struct NotifySwitchAccountResponse {}
}

// ---------------------------------------------------------------------------
// browser
// ---------------------------------------------------------------------------

/// `lunarclient.gameipc.browser.v1.OpenUrlRequest.Initiator` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpenUrlInitiator {
    Unspecified = 0,
    Cosmetics = 1,
    Alert = 2,
    Auth = 3,
    Blog = 4,
    SocialLink = 5,
    HomeButton = 6,
    LinkConfirm = 7,
    ScreenshotUpload = 8,
    HomeCta = 9,
    StorePreview = 10,
}

impl OpenUrlInitiator {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Cosmetics),
            2 => Some(Self::Alert),
            3 => Some(Self::Auth),
            4 => Some(Self::Blog),
            5 => Some(Self::SocialLink),
            6 => Some(Self::HomeButton),
            7 => Some(Self::LinkConfirm),
            8 => Some(Self::ScreenshotUpload),
            9 => Some(Self::HomeCta),
            10 => Some(Self::StorePreview),
            _ => None,
        }
    }
}

/// `lunarclient.gameipc.browser.v1.OpenUrlRequest.OpenType` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpenUrlType {
    Unspecified = 0,
    ForceEmbedded = 1,
    ForceExternal = 2,
}

impl OpenUrlType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::ForceEmbedded),
            2 => Some(Self::ForceExternal),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.browser.v1.OpenUrlRequest`.
    pub struct OpenUrlRequest {
        1 => url: String : string,
        2 => initiator: i32 : enum_i32,
        3 => open_type: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.browser.v1.OpenUrlResponse`.
    pub struct OpenUrlResponse {}
}

// ---------------------------------------------------------------------------
// chat
// ---------------------------------------------------------------------------

message! {
    /// `lunarclient.gameipc.chat.v1.ReceiveMessageRequest`.
    pub struct ReceiveMessageRequest {
        1 => sender: Option<UuidAndUsername> : message,
        2 => content: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.chat.v1.ReceiveMessageResponse`.
    pub struct ReceiveMessageResponse {}
}

message! {
    /// `lunarclient.gameipc.chat.v1.SendChatPush`.
    pub struct SendChatPush {
        1 => message: String : string,
    }
}

// ---------------------------------------------------------------------------
// location
// ---------------------------------------------------------------------------

message! {
    /// `lunarclient.gameipc.location.v1.UpdateLocationRequest`.
    pub struct UpdateLocationRequest {
        1 => location: Option<Location> : message,
        2 => inbound_location: Option<InboundLocation> : message,
    }
}

message! {
    /// `lunarclient.gameipc.location.v1.UpdateLocationResponse`.
    pub struct UpdateLocationResponse {}
}

message! {
    /// `lunarclient.gameipc.location.v1.UpdateFocusRequest`.
    pub struct UpdateFocusRequest {
        1 => focused: bool : bool,
    }
}

message! {
    /// `lunarclient.gameipc.location.v1.UpdateFocusResponse`.
    pub struct UpdateFocusResponse {}
}

message! {
    /// `lunarclient.gameipc.location.v1.FocusGamePush`.
    pub struct FocusGamePush {}
}

// ---------------------------------------------------------------------------
// paynow
// ---------------------------------------------------------------------------

/// `CheckPayNowCapabilitiesResponse.EmbeddedCheckout` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PayNowEmbeddedCheckout {
    Unspecified = 0,
    OverwolfOverlay = 1,
    ElectronWindow = 2,
}

impl PayNowEmbeddedCheckout {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::OverwolfOverlay),
            2 => Some(Self::ElectronWindow),
            _ => None,
        }
    }
}

/// `OpenPayNowJsCheckoutResponse.Status` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PayNowCheckoutStatus {
    Unspecified = 0,
    Ok = 1,
    InternalError = 2,
    ServerNotAllowed = 3,
}

impl PayNowCheckoutStatus {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Ok),
            2 => Some(Self::InternalError),
            3 => Some(Self::ServerNotAllowed),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.paynow.v1.CheckPayNowCapabilitiesRequest`.
    pub struct CheckPayNowCapabilitiesRequest {}
}

message! {
    /// `lunarclient.gameipc.paynow.v1.CheckPayNowCapabilitiesResponse`.
    pub struct CheckPayNowCapabilitiesResponse {
        1 => embedded_checkout: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.paynow.v1.OpenPayNowJsCheckoutRequest`.
    pub struct OpenPayNowJsCheckoutRequest {
        1 => checkout_token: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.paynow.v1.OpenPayNowJsCheckoutResponse`.
    pub struct OpenPayNowJsCheckoutResponse {
        1 => status: i32 : enum_i32,
        2 => open_minecraft_screen: bool : bool,
    }
}

message! {
    /// `lunarclient.gameipc.paynow.v1.PayNowJsCheckoutClosed`.
    pub struct PayNowJsCheckoutClosed {}
}

// ---------------------------------------------------------------------------
// promotion
// ---------------------------------------------------------------------------

/// `lunarclient.gameipc.promotion.v1.PromotionType` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromotionType {
    Unspecified = 0,
    Video = 1,
    Outplayed = 2,
    Medal = 3,
}

impl PromotionType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Video),
            2 => Some(Self::Outplayed),
            3 => Some(Self::Medal),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.promotion.v1.PendingPromotionUpdatePush`.
    pub struct PendingPromotionUpdatePush {
        2 => pending_promotions: Vec<i32> : repeated_enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.promotion.v1.CheckPendingPromotionRequest`.
    pub struct CheckPendingPromotionRequest {}
}

message! {
    /// `lunarclient.gameipc.promotion.v1.CheckPendingPromotionResponse`.
    pub struct CheckPendingPromotionResponse {
        2 => pending_promotions: Vec<i32> : repeated_enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.promotion.v1.PlayPromotionRequest`.
    pub struct PlayPromotionRequest {
        1 => promotion_type: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.promotion.v1.PlayPromotionResponse`.
    pub struct PlayPromotionResponse {}
}

// ---------------------------------------------------------------------------
// store
// ---------------------------------------------------------------------------

message! {
    /// `lunarclient.gameipc.store.v1.StartStorePreviewSessionPush`. Proto
    /// field 2 is inside `oneof _package_id`, so it is optional.
    pub struct StartStorePreviewSessionPush {
        1 => basket_ident: String : string,
        3 => currency: String : string,
        2 => package_id: Option<i32> : optional_int32,
    }
}

// ---------------------------------------------------------------------------
// styngr
// ---------------------------------------------------------------------------

/// `lunarclient.gameipc.styngr.v1.PlaylistLicense` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaylistLicense {
    Unspecified = 0,
    Licensed = 1,
    RoyaltyFree = 2,
}

impl PlaylistLicense {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Licensed),
            2 => Some(Self::RoyaltyFree),
            _ => None,
        }
    }
}

/// `lunarclient.gameipc.styngr.v1.PlaylistMonetization` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaylistMonetization {
    Unspecified = 0,
    InternalAdFunded = 1,
    ExternalAdFunded = 2,
    Premium = 3,
}

impl PlaylistMonetization {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::InternalAdFunded),
            2 => Some(Self::ExternalAdFunded),
            3 => Some(Self::Premium),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StyngrTrackState`.
    pub struct StyngrTrackState {
        1 => image_url: String : string,
        2 => title: String : string,
        3 => artist_names: Vec<String> : repeated_string,
        4 => liked: bool : bool,
        5 => remaining_skips: i32 : int32,
        6 => playlist_id: String : string,
        7 => playlist_name: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StyngrControlsState`.
    pub struct StyngrControlsState {
        1 => playing: bool : bool,
        2 => muted: bool : bool,
        3 => volume: f32 : float,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StyngrProgressState`.
    pub struct StyngrProgressState {
        1 => duration: f32 : float,
        2 => position: f32 : float,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StyngrTrackControlsUpdate`.
    pub struct StyngrTrackControlsUpdate {
        1 => playing: bool : bool,
        2 => muted: bool : bool,
        3 => volume: f32 : float,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StyngrTrackProgressUpdate`.
    pub struct StyngrTrackProgressUpdate {
        1 => duration: f32 : float,
        2 => position: f32 : float,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StyngrTrackUpdate`. Proto field 1 is
    /// inside `oneof _track`, so it is optional.
    pub struct StyngrTrackUpdate {
        1 => track: Option<StyngrTrackState> : optional_message,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.FetchStateRequest`.
    pub struct FetchStateRequest {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.FetchStateResponse`.
    pub struct FetchStateResponse {
        1 => track: Option<StyngrTrackState> : message,
        2 => controls: Option<StyngrControlsState> : message,
        3 => progress: Option<StyngrProgressState> : message,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.FetchPlaylistsRequest`.
    pub struct FetchPlaylistsRequest {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.FetchPlaylistsResponse`.
    pub struct FetchPlaylistsResponse {
        1 => playlists: Vec<Playlist> : repeated_message,
        2 => premium: bool : bool,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.FetchPlaylistsResponse.Playlist`. Proto
    /// field 3 is inside `oneof _description`, so it is optional.
    pub struct Playlist {
        1 => id: String : string,
        2 => name: String : string,
        3 => description: Option<String> : optional_string,
        4 => track_count: i32 : int32,
        5 => duration: Option<Duration> : message,
        6 => license: i32 : enum_i32,
        7 => monetization: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StartPlaylistRequest`.
    pub struct StartPlaylistRequest {
        1 => playlist_type: i32 : enum_i32,
        2 => playlist_id: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.StartPlaylistResponse`.
    pub struct StartPlaylistResponse {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.NextTrackRequest`.
    pub struct NextTrackRequest {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.NextTrackResponse`.
    pub struct NextTrackResponse {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.SetPlayingRequest`.
    pub struct SetPlayingRequest {
        1 => playing: bool : bool,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.SetPlayingResponse`.
    pub struct SetPlayingResponse {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.SetMutedRequest`.
    pub struct SetMutedRequest {
        1 => muted: bool : bool,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.SetMutedResponse`.
    pub struct SetMutedResponse {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.SetVolumeRequest`.
    pub struct SetVolumeRequest {
        1 => volume: f32 : float,
    }
}

message! {
    /// `lunarclient.gameipc.styngr.v1.SetVolumeResponse`.
    pub struct SetVolumeResponse {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.ToggleLikedRequest`.
    pub struct ToggleLikedRequest {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.ToggleLikedResponse`.
    pub struct ToggleLikedResponse {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.OpenSelectorRequest`.
    pub struct OpenSelectorRequest {}
}

message! {
    /// `lunarclient.gameipc.styngr.v1.OpenSelectorResponse`.
    pub struct OpenSelectorResponse {}
}

// ---------------------------------------------------------------------------
// tebex
// ---------------------------------------------------------------------------

/// `CheckTebexCapabilitiesResponse.EmbeddedCheckout` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TebexEmbeddedCheckout {
    Unspecified = 0,
    OverwolfOverlay = 1,
    ElectronWindow = 2,
}

impl TebexEmbeddedCheckout {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::OverwolfOverlay),
            2 => Some(Self::ElectronWindow),
            _ => None,
        }
    }
}

/// `OpenTebexJsCheckoutResponse.Status` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TebexCheckoutStatus {
    Unspecified = 0,
    Ok = 1,
    InternalError = 2,
    ServerNotAllowed = 3,
}

impl TebexCheckoutStatus {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Ok),
            2 => Some(Self::InternalError),
            3 => Some(Self::ServerNotAllowed),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.gameipc.tebex.v1.CheckTebexCapabilitiesRequest`.
    pub struct CheckTebexCapabilitiesRequest {}
}

message! {
    /// `lunarclient.gameipc.tebex.v1.CheckTebexCapabilitiesResponse`.
    pub struct CheckTebexCapabilitiesResponse {
        1 => embedded_checkout: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.gameipc.tebex.v1.OpenTebexJsCheckoutRequest`.
    pub struct OpenTebexJsCheckoutRequest {
        1 => basket_ident: String : string,
        2 => locale: String : string,
    }
}

message! {
    /// `lunarclient.gameipc.tebex.v1.OpenTebexJsCheckoutResponse`.
    pub struct OpenTebexJsCheckoutResponse {
        1 => status: i32 : enum_i32,
        2 => open_minecraft_screen: bool : bool,
    }
}

message! {
    /// `lunarclient.gameipc.tebex.v1.TebexJsCheckoutClosed`.
    pub struct TebexJsCheckoutClosed {}
}
