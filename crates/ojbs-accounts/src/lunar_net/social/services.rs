//! Service and push tables for the Lunar social websocket.
//!
//! One [`ServiceSpec`] per proto service: the full service name plus every RPC
//! with its request/response message names exactly as declared in the harvested
//! protos. One [`PushSpec`] per push message: the `Any` type name and the
//! [`PushKind`] the state machine routes it to.
//!
//! The tables are static data; [`check_tables`] proves at test time that every
//! entry is unique and non-empty, so a typo cannot silently create a dead route.

/// One RPC: proto method name and its request/response message names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodSpec {
    pub name: &'static str,
    pub request: &'static str,
    pub response: &'static str,
}

/// One proto service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceSpec {
    pub name: &'static str,
    pub methods: &'static [MethodSpec],
}

impl ServiceSpec {
    pub fn method(&self, name: &str) -> Option<&'static MethodSpec> {
        self.methods.iter().find(|method| method.name == name)
    }

    pub fn method_names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.methods.iter().map(|method| method.name)
    }
}

/// One push type routed by the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushSpec {
    pub type_name: &'static str,
    pub kind: PushKind,
}

/// The decoded family of a push, used by the state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PushKind {
    // friend
    FriendStatus,
    FriendRadioInfo,
    FriendRemovedYou,
    FriendRequestReceived,
    FriendRequestAccepted,
    FriendRequestDenied,
    FriendRequestCanceled,
    // conversation
    ConversationMessage,
    ConversationPreSendAction,
    ConversationOwnerUpdate,
    ConversationAddParticipants,
    ConversationRemoveParticipant,
    ConversationUpdateName,
    ConversationUpdateIcon,
    ConversationAddPinnedMessage,
    ConversationRemovePinnedMessage,
    ConversationUpdateInvitePolicy,
    ConversationUpdateNamePolicy,
    ConversationUpdateIconPolicy,
    ConversationUpdateMessagePinningPolicy,
    ConversationAdded,
    ConversationRemoved,
    ConversationRemoveMessage,
    ConversationMessageHistoryDeleted,
    RefreshConversations,
    // chat
    ReceiveChat,
    // notification
    DisplayNotification,
    DisplayChatMessage,
    NewNotification,
    RemoveNotification,
    // socials
    RefreshSocials,
}

impl PushKind {
    /// The proto package family this push belongs to.
    pub fn family(self) -> &'static str {
        match self {
            PushKind::FriendStatus
            | PushKind::FriendRadioInfo
            | PushKind::FriendRemovedYou
            | PushKind::FriendRequestReceived
            | PushKind::FriendRequestAccepted
            | PushKind::FriendRequestDenied
            | PushKind::FriendRequestCanceled => FRIEND_PACKAGE,
            PushKind::ConversationMessage
            | PushKind::ConversationPreSendAction
            | PushKind::ConversationOwnerUpdate
            | PushKind::ConversationAddParticipants
            | PushKind::ConversationRemoveParticipant
            | PushKind::ConversationUpdateName
            | PushKind::ConversationUpdateIcon
            | PushKind::ConversationAddPinnedMessage
            | PushKind::ConversationRemovePinnedMessage
            | PushKind::ConversationUpdateInvitePolicy
            | PushKind::ConversationUpdateNamePolicy
            | PushKind::ConversationUpdateIconPolicy
            | PushKind::ConversationUpdateMessagePinningPolicy
            | PushKind::ConversationAdded
            | PushKind::ConversationRemoved
            | PushKind::ConversationRemoveMessage
            | PushKind::ConversationMessageHistoryDeleted
            | PushKind::RefreshConversations => CONVERSATION_PACKAGE,
            PushKind::ReceiveChat => CHAT_PACKAGE,
            PushKind::DisplayNotification
            | PushKind::DisplayChatMessage
            | PushKind::NewNotification
            | PushKind::RemoveNotification => NOTIFICATION_PACKAGE,
            PushKind::RefreshSocials => SOCIALS_PACKAGE,
        }
    }

    /// The service whose push stream carries this kind.
    pub fn service(self) -> &'static ServiceSpec {
        match self.family() {
            FRIEND_PACKAGE => &FRIEND_SERVICE,
            CONVERSATION_PACKAGE => &CONVERSATION_SERVICE,
            CHAT_PACKAGE => &CHAT_SERVICE,
            NOTIFICATION_PACKAGE => &NOTIFICATION_SERVICE,
            SOCIALS_PACKAGE => &SOCIALS_SERVICE,
            _ => &SUBSCRIBER_SERVICE,
        }
    }
}

pub const FRIEND_PACKAGE: &str = "lunarclient.websocket.friend.v1";
pub const CONVERSATION_PACKAGE: &str = "lunarclient.websocket.conversation.v1";
pub const CHAT_PACKAGE: &str = "lunarclient.websocket.chat.v1";
pub const NOTIFICATION_PACKAGE: &str = "lunarclient.websocket.notification.v1";
pub const SOCIALS_PACKAGE: &str = "lunarclient.websocket.socials.v1";
pub const SUBSCRIPTION_PACKAGE: &str = "lunarclient.websocket.subscription.v1";
pub const SETTING_PACKAGE: &str = "lunarclient.websocket.setting.v1";

const fn method(
    name: &'static str,
    request: &'static str,
    response: &'static str,
) -> MethodSpec {
    MethodSpec { name, request, response }
}

/// `lunarclient.websocket.friend.v1.FriendService` - 15 RPCs.
pub const FRIEND_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.friend.v1.FriendService",
    methods: &[
        method("Login", "LoginRequest", "LoginResponse"),
        method(
            "BroadcastLocationChange",
            "BroadcastLocationChangeRequest",
            "BroadcastLocationChangeResponse",
        ),
        method(
            "BroadcastStatusChange",
            "BroadcastStatusChangeRequest",
            "BroadcastStatusChangeResponse",
        ),
        method(
            "BroadcastServerKick",
            "BroadcastServerKickRequest",
            "BroadcastServerKickResponse",
        ),
        method("RemoveFriend", "RemoveFriendRequest", "RemoveFriendResponse"),
        method(
            "ToggleFriendRequests",
            "ToggleFriendRequestsRequest",
            "ToggleFriendRequestsResponse",
        ),
        method(
            "SendFriendRequest",
            "SendFriendRequestRequest",
            "SendFriendRequestResponse",
        ),
        method(
            "CancelFriendRequest",
            "CancelFriendRequestRequest",
            "CancelFriendRequestResponse",
        ),
        method(
            "AcceptFriendRequest",
            "AcceptFriendRequestRequest",
            "AcceptFriendRequestResponse",
        ),
        method("DenyFriendRequest", "DenyFriendRequestRequest", "DenyFriendRequestResponse"),
        method("AddFriendPin", "AddFriendPinRequest", "AddFriendPinResponse"),
        method("RemoveFriendPin", "RemoveFriendPinRequest", "RemoveFriendPinResponse"),
        method(
            "SetLastSeenVisibility",
            "SetLastSeenVisibilityRequest",
            "SetLastSeenVisibilityResponse",
        ),
        method(
            "SetCountryFlagVisibility",
            "SetCountryFlagVisibilityRequest",
            "SetCountryFlagVisibilityResponse",
        ),
        method(
            "SetGroupChatInvitePrivacy",
            "SetGroupChatInvitePrivacyRequest",
            "SetGroupChatInvitePrivacyResponse",
        ),
    ],
};

/// `lunarclient.websocket.conversation.v1.ConversationService` - 24 RPCs.
pub const CONVERSATION_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.conversation.v1.ConversationService",
    methods: &[
        method("Login", "LoginRequest", "LoginResponse"),
        method(
            "SendConversationMessage",
            "SendConversationMessageRequest",
            "SendConversationMessageResponse",
        ),
        method("PreSendAction", "PreSendActionRequest", "PreSendActionResponse"),
        method("LoadConversation", "LoadConversationRequest", "LoadConversationResponse"),
        method("CreateConversation", "CreateConversationRequest", "CreateConversationResponse"),
        method("DeleteConversation", "DeleteConversationRequest", "DeleteConversationResponse"),
        method(
            "DeleteConversationMessage",
            "DeleteConversationMessageRequest",
            "DeleteConversationMessageResponse",
        ),
        method(
            "DeleteConversationMessageHistory",
            "DeleteConversationMessageHistoryRequest",
            "DeleteConversationMessageHistoryResponse",
        ),
        method(
            "UpdateConversationOwner",
            "UpdateConversationOwnerRequest",
            "UpdateConversationOwnerResponse",
        ),
        method(
            "AddConversationParticipants",
            "AddConversationParticipantsRequest",
            "AddConversationParticipantsResponse",
        ),
        method(
            "RemoveConversationParticipant",
            "RemoveConversationParticipantRequest",
            "RemoveConversationParticipantResponse",
        ),
        method(
            "UpdateConversationName",
            "UpdateConversationNameRequest",
            "UpdateConversationNameResponse",
        ),
        method(
            "UpdateConversationIcon",
            "UpdateConversationIconRequest",
            "UpdateConversationIconResponse",
        ),
        method("LoadPinnedMessages", "LoadPinnedMessagesRequest", "LoadPinnedMessagesResponse"),
        method("AddPinnedMessage", "AddPinnedMessageRequest", "AddPinnedMessageResponse"),
        method(
            "RemovePinnedMessage",
            "RemovePinnedMessageRequest",
            "RemovePinnedMessageResponse",
        ),
        method("SetInvitePolicy", "SetInvitePolicyRequest", "SetInvitePolicyResponse"),
        method("SetNamePolicy", "SetNamePolicyRequest", "SetNamePolicyResponse"),
        method("SetIconPolicy", "SetIconPolicyRequest", "SetIconPolicyResponse"),
        method(
            "SetMessagePinningPolicy",
            "SetMessagePinningPolicyRequest",
            "SetMessagePinningPolicyResponse",
        ),
        method(
            "SetConversationPinned",
            "SetConversationPinnedRequest",
            "SetConversationPinnedResponse",
        ),
        method("GetUploadUrls", "GetUploadUrlsRequest", "GetUploadUrlsResponse"),
        method("UnfocusConversations", "UnfocusConversationsRequest", "UnfocusConversationsResponse"),
        method("GetConversations", "GetConversationsRequest", "GetConversationsResponse"),
    ],
};

/// `lunarclient.websocket.chat.v1.ChatService` - 1 RPC.
pub const CHAT_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.chat.v1.ChatService",
    methods: &[method("SendChat", "SendChatRequest", "SendChatResponse")],
};

/// `lunarclient.websocket.socials.v1.SocialsService` - 3 RPCs.
pub const SOCIALS_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.socials.v1.SocialsService",
    methods: &[
        method("Login", "LoginRequest", "LoginResponse"),
        method("UnlinkSocial", "UnlinkSocialRequest", "UnlinkSocialResponse"),
        method(
            "SetSocialsVisibility",
            "SetSocialsVisibilityRequest",
            "SetSocialsVisibilityResponse",
        ),
    ],
};

/// `lunarclient.websocket.notification.v1.NotificationService` - 5 RPCs.
pub const NOTIFICATION_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.notification.v1.NotificationService",
    methods: &[
        method("Login", "LoginRequest", "LoginResponse"),
        method("OpenNotification", "OpenNotificationRequest", "OpenNotificationResponse"),
        method(
            "MarkAllNotificationsAsRead",
            "MarkAllNotificationsAsReadRequest",
            "MarkAllNotificationsAsReadResponse",
        ),
        method("OpenAlert", "OpenAlertRequest", "OpenAlertResponse"),
        method("DeleteNotification", "DeleteNotificationRequest", "DeleteNotificationResponse"),
    ],
};

/// `lunarclient.websocket.subscription.v1.SubscriptionService` - 2 RPCs.
pub const SUBSCRIBER_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.subscription.v1.SubscriptionService",
    methods: &[
        method("SubscribeV2", "SubscribeV2Request", "SubscribeV2Response"),
        method("Unsubscribe", "UnsubscribeRequest", "UnsubscribeResponse"),
    ],
};

/// `lunarclient.websocket.setting.v1.SettingService` - 2 RPCs.
pub const SETTING_SERVICE: ServiceSpec = ServiceSpec {
    name: "lunarclient.websocket.setting.v1.SettingService",
    methods: &[
        method("UpdateLauncherSetting", "UpdateLauncherSettingRequest", "UpdateLauncherSettingResponse"),
        method("UpdateClientSetting", "UpdateClientSettingRequest", "UpdateClientSettingResponse"),
    ],
};

/// Every service modelled by this module.
pub const SERVICES: &[&ServiceSpec] = &[
    &FRIEND_SERVICE,
    &CONVERSATION_SERVICE,
    &CHAT_SERVICE,
    &SOCIALS_SERVICE,
    &NOTIFICATION_SERVICE,
    &SUBSCRIBER_SERVICE,
    &SETTING_SERVICE,
];

const fn push(type_name: &'static str, kind: PushKind) -> PushSpec {
    PushSpec { type_name, kind }
}

/// Every push message in the seven social families, by full proto type name.
pub const PUSHES: &[PushSpec] = &[
    push("lunarclient.websocket.friend.v1.FriendStatusPush", PushKind::FriendStatus),
    push("lunarclient.websocket.friend.v1.FriendRadioInfoPush", PushKind::FriendRadioInfo),
    push("lunarclient.websocket.friend.v1.FriendRemovedYouPush", PushKind::FriendRemovedYou),
    push(
        "lunarclient.websocket.friend.v1.FriendRequestReceivedPush",
        PushKind::FriendRequestReceived,
    ),
    push(
        "lunarclient.websocket.friend.v1.FriendRequestAcceptedPush",
        PushKind::FriendRequestAccepted,
    ),
    push(
        "lunarclient.websocket.friend.v1.FriendRequestDeniedPush",
        PushKind::FriendRequestDenied,
    ),
    push(
        "lunarclient.websocket.friend.v1.FriendRequestCanceledPush",
        PushKind::FriendRequestCanceled,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationMessagePush",
        PushKind::ConversationMessage,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationPreSendActionPush",
        PushKind::ConversationPreSendAction,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationOwnerUpdatePush",
        PushKind::ConversationOwnerUpdate,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationAddParticipantsPush",
        PushKind::ConversationAddParticipants,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationRemoveParticipantPush",
        PushKind::ConversationRemoveParticipant,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationUpdateNamePush",
        PushKind::ConversationUpdateName,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationUpdateIconPush",
        PushKind::ConversationUpdateIcon,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationAddPinnedMessagePush",
        PushKind::ConversationAddPinnedMessage,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationRemovePinnedMessagePush",
        PushKind::ConversationRemovePinnedMessage,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationUpdateInvitePolicyPush",
        PushKind::ConversationUpdateInvitePolicy,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationUpdateNamePolicyPush",
        PushKind::ConversationUpdateNamePolicy,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationUpdateIconPolicyPush",
        PushKind::ConversationUpdateIconPolicy,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationUpdateMessagePinningPolicyPush",
        PushKind::ConversationUpdateMessagePinningPolicy,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationAddedPush",
        PushKind::ConversationAdded,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationRemovedPush",
        PushKind::ConversationRemoved,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationRemoveMessagePush",
        PushKind::ConversationRemoveMessage,
    ),
    push(
        "lunarclient.websocket.conversation.v1.ConversationMessageHistoryDeletedPush",
        PushKind::ConversationMessageHistoryDeleted,
    ),
    push(
        "lunarclient.websocket.conversation.v1.RefreshConversationsPush",
        PushKind::RefreshConversations,
    ),
    push("lunarclient.websocket.chat.v1.ReceiveChatPush", PushKind::ReceiveChat),
    push(
        "lunarclient.websocket.notification.v1.DisplayNotificationPush",
        PushKind::DisplayNotification,
    ),
    push(
        "lunarclient.websocket.notification.v1.DisplayChatMessagePush",
        PushKind::DisplayChatMessage,
    ),
    push(
        "lunarclient.websocket.notification.v1.NewNotificationPush",
        PushKind::NewNotification,
    ),
    push(
        "lunarclient.websocket.notification.v1.RemoveNotificationPush",
        PushKind::RemoveNotification,
    ),
    push("lunarclient.websocket.socials.v1.RefreshSocialsPush", PushKind::RefreshSocials),
];

/// Routes an `Any` type name to its push kind.
///
/// Accepts the full proto name or any type URL ending in it
/// (`type.googleapis.com/lunarclient.websocket.chat.v1.ReceiveChatPush`).
pub fn push_kind(type_name: &str) -> Option<PushKind> {
    PUSHES
        .iter()
        .find(|spec| {
            type_name == spec.type_name
                || type_name.ends_with(&format!(".{}", spec.type_name))
                || type_name.ends_with(&format!("/{}", spec.type_name))
        })
        .map(|spec| spec.kind)
}

/// The service a full RPC service name resolves to.
pub fn service(name: &str) -> Option<&'static ServiceSpec> {
    SERVICES.iter().copied().find(|service| service.name == name)
}

/// Structural checks the static tables cannot express at compile time.
pub fn check_tables() -> Result<(), String> {
    for (index, service) in SERVICES.iter().enumerate() {
        if service.name.is_empty() {
            return Err(format!("service {index} has an empty name"));
        }
        if service.methods.is_empty() {
            return Err(format!("{} has no methods", service.name));
        }
        for (position, method) in service.methods.iter().enumerate() {
            if method.name.is_empty() || method.request.is_empty() || method.response.is_empty() {
                return Err(format!("{} has an incomplete method", service.name));
            }
            if service.methods[..position].iter().any(|other| other.name == method.name) {
                return Err(format!("{} repeats {}", service.name, method.name));
            }
        }
        if SERVICES[..index].iter().any(|other| other.name == service.name) {
            return Err(format!("service {} is listed twice", service.name));
        }
    }
    for (index, spec) in PUSHES.iter().enumerate() {
        if spec.type_name.is_empty() {
            return Err(format!("push {index} has an empty type name"));
        }
        if PUSHES[..index].iter().any(|other| other.type_name == spec.type_name) {
            return Err(format!("push {} is listed twice", spec.type_name));
        }
        if PUSHES[..index].iter().any(|other| other.kind == spec.kind) {
            return Err(format!("push kind {:?} is routed twice", spec.kind));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_structurally_sound() {
        check_tables().unwrap();
    }

    #[test]
    fn service_method_counts_match_the_protos() {
        assert_eq!(FRIEND_SERVICE.methods.len(), 15);
        assert_eq!(CONVERSATION_SERVICE.methods.len(), 24);
        assert_eq!(CHAT_SERVICE.methods.len(), 1);
        assert_eq!(SOCIALS_SERVICE.methods.len(), 3);
        assert_eq!(NOTIFICATION_SERVICE.methods.len(), 5);
        assert_eq!(SUBSCRIBER_SERVICE.methods.len(), 2);
        assert_eq!(SETTING_SERVICE.methods.len(), 2);
        assert_eq!(SERVICES.iter().map(|service| service.methods.len()).sum::<usize>(), 52);
    }

    #[test]
    fn every_push_kind_is_registered_once() {
        assert_eq!(PUSHES.len(), 31);
        for spec in PUSHES {
            assert_eq!(push_kind(spec.type_name), Some(spec.kind));
            let type_url = format!("type.googleapis.com/{}", spec.type_name);
            assert_eq!(push_kind(&type_url), Some(spec.kind));
        }
        assert_eq!(push_kind("type.googleapis.com/other.UnknownPush"), None);
        assert_eq!(push_kind(""), None);
    }

    #[test]
    fn services_resolve_by_full_name() {
        assert_eq!(service(FRIEND_SERVICE.name), Some(&FRIEND_SERVICE));
        assert_eq!(service(CONVERSATION_SERVICE.name), Some(&CONVERSATION_SERVICE));
        assert_eq!(service("lunarclient.websocket.friend.v1.Nope"), None);
        assert!(FRIEND_SERVICE.method("Login").is_some());
        assert!(FRIEND_SERVICE.method("login").is_none());
    }

    #[test]
    fn every_push_kind_has_a_family_service() {
        for spec in PUSHES {
            let service = spec.kind.service();
            let expected_prefix = match spec.kind.family() {
                FRIEND_PACKAGE => "Friend",
                CONVERSATION_PACKAGE => "Conversation",
                CHAT_PACKAGE => "Chat",
                NOTIFICATION_PACKAGE => "Notification",
                SOCIALS_PACKAGE => "Socials",
                _ => "",
            };
            assert!(
                service.name.rsplit('.').next().unwrap().starts_with(expected_prefix),
                "{}",
                spec.type_name
            );
        }
    }
}
