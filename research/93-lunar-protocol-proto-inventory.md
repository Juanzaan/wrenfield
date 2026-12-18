# 93 â€” Lunar protocol proto inventory

**Date:** 2026-12-18. **Scope:** public repo `ohlunaaa/lunar-protocol` harvested into
`research/data/lunar-protocol-protos/`, compared against our Apollo, game-websocket and launcher code.
**No binaries, jars, installers or releases were executed.** Nothing under `crates/`, `java/` or an
existing `research/*.md` was modified.

Tags: **[WEB]** = read from the downloaded repo or GitHub API; **[LOCAL]** = read from this workspace;
**[INFERRED]** = deduction from names/fields, not stated by either source.

Source facts [WEB]:

| item | value |
|---|---|
| repo | `https://github.com/ohlunaaa/lunar-protocol` |
| default branch | `main` |
| commit | `e0674993d20a06500ca98f4e732aa72f9af4a5a5` |
| commit date | 2026-11-16T10:36:23Z |
| downloaded via | `https://codeload.github.com/ohlunaaa/lunar-protocol/zip/refs/heads/main` (no auth) |
| license | none in the repo â€” **reference only, no license file** |
| copied here | all 180 `.proto` files under the original paths + `SOURCE.txt` |

The repo's own claim is 176 `.proto` files extracted from `lunar.jar` plus 4 hand-written files; the
download has exactly 180 (`proto/extracted/` = 176, `proto/` = 4) [WEB]. Parsed inventory totals:
**88 packages, 806 messages (778 top-level + 28 nested), 1764 fields, 151 enums, 41 services, 153 RPCs.**
The parse was done with a small tokenizer-based proto reader in scratch; it handles nested messages,
enums, `map<>`, oneofs, services and streaming flags. The raw parse is `inventory.json` in
`%TEMP%\swarm\protos\` (scratch, not committed).

## Services (41)
| service | # | rpcs (request ΓåÆ response) | what it likely does |
|---|---:|---|---|
| `lunarclient.gameipc.auth.v1.AuthService` | 2 | `RefreshAccount`(RefreshAccountRequest ΓåÆ RefreshAccountResponse)<br>`AddAccount`(AddAccountRequest ΓåÆ AddAccountResponse) | Launcher-side account refresh/add over local GameIPC. |
| `lunarclient.gameipc.browser.v1.BrowserService` | 1 | `OpenUrl`(OpenUrlRequest ΓåÆ OpenUrlResponse) | Game asks the launcher to open a URL. |
| `lunarclient.gameipc.chat.v1.ChatService` | 1 | `ReceiveMessage`(ReceiveMessageRequest ΓåÆ ReceiveMessageResponse) | Launcher injects a chat line into the running game. |
| `lunarclient.gameipc.launch.v1.LaunchService` | 1 | `LaunchGame`(LaunchGameRequest ΓåÆ LaunchGameResponse) | GameIPC launch hand-off between game and launcher. |
| `lunarclient.gameipc.location.v1.LocationService` | 2 | `UpdateFocus`(UpdateFocusRequest ΓåÆ UpdateFocusResponse)<br>`UpdateLocation`(UpdateLocationRequest ΓåÆ UpdateLocationResponse) | Window focus and player location updates. |
| `lunarclient.gameipc.paynow.v1.PayNowService` | 2 | `OpenPayNowJsCheckout`(OpenPayNowJsCheckoutRequest ΓåÆ OpenPayNowJsCheckoutResponse)<br>`CheckPayNowCapabilities`(CheckPayNowCapabilitiesRequest ΓåÆ CheckPayNowCapabilitiesResponse) | PayNow checkout bridge (open JS checkout, capabilities). |
| `lunarclient.gameipc.promotion.v1.PromotionService` | 2 | `CheckPendingPromotion`(CheckPendingPromotionRequest ΓåÆ CheckPendingPromotionResponse)<br>`PlayPromotion`(PlayPromotionRequest ΓåÆ PlayPromotionResponse) | Pending promotion check and playback. |
| `lunarclient.gameipc.styngr.v1.StyngrRadioService` | 9 | `FetchState`(FetchStateRequest ΓåÆ FetchStateResponse)<br>`FetchPlaylists`(FetchPlaylistsRequest ΓåÆ FetchPlaylistsResponse)<br>`StartPlaylist`(StartPlaylistRequest ΓåÆ StartPlaylistResponse)<br>`NextTrack`(NextTrackRequest ΓåÆ NextTrackResponse)<br>`SetPlaying`(SetPlayingRequest ΓåÆ SetPlayingResponse)<br>`SetMuted`(SetMutedRequest ΓåÆ SetMutedResponse)<br>`SetVolume`(SetVolumeRequest ΓåÆ SetVolumeResponse)<br>`ToggleLiked`(ToggleLikedRequest ΓåÆ ToggleLikedResponse)<br>`OpenSelector`(OpenSelectorRequest ΓåÆ OpenSelectorResponse) | In-game radio transport: state, playlists, track, volume, like, selector. |
| `lunarclient.gameipc.tebex.v1.TebexService` | 2 | `OpenTebexJsCheckout`(OpenTebexJsCheckoutRequest ΓåÆ OpenTebexJsCheckoutResponse)<br>`CheckTebexCapabilities`(CheckTebexCapabilitiesRequest ΓåÆ CheckTebexCapabilitiesResponse) | Tebex store checkout bridge and capabilities. |
| `lunarclient.websocket.analytics.v1.AnalyticsService` | 3 | `RecordCounters`(RecordCountersRequest ΓåÆ RecordCountersResponse)<br>`RecordPinnedServerInteraction`(RecordPinnedServerInteractionRequest ΓåÆ RecordPinnedServerInteractionResponse)<br>`RecordEnabledMods`(RecordEnabledModsRequest ΓåÆ RecordEnabledModsResponse) | Client telemetry: counters, pinned server, enabled mods. |
| `lunarclient.websocket.apollo.v1.ApolloService` | 1 | `TrackFeatureAdoption`(TrackFeatureAdoptionRequest ΓåÆ TrackFeatureAdoptionResponse) | Apollo feature-adoption tracking. |
| `lunarclient.websocket.badge.v1.BadgeService` | 2 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`EquipBadge`(EquipBadgeRequest ΓåÆ EquipBadgeResponse) | Badge inventory login and equip. |
| `lunarclient.websocket.chat.v1.ChatService` | 1 | `SendChat`(SendChatRequest ΓåÆ SendChatResponse) | Send a direct chat message to another player. |
| `lunarclient.websocket.conversation.v1.ConversationService` | 24 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`SendConversationMessage`(SendConversationMessageRequest ΓåÆ SendConversationMessageResponse)<br>`PreSendAction`(PreSendActionRequest ΓåÆ PreSendActionResponse)<br>`LoadConversation`(LoadConversationRequest ΓåÆ LoadConversationResponse)<br>`CreateConversation`(CreateConversationRequest ΓåÆ CreateConversationResponse)<br>`DeleteConversation`(DeleteConversationRequest ΓåÆ DeleteConversationResponse)<br>`DeleteConversationMessage`(DeleteConversationMessageRequest ΓåÆ DeleteConversationMessageResponse)<br>`DeleteConversationMessageHistory`(DeleteConversationMessageHistoryRequest ΓåÆ DeleteConversationMessageHistoryResponse)<br>`UpdateConversationOwner`(UpdateConversationOwnerRequest ΓåÆ UpdateConversationOwnerResponse)<br>`AddConversationParticipants`(AddConversationParticipantsRequest ΓåÆ AddConversationParticipantsResponse)<br>`RemoveConversationParticipant`(RemoveConversationParticipantRequest ΓåÆ RemoveConversationParticipantResponse)<br>`UpdateConversationName`(UpdateConversationNameRequest ΓåÆ UpdateConversationNameResponse)<br>`UpdateConversationIcon`(UpdateConversationIconRequest ΓåÆ UpdateConversationIconResponse)<br>`LoadPinnedMessages`(LoadPinnedMessagesRequest ΓåÆ LoadPinnedMessagesResponse)<br>`AddPinnedMessage`(AddPinnedMessageRequest ΓåÆ AddPinnedMessageResponse)<br>`RemovePinnedMessage`(RemovePinnedMessageRequest ΓåÆ RemovePinnedMessageResponse)<br>`SetInvitePolicy`(SetInvitePolicyRequest ΓåÆ SetInvitePolicyResponse)<br>`SetNamePolicy`(SetNamePolicyRequest ΓåÆ SetNamePolicyResponse)<br>`SetIconPolicy`(SetIconPolicyRequest ΓåÆ SetIconPolicyResponse)<br>`SetMessagePinningPolicy`(SetMessagePinningPolicyRequest ΓåÆ SetMessagePinningPolicyResponse)<br>`SetConversationPinned`(SetConversationPinnedRequest ΓåÆ SetConversationPinnedResponse)<br>`GetUploadUrls`(GetUploadUrlsRequest ΓåÆ GetUploadUrlsResponse)<br>`UnfocusConversations`(UnfocusConversationsRequest ΓåÆ UnfocusConversationsResponse)<br>`GetConversations`(GetConversationsRequest ΓåÆ GetConversationsResponse) | Full messenger: conversations, participants, messages, pins, uploads. |
| `lunarclient.websocket.cosmetic.v2.CosmeticService` | 10 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`CreateOutfit`(CreateOutfitRequest ΓåÆ CreateOutfitResponse)<br>`UpdateOutfit`(UpdateOutfitRequest ΓåÆ UpdateOutfitResponse)<br>`DeleteOutfit`(DeleteOutfitRequest ΓåÆ DeleteOutfitResponse)<br>`SelectOutfit`(SelectOutfitRequest ΓåÆ SelectOutfitResponse)<br>`FavoriteCosmetic`(FavoriteCosmeticRequest ΓåÆ FavoriteCosmeticResponse)<br>`UnfavoriteCosmetic`(UnfavoriteCosmeticRequest ΓåÆ UnfavoriteCosmeticResponse)<br>`LoadTabLogos`(LoadTabLogosRequest ΓåÆ LoadTabLogosResponse)<br>`SetCosmeticOwnershipVisibility`(SetCosmeticOwnershipVisibilityRequest ΓåÆ SetCosmeticOwnershipVisibilityResponse)<br>`UpdateLunarPlusColor`(UpdateLunarPlusColorRequest ΓåÆ UpdateLunarPlusColorResponse) | Cosmetics inventory, outfits, favourites, tab logos, visibility, Lunar+ colour. |
| `lunarclient.websocket.emote.v1.EmoteService` | 5 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`UseEmote`(UseEmoteRequest ΓåÆ UseEmoteResponse)<br>`GetJamPlayback`(GetJamPlaybackRequest ΓåÆ GetJamPlaybackResponse)<br>`StopEmote`(StopEmoteRequest ΓåÆ StopEmoteResponse)<br>`UpdateEquippedEmotes`(UpdateEquippedEmotesRequest ΓåÆ UpdateEquippedEmotesResponse) | Emote inventory, playback, jam audio, equipped slots. |
| `lunarclient.websocket.friend.v1.FriendService` | 15 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`BroadcastLocationChange`(BroadcastLocationChangeRequest ΓåÆ BroadcastLocationChangeResponse)<br>`BroadcastStatusChange`(BroadcastStatusChangeRequest ΓåÆ BroadcastStatusChangeResponse)<br>`BroadcastServerKick`(BroadcastServerKickRequest ΓåÆ BroadcastServerKickResponse)<br>`RemoveFriend`(RemoveFriendRequest ΓåÆ RemoveFriendResponse)<br>`ToggleFriendRequests`(ToggleFriendRequestsRequest ΓåÆ ToggleFriendRequestsResponse)<br>`SendFriendRequest`(SendFriendRequestRequest ΓåÆ SendFriendRequestResponse)<br>`CancelFriendRequest`(CancelFriendRequestRequest ΓåÆ CancelFriendRequestResponse)<br>`AcceptFriendRequest`(AcceptFriendRequestRequest ΓåÆ AcceptFriendRequestResponse)<br>`DenyFriendRequest`(DenyFriendRequestRequest ΓåÆ DenyFriendRequestResponse)<br>`AddFriendPin`(AddFriendPinRequest ΓåÆ AddFriendPinResponse)<br>`RemoveFriendPin`(RemoveFriendPinRequest ΓåÆ RemoveFriendPinResponse)<br>`SetLastSeenVisibility`(SetLastSeenVisibilityRequest ΓåÆ SetLastSeenVisibilityResponse)<br>`SetCountryFlagVisibility`(SetCountryFlagVisibilityRequest ΓåÆ SetCountryFlagVisibilityResponse)<br>`SetGroupChatInvitePrivacy`(SetGroupChatInvitePrivacyRequest ΓåÆ SetGroupChatInvitePrivacyResponse) | Friends list, presence/location, requests, pins, privacy. |
| `lunarclient.websocket.heartbeat.v1.HeartbeatService` | 2 | `LauncherHeartbeat`(LauncherHeartbeatRequest ΓåÆ LauncherHeartbeatResponse)<br>`GameHeartbeat`(GameHeartbeatRequest ΓåÆ GameHeartbeatResponse) | Launcher and game keepalive; game reports mod on/off map. |
| `lunarclient.websocket.hostedworld.v1.HostedWorldService` | 8 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`StartHostingWorld`(StartHostingWorldRequest ΓåÆ StartHostingWorldResponse)<br>`StopHostingWorld`(StopHostingWorldRequest ΓåÆ StopHostingWorldResponse)<br>`HostedWorldHeartbeat`(HostedWorldHeartbeatRequest ΓåÆ HostedWorldHeartbeatResponse)<br>`ListHostedWorlds`(ListHostedWorldsRequest ΓåÆ ListHostedWorldsResponse)<br>`PreJoinHostedWorld`(PreJoinHostedWorldRequest ΓåÆ PreJoinHostedWorldResponse)<br>`JoinHostedWorld`(JoinHostedWorldRequest ΓåÆ JoinHostedWorldResponse)<br>`ConfirmHostedWorldJoin`(ConfirmHostedWorldJoinRequest ΓåÆ ConfirmHostedWorldJoinResponse) | Host/join Lunar hosted worlds: start, stop, heartbeat, list, join cycle. |
| `lunarclient.websocket.jam.v1.JamService` | 1 | `Login`(LoginRequest ΓåÆ LoginResponse) | Jam music login. |
| `lunarclient.websocket.language.v1.LanguageService` | 1 | `UpdateLanguage`(UpdateLanguageRequest ΓåÆ UpdateLanguageResponse) | Report the selected language. |
| `lunarclient.websocket.legacyapi.v1.LegacyApiService` | 1 | `RecordDeprecatedApiUsage`(RecordDeprecatedApiUsageRequest ΓåÆ RecordDeprecatedApiUsageResponse) | Record deprecated API usage. |
| `lunarclient.websocket.liveexperience.v1.LiveExperienceService` | 2 | `LoadLiveExperience`(LoadLiveExperienceRequest ΓåÆ LoadLiveExperienceResponse)<br>`JoinLiveExperience`(JoinLiveExperienceRequest ΓåÆ JoinLiveExperienceResponse) | Load/join a live in-game experience. |
| `lunarclient.websocket.logupload.v1.LogUploadService` | 2 | `StartLogUpload`(StartLogUploadRequest ΓåÆ StartLogUploadResponse)<br>`CompleteLogUpload`(CompleteLogUploadRequest ΓåÆ CompleteLogUploadResponse) | Start and complete a log upload. |
| `lunarclient.websocket.marker.v1.MarkerService` | 1 | `BroadcastNewMarker`(BroadcastNewMarkerRequest ΓåÆ BroadcastNewMarkerResponse) | Broadcast a new world marker. |
| `lunarclient.websocket.notification.v1.NotificationService` | 5 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`OpenNotification`(OpenNotificationRequest ΓåÆ OpenNotificationResponse)<br>`MarkAllNotificationsAsRead`(MarkAllNotificationsAsReadRequest ΓåÆ MarkAllNotificationsAsReadResponse)<br>`OpenAlert`(OpenAlertRequest ΓåÆ OpenAlertResponse)<br>`DeleteNotification`(DeleteNotificationRequest ΓåÆ DeleteNotificationResponse) | Notification inbox: login, open, read-all, alert, delete. |
| `lunarclient.websocket.paynow.v1.PayNowService` | 2 | `PayNowCheckoutOpened`(PayNowCheckoutOpenedRequest ΓåÆ PayNowCheckoutOpenedResponse)<br>`PayNowCheckoutClosed`(PayNowCheckoutClosedRequest ΓåÆ PayNowCheckoutClosedResponse) | Report PayNow checkout opened/closed. |
| `lunarclient.websocket.performance.v1.PerformanceService` | 3 | `RecordPerfSnapshot`(RecordPerfSnapshotRequest ΓåÆ RecordPerfSnapshotResponse)<br>`StartJfrUpload`(StartJfrUploadRequest ΓåÆ StartJfrUploadResponse)<br>`CompleteJfrUpload`(CompleteJfrUploadRequest ΓåÆ CompleteJfrUploadResponse) | Perf snapshot upload and JFR profile upload. |
| `lunarclient.websocket.promotion.v1.PromotionService` | 6 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`StartPromotionView`(StartPromotionViewRequest ΓåÆ StartPromotionViewResponse)<br>`EndPromotionView`(EndPromotionViewRequest ΓåÆ EndPromotionViewResponse)<br>`ClaimOutplayedReward`(ClaimOutplayedRewardRequest ΓåÆ ClaimOutplayedRewardResponse)<br>`ClaimRewindPuzzleReward`(ClaimRewindPuzzleRewardRequest ΓåÆ ClaimRewindPuzzleRewardResponse)<br>`ClaimPendingReward`(ClaimPendingRewardRequest ΓåÆ ClaimPendingRewardResponse) | Promotion views and reward claims. |
| `lunarclient.websocket.radio.v1.RadioService` | 3 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`BroadcastRadioInfoChange`(BroadcastRadioInfoChangeRequest ΓåÆ BroadcastRadioInfoChangeResponse)<br>`SetRadioPlayingVisibility`(SetRadioPlayingVisibilityRequest ΓåÆ SetRadioPlayingVisibilityResponse) | Radio login, broadcast now-playing, playing visibility. |
| `lunarclient.websocket.screenshot.v1.ScreenshotService` | 3 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`RecordScreenshot`(RecordScreenshotRequest ΓåÆ RecordScreenshotResponse)<br>`SetDefaultUploadPrivacy`(SetDefaultUploadPrivacyRequest ΓåÆ SetDefaultUploadPrivacyResponse) | Screenshot login, record upload, default privacy. |
| `lunarclient.websocket.server.v1.ServerService` | 4 | `GetPlayerCounts`(GetPlayerCountsRequest ΓåÆ GetPlayerCountsResponse)<br>`CheckServerRecommendations`(CheckServerRecommendationsRequest ΓåÆ CheckServerRecommendationsResponse)<br>`GetServerRecommendations`(GetServerRecommendationsRequest ΓåÆ GetServerRecommendationsResponse)<br>`CheckAuthorizedFeatures`(CheckAuthorizedFeaturesRequest ΓåÆ CheckAuthorizedFeaturesResponse) | Player counts, server recommendations, authorized features. |
| `lunarclient.websocket.serverdiscovery.v1.ServerDiscoveryService` | 7 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`DiscoverServers`(DiscoverServersRequest ΓåÆ DiscoverServersResponse)<br>`SearchServers`(SearchServersRequest ΓåÆ SearchServersResponse)<br>`LoadAutocompleteSuggestions`(LoadAutocompleteSuggestionsRequest ΓåÆ LoadAutocompleteSuggestionsResponse)<br>`LoadServerModal`(LoadServerModalRequest ΓåÆ LoadServerModalResponse)<br>`TrackSectionNotInterested`(TrackSectionNotInterestedRequest ΓåÆ TrackSectionNotInterestedResponse)<br>`TrackServerJoin`(TrackServerJoinRequest ΓåÆ TrackServerJoinResponse) | Server browser: discover/search, autocomplete, modal, tracking. |
| `lunarclient.websocket.setting.v1.SettingService` | 2 | `UpdateLauncherSetting`(UpdateLauncherSettingRequest ΓåÆ UpdateLauncherSettingResponse)<br>`UpdateClientSetting`(UpdateClientSettingRequest ΓåÆ UpdateClientSettingResponse) | Update launcher/client settings. |
| `lunarclient.websocket.skyblock.v1.SkyblockService` | 1 | `BroadcastDungeonUpdate`(BroadcastDungeonUpdateRequest ΓåÆ BroadcastDungeonUpdateResponse) | Broadcast SkyBlock dungeon map updates. |
| `lunarclient.websocket.socials.v1.SocialsService` | 3 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`UnlinkSocial`(UnlinkSocialRequest ΓåÆ UnlinkSocialResponse)<br>`SetSocialsVisibility`(SetSocialsVisibilityRequest ΓåÆ SetSocialsVisibilityResponse) | Social account login, unlink, visibility. |
| `lunarclient.websocket.spray.v1.SprayService` | 4 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`UseSpray`(UseSprayRequest ΓåÆ UseSprayResponse)<br>`RemoveSpray`(RemoveSprayRequest ΓåÆ RemoveSprayResponse)<br>`UpdateEquippedSprays`(UpdateEquippedSpraysRequest ΓåÆ UpdateEquippedSpraysResponse) | Spray inventory, use/remove, equipped slots. |
| `lunarclient.websocket.store.v1.StoreService` | 2 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`SetIncomingGiftPrivacy`(SetIncomingGiftPrivacyRequest ΓåÆ SetIncomingGiftPrivacyResponse) | Store login and gift privacy. |
| `lunarclient.websocket.subscription.v1.SubscriptionService` | 2 | `SubscribeV2`(SubscribeV2Request ΓåÆ SubscribeV2Response)<br>`Unsubscribe`(UnsubscribeRequest ΓåÆ UnsubscribeResponse) | Subscribe/unsubscribe to other players' cosmetic and radio pushes. |
| `lunarclient.websocket.tebex.v1.TebexService` | 2 | `TebexJsCheckoutOpened`(TebexJsCheckoutOpenedRequest ΓåÆ TebexJsCheckoutOpenedResponse)<br>`TebexJsCheckoutClosed`(TebexJsCheckoutClosedRequest ΓåÆ TebexJsCheckoutClosedResponse) | Report Tebex checkout opened/closed. |
| `lunarclient.websocket.wrapped.v1.WrappedService` | 3 | `Login`(LoginRequest ΓåÆ LoginResponse)<br>`RecordCounters`(RecordCountersRequest ΓåÆ RecordCountersResponse)<br>`SetLeaderboardVisibility`(SetLeaderboardVisibilityRequest ΓåÆ SetLeaderboardVisibilityResponse) | Year-in-review counters and leaderboard visibility. |

## Packages and message counts

Counts include nested messages. Packages are grouped by prefix in sort order.

| package | messages | fields |
|---|---:|---:|
| `lunarclient.apollo.beam.v1` | 3 | 4 |
| `lunarclient.apollo.border.v1` | 3 | 9 |
| `lunarclient.apollo.button.v1` | 6 | 22 |
| `lunarclient.apollo.chat.v1` | 7 | 8 |
| `lunarclient.apollo.coloredfire.v1` | 3 | 3 |
| `lunarclient.apollo.common.v1` | 20 | 62 |
| `lunarclient.apollo.configurable.v1` | 3 | 7 |
| `lunarclient.apollo.cooldown.v1` | 4 | 9 |
| `lunarclient.apollo.cosmetic.v1` | 15 | 31 |
| `lunarclient.apollo.entity.v1` | 4 | 4 |
| `lunarclient.apollo.evnt.v1` | 17 | 49 |
| `lunarclient.apollo.glow.v1` | 3 | 3 |
| `lunarclient.apollo.heightlimit.v1` | 3 | 4 |
| `lunarclient.apollo.hologram.v1` | 3 | 7 |
| `lunarclient.apollo.hud.v1` | 1 | 2 |
| `lunarclient.apollo.inventory.v1` | 5 | 7 |
| `lunarclient.apollo.limb.v1` | 4 | 8 |
| `lunarclient.apollo.marker.v1` | 14 | 40 |
| `lunarclient.apollo.modsetting.v1` | 7 | 16 |
| `lunarclient.apollo.nametag.v1` | 3 | 4 |
| `lunarclient.apollo.nickhider.v1` | 2 | 1 |
| `lunarclient.apollo.notification.v1` | 2 | 4 |
| `lunarclient.apollo.packetenrichment.v1` | 13 | 34 |
| `lunarclient.apollo.paynow.v1` | 1 | 1 |
| `lunarclient.apollo.pingmarker.v1` | 8 | 17 |
| `lunarclient.apollo.player.v1` | 4 | 10 |
| `lunarclient.apollo.richpresence.v1` | 2 | 8 |
| `lunarclient.apollo.serverlink.v1` | 6 | 6 |
| `lunarclient.apollo.staffmod.v1` | 2 | 3 |
| `lunarclient.apollo.stopwatch.v1` | 12 | 27 |
| `lunarclient.apollo.team.v1` | 3 | 5 |
| `lunarclient.apollo.tebex.v1` | 1 | 2 |
| `lunarclient.apollo.title.v1` | 2 | 8 |
| `lunarclient.apollo.tntcountdown.v1` | 1 | 2 |
| `lunarclient.apollo.totemcounter.v1` | 4 | 4 |
| `lunarclient.apollo.transfer.v1` | 5 | 11 |
| `lunarclient.apollo.vignette.v1` | 2 | 2 |
| `lunarclient.apollo.waypoint.v1` | 6 | 21 |
| `lunarclient.authenticator.v1` | 15 | 29 |
| `lunarclient.common.v1` | 45 | 108 |
| `lunarclient.gameipc.auth.v1` | 8 | 8 |
| `lunarclient.gameipc.browser.v1` | 2 | 3 |
| `lunarclient.gameipc.chat.v1` | 3 | 3 |
| `lunarclient.gameipc.handshake.v1` | 1 | 3 |
| `lunarclient.gameipc.launch.v1` | 4 | 6 |
| `lunarclient.gameipc.location.v1` | 5 | 3 |
| `lunarclient.gameipc.paynow.v1` | 5 | 4 |
| `lunarclient.gameipc.promotion.v1` | 5 | 3 |
| `lunarclient.gameipc.protocol.v1` | 3 | 11 |
| `lunarclient.gameipc.store.v1` | 1 | 3 |
| `lunarclient.gameipc.styngr.v1` | 25 | 35 |
| `lunarclient.gameipc.tebex.v1` | 5 | 5 |
| `lunarclient.websocket.analytics.v1` | 8 | 8 |
| `lunarclient.websocket.apollo.v1` | 2 | 2 |
| `lunarclient.websocket.badge.v1` | 6 | 9 |
| `lunarclient.websocket.chat.v1` | 3 | 4 |
| `lunarclient.websocket.conversation.v1` | 92 | 222 |
| `lunarclient.websocket.cosmetic.v1` | 1 | 5 |
| `lunarclient.websocket.cosmetic.v2` | 40 | 91 |
| `lunarclient.websocket.emote.v1` | 16 | 31 |
| `lunarclient.websocket.friend.v1` | 41 | 82 |
| `lunarclient.websocket.handshake.v1` | 13 | 79 |
| `lunarclient.websocket.heartbeat.v1` | 12 | 36 |
| `lunarclient.websocket.hostedworld.v1` | 28 | 60 |
| `lunarclient.websocket.jam.v1` | 4 | 5 |
| `lunarclient.websocket.language.v1` | 3 | 3 |
| `lunarclient.websocket.legacyapi.v1` | 2 | 1 |
| `lunarclient.websocket.liveexperience.v1` | 6 | 10 |
| `lunarclient.websocket.logupload.v1` | 6 | 10 |
| `lunarclient.websocket.marker.v1` | 4 | 7 |
| `lunarclient.websocket.notification.v1` | 15 | 15 |
| `lunarclient.websocket.paynow.v1` | 5 | 3 |
| `lunarclient.websocket.performance.v1` | 13 | 80 |
| `lunarclient.websocket.promotion.v1` | 18 | 26 |
| `lunarclient.websocket.protocol.v1` | 4 | 11 |
| `lunarclient.websocket.radio.v1` | 12 | 35 |
| `lunarclient.websocket.screenshot.v1` | 11 | 33 |
| `lunarclient.websocket.server.v1` | 10 | 17 |
| `lunarclient.websocket.serverdiscovery.v1` | 22 | 55 |
| `lunarclient.websocket.setting.v1` | 6 | 12 |
| `lunarclient.websocket.skyblock.v1` | 9 | 21 |
| `lunarclient.websocket.socials.v1` | 9 | 13 |
| `lunarclient.websocket.spray.v1` | 13 | 26 |
| `lunarclient.websocket.store.v1` | 5 | 3 |
| `lunarclient.websocket.subscription.v1` | 12 | 19 |
| `lunarclient.websocket.tebex.v1` | 5 | 5 |
| `lunarclient.websocket.v1` | 12 | 31 |
| `lunarclient.websocket.wrapped.v1` | 7 | 5 |

## Notable messages and field numbers

Only the messages that matter for our client work; the full field list for every message is in the
harvested files themselves.

### Apollo (binary plugin channel)

- `common.v1.Color{1:int32 color}`; `Uuid{1:fixed64 high64, 2:fixed64 low64}`;
  `Location{1:world, 2:x, 3:y, 4:z}`; `BlockLocation{1:world, 2:x sint32, 3:y sint32, 4:z sint32}` [WEB].
- `common.v1.Component{1:content, 2:color, 3:decorators, 4:children}`; `Icon` oneof
  `{1:item_stack, 2:simple_resource_location, 3:advanced_resource_location, 4:resource_location}` [WEB].
- `cosmetic.v1.Cosmetic{1:id, oneof options: 2:hat, 3:cloak, 4:pet, 5:body}`; `Emote{1:id, 2:metadata}`;
  `DisplaySprayMessage{1:spray_id, 2:location, 3:facing, 4:rotation, 5:duration}` [WEB].
- `waypoint.v1.DisplayWaypointMessage{1:name, 2:location, 3:color, 4:prevent_removal, 5:hidden,
  6:show_beam, 7:highlight_block, 8:highlight_block_line_width, 9:style}`;
  `WaypointTextStyle{1:show_text, 2:only_show_text_when_looking_near, 3:show_icons, 4:text_icon_scale,
  5:label_scale, 6:box_padding, 7:box_borders, 8:text_shadow, 9:show_distance}`;
  `Show/Hide/RemoveWaypointMessage{1:name}`; `ResetWaypointsMessage{}` [WEB].
- `marker.v1.DisplayMarkerMessage{1:id, 2:location, 3:owner_id, 4:owner_name, 5:flag, 6:target,
  7:duration, 8:in_game_notification, 9:chat_notify, 10:middle_click_remove, 11:style}`;
  flag variants `NormalMarker/DangerMarker/InfoMarker/InterestMarker{1:color}` [WEB].
- `modsetting.v1.ModStatusResponse{1:request_id bytes, 2:page, 3:total_pages, 4:mod_options}` [WEB].
- `totemcounter.v1.TotemCounter{1:player_uuid, 2:pops}`;
  `OverrideTotemCountersMessage{1:totem_counters}`; `ResetTotemCounterMessage{1:player_uuids}`;
  `ResetTotemCountersMessage{}` [WEB].
- `nametag.v1.OverrideNametagMessage{1:player_uuid, 3:adventure_json_lines repeated,
  4:visibility_override}` [WEB].
- `title.v1.DisplayTitleMessage{1:title_type, 3:scale, 4:fade_in_time, 5:display_time,
  6:fade_out_time, 7:adventure_json_message, 8:interpolation_scale, 9:interpolation_rate}` [WEB].
- `transfer.v1.PingRequest{1:request_id bytes, 2:server_ips}`; `PingResponse{1:request_id, 2:ping_data}`;
  `PingData{1:server_ip, 2:status, 3:ping}`; `TransferRequest{1:request_id, 2:server_ip}`;
  `TransferResponse{1:request_id, 2:status}` [WEB].

### Game websocket

- Handshake: `lunarclient.websocket.handshake.v1.Handshake{1:identity, 2:launcher_version,
  3:installation_id, 5:operating_system, 6:cpu_architecture, 7:language, 8:game_handshake,
  9:launcher_handshake, 10:canary_token, 11:operating_system_release, 12:overwolf_muid}` [WEB].
- `GameHandshake{1:minecraft_version, 2:lunar_client_version, 3:location, 4:ichor_modules repeated,
  5:installed_mods repeated, 6:modpack, 7:gl_extensions repeated, 8:launch_id, 9:nvidia_memory,
  10:mesa_memory (oneof gpu_memory), 11:settings repeated, 12:lunar_client_ui_version}` [WEB].
- `LauncherHandshake{1:environment, 2:session_id, 3:updater_stream, 4:electron_binaries_type,
  5:elevated, 6:silent_start, 7:uptime_since_start, 8:started_at, 9:build_number, 10:git_commit_hash,
  11:git_short_commit_hash, 12:radio_info, 13:optimized_ads, 14:analytics, 15:owahe, 16:settings,
  17:safe_storage}` [WEB].
- `MinecraftIdentity{1:player, 2:type, 3:authenticator_jwt, 4:skins repeated, 5:capes repeated,
  6:attributes, 8:created_at, 9:name_change, 10:owns_bedrock_edition}` [WEB].
- RPC framing: `ServerboundWebSocketMessage{1:request_id bytes, 2:service, 3:method, 4:input bytes}`;
  `ClientboundWebSocketMessage` oneof `{1:rpc_response, 2:push_notification Any}`;
  `WebSocketRpcResponse{1:request_id bytes, 2:output bytes}` [WEB].
- `WebSocketRichClosePush{1:reconnect_delay enum, 2:reason, 3:reconnect_authenticator_jwt}`,
  enum `RECONNECT_DELAY_UNSPECIFIED=0, RECONNECT_DELAY_IMMEDIATE=1, RECONNECT_DELAY_NORMAL=2` [WEB].
- Authenticator: `HelloMessage{1:identity, 2:initiator}`;
  `EncryptionRequestMessage{1:public_key, 2:random_bytes}`;
  `EncryptionResponseMessage{1:secret_key, 2:public_key}`; `EncryptionFailMessage{1:reason}`;
  `AuthSuccessMessage{1:jwt, 2:encrypted_jwt}` (the extracted file has 2; the hand-written
  `authenticator.proto` lists only 1) [WEB].
- Subscription: `SubscribeV2Request{1:target_uuids}`;
  `SubscribeV2Response{1:cosmetic_pushes, 2:radio_pushes}`;
  `PlayerCosmeticsPushV2{1:player_uuid, 2:logo_color, 3:logo_always_show, 4:plus_color,
  5:conditional_cosmetics, 6:default_cosmetics, 7:badge_id, 8:outfit_uuid}`;
  `EquippedCosmetic{1:id int64}`; `ConditionalCosmetics{1:cosmetics}` [WEB].
- Cosmetics v2: `EquippedCosmetic{1:cosmetic_id, 2:geckolib_metadata, 3:cloth_cloak, 4-8 show/over
  flags, 9:hat_height_offset, 10:flip_arm}`; `OwnedCosmetic{1:id, 2:granted_at, 3:expires_at,
  4:expiration_reason, 5:gift_info}`; `Outfit{1:id, 2:name, 3:cosmetics, 4:favorite, 5:created_at,
  6:updated_at, 7:skin_hash, 8:badge_id}`; `LoginResponse{1:logo_color, 2:logo_always_show,
  3:plus_color, 4:available_plus_colors, 5:plus_free_ids, 6:owned_cosmetics, 7:has_all_flag,
  8:rank_name, 9:favorite_ids, 10:outfits, 11:outfit_tree, 12:artist_tools,
  13:ownership_visibility, 14:tester_tools, 15:discord_rewards, 16:discord_tag_rewards}` [WEB].
- Emotes: `UseEmotePush{1:player_uuid, 2:emote_id, 3:emote_metadata, 4:emote_soundtrack_url,
  5:emote_jam_id}`; `StopEmotePush{1:player_uuid}`; `LoginResponse{5:has_all, 7:owned, 8:equipped,
  9:plus_free_ids}`; `UpdateEquippedEmotesRequest{2:equipped_emotes}` [WEB].
- Friends: `OnlineFriend{1:player, 2:status, 3:location, 4:minecraft_version, 5:just_came_online,
  6:hosted_world_joinability, 7:logo_color, 8:modpack, 9:plus_color, 10:is_radio_premium,
  11:friends_since, 12:socials, 13:rank_name, 14:country_code, 15:badge_id}`;
  `LoginResponse{1:current_status, 2:offline_friends, 3:allow_friend_requests, 6:outbound_requests,
  7:inbound_requests, 8:pinned_friends, 9:last_seen_visibility, 10:country_flag_visibility,
  11:online_friends, 12:user_created_at}` [WEB].
- Servers: `CheckAuthorizedFeaturesResponse{1:scopes, 2:associated_cosmetic_ids,
  3:associated_emote_ids, 4:associated_spray_ids}`; `GetPlayerCountsResponse.Server{1:server_id,
  2:status, 3:online_count, 4:max_count}` [WEB].
- Chat: `SendChatRequest{1:target_uuid, 2:chat_message}`;
  `ReceiveChatPush{1:sender_uuid, 2:chat_message}` [WEB].
- Badges/sprays/radio: `BadgeService.LoginResponse{1:owned_badges, 2:equipped_badge_id,
  3:has_all_badges_flag}`; `SprayService.LoginResponse{1:owned_sprays, 2:equipped_sprays,
  4:has_all_flag, 5:max_active_sprays, 6:plus_free_ids}`;
  `UseSprayRequest{1:spray_id, 2:pos, 3:facing, 4:rotation}`;
  `InboundRadioInfo{1:track, 2:station}`; `InboundRadioTrack{1:title, 2:track_id, 3:asset_id,
  4:liked, 5:artist_names, 7:duration, 8:progress, 9:position, 10:paused, 11:image_url,
  12:custom_metadata, 13:album_name, 14:royalty_free_usage_report_id}` [WEB].
- Performance: `RecordPerfSnapshotRequest` is the largest message in the dump (49 top-level fields):
  `1:fps, 2:rendered_chunk_sections, 3:loaded_chunks, 4:rendered_entities, 5:rendered_players,
  6:rendered_particles, 7:free_memory_kb, 8:total_memory_kb, 9:max_memory_kb, 10:gpu_usage,
  11:lunar_huds, 12:rendered_geckolib_cosmetics, 13:rendered_cosmetics, 14:rendered_emotes,
  15:frametime, 16:rendered_turbo_entities, 17:direct_memory_kb, 18:off_heap_memory_kb,
  19:using_external_shaders, 20:average_fps, 21:rendered_turbo_block_entities,
  22:rendered_block_entities, 23:nvidia_memory, 24:amd_memory, 25:width â€¦ 48:turbo_block_entities_far,
  49:gpu_name, 50-55:gc stats, 56-58:frame-time average/fastest/slowest, 59:graphics_backend,
  60:sodium_present, 61:texture_filtering, 62:processor_name, 63:processor_thread_count` [WEB].
- Hosted worlds: `LoginResponse{1:hosting_enabled, 2:joining_enabled, 3:max_world_player_count,
  4:ping_requests, 5:multiplayer_refresh_interval_seconds}`;
  `Heartbeat{1:allowed_join_sources, 2:max_players, 3:whitelisted_uuids, 4:online_players,
  5:offline_players, 6:ping_responses}`; `JoinHostedWorldPush{1:relay, 2:relay_session_id,
  3:joiner_uuid, 4:simple_voice_chat_endpoint}` [WEB].
- SkyBlock: `DungeonUpdate{1:early_in_door, 2:early_in_room, 3:early_in_unknown, 4:room_detection,
  5:room_secrets}`; `DungeonUpdatePush{1:sender_uuid, 2:update}` [WEB].
- Conversation (messenger): `Conversation{1:conversation_reference, 2:participants, 3:type,
  4:last_activity_time, 5:name, 6:conversation_image_url, 7:owner_uuid, 8:user_state,
  9:participant_limit, 10:invite_policy, 11:name_policy, 12:icon_policy,
  13:message_pinning_policy, 14:latest_message}`; `ConversationMessage{1:id, 2:sent_at, 3:sender,
  4:contents, 5:kind, 6:pinned}`; `LoginResponse{1:conversations, 2:participant_limit,
  3:sticker_packs, 4:emoji_categories, 5:total_conversations, 6:max_message_length,
  7:pinned_conversation_limit}` [WEB].

### GameIPC / launcher-local socket

- `gameipc.handshake.v1.Handshake{1:launch_id, 2:process_id, 3:installation_id}` [WEB].
- `gameipc.protocol.v1.LauncherboundIPCMessage{1:request_id bytes, 2:service, 3:method, 4:input bytes,
  6:full_method, 7:input_name, 8:input_full_name}`;
  `GameboundIPCMessage` oneof `{1:rpc_response, 2:push_notification Any}`;
  `IPCRpcResponse{1:request_id bytes, 2:output bytes}` [WEB].
- `gameipc.launch.v1.LaunchGameRequest{1:version, 2:module, 3:auto_join_server_ip, 4:launch_source,
  5:modpack}`; `PlayServerPush{1:auto_join_server_ip}`; `ExitGamePush{}` [WEB].
- `gameipc.auth.v1`: 8 messages over `RefreshAccount` / `AddAccount`; `gameipc.styngr.v1`: 25 messages
  over 9 radio RPCs [WEB].

## Delta against our code

Effort: **S** = one codec/enum/field fix, **M** = several fields or a new nested type, **L** = a new
module or a large message family. Status is our implementation, not the schema.

### Apollo

Method [LOCAL]: parsed our local proto archive `research/apollo/protos` (60 files, the BSR set from
`63-apollo-protos-public.md`) with the same parser and diffed every message by field number, then
checked the Rust module files for the message type constant. The public dump has **204 Apollo messages
in all 38 packages; every one of them is already present in our local archive** (the only "absent"
entries are the synthetic `map<>` entry messages `ConfigurableSettings.PropertiesEntry` and
`PlayerHandshakeMessage.ModStatusEntry`, which are not real wire messages) [LOCAL+WEB].

| message | status in our code | exact delta | effort |
|---|---|---|---|
| `apollo.waypoint.v1.DisplayWaypointMessage` | **missing in core binary codec**, JSON path only in `crates/ojbs-agent/src/apollo_client.rs` | add fields 1-9 (see notable); `WaypointTextStyle` 1-9 | **L** |
| `apollo.waypoint.v1.WaypointTextStyle` | missing | 9 fields, all bool/float | **M** |
| `apollo.waypoint.v1.ShowWaypointMessage` | missing | `1:name` | **S** |
| `apollo.waypoint.v1.HideWaypointMessage` | missing | `1:name` | **S** |
| `apollo.waypoint.v1.RemoveWaypointMessage` | missing | `1:name` | **S** |
| `apollo.waypoint.v1.ResetWaypointsMessage` | missing | empty | **S** |
| `apollo.marker.v1.{Normal,Danger,Info,Interest}Marker` | **partial** in `marker.rs` | `1:color` each; flag oneof variants | **S** |
| `apollo.common.v1.{LunarClientVersion,MinecraftVersion}` | reported "missing" by name check only | codecs live in `crates/ojbs-accounts/src/lunar_net/proto.rs`, not in core | none |
| `apollo.common.v1.{BlockLocation,Profile}` | **partial** by name check | implemented as `read_*`/`put_*` helpers in `common.rs`, not a struct named after the proto | none |
| `apollo.button/chat/configurable/...` | implemented | `research/63` counts are stale: button (6), chat (7), evnt (17), marker (10), stopwatch (12) are wired now | none |
| `Button.14 select_chat_tab`, `DisplayLiveChatMessage.3 tab_id`, `ItemStackIcon.3 custom_model_data`, `DisplayHologram.3 lines`, `OverrideNametag.2 lines`, `DisplayNotification.1-3`, `PlayerHandshake.3/5`, `TeamMember.2`, `DisplayTitle.2` | keep ours | the public dump is **older** than our archive here (local archive is a superset); adding these back would be a regression | none |

So Apollo is **schema-complete**: 0 real messages to add, 6 waypoint messages absent from the core
binary codec (JSON handled in the agent), 4 marker flag variants partial.

### Game websocket

Compared against `crates/ojbs-accounts/src/lunar_net/proto.rs` and `rpc.rs` [LOCAL].

| message | status | exact fields to add / fix | effort |
|---|---|---|---|
| `websocket.protocol.v1.WebSocketRichClosePush` | **wrong** (inferred) | fields are `1:reconnect_delay enum, 2:reason string, 3:reconnect_authenticator_jwt string`; ours is `1:delay, 2:jwt`. Enum is `IMMEDIATE=1, NORMAL=2`; our constants are `NORMAL=1, IMMEDIATE=2` (swapped) | **S** |
| `websocket.protocol.v1.ServerboundWebSocketMessage` | partial | `1:request_id` is **bytes**, ours is `string` (wire-compatible for ASCII ids) | **S** |
| `websocket.protocol.v1.WebSocketRpcResponse` | partial | `1:request_id` **bytes**; `2:output` bytes | **S** |
| `websocket.handshake.v1.MinecraftIdentity` | partial | add `4:skins repeated Skin{1:id, 2:state, 3:skin}`, `5:capes repeated Cape{1:id, 2:state, 3:texture_id, 4:alias}`, `6:attributes{1-7 + BannedScope}`, `9:name_change{1:last_changed_at, 2:allowed}` | **M** |
| `websocket.handshake.v1.GameHandshake` | partial | add `3:location`, `5:installed_mods`, `6:modpack`, `9:nvidia_memory` / `10:mesa_memory` (oneof `gpu_memory`), `11:settings`, `12:lunar_client_ui_version`; our 13/14 (gpu/processor name) are not in this dump | **M** |
| `websocket.handshake.v1.LauncherHandshake` | partial | add `3:updater_stream`, `4:electron_binaries_type`, `7:uptime_since_start`, `8:started_at`, `12:radio_info`, `13:optimized_ads`, `14:analytics`, `15:owahe`, `16:settings`, `17:safe_storage` | **M** |
| `websocket.heartbeat.v1.GameHeartbeatRequest` | matches dump, but dump lost the field | extracted file has only the nested `ModsEntry{1:key,2:value}` and no field; docs say `mods map<string,bool>`; the field number is not recoverable from this dump â€” treat as `1` only if a capture confirms it [INFERRED] | **S** |
| `websocket.handshake.v1.Handshake` | complete | dump fields 1,2,3,5,6,7,8,9,10,11,12 all modelled; we additionally model `4:hwid`, which is not in the dump | none |
| `websocket.handshake.v1.SessionIdentifyPush` | complete | `1:session_id` | none |
| `authenticator.v1.{Hello,EncryptionRequest,EncryptionResponse,EncryptionFail}Message` | complete | all fields match | none |
| `authenticator.v1.AuthSuccessMessage` | complete | `1:jwt`; we also model `2:encrypted_jwt`, which the extracted file has and the hand-written file does not | none |
| `websocket.protocol.v1.ClientboundWebSocketMessage` | complete | oneof 1 rpc_response / 2 push Any | none |
| `websocket.heartbeat.v1.{GameHeartbeatResponse,LauncherHeartbeatResponse}` | complete / missing | game response empty; launcher response `1:online_counts` not modelled | **S** |

Service-string note [LOCAL]: `rpc.rs` sends `heartbeat.v1.HeartbeatService` / `gameHeartbeat`, while the
proto names are `lunarclient.websocket.heartbeat.v1.HeartbeatService` / `GameHeartbeat`. The short
service form is what our socket uses; the dump does not say which casing the server expects.

### Launcher API / GameIPC

No GameIPC code exists in this workspace (`grep -i gameipc|28190` across `crates/` returns nothing)
[LOCAL]. The HTTP launcher API itself is not in this proto dump (it is in `docs/REST_API.md` in the
source repo, not harvested here); these rows are the local-socket half [WEB].

| message | status | fields | effort |
|---|---|---|---|
| `gameipc.handshake.v1.Handshake` | **missing** | `1:launch_id, 2:process_id, 3:installation_id` | **S** |
| `gameipc.protocol.v1.{LauncherboundIPCMessage,GameboundIPCMessage,IPCRpcResponse}` | **missing** | see notable; request ids are bytes | **M** |
| `gameipc.launch.v1.{LaunchGameRequest,PlayServerPush,ExitGamePush}` | **missing** | `1:version, 2:module, 3:auto_join_server_ip, 4:launch_source, 5:modpack`; push `1:ip`; exit empty | **M** |
| `gameipc.auth.v1` (8 messages, 2 RPCs) | **missing** | RefreshAccount / AddAccount request+response | **M** |
| `gameipc.styngr.v1` (25 messages, 9 RPCs) | **missing** | radio transport; only needed if we embed the music player | **L** |
| `gameipc.{browser,chat,location,paynow,promotion,tebex,store}.v1` | **missing** | small push/service messages, 1-5 fields each | **S** each |

## Top 15 missing messages to implement next

Ranked by value to our client; grouped by subsystem. Effort from the delta above.

| # | subsystem | message | fields to add | effort |
|---:|---|---|---|---|
| 1 | game websocket | `protocol.v1.WebSocketRichClosePush` | correct `1:enum, 2:reason, 3:jwt`; fix IMMEDIATE/NORMAL values | **S** |
| 2 | game websocket | `protocol.v1.ServerboundWebSocketMessage` | `1:request_id` bytes | **S** |
| 3 | game websocket | `handshake.v1.MinecraftIdentity` | 4 skins, 5 capes, 6 attributes, 9 name_change | **M** |
| 4 | game websocket | `handshake.v1.GameHandshake` | 3, 5, 6, 9/10, 11, 12 | **M** |
| 5 | game websocket | `handshake.v1.LauncherHandshake` | 3, 4, 7, 8, 12-17 | **M** |
| 6 | game websocket | `heartbeat.v1.GameHeartbeatRequest` | recover the `mods` map field number from a capture | **S** |
| 7 | game websocket | `subscription.v1.PlayerCosmeticsPushV2` | 1-8; the cosmetics push we will mirror | **M** |
| 8 | game websocket | `subscription.v1.EquippedCosmetic` | `1:id int64` | **S** |
| 9 | game websocket | `emote.v1.UseEmotePush` | 1-5 | **S** |
| 10 | game websocket | `friend.v1.OnlineFriend` | 1-15 | **M** |
| 11 | Apollo | `waypoint.v1.DisplayWaypointMessage` | 1-9 (binary codec; JSON exists) | **L** |
| 12 | Apollo | `waypoint.v1.WaypointTextStyle` | 1-9 | **M** |
| 13 | Apollo | `marker.v1.NormalMarker` (+ 3 siblings) | `1:color` | **S** |
| 14 | launcher API | `gameipc.handshake.v1.Handshake` | 1-3 | **S** |
| 15 | launcher API | `gameipc.protocol.v1.LauncherboundIPCMessage` | 1-4, 6-8 | **M** |

Next after those: `gameipc.launch.v1.LaunchGameRequest` (launch hand-off), `friend.v1.LoginResponse`,
`cosmetic.v2.LoginResponse`, `hostedworld.v1.JoinHostedWorldPush`.

## Method and limits

- Download: GitHub repo API for the default branch + `codeload` zip, both unauthenticated [WEB].
- Parse: local tokenizer-based proto parser; it was spot-checked against
  `lunarclient_websocket_handshake_v1_common.proto` (empty-oneof edge case fixed) and
  `lunarclient_apollo_button_v1_button.proto` [WEB].
- Rust status: message type-constant presence in `crates/ojbs-core/src/apollo/<module>.rs`. A name that
  appears only in a comment can inflate "implemented"; the waypoint result was checked by hand (no
  `waypoint.rs` exists) [LOCAL].
- The dump is not necessarily the current client: the repo README's User-Agent example says
  `Lunar Client 1.8.9-2.16.0`, and several Apollo messages in it are older than our BSR archive [INFERRED].
  Where the two disagree, prefer the newer archive for Apollo and this dump for the websocket/GameIPC
  schemas, which we did not have before.
- `reqwest` does not appear in any proto; it is a launcher HTTP dependency, not a wire message [WEB].
- Apache-licensed or not, the repo has no license: facts (field numbers, names) are recorded here,
  no text is copied into a build.
