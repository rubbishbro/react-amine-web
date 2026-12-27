import type { components } from './schema';
import { ApiError, apiJson } from './http';

export { ApiError, apiJson };

export type PostPublic = components['schemas']['PostPublic'];
export type PostPage = components['schemas']['PostPage'];
export type PostCreateRequest = components['schemas']['PostCreateRequest'];
export type PostUpdateRequest = components['schemas']['PostUpdateRequest'];
export type CommentWithAuthor = components['schemas']['CommentWithAuthor'];
export type CommentLikeResponse = components['schemas']['CommentLikeResponse'];
export type LikeToggleResponse = components['schemas']['LikeToggleResponse'];
export type FavoriteToggleResponse = components['schemas']['FavoriteToggleResponse'];
export type PostInteractionStatus = components['schemas']['PostInteractionStatus'];
export type SearchAllResponse = components['schemas']['SearchAllResponse'];
export type AnimeWeekday = components['schemas']['AnimeWeekday'];
export type HealthResponse = components['schemas']['HealthResponse'];
export type UserMe = components['schemas']['UserMe'];
export type UserPublic = components['schemas']['UserPublic'];
export type ProfileUpdateRequest = components['schemas']['ProfileUpdateRequest'];
export type EmailCodeSendResponse = components['schemas']['EmailCodeSendResponse'];
export type RelationStatus = components['schemas']['RelationStatus'];
export type UserRelationStats = components['schemas']['UserRelationStats'];
export type NotificationOut = components['schemas']['NotificationOut'];
export type AnnouncementOut = components['schemas']['AnnouncementOut'];
export type DmMessageOut = components['schemas']['DmMessageOut'];
export type DmThreadSummary = components['schemas']['DmThreadSummary'];
export type PresenceResponse = components['schemas']['PresenceResponse'];
export type WsTicketResponse = components['schemas']['WsTicketResponse'];
export type UploadResponse = components['schemas']['UploadResponse'];
export type MascotInfoResponse = components['schemas']['MascotInfoResponse'];
export type MascotChatResponse = components['schemas']['MascotChatResponse'];
export type MascotTurn = components['schemas']['MascotTurn'];
export type MascotSettings = components['schemas']['MascotSettingsView'];
export type MascotSettingsInput = components['schemas']['MascotSettingsRequest'];

// --- Posts & Markdown ---

export function fetchPosts(
	params: {
		skip?: number;
		limit?: number;
		category?: string;
		author_id?: number;
		latest?: boolean;
		sort?: 'active' | 'latest' | 'hot';
	} = {},
	customFetch: typeof fetch = fetch
): Promise<PostPage> {
	const qs = new URLSearchParams();
	if (params.skip) qs.set('skip', String(params.skip));
	if (params.limit) qs.set('limit', String(params.limit));
	if (params.category) qs.set('category', params.category);
	if (params.author_id) qs.set('author_id', String(params.author_id));
	if (params.latest) qs.set('latest', 'true');
	if (params.sort) qs.set('sort', params.sort);
	const suffix = qs.toString() ? `?${qs.toString()}` : '';
	return apiJson<PostPage>(`/api/v1/posts${suffix}`, {}, customFetch);
}

export function fetchPostById(
	id: number,
	customFetch: typeof fetch = fetch,
	trackView = false
): Promise<PostPublic> {
	const qs = trackView ? '?track_view=true' : '?track_view=false';
	return apiJson<PostPublic>(`/api/v1/posts/${id}${qs}`, {}, customFetch);
}

export function createPost(payload: PostCreateRequest): Promise<PostPublic> {
	return apiJson<PostPublic>('/api/v1/posts', {
		method: 'POST',
		body: JSON.stringify(payload)
	});
}

export function updatePost(id: number, payload: PostUpdateRequest): Promise<PostPublic> {
	return apiJson<PostPublic>(`/api/v1/posts/${id}`, {
		method: 'PUT',
		body: JSON.stringify(payload)
	});
}

export function deletePost(id: number): Promise<PostPublic> {
	return apiJson<PostPublic>(`/api/v1/posts/${id}`, { method: 'DELETE' });
}

export function setPostPinned(id: number, pinned: boolean): Promise<PostPublic> {
	return apiJson<PostPublic>(`/api/v1/posts/${id}/pin`, {
		method: pinned ? 'POST' : 'DELETE'
	});
}

export function previewMarkdown(content: string): Promise<{ html: string }> {
	return apiJson<{ html: string }>('/api/v1/posts/preview', {
		method: 'POST',
		body: JSON.stringify({ content })
	});
}

// --- Comments ---

export function fetchPostComments(
	postId: number,
	customFetch: typeof fetch = fetch
): Promise<CommentWithAuthor[]> {
	return apiJson<CommentWithAuthor[]>(`/api/v1/comments/post/${postId}`, {}, customFetch);
}

export function createComment(payload: {
	post_id: number;
	content: string;
	parent_id?: number | null;
}): Promise<CommentWithAuthor> {
	return apiJson<CommentWithAuthor>('/api/v1/comments', {
		method: 'POST',
		body: JSON.stringify(payload)
	});
}

export function deleteComment(commentId: number): Promise<{ message: string }> {
	return apiJson<{ message: string }>(`/api/v1/comments/${commentId}`, { method: 'DELETE' });
}

export function toggleCommentLike(commentId: number): Promise<CommentLikeResponse> {
	return apiJson<CommentLikeResponse>(`/api/v1/comments/${commentId}/like`, { method: 'POST' });
}

// --- Interactions ---

export function togglePostLike(postId: number): Promise<LikeToggleResponse> {
	return apiJson<LikeToggleResponse>(`/api/v1/interact/posts/${postId}/like`, { method: 'POST' });
}

export function togglePostFavorite(postId: number): Promise<FavoriteToggleResponse> {
	return apiJson<FavoriteToggleResponse>(`/api/v1/interact/posts/${postId}/favorite`, {
		method: 'POST'
	});
}

export function fetchMyPostInteraction(
	postId: number,
	customFetch: typeof fetch = fetch
): Promise<PostInteractionStatus> {
	return apiJson<PostInteractionStatus>(`/api/v1/interact/posts/${postId}/me`, {}, customFetch, false);
}

// --- Search & Anime ---

export function searchAll(
	q: string,
	customFetch: typeof fetch = fetch,
	paging?: { post_skip: number; post_limit: number; user_skip: number; user_limit: number }
): Promise<SearchAllResponse> {
	const qs = new URLSearchParams({ q });
	for (const [key, value] of Object.entries(paging ?? {})) qs.set(key, String(value));
	return apiJson<SearchAllResponse>(`/api/v1/search/all?${qs.toString()}`, {}, customFetch);
}

export function fetchAnimeCalendar(customFetch: typeof fetch = fetch): Promise<AnimeWeekday[]> {
	return apiJson<AnimeWeekday[]>('/api/v1/anime/calendar', {}, customFetch);
}

// --- Auth, Users & Relations ---

export function requestEmailChange(new_email: string, current_password: string) {
	return apiJson<components['schemas']['EmailChangeCodes']>('/api/v1/users/me/email/codes', {
		method: 'POST',
		body: JSON.stringify({ new_email, current_password })
	});
}

export function confirmEmailChange(new_email: string, old_code: string, new_code: string) {
	return apiJson<components['schemas']['MessageResponse']>('/api/v1/users/me/email', {
		method: 'PUT',
		body: JSON.stringify({ new_email, old_code, new_code })
	});
}

export function loginWithPassword(identifier: string, password: string): Promise<UserMe> {
	return apiJson<UserMe>(
		'/api/v1/auth/login',
		{
			method: 'POST',
			body: JSON.stringify({ identifier, password })
		},
		fetch,
		false
	);
}

export function logoutSession(): Promise<{ message: string }> {
	return apiJson<{ message: string }>('/api/v1/auth/logout', { method: 'POST' }, fetch, false);
}

export function sendEmailCode(
	email: string,
	purpose: 'register' | 'reset_password'
): Promise<EmailCodeSendResponse> {
	return apiJson<EmailCodeSendResponse>(
		'/api/v1/auth/email-code/send',
		{
			method: 'POST',
			body: JSON.stringify({ email, purpose })
		},
		fetch,
		false
	);
}

export function registerByEmail(payload: {
	email: string;
	username: string;
	password: string;
	code: string;
}): Promise<UserMe> {
	return apiJson<UserMe>(
		'/api/v1/auth/register-email',
		{
			method: 'POST',
			body: JSON.stringify(payload)
		},
		fetch,
		false
	);
}

export function resetPasswordByCode(payload: {
	email: string;
	code: string;
	new_password: string;
}): Promise<{ message: string }> {
	return apiJson<{ message: string }>(
		'/api/v1/auth/password-reset',
		{
			method: 'POST',
			body: JSON.stringify(payload)
		},
		fetch,
		false
	);
}

export function fetchCurrentUser(customFetch: typeof fetch = fetch): Promise<UserMe> {
	return apiJson<UserMe>('/api/v1/users/me', {}, customFetch);
}

export function updateMyProfile(payload: ProfileUpdateRequest): Promise<UserMe> {
	return apiJson<UserMe>('/api/v1/users/me', {
		method: 'PATCH',
		body: JSON.stringify(payload)
	});
}

export function fetchPublicUser(id: number, customFetch: typeof fetch = fetch): Promise<UserPublic> {
	return apiJson<UserPublic>(`/api/v1/users/${id}`, {}, customFetch);
}

export function fetchUserStats(
	id: number,
	customFetch: typeof fetch = fetch
): Promise<UserRelationStats> {
	return apiJson<UserRelationStats>(`/api/v1/users/${id}/stats`, {}, customFetch);
}

export function fetchRelationStatus(id: number): Promise<RelationStatus> {
	return apiJson<RelationStatus>(`/api/v1/users/${id}/relation`, {}, fetch, false);
}

export function followUser(id: number): Promise<{ success: boolean }> {
	return apiJson<{ success: boolean }>(`/api/v1/users/${id}/follow`, { method: 'POST' });
}

export function unfollowUser(id: number): Promise<{ success: boolean }> {
	return apiJson<{ success: boolean }>(`/api/v1/users/${id}/follow`, { method: 'DELETE' });
}

export function blockUser(id: number): Promise<{ success: boolean }> {
	return apiJson<{ success: boolean }>(`/api/v1/users/${id}/block`, { method: 'POST' });
}

export function unblockUser(id: number): Promise<{ success: boolean }> {
	return apiJson<{ success: boolean }>(`/api/v1/users/${id}/block`, { method: 'DELETE' });
}

export function fetchMyBlockedUsers(): Promise<UserPublic[]> {
	return apiJson<UserPublic[]>('/api/v1/users/me/blocked');
}

export function fetchUserFollowing(id: number): Promise<UserPublic[]> {
	return apiJson<UserPublic[]>(`/api/v1/users/${id}/following`);
}

export function activateAdminRole(secretKey: string, currentPassword: string): Promise<UserMe> {
	return apiJson<UserMe>('/api/v1/admin/activate', {
		method: 'POST',
		body: JSON.stringify({ secret_key: secretKey, current_password: currentPassword })
	});
}

// --- Notifications & Announcements ---

export function fetchNotifications(
	params: { skip?: number; limit?: number; unread_only?: boolean } = {}
): Promise<NotificationOut[]> {
	const qs = new URLSearchParams();
	if (params.skip) qs.set('skip', String(params.skip));
	if (params.limit) qs.set('limit', String(params.limit));
	if (params.unread_only) qs.set('unread_only', 'true');
	const suffix = qs.toString() ? `?${qs.toString()}` : '';
	return apiJson<NotificationOut[]>(`/api/v1/notifications${suffix}`);
}

export function fetchUnreadNotificationCount(): Promise<{ unread_count: number }> {
	return apiJson<{ unread_count: number }>('/api/v1/notifications/unread-count', {}, fetch, false);
}

export function fetchUnreadDmCount(): Promise<{ unread_count: number }> {
	return apiJson<{ unread_count: number }>('/api/v1/dm/unread-count', {}, fetch, false);
}

export function fetchAnnouncements(): Promise<AnnouncementOut[]> {
	return apiJson<AnnouncementOut[]>('/api/v1/notifications/announcements');
}

export function markNotificationRead(id: number): Promise<NotificationOut> {
	return apiJson<NotificationOut>(`/api/v1/notifications/${id}/read`, { method: 'PATCH' });
}

export function markAllNotificationsRead(): Promise<{ marked: number }> {
	return apiJson<{ marked: number }>('/api/v1/notifications/read-all', { method: 'POST' });
}

export function clearReadNotifications(): Promise<{ deleted: number }> {
	return apiJson<{ deleted: number }>('/api/v1/notifications/clear-read', { method: 'DELETE' });
}

// --- Direct Messages ---

export function fetchDmThreads(): Promise<DmThreadSummary[]> {
	return apiJson<DmThreadSummary[]>('/api/v1/dm/threads');
}

export const DM_PAGE_SIZE = 50;

export function fetchDmThread(otherId: number, beforeId?: number): Promise<DmMessageOut[]> {
	const query = new URLSearchParams({ limit: String(DM_PAGE_SIZE) });
	if (beforeId) query.set('before_id', String(beforeId));
	return apiJson<DmMessageOut[]>(`/api/v1/dm/thread/${otherId}?${query}`);
}

export function markDmRead(otherId: number, message_ids: number[]) {
	return apiJson<components['schemas']['MarkedReadResponse']>(`/api/v1/dm/thread/${otherId}/read`, {
		method: 'POST',
		body: JSON.stringify({ message_ids })
	});
}

export function sendDmMessage(receiverId: number, content: string): Promise<DmMessageOut> {
	return apiJson<DmMessageOut>('/api/v1/dm/send', {
		method: 'POST',
		body: JSON.stringify({ receiver_id: receiverId, content })
	});
}

export function recallDmMessage(messageId: number): Promise<DmMessageOut> {
	return apiJson<DmMessageOut>(`/api/v1/dm/${messageId}/recall`, { method: 'POST' });
}

export function fetchDmPresence(
	customFetch: typeof fetch = fetch
): Promise<PresenceResponse> {
	return apiJson<PresenceResponse>('/api/v1/dm/presence', {}, customFetch, false);
}

export function issueDmWsTicket(): Promise<WsTicketResponse> {
	return apiJson<WsTicketResponse>('/api/v1/dm/ws-ticket', { method: 'POST' });
}

// --- Upload, Mascot & Admin ---

export function uploadPublicMedia(file: File): Promise<UploadResponse> {
	if (file.size === 0 || file.size > 10 * 1024 * 1024) {
		throw new ApiError('请选择非空且不超过 10 MB 的文件', 400);
	}
	const form = new FormData();
	form.append('file', file);
	return apiJson<UploadResponse>('/api/v1/upload', {
		method: 'POST',
		body: form
	});
}

export function fetchMascotInfo(): Promise<MascotInfoResponse> {
	return apiJson<MascotInfoResponse>('/api/v1/ai/mascot/info');
}

export function chatWithMascot(
	message: string,
	history: MascotTurn[] = [],
	character = 'reimu'
): Promise<MascotChatResponse> {
	return apiJson<MascotChatResponse>('/api/v1/ai/mascot/chat', {
		method: 'POST',
		body: JSON.stringify({ message, history, character })
	});
}

const mascotSettingsUrl = '/api/v1/admin/mascot';

export function getMascotSettings() {
	return apiJson<MascotSettings>(mascotSettingsUrl, { cache: 'no-store' });
}

export function saveMascotSettings(input: MascotSettingsInput) {
	return apiJson<MascotSettings>(mascotSettingsUrl, { method: 'PUT', body: JSON.stringify(input) });
}

export function resetMascotSettings() {
	return apiJson<MascotSettings>(mascotSettingsUrl, { method: 'DELETE' });
}

export function testMascotSettings(input: MascotSettingsInput) {
	return apiJson<components['schemas']['MascotTestResult']>(mascotSettingsUrl + '/test', {
		method: 'POST',
		body: JSON.stringify(input)
	});
}

export function adminListUsers(q = ''): Promise<UserMe[]> {
	const qs = q.trim() ? `?q=${encodeURIComponent(q.trim())}` : '';
	return apiJson<UserMe[]>(`/api/v1/admin/users${qs}`);
}

export function adminSetMute(userId: number, mute: boolean, reason = ''): Promise<UserMe> {
	return apiJson<UserMe>(`/api/v1/admin/users/${userId}/mute`, {
		method: mute ? 'POST' : 'DELETE',
		body: mute ? JSON.stringify({ reason }) : undefined
	});
}

export function adminSetBan(userId: number, ban: boolean, reason = ''): Promise<UserMe> {
	return apiJson<UserMe>(`/api/v1/admin/users/${userId}/ban`, {
		method: ban ? 'POST' : 'DELETE',
		body: ban ? JSON.stringify({ reason }) : undefined
	});
}

export function adminSetTitle(userId: number, title: string): Promise<UserMe> {
	return apiJson<UserMe>(`/api/v1/admin/users/${userId}/title`, {
		method: 'PUT',
		body: JSON.stringify({ title })
	});
}

export function adminCreateAnnouncement(
	title: string,
	content: string
): Promise<AnnouncementOut> {
	return apiJson<AnnouncementOut>('/api/v1/notifications/announcements', {
		method: 'POST',
		body: JSON.stringify({ title, content })
	});
}

export function adminDeleteAnnouncement(id: number): Promise<{ message: string }> {
	return apiJson<{ message: string }>(`/api/v1/notifications/announcements/${id}`, {
		method: 'DELETE'
	});
}
